//! Hardware H.264 MFT driven with GPU textures: capture texture → NV12 texture → encoder.
//!
//! The MFT is attached to the DXGI device manager of the capture device, so the uncompressed
//! frame never leaves the GPU. If the encoder refuses the D3D11 input type, `gpu_input` is
//! false and the caller must treat that as a failed probe — this module never silently
//! falls back to a system-memory copy.
#![allow(unsafe_op_in_unsafe_fn)] // every fn here is the Media Foundation / COM boundary

use std::error::Error;
use std::mem::ManuallyDrop;

use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Media::MediaFoundation::*;
use windows::core::{IUnknown, Interface};

use crate::gpu::GpuContext;
use crate::mf;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// One encoded access unit, Annex-B, owned because it crosses out of the GPU path.
pub struct EncodedPacket {
    pub data: Vec<u8>,
    pub pts_100ns: i64,
    pub duration_100ns: i64,
    pub keyframe: bool,
}

/// What to produce. Kept together because every field is an encoder-wide choice.
#[derive(Clone, Copy)]
pub struct Settings {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate: u32,
    pub gop_frames: u32,
}

/// Which codec the hardware encoder should produce. The fragment identifies the MFT.
#[derive(Clone, Copy, Debug)]
pub enum Codec {
    H264,
    Hevc,
    Av1,
}

impl Codec {
    pub const ALL: [Codec; 3] = [Codec::H264, Codec::Hevc, Codec::Av1];

    fn friendly(self) -> &'static str {
        match self {
            Codec::H264 => "H.264",
            Codec::Hevc => "HEVC",
            Codec::Av1 => "AV1",
        }
    }

    fn subtype(self) -> windows::core::GUID {
        match self {
            Codec::H264 => MFVideoFormat_H264,
            Codec::Hevc => MFVideoFormat_HEVC,
            Codec::Av1 => MFVideoFormat_AV1,
        }
    }
}

#[derive(Default)]
pub struct Pump {
    /// The encoder asked for another frame since the last pump.
    pub need_input: bool,
    pub drain_complete: bool,
    pub packets: usize,
    /// Time spent copying encoded bytes out of MFT samples, in 100 ns units. Measured here so a
    /// probe can separate the copy from the rest of the pump.
    pub copy_100ns: i64,
}

pub struct GpuEncoder {
    transform: IMFTransform,
    generator: IMFMediaEventGenerator,
    /// Held for the lifetime of the stream: the MFT keeps a borrowed pointer to it.
    _manager: IMFDXGIDeviceManager,
    output_type: IMFMediaType,
    provides_samples: bool,
    duration_100ns: i64,
    submitted: u64,
    input_requests: u64,
    pub name: String,
    pub d3d11_aware: bool,
    /// True only when SetInputType accepted NV12 *with* the device manager attached.
    pub gpu_input: bool,
    /// Set once a sample's DXGI buffer was proved to wrap the texture we passed in.
    pub input_is_our_texture: bool,
}

impl GpuEncoder {
    pub fn new(
        gpu: &GpuContext,
        settings: &Settings,
        subtype: &windows::core::GUID,
        codec: Codec,
    ) -> Result<Self> {
        unsafe {
            let Settings {
                width,
                height,
                fps,
                bitrate,
                gop_frames,
            } = *settings;
            let (transform, name) = mf::pick_encoder(codec.friendly())?;
            let duration_100ns = 10_000_000 / fps as i64;

            let attributes = transform.GetAttributes()?;
            let is_async = attributes.GetUINT32(&MF_TRANSFORM_ASYNC).unwrap_or(0);
            if is_async == 1 {
                attributes.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1)?;
            }
            // MF_SA_D3D11_AWARE == TRUE is the documented precondition for the next message.
            let d3d11_aware = attributes
                .GetUINT32(&MF_SA_D3D11_AWARE)
                .map(|value| value != 0)
                .unwrap_or(false);

            let (manager, token) = create_device_manager(gpu)?;

            let output_type = build_output_type(
                &transform,
                width,
                height,
                fps,
                bitrate,
                gop_frames,
                &codec.subtype(),
            )?;
            transform.SetOutputType(0, &output_type, 0)?;

            // Documented order for a Direct3D-aware MFT: attach the device manager, then
            // enumerate the *now changed* type list and configure from it. A hand-built media
            // type can miss attributes the encoder validates; an offered one cannot.
            transform.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, manager.as_raw() as usize)?;
            let input_type = take_input_type(&transform, subtype, width, height, fps)?;
            transform.SetInputType(0, &input_type, 0)?;
            let gpu_input = d3d11_aware;
            let _ = token;

            let stream_info = transform.GetOutputStreamInfo(0)?;
            let provides_samples =
                stream_info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32 != 0;

            transform.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0)?;
            transform.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
            transform.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;

            let generator: IMFMediaEventGenerator = transform.cast()?;

            Ok(Self {
                transform,
                generator,
                _manager: manager,
                output_type,
                provides_samples,
                duration_100ns,
                submitted: 0,
                input_requests: 0,
                name,
                d3d11_aware,
                gpu_input,
                input_is_our_texture: false,
            })
        }
    }

    /// True when the encoder is waiting for a frame (async MFT `METransformNeedInput`).
    pub fn wants_input(&self) -> bool {
        self.input_requests > self.submitted
    }

    /// Hand one GPU texture to the encoder. No `Map`, no staging texture, no CPU frame copy.
    pub fn submit(&mut self, texture: &ID3D11Texture2D, pts_100ns: i64) -> Result<()> {
        unsafe {
            let buffer = MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, texture, 0, false)
                .map_err(|error| format!("MFCreateDXGISurfaceBuffer: {error}"))?;
            // A DXGI surface buffer reports max length, not current length; the encoder rejects
            // a sample whose buffer claims zero bytes.
            let max_length = buffer
                .GetMaxLength()
                .map_err(|error| format!("GetMaxLength: {error}"))?;
            buffer
                .SetCurrentLength(max_length)
                .map_err(|error| format!("SetCurrentLength({max_length}): {error}"))?;

            // Proof for the report: the buffer wraps *this* texture, not a copy of it.
            if !self.input_is_our_texture {
                let dxgi: IMFDXGIBuffer = buffer.cast()?;
                let mut resource: *mut std::ffi::c_void = std::ptr::null_mut();
                if dxgi
                    .GetResource(&ID3D11Texture2D::IID, &mut resource)
                    .is_ok()
                    && !resource.is_null()
                {
                    // GetResource hands back an owned reference; drop ours by taking it.
                    let borrowed = ID3D11Texture2D::from_raw(resource);
                    self.input_is_our_texture = borrowed.as_raw() == texture.as_raw();
                }
            }

            let sample = MFCreateSample().map_err(|error| format!("MFCreateSample: {error}"))?;
            sample
                .AddBuffer(&buffer)
                .map_err(|error| format!("AddBuffer: {error}"))?;
            sample
                .SetSampleTime(pts_100ns)
                .map_err(|error| format!("SetSampleTime: {error}"))?;
            sample
                .SetSampleDuration(self.duration_100ns)
                .map_err(|error| format!("SetSampleDuration: {error}"))?;
            self.transform
                .ProcessInput(0, &sample, 0)
                .map_err(|error| format!("ProcessInput: {error}"))?;
            self.submitted += 1;
            Ok(())
        }
    }

    /// Drain every event that is already queued. Never blocks, so the caller keeps its cadence.
    pub fn pump(&mut self, sink: &mut dyn FnMut(EncodedPacket)) -> Result<Pump> {
        unsafe {
            let mut pump = Pump::default();
            loop {
                let event = match self.generator.GetEvent(MF_EVENT_FLAG_NO_WAIT) {
                    Ok(event) => event,
                    Err(error) if error.code() == MF_E_NO_EVENTS_AVAILABLE => break,
                    Err(error) => return Err(error.into()),
                };
                let kind = event.GetType()?;
                if kind == METransformNeedInput.0 as u32 {
                    self.input_requests += 1;
                    pump.need_input = true;
                } else if kind == METransformHaveOutput.0 as u32 {
                    let (packets, copy_100ns) = self.process_output(sink)?;
                    pump.packets += packets;
                    pump.copy_100ns += copy_100ns;
                } else if kind == METransformDrainComplete.0 as u32 {
                    pump.drain_complete = true;
                }
            }
            Ok(pump)
        }
    }

    /// End of stream, then collect the tail. Bounded: a stalled drain returns the error.
    pub fn drain(&mut self, sink: &mut dyn FnMut(EncodedPacket)) -> Result<()> {
        unsafe {
            self.transform
                .ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0)?;
            self.transform
                .ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN, 0)?;
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while std::time::Instant::now() < deadline {
                let pump = self.pump(sink)?;
                if pump.drain_complete {
                    return Ok(());
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            Err("encoder did not finish draining within 5 s".into())
        }
    }

    unsafe fn process_output(
        &mut self,
        sink: &mut dyn FnMut(EncodedPacket),
    ) -> Result<(usize, i64)> {
        let mut buffers = [MFT_OUTPUT_DATA_BUFFER {
            dwStreamID: 0,
            pSample: ManuallyDrop::new(None),
            dwStatus: 0,
            pEvents: ManuallyDrop::new(None),
        }];
        if !self.provides_samples {
            buffers[0].pSample = ManuallyDrop::new(Some(MFCreateSample()?));
        }

        let mut status = 0u32;
        match self.transform.ProcessOutput(0, &mut buffers, &mut status) {
            Ok(()) => {}
            Err(error) if error.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                self.renegotiate()?;
                return Ok((0, 0));
            }
            Err(error) => return Err(error.into()),
        }
        let Some(sample) = ManuallyDrop::take(&mut buffers[0].pSample) else {
            return Ok((0, 0));
        };
        let copy_100ns = emit_sample(&sample, sink)?;
        Ok((1, copy_100ns))
    }

    /// The encoder can demand a new output type mid-stream (resolution or bitrate change).
    unsafe fn renegotiate(&mut self) -> Result<()> {
        let previous = &self.output_type;
        let (width, height) = mf::unpack(previous.GetUINT64(&MF_MT_FRAME_SIZE)?);
        let (fps, denominator) = mf::unpack(previous.GetUINT64(&MF_MT_FRAME_RATE)?);
        let bitrate = previous.GetUINT32(&MF_MT_AVG_BITRATE).unwrap_or(12_000_000);
        let gop = previous
            .GetUINT32(&MF_MT_MAX_KEYFRAME_SPACING)
            .unwrap_or(fps);

        let subtype = previous
            .GetGUID(&MF_MT_SUBTYPE)
            .unwrap_or(MFVideoFormat_H264);
        let mut candidate = None;
        let mut index = 0u32;
        while let Ok(offered) = self.transform.GetOutputAvailableType(0, index) {
            if offered.GetGUID(&MF_MT_SUBTYPE).unwrap_or_default() == subtype {
                candidate = Some(offered);
                break;
            }
            index += 1;
        }
        let chosen = candidate.ok_or("encoder renegotiated but offers no H.264 type")?;
        chosen.SetUINT64(&MF_MT_FRAME_SIZE, mf::pack(width, height))?;
        chosen.SetUINT64(&MF_MT_FRAME_RATE, mf::pack(fps, denominator))?;
        chosen.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, mf::pack(1, 1))?;
        chosen.SetUINT32(&MF_MT_AVG_BITRATE, bitrate)?;
        chosen.SetUINT32(&MF_MT_MAX_KEYFRAME_SPACING, gop)?;
        self.transform.SetOutputType(0, &chosen, 0)?;
        self.output_type = chosen;
        Ok(())
    }
}

unsafe fn create_device_manager(gpu: &GpuContext) -> Result<(IMFDXGIDeviceManager, u32)> {
    let mut token = 0u32;
    let mut manager = None;
    MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
    let manager = manager.ok_or("MFCreateDXGIDeviceManager returned nothing")?;
    // The device manager documents the ID3D11Device; giving it the IDXGIDevice of the same
    // object is not the same contract, and some MFTs only resolve the device from ID3D11Device.
    let device: IUnknown = gpu.device.cast()?;
    manager.ResetDevice(&device, token)?;
    Ok((manager, token))
}

unsafe fn build_output_type(
    transform: &IMFTransform,
    width: u32,
    height: u32,
    fps: u32,
    bitrate: u32,
    gop_frames: u32,
    subtype: &windows::core::GUID,
) -> Result<IMFMediaType> {
    let mut candidate = None;
    let mut index = 0u32;
    while let Ok(offered) = transform.GetOutputAvailableType(0, index) {
        if offered.GetGUID(&MF_MT_SUBTYPE).unwrap_or_default() == *subtype {
            candidate = Some(offered);
            break;
        }
        index += 1;
    }
    let output_type = candidate.ok_or_else(|| format!("encoder offers no {subtype:?} output"))?;
    output_type.SetUINT64(&MF_MT_FRAME_SIZE, mf::pack(width, height))?;
    output_type.SetUINT64(&MF_MT_FRAME_RATE, mf::pack(fps, 1))?;
    output_type.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, mf::pack(1, 1))?;
    output_type.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
    output_type.SetUINT32(&MF_MT_AVG_BITRATE, bitrate)?;
    // Bounds the GOP in time. With the fixed-cadence policy the frame count advances even when
    // the screen is static, so the worst-case clip lead-in stays at this value.
    output_type.SetUINT32(&MF_MT_MAX_KEYFRAME_SPACING, gop_frames)?;
    Ok(output_type)
}

/// Clone the MFT's own offered input type: a hand-built type can miss attributes the encoder
/// validates, and the post-manager offer list is what the MFT says it will accept.
unsafe fn take_input_type(
    transform: &IMFTransform,
    subtype: &windows::core::GUID,
    width: u32,
    height: u32,
    fps: u32,
) -> Result<IMFMediaType> {
    let mut index = 0u32;
    let mut chosen = None;
    while let Ok(offered) = transform.GetInputAvailableType(0, index) {
        let offered_subtype = offered.GetGUID(&MF_MT_SUBTYPE).unwrap_or_default();
        if chosen.is_none() && offered_subtype == *subtype {
            chosen = Some(offered);
        }
        index += 1;
    }
    let input_type = match chosen {
        Some(offered) => offered,
        None => {
            let built = MFCreateMediaType()?;
            built.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            built.SetGUID(&MF_MT_SUBTYPE, subtype)?;
            built
        }
    };
    input_type.SetUINT64(&MF_MT_FRAME_SIZE, mf::pack(width, height))?;
    input_type.SetUINT64(&MF_MT_FRAME_RATE, mf::pack(fps, 1))?;
    input_type.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, mf::pack(1, 1))?;
    input_type.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
    Ok(input_type)
}

/// Copy the encoded access unit out of the sample. This is the only place bits leave the GPU.
/// Returns the copy cost in 100 ns units, so the pump can report it separately.
unsafe fn emit_sample(sample: &IMFSample, sink: &mut dyn FnMut(EncodedPacket)) -> Result<i64> {
    let buffer = sample.ConvertToContiguousBuffer()?;
    let mut data: *mut u8 = std::ptr::null_mut();
    let mut length: u32 = 0;
    buffer.Lock(&mut data, None, Some(&mut length as *mut u32))?;
    let mut copy_100ns = 0i64;
    if !data.is_null() && length > 0 {
        let bytes = std::slice::from_raw_parts(data, length as usize);
        let pts_100ns = sample.GetSampleTime().unwrap_or(0);
        let copy_started = std::time::Instant::now();
        let owned = bytes.to_vec();
        copy_100ns = (copy_started.elapsed().as_nanos() / 100) as i64;
        sink(EncodedPacket {
            data: owned,
            pts_100ns,
            duration_100ns: sample.GetSampleDuration().unwrap_or(0),
            keyframe: mf::has_idr(bytes),
        });
    }
    buffer.Unlock()?;
    Ok(copy_100ns)
}
