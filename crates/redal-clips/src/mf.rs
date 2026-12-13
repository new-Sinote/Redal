//! Probe A2: drive the hardware H.264 MFT with synthetic NV12 frames.
//!
//! Deliberately small: system-memory NV12 in, encoded bytes out, no D3D11 yet.
//! If the MFT refuses system memory, the probe reports that instead of hiding it.
#![allow(unsafe_op_in_unsafe_fn)] // every fn here is the Win32/COM boundary

use std::error::Error;

use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Variant::{VARIANT, VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_UI4};
use windows::core::{Interface, PWSTR};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub struct EncodeStats {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub frames_in: u32,
    pub packets_out: u32,
    pub bytes_out: u64,
    pub elapsed_ms: u128,
    pub encoder: String,
}

/// One encoded access unit, still in Annex-B form (start-code delimited).
pub struct Packet<'a> {
    pub data: &'a [u8],
    /// Presentation time from the encoder, in 100 ns units.
    pub pts_100ns: i64,
    pub keyframe: bool,
}

/// Media Foundation packs two 32-bit values into one UINT64 attribute.
pub fn pack(high: u32, low: u32) -> u64 {
    ((high as u64) << 32) | low as u64
}

pub fn unpack(value: u64) -> (u32, u32) {
    ((value >> 32) as u32, value as u32)
}

/// Encode `frames` synthetic NV12 frames, handing every encoded packet to `sink`.
pub fn encode_h264<F>(
    width: u32,
    height: u32,
    fps: u32,
    frames: u32,
    mut sink: F,
) -> Result<EncodeStats>
where
    F: FnMut(Packet<'_>) -> Result<()>,
{
    let mut source = |index: u32| unsafe { Ok(Some(make_nv12_sample(width, height, index, fps)?)) };
    encode_frames_h264(
        width,
        height,
        fps,
        12_000_000,
        frames,
        &mut source,
        &mut sink,
    )
}

/// Encode frames supplied by `source(index) -> Option<IMFSample>` at an
/// explicit bitrate. `expected_frames` bounds the pump loop and its deadline.
/// This is the export path; `encode_h264` above is the synthetic probe case.
pub fn encode_frames_h264<F, G>(
    width: u32,
    height: u32,
    fps: u32,
    bitrate: u32,
    expected_frames: u32,
    source: &mut G,
    sink: &mut F,
) -> Result<EncodeStats>
where
    F: FnMut(Packet<'_>) -> Result<()>,
    G: FnMut(u32) -> Result<Option<IMFSample>>,
{
    unsafe {
        MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
        let result = encode_inner(width, height, fps, expected_frames, bitrate, source, sink);
        let _ = MFShutdown();
        result
    }
}

unsafe fn encode_inner<F, G>(
    width: u32,
    height: u32,
    fps: u32,
    frames: u32,
    bitrate: u32,
    source: &mut G,
    sink: &mut F,
) -> Result<EncodeStats>
where
    F: FnMut(Packet<'_>) -> Result<()>,
    G: FnMut(u32) -> Result<Option<IMFSample>>,
{
    let started = std::time::Instant::now();
    let (transform, encoder) = pick_h264_encoder()?;

    // ---- async unlock must happen before any type is set ----
    let attributes = transform.GetAttributes()?;
    let is_async = attributes.GetUINT32(&MF_TRANSFORM_ASYNC).unwrap_or(0);
    if is_async == 1 {
        attributes.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1)?;
    }

    // Zero B-pictures + low latency (mirrors encoder.rs policy): pts == dts,
    // so the sink can feed muxide in decode order with monotonic stamps.
    set_zero_bframes(&transform);

    // ---- output type: take the MFT's own H.264 type and pin our format ----
    let mut output_type = None;
    let mut index = 0u32;
    while let Ok(candidate) = transform.GetOutputAvailableType(0, index) {
        if candidate.GetGUID(&MF_MT_SUBTYPE).unwrap_or_default() == MFVideoFormat_H264 {
            output_type = Some(candidate);
            break;
        }
        index += 1;
    }
    let output_type = output_type.ok_or("no H.264 output type offered")?;
    output_type.SetUINT64(&MF_MT_FRAME_SIZE, pack(width, height))?;
    output_type.SetUINT64(&MF_MT_FRAME_RATE, pack(fps, 1))?;
    output_type.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack(1, 1))?;
    output_type.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
    output_type.SetUINT32(&MF_MT_AVG_BITRATE, bitrate)?;
    // Mirror the GPU encoder's output pins (encoder.rs): explicit Main
    // profile + keyframe spacing. The MFT-suggested type alone encodes
    // with B-pictures on the system-memory path.
    output_type.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_Main.0 as u32)?;
    output_type.SetUINT32(&MF_MT_MAX_KEYFRAME_SPACING, fps)?;
    transform.SetOutputType(0, &output_type, 0)?;

    // ---- input type: NV12 at the same geometry ----
    let input_type = MFCreateMediaType()?;
    input_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
    input_type.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
    input_type.SetUINT64(&MF_MT_FRAME_SIZE, pack(width, height))?;
    input_type.SetUINT64(&MF_MT_FRAME_RATE, pack(fps, 1))?;
    input_type.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack(1, 1))?;
    input_type.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
    transform.SetInputType(0, &input_type, 0)?;

    // ---- output sample policy ----
    let stream_info = transform.GetOutputStreamInfo(0)?;
    let mft_provides_samples =
        stream_info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32 != 0;
    println!(
        "output stream: provides_samples={mft_provides_samples} cbSize={} alignment={}",
        stream_info.cbSize, stream_info.cbAlignment
    );

    transform.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0)?;
    transform.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
    transform.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;

    let generator: IMFMediaEventGenerator = transform.cast()?;
    let mut sent = 0u32;
    let mut packets = 0u32;
    let mut bytes = 0u64;
    let mut end_of_stream_sent = false;
    let deadline = started + std::time::Duration::from_secs(u64::from(frames) / 2 + 30);

    while packets < frames {
        if std::time::Instant::now() > deadline {
            return Err(format!("timeout: {packets}/{frames} packets (deadline exceeded)").into());
        }

        let event = generator.GetEvent(MEDIA_EVENT_GENERATOR_GET_EVENT_FLAGS(0))?;
        let kind = event.GetType()?;

        if kind == METransformNeedInput.0 as u32 {
            if sent < frames {
                match source(sent)? {
                    Some(sample) => {
                        transform.ProcessInput(0, &sample, 0)?;
                        sent += 1;
                    }
                    None => {
                        // Source exhausted early: drain what we have; the
                        // packet-count loop below will time out if short.
                        if !end_of_stream_sent {
                            transform.ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0)?;
                            transform.ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN, 0)?;
                            end_of_stream_sent = true;
                        }
                    }
                }
            } else if !end_of_stream_sent {
                transform.ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0)?;
                transform.ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN, 0)?;
                end_of_stream_sent = true;
            }
        } else if kind == METransformHaveOutput.0 as u32 {
            let mut buffers = [MFT_OUTPUT_DATA_BUFFER {
                dwStreamID: 0,
                pSample: std::mem::ManuallyDrop::new(None),
                dwStatus: 0,
                pEvents: std::mem::ManuallyDrop::new(None),
            }];
            if !mft_provides_samples {
                buffers[0].pSample = std::mem::ManuallyDrop::new(Some(MFCreateSample()?));
            }

            let mut status = 0u32;
            match transform.ProcessOutput(0, &mut buffers, &mut status) {
                Ok(()) => {
                    if let Some(sample) = std::mem::ManuallyDrop::take(&mut buffers[0].pSample) {
                        bytes += emit_sample(&sample, sink)?;
                        packets += 1;
                    }
                }
                Err(error) if error.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                    renegotiate_output(&transform, &output_type)?;
                }
                Err(error) => return Err(error.into()),
            }
        }
    }

    Ok(EncodeStats {
        width,
        height,
        fps,
        frames_in: sent,
        packets_out: packets,
        bytes_out: bytes,
        elapsed_ms: started.elapsed().as_millis(),
        encoder,
    })
}

fn variant_ui4(value: u32) -> VARIANT {
    VARIANT {
        Anonymous: VARIANT_0 {
            Anonymous: std::mem::ManuallyDrop::new(VARIANT_0_0 {
                vt: VT_UI4,
                wReserved1: 0,
                wReserved2: 0,
                wReserved3: 0,
                Anonymous: VARIANT_0_0_0 { ulVal: value },
            }),
        },
    }
}

/// Best-effort codecapi policy (see encoder.rs `set_codecapi`): failures are
/// ignored here because the sink's monotonic-stamp check will surface a
/// B-frame-emitting MFT as an error instead of corrupt output.
unsafe fn set_zero_bframes(transform: &IMFTransform) {
    let Ok(codecapi) = transform.cast::<ICodecAPI>() else {
        return;
    };
    if codecapi
        .IsSupported(&CODECAPI_AVEncMPVDefaultBPictureCount)
        .is_ok()
    {
        let _ = codecapi.SetValue(&CODECAPI_AVEncMPVDefaultBPictureCount, &variant_ui4(0));
    }
    if codecapi.IsSupported(&CODECAPI_AVLowLatencyMode).is_ok() {
        let _ = codecapi.SetValue(&CODECAPI_AVLowLatencyMode, &variant_ui4(1));
    }
}

/// The encoder can demand a new output type mid-stream; re-apply our geometry to what it offers.
unsafe fn renegotiate_output(transform: &IMFTransform, previous: &IMFMediaType) -> Result<()> {
    let mut candidate = None;
    let mut index = 0u32;
    while let Ok(offered) = transform.GetOutputAvailableType(0, index) {
        if offered.GetGUID(&MF_MT_SUBTYPE).unwrap_or_default() == MFVideoFormat_H264 {
            candidate = Some(offered);
            break;
        }
        index += 1;
    }
    let chosen = candidate.ok_or("encoder renegotiated but offers no H.264 type")?;
    let (width, height) = unpack(previous.GetUINT64(&MF_MT_FRAME_SIZE)?);
    let (fps, denominator) = unpack(previous.GetUINT64(&MF_MT_FRAME_RATE)?);
    chosen.SetUINT64(&MF_MT_FRAME_SIZE, pack(width, height))?;
    chosen.SetUINT64(&MF_MT_FRAME_RATE, pack(fps, denominator))?;
    chosen.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack(1, 1))?;
    transform.SetOutputType(0, &chosen, 0)?;
    Ok(())
}

/// Copy the encoded packet out of the sample and hand it to the caller.
/// The bytes are Annex-B (start-code delimited), which is what the encoder emits
/// and what muxide accepts directly.
unsafe fn emit_sample(
    sample: &IMFSample,
    sink: &mut dyn FnMut(Packet<'_>) -> Result<()>,
) -> Result<u64> {
    let buffer = sample.ConvertToContiguousBuffer()?;
    let mut data: *mut u8 = std::ptr::null_mut();
    let mut length: u32 = 0;
    buffer.Lock(&mut data, None, Some(&mut length as *mut u32))?;
    let written = if data.is_null() || length == 0 {
        0
    } else {
        let bytes = std::slice::from_raw_parts(data, length as usize);
        let pts_100ns = sample.GetSampleTime()?;
        sink(Packet {
            data: bytes,
            pts_100ns,
            keyframe: has_idr(bytes),
        })?;
        length as u64
    };
    buffer.Unlock()?;
    Ok(written)
}

/// Annex-B walk: true when the access unit contains an SPS (NAL type 7).
pub fn has_sps(annexb: &[u8]) -> bool {
    has_nal_type(annexb, 7)
}

/// Annex-B walk: true when the access unit contains a NAL of `nal_type`.
fn has_nal_type(annexb: &[u8], nal_type: u8) -> bool {
    let mut i = 0;
    while i + 3 < annexb.len() {
        if annexb[i] == 0 && annexb[i + 1] == 0 && annexb[i + 2] == 1 {
            if annexb[i + 3] & 0x1F == nal_type {
                return true;
            }
            i += 4;
        } else {
            i += 1;
        }
    }
    false
}

/// Annex-B walk: true when the access unit contains an IDR slice (NAL type 5).
pub fn has_idr(annexb: &[u8]) -> bool {
    has_nal_type(annexb, 5)
}

/// Synthetic frame: a moving vertical bar over a gradient. Neutral chroma keeps this
/// probe about the encoder, not about colour conversion.
unsafe fn make_nv12_sample(width: u32, height: u32, index: u32, fps: u32) -> Result<IMFSample> {
    let luma_size = (width * height) as usize;
    let total = luma_size + (width * height / 2) as usize;

    let buffer = MFCreateMemoryBuffer(total as u32)?;
    let mut data: *mut u8 = std::ptr::null_mut();
    buffer.Lock(&mut data, None, None)?;
    let pixels = std::slice::from_raw_parts_mut(data, total);

    let bar_x = (index as u64 * 7 % width as u64) as u32;
    for y in 0..height {
        for x in 0..width {
            let gradient = (x * 200 / width.max(1)) as u8;
            let in_bar = x >= bar_x && x < bar_x.saturating_add(width / 8);
            pixels[(y * width + x) as usize] = if in_bar { 235 } else { gradient };
        }
    }
    for chroma in &mut pixels[luma_size..] {
        *chroma = 128;
    }
    buffer.Unlock()?;
    buffer.SetCurrentLength(total as u32)?;

    let sample = MFCreateSample()?;
    sample.AddBuffer(&buffer)?;
    sample.SetSampleTime(index as i64 * 10_000_000 / fps as i64)?;
    sample.SetSampleDuration(10_000_000 / fps as i64)?;
    Ok(sample)
}

/// Wrap a tight-packed NV12 frame (luma + interleaved chroma, no padding)
/// as an MF sample stamped `pts_100ns` with `duration_100ns`.
pub fn make_nv12_sample_from_bytes(
    width: u32,
    height: u32,
    nv12: &[u8],
    pts_100ns: i64,
    duration_100ns: i64,
) -> Result<IMFSample> {
    let expected = (width * height * 3 / 2) as usize;
    if nv12.len() < expected {
        return Err(format!("nv12 frame too small: {} < {expected}", nv12.len()).into());
    }
    unsafe {
        let buffer = MFCreateMemoryBuffer(expected as u32)?;
        let mut data: *mut u8 = std::ptr::null_mut();
        buffer.Lock(&mut data, None, None)?;
        let pixels = std::slice::from_raw_parts_mut(data, expected);
        pixels.copy_from_slice(&nv12[..expected]);
        buffer.Unlock()?;
        buffer.SetCurrentLength(expected as u32)?;
        let sample = MFCreateSample()?;
        sample.AddBuffer(&buffer)?;
        sample.SetSampleTime(pts_100ns)?;
        sample.SetSampleDuration(duration_100ns)?;
        Ok(sample)
    }
}

/// Pick the hardware H.264 MFT by what it actually is, never by assuming a vendor.
pub(crate) unsafe fn pick_h264_encoder() -> Result<(IMFTransform, String)> {
    pick_encoder("H.264")
}

/// Pick the hardware encoder whose friendly name contains `fragment`.
///
/// # Safety
/// COM boundary: the MFT enumeration/activation calls run on this thread
/// with the process COM state initialized; the friendly name is freed
/// with CoTaskMemFree.
pub unsafe fn pick_encoder(fragment: &str) -> Result<(IMFTransform, String)> {
    let mut activates: *mut Option<IMFActivate> = std::ptr::null_mut();
    let mut count: u32 = 0;
    MFTEnumEx(
        MFT_CATEGORY_VIDEO_ENCODER,
        MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_SORTANDFILTER,
        None,
        None,
        &mut activates,
        &mut count,
    )?;

    let mut chosen: Option<(IMFTransform, String)> = None;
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

            if friendly.contains(fragment)
                && let Ok(transform) = activate.ActivateObject::<IMFTransform>()
            {
                chosen = Some((transform, friendly));
                break;
            }
        }
        CoTaskMemFree(Some(activates as *const _));
    }

    chosen.ok_or_else(|| "no hardware H.264 encoder MFT".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idr_detection_handles_both_start_code_widths() {
        assert!(has_idr(&[0, 0, 0, 1, 0x65, 0x88])); // 4-byte start code, IDR slice
        assert!(has_idr(&[0, 0, 1, 0x65, 0x88])); // 3-byte start code, IDR slice
        assert!(!has_idr(&[0, 0, 0, 1, 0x41, 0x9a])); // non-IDR slice
        assert!(!has_idr(&[0, 0, 0, 1, 0x67, 0x4d])); // SPS only
        assert!(!has_idr(&[]));
        assert!(has_sps(&[0, 0, 0, 1, 0x67, 0x4d, 0, 0, 1, 0x68, 0xee])); // SPS + PPS
        assert!(!has_sps(&[0, 0, 0, 1, 0x65, 0x88])); // IDR only
    }

    #[test]
    fn attribute_packing_round_trips() {
        assert_eq!(unpack(pack(1920, 1080)), (1920, 1080));
        assert_eq!(unpack(pack(60, 1)), (60, 1));
    }
}
