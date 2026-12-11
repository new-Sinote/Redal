//! Probe B: Windows Graphics Capture of the foreground window, GPU textures only.
//!
//! Answers two questions: does WGC hand us GPU textures on this machine, and at what
//! pacing? The single staging readback at the end is a diagnostic, not a pipeline step —
//! the recording path never maps a capture texture.
#![allow(unsafe_op_in_unsafe_fn)] // every fn here is the Win32/WinRT boundary

use std::error::Error;
use std::time::{Duration, Instant};

use windows::Foundation::TimeSpan;
use windows::Graphics::Capture::{
    Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession,
};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Foundation::{HMODULE, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::{IDXGIAdapter, IDXGIDevice};
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint};
use windows::Win32::System::WinRT::Direct3D11::{
    CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::System::WinRT::{
    RO_INIT_MULTITHREADED, RoGetActivationFactory, RoInitialize, RoUninitialize,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowRect, GetWindowTextW, IsIconic, IsWindowVisible,
};
use windows::core::{BOOL, HSTRING, Interface};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

struct WindowSearch<'a> {
    needle: &'a str,
    found: Option<HWND>,
}

unsafe extern "system" fn find_window(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let search = &mut *(lparam.0 as *mut WindowSearch<'_>);
    if search.found.is_some() {
        return BOOL(0);
    }
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return BOOL(1);
    }
    let mut title = [0u16; 256];
    let len = GetWindowTextW(hwnd, &mut title);
    if len <= 0 {
        return BOOL(1);
    }
    if !String::from_utf16_lossy(&title[..len as usize]).contains(search.needle) {
        return BOOL(1);
    }
    let mut rect = RECT::default();
    if GetWindowRect(hwnd, &mut rect).is_err()
        || rect.right - rect.left < 64
        || rect.bottom - rect.top < 64
    {
        return BOOL(1);
    }
    search.found = Some(hwnd);
    BOOL(0)
}

pub struct CaptureStats {
    pub window: String,
    pub width: i32,
    pub height: i32,
    pub frames: u32,
    pub span_seconds: f64,
    pub min_gap_ms: f64,
    pub max_gap_ms: f64,
    pub mean_gap_ms: f64,
    /// Share of sampled pixels that are not near-black in a single read-back frame.
    pub nonblack_pct: f64,
}

pub fn capture(seconds: f64, filter: Option<&str>) -> Result<CaptureStats> {
    unsafe {
        // The capture stack and CreateFreeThreaded want an MTA thread. Already-initialized
        // is fine, so the error is deliberately ignored.
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
        let result = capture_inner(seconds, filter);
        RoUninitialize();
        result
    }
}

unsafe fn capture_inner(seconds: f64, filter: Option<&str>) -> Result<CaptureStats> {
    if !GraphicsCaptureSession::IsSupported()? {
        return Err("Windows Graphics Capture is not supported on this system".into());
    }

    // `--monitor` captures the primary display; anything else treats the argument as a
    // window-title fragment, and no argument captures the foreground window.
    let monitor = filter == Some("--monitor");
    let hwnd = if monitor {
        HWND::default()
    } else {
        match filter {
            Some(needle) => {
                let mut search = WindowSearch {
                    needle,
                    found: None,
                };
                // Returning FALSE from the callback stops enumeration, which makes the call
                // report failure; the found flag is the real result.
                let _ = EnumWindows(Some(find_window), LPARAM(&mut search as *mut _ as isize));
                search
                    .found
                    .ok_or_else(|| format!("no visible window whose title contains {needle:?}"))?
            }
            None => GetForegroundWindow(),
        }
    };
    if !monitor && hwnd.0.is_null() {
        return Err("no foreground window to capture".into());
    }
    let window = if monitor {
        "primary monitor".to_string()
    } else {
        let mut title = [0u16; 512];
        let len = GetWindowTextW(hwnd, &mut title).max(0) as usize;
        String::from_utf16_lossy(&title[..len])
    };

    // BGRA_SUPPORT is required for WGC interop; VIDEO_SUPPORT is what the encoder needs later.
    let mut device = None;
    let mut context = None;
    let mut level = D3D_FEATURE_LEVEL_11_0;
    D3D11CreateDevice(
        None::<&IDXGIAdapter>,
        D3D_DRIVER_TYPE_HARDWARE,
        HMODULE::default(),
        D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
        Some(&[D3D_FEATURE_LEVEL_11_0]),
        D3D11_SDK_VERSION,
        Some(&mut device),
        Some(&mut level),
        Some(&mut context),
    )?;
    let device = device.ok_or("D3D11CreateDevice produced no device")?;
    let context = context.ok_or("D3D11CreateDevice produced no context")?;

    let winrt_device: IDirect3DDevice =
        CreateDirect3D11DeviceFromDXGIDevice(&device.cast::<IDXGIDevice>()?)?.cast()?;
    let interop: IGraphicsCaptureItemInterop = RoGetActivationFactory(&HSTRING::from(
        "Windows.Graphics.Capture.GraphicsCaptureItem",
    ))?;
    let item: GraphicsCaptureItem = if monitor {
        let hmonitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        interop.CreateForMonitor(hmonitor)?
    } else {
        interop.CreateForWindow(hwnd)?
    };
    let size = item.Size()?;

    let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
        &winrt_device,
        DirectXPixelFormat::B8G8R8A8UIntNormalized,
        2,
        size,
    )?;
    let session = pool.CreateCaptureSession(&item)?;
    session.SetIsCursorCaptureEnabled(false)?;
    // Throttle to a 60 fps target instead of the compositor's native rate.
    // TimeSpan is 100 ns units: 166_667 ≈ 16.67 ms.
    let _ = session.SetMinUpdateInterval(TimeSpan { duration: 166_667 });
    session.StartCapture()?;

    let started = Instant::now();
    let mut times: Vec<i64> = Vec::new();
    let mut latest: Option<ID3D11Texture2D> = None;
    while started.elapsed().as_secs_f64() < seconds {
        match pool.TryGetNextFrame() {
            Ok(frame) => {
                times.push(frame.SystemRelativeTime()?.duration);
                let surface = frame.Surface()?;
                let access: IDirect3DDxgiInterfaceAccess = surface.cast()?;
                latest = Some(access.GetInterface()?);
                // Every frame must be closed exactly once, or pool delivery stalls.
                frame.Close()?;
            }
            Err(_) => std::thread::sleep(Duration::from_millis(2)),
        }
    }

    let nonblack_pct = match &latest {
        Some(texture) => nonblack_share(&device, &context, texture)?,
        None => 0.0,
    };
    session.Close()?;
    pool.Close()?;

    let gaps: Vec<f64> = times
        .windows(2)
        .map(|pair| (pair[1] - pair[0]) as f64 / 10_000.0)
        .collect();
    let span_seconds = match (times.first(), times.last()) {
        (Some(first), Some(last)) => (last - first) as f64 / 10_000_000.0,
        _ => 0.0,
    };

    Ok(CaptureStats {
        window,
        width: size.Width,
        height: size.Height,
        frames: times.len() as u32,
        span_seconds,
        min_gap_ms: gaps.iter().copied().fold(f64::MAX, f64::min),
        max_gap_ms: gaps.iter().copied().fold(0.0, f64::max),
        mean_gap_ms: if gaps.is_empty() {
            0.0
        } else {
            gaps.iter().sum::<f64>() / gaps.len() as f64
        },
        nonblack_pct,
    })
}

/// Diagnostic-only: copy one captured texture to a staging texture and sample it.
unsafe fn nonblack_share(
    device: &ID3D11Device,
    context: &ID3D11DeviceContext,
    texture: &ID3D11Texture2D,
) -> Result<f64> {
    let mut desc = D3D11_TEXTURE2D_DESC::default();
    texture.GetDesc(&mut desc);
    desc.Usage = D3D11_USAGE_STAGING;
    desc.BindFlags = 0;
    desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
    desc.MiscFlags = 0;

    let mut staging = None;
    device.CreateTexture2D(&desc, None, Some(&mut staging))?;
    let staging = staging.ok_or("could not create staging texture")?;
    context.CopyResource(&staging, texture);

    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
    context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;

    let row_pitch = mapped.RowPitch as usize;
    let mut lit = 0usize;
    let mut total = 0usize;
    for y in (0..desc.Height as usize).step_by(8) {
        let row = (mapped.pData as *const u8).add(y * row_pitch);
        for x in (0..desc.Width as usize).step_by(8) {
            let pixel = row.add(x * 4);
            if *pixel > 8 || *pixel.add(1) > 8 || *pixel.add(2) > 8 {
                lit += 1;
            }
            total += 1;
        }
    }
    context.Unmap(&staging, 0);

    Ok(lit as f64 * 100.0 / total.max(1) as f64)
}
