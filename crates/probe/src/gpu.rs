//! One D3D11 device for capture, colour conversion and encode, plus the BGRA→NV12 blit.
//!
//! The device is the single owner of all GPU resources: WGC produces textures on it, the
//! video processor converts on it, and the MFT encodes on it through the DXGI device manager.
//! Nothing in this module reads a frame back to the CPU.
#![allow(unsafe_op_in_unsafe_fn)] // every fn here is the D3D11 boundary

use std::error::Error;
use std::mem::ManuallyDrop;

use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0};
use windows::Win32::Graphics::Direct3D10::ID3D10Multithread;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_NV12, DXGI_RATIONAL, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::IDXGIAdapter;
use windows::core::{BOOL, Interface};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub struct GpuContext {
    pub device: ID3D11Device,
    pub context: ID3D11DeviceContext,
}

impl GpuContext {
    pub fn new() -> Result<Self> {
        // BGRA: WGC interop. VIDEO_SUPPORT: video processor. The latter is what makes
        // the encoder/MFT path possible at all.
        let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT;
        unsafe {
            let mut device = None;
            let mut context = None;
            let mut level = D3D_FEATURE_LEVEL_11_0;
            D3D11CreateDevice(
                None::<&IDXGIAdapter>,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                flags,
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut device),
                Some(&mut level),
                Some(&mut context),
            )?;
            let device = device.ok_or("D3D11CreateDevice produced no device")?;
            let context = context.ok_or("D3D11CreateDevice produced no context")?;

            // WGC hands frames over on its own thread while we convert here; without this the
            // immediate context races and the failure is intermittent, which is worse than fatal.
            let multithread: ID3D10Multithread = device.cast()?;
            let _ = multithread.SetMultithreadProtected(true);

            Ok(Self { device, context })
        }
    }
}

/// BGRA (what WGC delivers) → NV12 (what the encoder takes), on the GPU, with scaling.
pub struct Nv12Converter {
    video_device: ID3D11VideoDevice,
    video_context: ID3D11VideoContext,
    enumerator: ID3D11VideoProcessorEnumerator,
    processor: ID3D11VideoProcessor,
    /// Rotated per conversion so the encoder is never handed a texture being overwritten.
    outputs: Vec<(ID3D11Texture2D, ID3D11VideoProcessorOutputView)>,
}

impl Nv12Converter {
    pub fn new(
        gpu: &GpuContext,
        input_width: u32,
        input_height: u32,
        output_width: u32,
        output_height: u32,
        fps: u32,
        slots: usize,
    ) -> Result<Self> {
        unsafe {
            let video_device: ID3D11VideoDevice = gpu.device.cast()?;
            let video_context: ID3D11VideoContext = gpu.context.cast()?;

            let content = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
                InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
                InputFrameRate: DXGI_RATIONAL {
                    Numerator: fps,
                    Denominator: 1,
                },
                InputWidth: input_width,
                InputHeight: input_height,
                OutputFrameRate: DXGI_RATIONAL {
                    Numerator: fps,
                    Denominator: 1,
                },
                OutputWidth: output_width,
                OutputHeight: output_height,
                Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
            };
            let enumerator = video_device.CreateVideoProcessorEnumerator(&content)?;
            let processor = video_device.CreateVideoProcessor(&enumerator, 0)?;

            // BGRA from WGC is full-range sRGB.
            let input_cs = D3D11_VIDEO_PROCESSOR_COLOR_SPACE { _bitfield: 0 };
            // Output: BT.709 matrix (bit 2), studio range 16-235 (bits 4-5 = 1).
            let output_cs = D3D11_VIDEO_PROCESSOR_COLOR_SPACE { _bitfield: 0x14 };
            video_context.VideoProcessorSetStreamColorSpace(&processor, 0, &input_cs);
            video_context.VideoProcessorSetOutputColorSpace(&processor, &output_cs);
            video_context.VideoProcessorSetStreamFrameFormat(
                &processor,
                0,
                D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
            );

            // Video-processor output views require DEFAULT usage + RENDER_TARGET, no MSAA.
            let texture_desc = D3D11_TEXTURE2D_DESC {
                Width: output_width,
                Height: output_height,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_NV12,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_VIDEO_ENCODER.0) as u32,
                CPUAccessFlags: 0,
                MiscFlags: 0,
            };
            let mut output_desc = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
                ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
                ..Default::default()
            };
            output_desc.Anonymous.Texture2D = D3D11_TEX2D_VPOV { MipSlice: 0 };

            let mut outputs = Vec::with_capacity(slots.max(1));
            for _ in 0..slots.max(1) {
                let mut texture = None;
                gpu.device
                    .CreateTexture2D(&texture_desc, None, Some(&mut texture))?;
                let texture = texture.ok_or("no NV12 output texture")?;
                let mut view = None;
                video_device.CreateVideoProcessorOutputView(
                    &texture,
                    &enumerator,
                    &output_desc,
                    Some(&mut view),
                )?;
                outputs.push((texture, view.ok_or("no video processor output view")?));
            }

            Ok(Self {
                video_device,
                video_context,
                enumerator,
                processor,
                outputs,
            })
        }
    }

    pub fn slots(&self) -> usize {
        self.outputs.len()
    }

    /// Convert one captured BGRA texture into NV12 slot `slot`.
    pub fn convert(&self, input: &ID3D11Texture2D, slot: usize) -> Result<()> {
        unsafe {
            let mut input_desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
                // BGRA is a typed DXGI format, not a FourCC.
                FourCC: 0,
                ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
                ..Default::default()
            };
            input_desc.Anonymous.Texture2D = D3D11_TEX2D_VPIV {
                MipSlice: 0,
                ArraySlice: 0,
            };
            let mut input_view = None;
            self.video_device.CreateVideoProcessorInputView(
                input,
                &self.enumerator,
                &input_desc,
                Some(&mut input_view),
            )?;

            let stream = D3D11_VIDEO_PROCESSOR_STREAM {
                Enable: BOOL(1),
                OutputIndex: 0,
                InputFrameOrField: 0,
                PastFrames: 0,
                FutureFrames: 0,
                ppPastSurfaces: std::ptr::null_mut(),
                pInputSurface: ManuallyDrop::new(input_view),
                ppFutureSurfaces: std::ptr::null_mut(),
                ppPastSurfacesRight: std::ptr::null_mut(),
                pInputSurfaceRight: ManuallyDrop::new(None),
                ppFutureSurfacesRight: std::ptr::null_mut(),
            };
            let (_, output_view) = &self.outputs[slot % self.outputs.len()];
            self.video_context
                .VideoProcessorBlt(&self.processor, output_view, 0, &[stream])?;
            Ok(())
        }
    }

    pub fn output(&self, slot: usize) -> &ID3D11Texture2D {
        &self.outputs[slot % self.outputs.len()].0
    }

    /// The NV12 format is fixed by the encoder, so a mismatch is a bug, not a runtime choice.
    pub fn assert_nv12(&self) -> Result<()> {
        unsafe {
            for (texture, _) in &self.outputs {
                let mut desc = D3D11_TEXTURE2D_DESC::default();
                texture.GetDesc(&mut desc);
                if desc.Format != DXGI_FORMAT_NV12 {
                    return Err(
                        format!("expected NV12 output texture, made {:?}", desc.Format).into(),
                    );
                }
            }
            Ok(())
        }
    }
}
