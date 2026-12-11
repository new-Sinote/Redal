//! Step 4 audio: WASAPI capture (system loopback + microphone) -> mix on one QPC timeline ->
//! Media Foundation AAC encode -> bounded ring, ready for the single-track muxer.
//!
//! The design mirrors the video path's discipline: timestamps come from the capture buffers'
//! QPC positions rebased to the recorder's T0 (never from arrival time), every queue is bounded,
//! and a capture failure degrades to "that source is silent" instead of killing the recorder.
//! Per-process loopback (Phase 5 detection supplies the pid) is currently BLOCKED: the
//! async activation API fail-fasts on the target machine (see the gate report). Sessions
//! fall back to system loopback, logged.
#![allow(unsafe_op_in_unsafe_fn)] // the WASAPI / Media Foundation boundary

use std::collections::VecDeque;
use std::error::Error;
use std::mem::ManuallyDrop;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::WAIT_OBJECT_0;
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
    AUDCLNT_STREAMFLAGS_LOOPBACK, EDataFlow, IAudioCaptureClient, IAudioClient,
    IMMDeviceEnumerator, MMDeviceEnumerator, WAVEFORMATEX, eCapture, eConsole, eRender,
};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CLSCTX_ALL, CoTaskMemFree};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::core::{Interface, PCWSTR, PWSTR};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Pipeline format: everything is converted to this before mixing/encoding.
pub const SAMPLE_RATE: u32 = 48_000;
pub const CHANNELS: u16 = 2;
/// AAC bitrate for the mixed track (muxide single-track design, Step 4 decision).
pub const AAC_BITRATE: u32 = 160_000;

const FRAME_100NS_NUM: i64 = 10_000_000; // 100 ns units per second

/// Current QPC in 100 ns units, the one clock video ticks and audio buffers share.
///
/// WASAPI buffer positions are already 100 ns units, and raw QPC ticks are only 100 ns
/// when the performance frequency is exactly 10 MHz (true on the target machine, but not
/// a law). Convert through the reported frequency instead of assuming a divisor —
/// an assumed `/10` here put every audio timestamp a full uptime-epoch away from video.
pub fn qpc_100ns() -> i64 {
    static FREQUENCY: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    let frequency = *FREQUENCY.get_or_init(|| unsafe {
        let mut value = 10_000_000i64;
        let _ = windows::Win32::System::Performance::QueryPerformanceFrequency(&mut value);
        if value <= 0 { 10_000_000 } else { value }
    });
    unsafe {
        let mut counter = 0i64;
        let _ = windows::Win32::System::Performance::QueryPerformanceCounter(&mut counter);
        (counter as i128 * 10_000_000 / frequency as i128) as i64
    }
}

fn frames_to_100ns(frames: i64) -> i64 {
    frames * FRAME_100NS_NUM / SAMPLE_RATE as i64
}

// -------------------------------------------------------------------------- ring

/// One encoded AAC access unit in the audio ring.
#[derive(Clone, Debug)]
pub struct AudioPacket {
    pub data: Arc<Vec<u8>>,
    pub pts_100ns: i64,
    pub duration_100ns: i64,
}

/// Bounded ring of AAC packets, sized like the video ring (same clip window + one GOP of
/// slack, 25 % byte headroom). Eviction drops the oldest packets whole; AAC frames are
/// independent, so no GOP alignment is needed.
pub struct AudioRing {
    packets: VecDeque<AudioPacket>,
    bytes: usize,
    max_bytes: usize,
    max_duration_100ns: i64,
}

impl AudioRing {
    pub fn for_clip(clip_seconds: u32) -> Self {
        let one_second_bytes = AAC_BITRATE as usize / 8;
        Self {
            packets: VecDeque::new(),
            bytes: 0,
            // 2x headroom over the 160 kbit/s target: the MS AAC encoder actually runs
            // ~200 kbit/s, and at exactly 1.25x the byte cap evicted the ring down to
            // 26 s while the video ring held 31 s (measured in the Step 4 test run).
            // The duration cap is the binding limit; this remains a hard safety bound.
            max_bytes: one_second_bytes * (clip_seconds as usize + 2) * 2,
            max_duration_100ns: clip_seconds as i64 * 10_000_000 + 10_000_000,
        }
    }

    pub fn push(&mut self, packet: AudioPacket) {
        self.bytes += packet.data.len();
        self.packets.push_back(packet);
        self.evict();
    }

    /// Drop everything (session boundary: a new stream's timestamps restart at zero).
    pub fn clear(&mut self) {
        self.packets.clear();
        self.bytes = 0;
    }

    pub fn snapshot(&self) -> Vec<AudioPacket> {
        self.packets.iter().cloned().collect()
    }

    pub fn stats(&self) -> (usize, usize) {
        (self.bytes, self.packets.len())
    }

    fn evict(&mut self) {
        while !self.packets.is_empty() {
            let duration = match (self.packets.front(), self.packets.back()) {
                (Some(first), Some(last)) => {
                    (last.pts_100ns + last.duration_100ns) - first.pts_100ns
                }
                _ => 0,
            };
            if self.bytes <= self.max_bytes && duration <= self.max_duration_100ns {
                return;
            }
            // With a single packet left there is nothing older to drop; keeping it beats
            // an empty ring (same min-clip logic as the video ring).
            if self.packets.len() == 1 {
                return;
            }
            if let Some(dropped) = self.packets.pop_front() {
                self.bytes -= dropped.data.len();
            }
        }
    }
}

// ----------------------------------------------------------------------- mixing

struct Chunk {
    pts_100ns: i64,
    /// Interleaved stereo f32 at 48 kHz.
    samples: Vec<f32>,
}

/// Mix one source chunk into the pending timeline at its QPC position. Gaps become silence
/// (the pending buffer is zero-extended up to the chunk), overlaps sum. `anchor_pts` is the
/// QPC timestamp (100 ns) of `pending[0]`; it is (re)anchored by the first chunk and advanced
/// by the flush path as audio is submitted.
///
/// The timeline lives in the PTS domain, not in frame-index space: endpoint clocks run a
/// fraction of a percent off nominal (measured ~0.16 % on the target machine), so converting
/// absolute QPC to a nominal-rate frame index stretches the timeline by that much (measured:
/// +0.95 s of drift over 590 s). Anchoring to each chunk's pts bounds the error to one frame.
fn mix_chunk(pending: &mut Vec<f32>, anchor_pts: &mut Option<i64>, chunk: &Chunk) {
    let frames = (chunk.samples.len() / CHANNELS as usize) as i64;
    if frames == 0 {
        return;
    }
    let Some(anchor) = *anchor_pts else {
        *anchor_pts = Some(chunk.pts_100ns);
        pending.extend_from_slice(&chunk.samples);
        return;
    };
    // Chunk start relative to the pending timeline start, in frames (rounded, so per-chunk
    // clock skew lands within half a frame instead of accumulating).
    let delta_100ns = chunk.pts_100ns - anchor;
    let start_offset = (delta_100ns * SAMPLE_RATE as i64 + FRAME_100NS_NUM / 2) / FRAME_100NS_NUM;
    if start_offset + frames <= 0 {
        return; // entirely inside audio already submitted to the encoder
    }
    // One rule covers every case: drop any already-submitted prefix, then sum what remains
    // into the pending buffer at its timeline offset. A gap resizes with zeros first
    // (silence — time is never compressed); an overlap sums into existing samples.
    let skip = if start_offset < 0 {
        (-start_offset * CHANNELS as i64) as usize
    } else {
        0
    };
    let live = &chunk.samples[skip..];
    let offset = (start_offset.max(0) * CHANNELS as i64) as usize;
    if offset + live.len() > pending.len() {
        pending.resize(offset + live.len(), 0.0);
    }
    for (index, sample) in live.iter().enumerate() {
        pending[offset + index] += *sample;
    }
}

// ------------------------------------------------------------------ conversion

struct SourceFormat {
    channels: u16,
    sample_rate: u32,
    is_float: bool,
    bits: u16,
    block_align: usize,
}

/// Read a WAVEFORMATEX (already fetched from the device), resolving extensible subformats.
unsafe fn parse_format(mix: *const WAVEFORMATEX) -> Result<SourceFormat> {
    if mix.is_null() {
        return Err("endpoint mix format was null".into());
    }
    let tag = (*mix).wFormatTag;
    let is_float = if tag == 0xFFFE {
        // WAVE_FORMAT_EXTENSIBLE: SubFormat GUID at offset 24, first u16 is 1 (PCM) or 3 (float).
        let sub = *((mix as *const u8).add(24) as *const u16);
        sub == 3
    } else {
        tag == 3 // WAVE_FORMAT_IEEE_FLOAT
    };
    Ok(SourceFormat {
        channels: (*mix).nChannels,
        sample_rate: (*mix).nSamplesPerSec,
        is_float,
        bits: (*mix).wBitsPerSample,
        block_align: (*mix).nBlockAlign as usize,
    })
}

/// Convert endpoint PCM (any supported format) to interleaved stereo f32 at 48 kHz.
/// Resampling is streaming linear interpolation with a one-frame lookahead — endpoints on
/// the target machine are natively 48 kHz, so this normally passes straight through.
struct Converter {
    format: SourceFormat,
    /// Native-rate stereo frames awaiting resample lookahead.
    pending: Vec<f32>,
    /// Fractional read position inside `pending`, in frames.
    position: f64,
}

impl Converter {
    fn new(format: SourceFormat) -> Self {
        Self {
            format,
            pending: Vec::new(),
            position: 0.0,
        }
    }

    fn convert(&mut self, data: &[u8], frames: usize, silent: bool) -> Vec<f32> {
        let channels = self.format.channels.max(1) as usize;
        let mut native: Vec<f32> = Vec::with_capacity(frames * 2);
        for frame in 0..frames {
            for channel in 0..2 {
                let source_channel = channel.min(channels - 1);
                let sample = if silent {
                    0.0
                } else {
                    self.read_sample(data, frame * channels + source_channel)
                };
                native.push(sample);
            }
        }
        if self.format.sample_rate == SAMPLE_RATE {
            return native;
        }
        self.pending.extend_from_slice(&native);
        let step = self.format.sample_rate as f64 / SAMPLE_RATE as f64;
        let available = self.pending.len() / 2;
        let mut out = Vec::new();
        while (self.position as usize) + 1 < available {
            let index = self.position as usize;
            let frac = (self.position - index as f64) as f32;
            for channel in 0..2 {
                let a = self.pending[index * 2 + channel];
                let b = self.pending[(index + 1) * 2 + channel];
                out.push(a + (b - a) * frac);
            }
            self.position += step;
        }
        let consumed = self.position as usize;
        if consumed > 0 {
            self.pending.drain(..consumed * 2);
            self.position -= consumed as f64;
        }
        out
    }

    fn read_sample(&self, data: &[u8], sample_index: usize) -> f32 {
        let bytes_per = (self.format.bits as usize).max(8) / 8;
        let offset = sample_index * bytes_per;
        if offset + bytes_per > data.len() {
            return 0.0;
        }
        let slice = &data[offset..offset + bytes_per];
        if self.format.is_float {
            match bytes_per {
                4 => f32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]),
                8 => f64::from_le_bytes([
                    slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
                ]) as f32,
                _ => 0.0,
            }
        } else {
            match bytes_per {
                2 => i16::from_le_bytes([slice[0], slice[1]]) as f32 / 32768.0,
                3 => {
                    let value = i32::from_le_bytes([slice[0], slice[1], slice[2], 0]);
                    let sign_extended = (value << 8) >> 8;
                    sign_extended as f32 / 8_388_608.0
                }
                4 => {
                    i32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]) as f32
                        / 2_147_483_648.0
                }
                _ => 0.0,
            }
        }
    }
}

// --------------------------------------------------------------------- capture

#[derive(Clone, Copy)]
pub enum SourceKind {
    SystemLoopback,
    Microphone,
    /// Per-process loopback for the tracked game pid (Step 5); falls back to system
    /// loopback when activation fails (logged, never fatal to the recorder).
    ProcessLoopback(u32),
}

impl SourceKind {
    fn label(self) -> &'static str {
        match self {
            SourceKind::SystemLoopback => "system-loopback",
            SourceKind::Microphone => "microphone",
            SourceKind::ProcessLoopback(_) => "process-loopback",
        }
    }

    fn flow(self) -> EDataFlow {
        match self {
            SourceKind::SystemLoopback | SourceKind::ProcessLoopback(_) => eRender,
            SourceKind::Microphone => eCapture,
        }
    }

    fn stream_flags(self) -> u32 {
        match self {
            SourceKind::SystemLoopback | SourceKind::ProcessLoopback(_) => {
                AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK
            }
            SourceKind::Microphone => AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
        }
    }
}

/// One capture thread. Failures are logged and end the thread; the recorder keeps going
/// with whatever sources remain (video is never held hostage to an audio device).
fn capture_thread(kind: SourceKind, t0_100ns: i64, stop: Arc<AtomicBool>, tx: SyncSender<Chunk>) {
    let label = kind.label();
    let result = crate::capture::with_apartment(|| capture_loop(kind, t0_100ns, &stop, &tx));
    match result {
        Ok(()) => println!("audio[{label}]   : stopped cleanly"),
        Err(error) => println!("audio[{label}]   : stopped ({error}); that source stays silent"),
    }
}

fn capture_loop(
    kind: SourceKind,
    t0_100ns: i64,
    stop: &AtomicBool,
    tx: &SyncSender<Chunk>,
) -> Result<()> {
    unsafe {
        // Endpoint acquisition: per-process loopback activates asynchronously and falls
        // back to the system render endpoint on any failure (logged, never fatal).
        let open_endpoint = |flow: EDataFlow| -> Result<(IAudioClient, *mut WAVEFORMATEX)> {
            let enumerator: IMMDeviceEnumerator = windows::Win32::System::Com::CoCreateInstance(
                &MMDeviceEnumerator,
                None,
                CLSCTX_ALL,
            )?;
            let device = enumerator.GetDefaultAudioEndpoint(flow, eConsole)?;
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
            let mix = client.GetMixFormat()?;
            Ok((client, mix))
        };
        let (client, mix) = match kind {
            SourceKind::ProcessLoopback(pid) => {
                // BLOCKED (Step 5): ActivateAudioInterfaceAsync fail-fasts this process
                // nondeterministically inside COM on the target machine — reproduced
                // target-independently (explorer.exe too), with macro-generated and
                // hand-written handlers, on capture/main/dedicated threads. Full evidence
                // in docs/ai/STEP-5-GATE-REPORT.md. System loopback covers the session.
                println!(
                    "audio[{}]: per-process loopback for pid {pid} unavailable (activation blocked); system loopback instead",
                    kind.label()
                );
                open_endpoint(eRender)?
            }
            _ => open_endpoint(kind.flow())?,
        };
        let format = parse_format(mix)?;
        let event = CreateEventW(None, false, false, PCWSTR::null())?;
        let init = client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            kind.stream_flags(),
            0,
            0,
            mix,
            None,
        );
        CoTaskMemFree(Some(mix as *mut _));
        init?;
        let capture: IAudioCaptureClient = client.GetService()?;
        client.SetEventHandle(event)?;
        client.Start()?;
        println!(
            "audio[{}]: {} Hz, {} ch, {}-bit {}",
            kind.label(),
            format.sample_rate,
            format.channels,
            format.bits,
            if format.is_float { "float" } else { "int" }
        );
        let mut converter = Converter::new(format);
        let mut running = true;
        while running && !stop.load(Ordering::SeqCst) {
            let waited = WaitForSingleObject(event, 100);
            if waited != WAIT_OBJECT_0 || stop.load(Ordering::SeqCst) {
                continue;
            }
            loop {
                let packet_frames = match capture.GetNextPacketSize() {
                    Ok(frames) => frames,
                    Err(_) => break,
                };
                if packet_frames == 0 {
                    break;
                }
                let mut data: *mut u8 = std::ptr::null_mut();
                let mut frames = 0u32;
                let mut flags = 0u32;
                let mut qpc = 0u64;
                if capture
                    .GetBuffer(&mut data, &mut frames, &mut flags, None, Some(&mut qpc))
                    .is_err()
                {
                    break;
                }
                let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
                let bytes_len = frames as usize * converter.format.block_align;
                let samples = if data.is_null() || frames == 0 {
                    Vec::new()
                } else {
                    let slice = std::slice::from_raw_parts(data, bytes_len);
                    converter.convert(slice, frames as usize, silent)
                };
                let _ = capture.ReleaseBuffer(frames);
                if !samples.is_empty() {
                    let chunk = Chunk {
                        pts_100ns: qpc as i64 - t0_100ns,
                        samples,
                    };
                    if tx.send(chunk).is_err() {
                        running = false;
                        break;
                    }
                }
            }
        }
        let _ = client.Stop();
        windows::Win32::Foundation::CloseHandle(event).ok();
        Ok(())
    }
}

// ------------------------------------------------------------------ AAC encoder

pub struct AacEncoder {
    transform: IMFTransform,
    /// `None` for synchronous MFTs (the Microsoft AAC encoder does not implement
    /// `GetAttributes` and exposes no event generator); output is then pulled with
    /// `ProcessOutput` until `MF_E_TRANSFORM_NEED_MORE_INPUT`.
    generator: Option<IMFMediaEventGenerator>,
    provides_samples: bool,
    /// Caller-allocated output buffer size (only used when the MFT does not provide samples).
    output_cb_size: u32,
    queue: VecDeque<(Vec<f32>, i64)>,
    eos_sent: bool,
    pub name: String,
}

impl AacEncoder {
    pub fn new() -> Result<Self> {
        unsafe {
            let (transform, name) = pick_aac_encoder()?;
            // GetAttributes returns E_NOTIMPL on this MFT; absence of attributes just means
            // "assume synchronous until the event-generator cast below says otherwise".
            if let Ok(attributes) = transform.GetAttributes() {
                if attributes.GetUINT32(&MF_TRANSFORM_ASYNC).unwrap_or(0) == 1 {
                    attributes.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1)?;
                }
            }
            let output_type = build_aac_output_type(&transform)?;
            transform
                .SetOutputType(0, &output_type, 0)
                .map_err(|error| format!("AAC SetOutputType: {error}"))?;
            // Take the MFT's own offered PCM16/48 kHz/stereo type exactly as offered: a
            // hand-built type, and even pinning ours onto an offered one, is rejected with
            // MF_E_INVALIDMEDIATYPE by this encoder (measured). Its *float* offered types
            // are accepted but the samples are then read as int16 (measured: clean sine in,
            // 4.9 kHz garbage out at 2x duration), so the pipeline converts to PCM16 here.
            let mut input_type = None;
            let mut index = 0u32;
            while let Ok(offered) = transform.GetInputAvailableType(0, index) {
                if offered.GetGUID(&MF_MT_SUBTYPE).unwrap_or_default() == MFAudioFormat_PCM
                    && offered
                        .GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)
                        .unwrap_or(0)
                        == SAMPLE_RATE
                    && offered.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).unwrap_or(0) == CHANNELS as u32
                    && offered.GetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE).unwrap_or(0) == 16
                {
                    input_type = Some(offered);
                    break;
                }
                index += 1;
            }
            let input_type = match input_type {
                Some(offered) => offered,
                None => {
                    let built = MFCreateMediaType()?;
                    built.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
                    built.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
                    built.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, SAMPLE_RATE)?;
                    built.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, CHANNELS as u32)?;
                    built.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
                    built.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
                    built.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, SAMPLE_RATE * 4)?;
                    built
                }
            };
            if let Err(error) = transform.SetInputType(0, &input_type, 0) {
                // Diagnostic dump (only on this failure path): what does this MFT offer?
                let mut index = 0u32;
                while let Ok(offered) = transform.GetInputAvailableType(0, index) {
                    println!(
                        "audio[encoder] : input[{}] subtype={:?} ch={:?} rate={:?} bits={:?}",
                        index,
                        offered.GetGUID(&MF_MT_SUBTYPE),
                        offered.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS),
                        offered.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND),
                        offered.GetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE)
                    );
                    index += 1;
                    if index > 16 {
                        break;
                    }
                }
                return Err(format!("AAC SetInputType: {error}").into());
            }

            let info = transform
                .GetOutputStreamInfo(0)
                .map_err(|error| format!("AAC GetOutputStreamInfo: {error}"))?;
            let provides_samples = info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32 != 0;
            let output_cb_size = info.cbSize;
            transform
                .ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0)
                .map_err(|error| format!("AAC FLUSH: {error}"))?;
            transform
                .ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)
                .map_err(|error| format!("AAC BEGIN_STREAMING: {error}"))?;
            transform
                .ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)
                .map_err(|error| format!("AAC START_OF_STREAM: {error}"))?;
            let generator: Option<IMFMediaEventGenerator> = transform.cast().ok();
            Ok(Self {
                transform,
                generator,
                provides_samples,
                output_cb_size,
                queue: VecDeque::new(),
                eos_sent: false,
                name,
            })
        }
    }

    /// Queue one PCM block and collect whatever the encoder releases.
    pub fn submit(
        &mut self,
        pcm: &[f32],
        pts_100ns: i64,
        sink: &mut dyn FnMut(AudioPacket),
    ) -> Result<()> {
        self.queue.push_back((pcm.to_vec(), pts_100ns));
        self.drive(sink, Duration::from_millis(100))
    }

    /// End of stream, then collect the tail (bounded, like the video encoder's drain).
    pub fn drain(&mut self, sink: &mut dyn FnMut(AudioPacket)) -> Result<()> {
        self.drive(sink, Duration::from_secs(5))
    }

    fn drive(&mut self, sink: &mut dyn FnMut(AudioPacket), budget: Duration) -> Result<()> {
        unsafe {
            if self.generator.is_none() {
                return self.drive_sync(sink, budget);
            }
            // Clone the COM reference so the borrow ends before the &mut self calls below.
            let generator = self.generator.clone().expect("checked above");
            let deadline = Instant::now() + budget;
            loop {
                let event = match generator.GetEvent(MF_EVENT_FLAG_NO_WAIT) {
                    Ok(event) => event,
                    Err(error) if error.code() == MF_E_NO_EVENTS_AVAILABLE => {
                        if Instant::now() >= deadline || self.queue.is_empty() {
                            return Ok(());
                        }
                        std::thread::sleep(Duration::from_millis(1));
                        continue;
                    }
                    Err(error) => return Err(error.into()),
                };
                let kind = event.GetType()?;
                if kind == METransformDrainComplete.0 as u32 {
                    return Ok(());
                } else if kind == METransformNeedInput.0 as u32 {
                    let Some((pcm, pts)) = self.queue.pop_front() else {
                        return Ok(());
                    };
                    self.process_input(&pcm, pts)?;
                } else if kind == METransformHaveOutput.0 as u32 {
                    self.process_output(sink)?;
                }
            }
        }
    }

    /// Synchronous-MFT drive: push every queued block, then pull outputs until the encoder
    /// asks for more input. With a drain budget, end-of-stream is signalled first (once).
    unsafe fn drive_sync(
        &mut self,
        sink: &mut dyn FnMut(AudioPacket),
        budget: Duration,
    ) -> Result<()> {
        if budget > Duration::from_millis(200) && !self.eos_sent {
            self.eos_sent = true;
            self.transform
                .ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0)?;
            self.transform
                .ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN, 0)?;
        }
        while let Some((pcm, pts)) = self.queue.pop_front() {
            self.process_input(&pcm, pts)?;
        }
        while self.process_output(sink)? {}
        Ok(())
    }

    unsafe fn process_input(&self, pcm: &[f32], pts_100ns: i64) -> Result<()> {
        // Input type is PCM16 (see `new`): convert the pipeline's float samples here.
        let converted: Vec<i16> = pcm
            .iter()
            .map(|sample| (sample.clamp(-1.0, 1.0) * 32767.0).round() as i16)
            .collect();
        let byte_len = converted.len() * 2;
        let buffer = MFCreateMemoryBuffer(byte_len as u32)
            .map_err(|error| format!("AAC MFCreateMemoryBuffer: {error}"))?;
        let mut data: *mut u8 = std::ptr::null_mut();
        buffer
            .Lock(&mut data, None, None)
            .map_err(|error| format!("AAC buffer Lock: {error}"))?;
        std::ptr::copy_nonoverlapping(converted.as_ptr() as *const u8, data, byte_len);
        buffer
            .Unlock()
            .map_err(|error| format!("AAC buffer Unlock: {error}"))?;
        buffer
            .SetCurrentLength(byte_len as u32)
            .map_err(|error| format!("AAC SetCurrentLength: {error}"))?;
        let sample = MFCreateSample().map_err(|error| format!("AAC MFCreateSample: {error}"))?;
        sample
            .AddBuffer(&buffer)
            .map_err(|error| format!("AAC AddBuffer: {error}"))?;
        sample
            .SetSampleTime(pts_100ns)
            .map_err(|error| format!("AAC SetSampleTime: {error}"))?;
        let frames = (pcm.len() / CHANNELS as usize) as i64;
        sample
            .SetSampleDuration(frames_to_100ns(frames))
            .map_err(|error| format!("AAC SetSampleDuration: {error}"))?;
        self.transform
            .ProcessInput(0, &sample, 0)
            .map_err(|error| format!("AAC ProcessInput: {error}"))?;
        Ok(())
    }

    /// Pull one output sample. `Ok(true)` = progress (sample emitted, or a stream change
    /// was swallowed and the caller should retry); `Ok(false)` = the encoder needs input.
    unsafe fn process_output(&mut self, sink: &mut dyn FnMut(AudioPacket)) -> Result<bool> {
        let mut buffers = [MFT_OUTPUT_DATA_BUFFER {
            dwStreamID: 0,
            pSample: ManuallyDrop::new(None),
            dwStatus: 0,
            pEvents: ManuallyDrop::new(None),
        }];
        if !self.provides_samples {
            // Sync MFTs that do not provide samples require a caller buffer of cbSize;
            // an empty sample is rejected with E_INVALIDARG (measured).
            let sample =
                MFCreateSample().map_err(|error| format!("AAC output MFCreateSample: {error}"))?;
            let buffer = MFCreateMemoryBuffer(self.output_cb_size.max(4096))
                .map_err(|error| format!("AAC output MFCreateMemoryBuffer: {error}"))?;
            sample
                .AddBuffer(&buffer)
                .map_err(|error| format!("AAC output AddBuffer: {error}"))?;
            buffers[0].pSample = ManuallyDrop::new(Some(sample));
        }
        let mut status = 0u32;
        match self.transform.ProcessOutput(0, &mut buffers, &mut status) {
            Ok(()) => {}
            Err(error) => {
                // Release whatever sample sits in the output slot: `ManuallyDrop` would
                // otherwise leak it (and its buffer) on every NEED_MORE_INPUT return —
                // measured as ~0.4 MB/s of working-set growth in the 10-minute run.
                drop(ManuallyDrop::take(&mut buffers[0].pSample));
                if error.code() == MF_E_TRANSFORM_NEED_MORE_INPUT {
                    return Ok(false);
                }
                if error.code() == MF_E_TRANSFORM_STREAM_CHANGE {
                    return Ok(true);
                }
                return Err(format!("AAC ProcessOutput: {error}").into());
            }
        }
        let Some(sample) = ManuallyDrop::take(&mut buffers[0].pSample) else {
            return Ok(false);
        };
        let buffer = sample
            .ConvertToContiguousBuffer()
            .map_err(|error| format!("AAC ConvertToContiguousBuffer: {error}"))?;
        let mut data: *mut u8 = std::ptr::null_mut();
        let mut length = 0u32;
        buffer
            .Lock(&mut data, None, Some(&mut length as *mut u32))
            .map_err(|error| format!("AAC output Lock: {error}"))?;
        if !data.is_null() && length > 0 {
            let payload = std::slice::from_raw_parts(data, length as usize);
            let pts = sample.GetSampleTime().unwrap_or(0);
            // Trust the encoder's duration (512-frame packets on this MFT); only a missing
            // duration falls back to one 512-frame packet.
            let duration = sample
                .GetSampleDuration()
                .unwrap_or(0)
                .max(frames_to_100ns(512));
            let mut framed = adts_header(payload.len());
            framed.extend_from_slice(payload);
            sink(AudioPacket {
                data: Arc::new(framed),
                pts_100ns: pts,
                duration_100ns: duration,
            });
        }
        buffer.Unlock()?;
        Ok(true)
    }
}

unsafe fn pick_aac_encoder() -> Result<(IMFTransform, String)> {
    let mut activates: *mut Option<IMFActivate> = std::ptr::null_mut();
    let mut count = 0u32;
    // No HARDWARE flag: the Microsoft AAC encoder is a software MFT (unlike video, there is
    // no hardware AAC on this class of machine, and the flag filters the only candidate out).
    MFTEnumEx(
        MFT_CATEGORY_AUDIO_ENCODER,
        MFT_ENUM_FLAG_SORTANDFILTER,
        None,
        None,
        &mut activates,
        &mut count,
    )?;
    let mut chosen = None;
    if !activates.is_null() && count > 0 {
        let list = std::slice::from_raw_parts(activates, count as usize);
        for activate in list.iter().flatten() {
            let mut name = PWSTR::null();
            let mut length = 0u32;
            if activate
                .GetAllocatedString(&MFT_FRIENDLY_NAME_Attribute, &mut name, &mut length)
                .is_err()
            {
                continue;
            }
            let friendly = name.to_string().unwrap_or_default();
            CoTaskMemFree(Some(name.0 as *const _));
            if friendly.contains("AAC") {
                if let Ok(transform) = activate.ActivateObject::<IMFTransform>() {
                    chosen = Some((transform, friendly));
                    break;
                }
            }
        }
        CoTaskMemFree(Some(activates as *const _));
    }
    chosen.ok_or_else(|| "no AAC encoder MFT found".into())
}

unsafe fn build_aac_output_type(transform: &IMFTransform) -> Result<IMFMediaType> {
    let mut candidate = None;
    let mut index = 0u32;
    while let Ok(offered) = transform.GetOutputAvailableType(0, index) {
        if offered.GetGUID(&MF_MT_SUBTYPE).unwrap_or_default() == MFAudioFormat_AAC {
            candidate = Some(offered);
            break;
        }
        index += 1;
    }
    let output_type = candidate.ok_or("AAC encoder offers no AAC output type")?;
    output_type.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, SAMPLE_RATE)?;
    output_type.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, CHANNELS as u32)?;
    output_type.SetUINT32(&MF_MT_AVG_BITRATE, AAC_BITRATE)?;
    Ok(output_type)
}

/// 7-byte ADTS header for one raw AAC-LC frame (48 kHz, stereo). Muxide requires ADTS frames;
/// the Media Foundation encoder emits raw AAC, so the header is added at this boundary.
fn adts_header(payload_len: usize) -> Vec<u8> {
    let frame_len = payload_len + 7;
    let profile = 1usize; // AAC LC
    let sr_index = 3usize; // 48 kHz
    let channels = CHANNELS as usize;
    vec![
        0xFF,
        0xF1,
        (((profile & 0x3) << 6) | ((sr_index & 0xF) << 2) | ((channels >> 2) & 0x1)) as u8,
        (((channels & 0x3) << 6) | ((frame_len >> 11) & 0x3)) as u8,
        (frame_len >> 3) as u8,
        (((frame_len & 0x7) << 5) | 0x1F) as u8,
        0xFC,
    ]
}

// --------------------------------------------------------------------- pipeline

/// How much mixed audio the pipeline holds back for late-arriving source chunks (100 ms).
const TAIL_FRAMES: i64 = SAMPLE_RATE as i64 / 10;
/// PCM block fed to the AAC encoder (1024 frames ≈ one AAC frame).
const BLOCK_FRAMES: usize = 1024;

/// Spawn the enabled capture threads and the mixing/encoding pipeline thread.
/// Shutdown is `stop` + join, handled by the caller. A disabled source simply never
/// clones the sender, so the pipeline still ends when the enabled sources stop.
pub fn spawn_audio(
    t0_100ns: i64,
    stop: Arc<AtomicBool>,
    ring: &'static Mutex<AudioRing>,
    system_enabled: bool,
    mic_enabled: bool,
    process_pid: Option<u32>,
) -> (
    Option<std::thread::JoinHandle<()>>,
    Option<std::thread::JoinHandle<()>>,
    std::thread::JoinHandle<()>,
) {
    let (tx, rx) = sync_channel::<Chunk>(128);
    // With a tracked game, its process loopback replaces the system capture entirely
    // (cleaner audio, no desktop bleed); without one, system loopback as before. The
    // capture thread activates its own client (the context that proved reliable).
    let (game_enabled, game_kind) = match process_pid {
        Some(pid) => (true, SourceKind::ProcessLoopback(pid)),
        None => (system_enabled, SourceKind::SystemLoopback),
    };
    let system = if game_enabled {
        let sys_tx = tx.clone();
        let stop_sys = Arc::clone(&stop);
        Some(
            std::thread::Builder::new()
                .name("audio-system".into())
                .spawn(move || capture_thread(game_kind, t0_100ns, stop_sys, sys_tx))
                .expect("spawn system audio thread"),
        )
    } else {
        None
    };
    let mic = if mic_enabled {
        let mic_tx = tx.clone();
        let stop_mic = Arc::clone(&stop);
        Some(
            std::thread::Builder::new()
                .name("audio-mic".into())
                .spawn(move || capture_thread(SourceKind::Microphone, t0_100ns, stop_mic, mic_tx))
                .expect("spawn mic thread"),
        )
    } else {
        None
    };
    drop(tx);
    let pipeline = std::thread::Builder::new()
        .name("audio-pipe".into())
        .spawn(move || pipeline_thread(rx, ring))
        .expect("spawn audio pipeline thread");
    (system, mic, pipeline)
}

fn pipeline_thread(rx: Receiver<Chunk>, ring: &'static Mutex<AudioRing>) {
    // MFStartup and encoder creation are deferred to the first submitted block: doing
    // either at thread start raced a capture thread's cold mmdevapi activation and
    // fail-fasted (measured). By the first chunk, activation has necessarily completed,
    // so creation is serialized after it with no locks. Failure ends the pipeline
    // (rx drops, captures exit).
    let mut encoder: Option<AacEncoder> = None;
    let mut mf_started = false;
    let mut pending: Vec<f32> = Vec::new();
    let mut anchor_pts: Option<i64> = None;
    let mut packets = 0u64;

    let mut sink = |packet: AudioPacket| {
        packets += 1;
        if let Ok(mut guard) = ring.lock() {
            guard.push(packet);
        }
    };

    let flush = |pending: &mut Vec<f32>,
                 anchor_pts: &mut Option<i64>,
                 encoder: &mut Option<AacEncoder>,
                 mf_started: &mut bool,
                 sink: &mut dyn FnMut(AudioPacket),
                 final_: bool|
     -> Result<()> {
        let available = (pending.len() / CHANNELS as usize) as i64;
        let keep_tail = if final_ { 0 } else { TAIL_FRAMES };
        let mut remaining = available - keep_tail;
        while remaining > 0 {
            let take = remaining.min(BLOCK_FRAMES as i64) as usize;
            let block_pts = anchor_pts.expect("anchored by first chunk");
            let block: Vec<f32> = pending.drain(..take * CHANNELS as usize).collect();
            if encoder.is_none() {
                if !*mf_started {
                    unsafe {
                        let _ = MFStartup(MF_VERSION, MFSTARTUP_FULL);
                    }
                    *mf_started = true;
                }
                match AacEncoder::new() {
                    Ok(created) => {
                        println!("audio[encoder] : {}", created.name);
                        *encoder = Some(created);
                    }
                    Err(error) => {
                        println!("audio[encoder] : unavailable ({error}); audio stops");
                        return Err(error);
                    }
                }
            }
            encoder
                .as_mut()
                .expect("just created")
                .submit(&block, block_pts, sink)?;
            if let Some(anchor) = anchor_pts.as_mut() {
                *anchor += frames_to_100ns(take as i64);
            }
            remaining -= take as i64;
        }
        Ok(())
    };

    while let Ok(chunk) = rx.recv() {
        mix_chunk(&mut pending, &mut anchor_pts, &chunk);
        if let Err(error) = flush(
            &mut pending,
            &mut anchor_pts,
            &mut encoder,
            &mut mf_started,
            &mut sink,
            false,
        ) {
            println!("audio[pipe]    : encode failed ({error}); audio stops");
            break;
        }
    }
    let _ = flush(
        &mut pending,
        &mut anchor_pts,
        &mut encoder,
        &mut mf_started,
        &mut sink,
        true,
    );
    if let Some(enc) = encoder.as_mut() {
        let _ = enc.drain(&mut sink);
    }
    drop(encoder);
    if mf_started {
        unsafe {
            let _ = MFShutdown();
        }
    }
    println!("audio[pipe]    : {packets} AAC packets encoded");
}

/// Isolation probe for Step 5: activate per-process loopback for `pid` and capture for
/// `seconds`, returning the encoded packet count. Used by `probe proc-test` to separate
/// activation bugs from session-loop bugs.
pub fn probe_process_loopback(pid: u32, seconds: u64) -> usize {
    let ring: &'static Mutex<AudioRing> = Box::leak(Box::new(Mutex::new(AudioRing::for_clip(30))));
    let stop = Arc::new(AtomicBool::new(false));
    let (system, _mic, pipeline) = spawn_audio(
        qpc_100ns(),
        Arc::clone(&stop),
        ring,
        false,
        false,
        Some(pid),
    );
    std::thread::sleep(Duration::from_secs(seconds));
    stop.store(true, Ordering::SeqCst);
    if let Some(thread) = system {
        let _ = thread.join();
    }
    let _ = pipeline.join();
    ring.lock().map(|guard| guard.stats().1).unwrap_or(0)
}

/// Mutex guard helper mirroring the video ring's lock-poison tolerance at save sites.
pub fn lock_ring(ring: &'static Mutex<AudioRing>) -> Option<MutexGuard<'static, AudioRing>> {
    ring.lock().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(pts_100ns: i64, value: f32, frames: usize) -> Chunk {
        Chunk {
            pts_100ns,
            samples: vec![value; frames * 2],
        }
    }

    #[test]
    fn mixer_sums_overlapping_sources() {
        let mut pending = Vec::new();
        let mut start = None;
        mix_chunk(&mut pending, &mut start, &chunk(0, 0.5, 480));
        mix_chunk(&mut pending, &mut start, &chunk(0, 0.25, 480));
        assert_eq!(pending.len(), 480 * 2);
        assert!(pending.iter().all(|sample| *sample == 0.75));
    }

    #[test]
    fn mixer_pads_gaps_with_silence_on_the_same_timeline() {
        let mut pending = Vec::new();
        let mut start = None;
        mix_chunk(&mut pending, &mut start, &chunk(0, 1.0, 480)); // 10 ms at t=0
        // Next chunk at t=30 ms: 20 ms of silence must appear between them.
        mix_chunk(&mut pending, &mut start, &chunk(300_000, 1.0, 480));
        assert_eq!(pending.len(), 1920 * 2);
        assert!(
            pending[480 * 2..1440 * 2]
                .iter()
                .all(|sample| *sample == 0.0)
        );
    }

    #[test]
    fn mixer_tracks_skewed_device_clock_without_accumulating_drift() {
        // Endpoint clock 0.16% slow (measured on the target machine): 480-frame chunks
        // arrive every 480/47923 s of QPC time instead of 480/48000 s. The old
        // frame-index mixer padded that skew into the timeline (+0.95 s over 590 s).
        let mut pending: Vec<f32> = Vec::new();
        let mut anchor: Option<i64> = None;
        let mut pts = 0i64;
        let step_100ns = 480 * FRAME_100NS_NUM / 47_923;
        let chunks = 6000; // 60 s of audio at 100 chunks/s
        for _ in 0..chunks {
            mix_chunk(&mut pending, &mut anchor, &chunk(pts, 0.5, 480));
            pts += step_100ns;
            // Simulate the pipeline flush: submit everything but the 100 ms tail.
            let available = (pending.len() / 2) as i64;
            let drain = available - TAIL_FRAMES;
            if drain > 0 {
                pending.drain(..drain as usize * 2);
                if let Some(start) = anchor.as_mut() {
                    *start += frames_to_100ns(drain);
                }
            }
            assert!(
                pending.len() <= (TAIL_FRAMES as usize + 480) * 2 + 16,
                "pending must stay bounded under skew, grew to {}",
                pending.len()
            );
        }
        // Anchor + held tail must track the device clock to within a few ms after 60 s.
        let timeline_end = anchor.expect("anchored") + frames_to_100ns((pending.len() / 2) as i64);
        let drift_100ns = (timeline_end - pts).abs();
        assert!(
            drift_100ns < 50_000,
            "skew must not accumulate: drift {} (100ns units) after 60 s",
            drift_100ns
        );
    }

    #[test]
    fn converter_duplicates_mono_and_scales_int16() {
        let format = SourceFormat {
            channels: 1,
            sample_rate: SAMPLE_RATE,
            is_float: false,
            bits: 16,
            block_align: 2,
        };
        let mut converter = Converter::new(format);
        let data: Vec<u8> = [16384i16, -16384]
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        let out = converter.convert(&data, 2, false);
        assert_eq!(out, vec![0.5, 0.5, -0.5, -0.5]);
        // Silent buffers must not leak device memory into the mix.
        let silent = converter.convert(&data, 1, true);
        assert_eq!(silent, vec![0.0, 0.0]);
    }

    #[test]
    fn converter_resamples_toward_48k() {
        let format = SourceFormat {
            channels: 2,
            sample_rate: 44_100,
            is_float: true,
            bits: 32,
            block_align: 8,
        };
        let mut converter = Converter::new(format);
        let frames = 4410usize; // 100 ms in, ~130 ms of lookahead held back
        let mut data = Vec::with_capacity(frames * 8);
        for value in 0..frames {
            data.extend_from_slice(&(value as f32 / 4410.0).to_le_bytes());
            data.extend_from_slice(&0.0f32.to_le_bytes());
        }
        let out = converter.convert(&data, frames, false);
        let out_frames = out.len() / 2;
        assert!(
            (4790..=4810).contains(&out_frames),
            "100 ms at 44.1 kHz should yield ~4800 frames at 48 kHz, got {out_frames}"
        );
    }

    #[test]
    fn adts_header_encodes_length_and_format() {
        let header = adts_header(100);
        assert_eq!(header.len(), 7);
        assert_eq!(header[0], 0xFF);
        assert_eq!(header[1], 0xF1);
        let frame_len = ((header[3] as usize & 0x3) << 11)
            | ((header[4] as usize) << 3)
            | ((header[5] as usize) >> 5);
        assert_eq!(frame_len, 107);
    }

    #[test]
    fn audio_ring_evicts_oldest_beyond_duration() {
        let mut ring = AudioRing::for_clip(1);
        for index in 0..200 {
            ring.push(AudioPacket {
                data: Arc::new(vec![0u8; 100]),
                pts_100ns: index * 213_333,
                duration_100ns: 213_333,
            });
        }
        let (bytes, packets) = ring.stats();
        assert!(packets < 200, "duration cap must evict");
        assert_eq!(bytes, packets * 100);
        let snapshot = ring.snapshot();
        assert!(
            snapshot
                .windows(2)
                .all(|pair| pair[0].pts_100ns < pair[1].pts_100ns)
        );
    }
}
