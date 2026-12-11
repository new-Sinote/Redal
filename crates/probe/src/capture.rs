//! Windows Graphics Capture, bound to a caller-owned D3D11 device.
//!
//! The pool is created on the *same* device that converts and encodes, so a captured frame is
//! an `ID3D11Texture2D` that never crosses to the CPU. `WgcSource` is the capture endpoint of
//! the recording pipeline; `capture()` is the Step 1 pacing probe that also uses it.
#![allow(unsafe_op_in_unsafe_fn)] // every fn here is the Win32/WinRT boundary

use std::error::Error;
use std::time::{Duration, Instant};

use windows::Foundation::TimeSpan;
use windows::Graphics::Capture::{
    Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession,
};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::{
    DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO, IDXGIAdapter, IDXGIDevice, IDXGIOutput,
    IDXGIOutput1, IDXGIOutputDuplication, IDXGIResource,
};
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint};
use windows::Win32::System::WinRT::Direct3D11::{
    CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::System::WinRT::{
    RO_INIT_MULTITHREADED, RoGetActivationFactory, RoInitialize, RoUninitialize,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowRect, GetWindowTextW, IsIconic, IsWindow,
    IsWindowVisible,
};
use windows::core::{BOOL, HSTRING, Interface};

use crate::gpu::GpuContext;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// WGC is activated on the calling thread, which must be a multi-threaded apartment.
pub fn with_apartment<T>(body: impl FnOnce() -> Result<T>) -> Result<T> {
    unsafe {
        // Already-initialized is fine; the error is deliberately ignored.
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
        let result = body();
        RoUninitialize();
        result
    }
}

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

pub struct WgcSource {
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    pub width: i32,
    pub height: i32,
    pub label: String,
    /// Captured window (None for monitor): destruction is reported as an error so the
    /// session loop rebuilds instead of re-submitting the last frame forever.
    hwnd: Option<HWND>,
}

impl WgcSource {
    /// `filter`: `--monitor`, a window-title fragment, or `None` for the foreground window.
    pub fn start(device: &ID3D11Device, filter: Option<&str>) -> Result<Self> {
        unsafe {
            if !GraphicsCaptureSession::IsSupported()? {
                return Err("Windows Graphics Capture is not supported on this system".into());
            }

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
                        // Returning FALSE stops enumeration, which windows-rs reports as an
                        // error with a zeroed last-error; the found flag is the real result.
                        let _ =
                            EnumWindows(Some(find_window), LPARAM(&mut search as *mut _ as isize));
                        search.found.ok_or_else(|| {
                            format!("no visible window whose title contains {needle:?}")
                        })?
                    }
                    None => GetForegroundWindow(),
                }
            };
            if !monitor && hwnd.0.is_null() {
                return Err("no foreground window to capture".into());
            }
            let label = if monitor {
                "primary monitor".to_string()
            } else {
                let mut title = [0u16; 512];
                let len = GetWindowTextW(hwnd, &mut title).max(0) as usize;
                String::from_utf16_lossy(&title[..len])
            };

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
            // TimeSpan is 100 ns units: 166_667 ≈ 16.67 ms.
            let _ = session.SetMinUpdateInterval(TimeSpan { duration: 166_667 });
            session.StartCapture()?;

            Ok(Self {
                pool,
                session,
                width: size.Width,
                height: size.Height,
                label,
                hwnd: if monitor { None } else { Some(hwnd) },
            })
        }
    }

    /// Non-blocking. Returns the newest frame's texture and its compositor timestamp.
    ///
    /// The texture stays valid after `Close()` while the caller holds this reference, and the
    /// caller converts it before asking for the next frame, so a recycled pool buffer can never
    /// be read while it is being rewritten.
    pub fn try_next(&self) -> Result<Option<(ID3D11Texture2D, i64)>> {
        unsafe {
            if let Some(hwnd) = self.hwnd {
                if !IsWindow(Some(hwnd)).as_bool() {
                    return Err("capture window was closed".into());
                }
            }
            match self.pool.TryGetNextFrame() {
                Ok(frame) => {
                    let timestamp = frame.SystemRelativeTime()?.duration;
                    let surface = frame.Surface()?;
                    let access: IDirect3DDxgiInterfaceAccess = surface.cast()?;
                    let texture: ID3D11Texture2D = access.GetInterface()?;
                    // Every frame is closed exactly once, or pool delivery stalls silently.
                    frame.Close()?;
                    Ok(Some((texture, timestamp)))
                }
                Err(_) => Ok(None),
            }
        }
    }

    pub fn close(&self) -> Result<()> {
        self.session.Close()?;
        self.pool.Close()?;
        Ok(())
    }
}

/// One capture endpoint behind a trait, so the recorder never learns which API is live.
pub trait CaptureSource {
    /// Non-blocking. Newest frame's texture and its presentation timestamp in the
    /// recorder's QPC epoch (100 ns units), or `None` when nothing new arrived.
    fn try_next(&self) -> Result<Option<(ID3D11Texture2D, i64)>>;
    fn width(&self) -> i32;
    fn height(&self) -> i32;
    fn label(&self) -> &str;
    fn close(&self) -> Result<()>;
}

impl CaptureSource for WgcSource {
    fn try_next(&self) -> Result<Option<(ID3D11Texture2D, i64)>> {
        WgcSource::try_next(self)
    }
    fn width(&self) -> i32 {
        self.width
    }
    fn height(&self) -> i32 {
        self.height
    }
    fn label(&self) -> &str {
        &self.label
    }
    fn close(&self) -> Result<()> {
        WgcSource::close(self)
    }
}

/// DXGI Desktop Duplication fallback for the primary output. Used only when WGC cannot
/// start (the classic case is an exclusive-fullscreen game); never silently preferred.
/// No cursor composition in v1 — the cursor is not drawn into duplicated frames.
pub struct DxgiSource {
    duplication: IDXGIOutputDuplication,
    width: i32,
    height: i32,
    label: String,
}

impl DxgiSource {
    pub fn start(device: &ID3D11Device) -> Result<Self> {
        unsafe {
            let dxgi_device: IDXGIDevice = device.cast()?;
            let adapter: IDXGIAdapter = dxgi_device.GetAdapter()?;
            let output: IDXGIOutput = adapter.EnumOutputs(0)?;
            let output1: IDXGIOutput1 = output.cast()?;
            let duplication: IDXGIOutputDuplication = output1.DuplicateOutput(device)?;
            let desc = output.GetDesc()?;
            Ok(Self {
                duplication,
                width: desc.DesktopCoordinates.right - desc.DesktopCoordinates.left,
                height: desc.DesktopCoordinates.bottom - desc.DesktopCoordinates.top,
                label: "primary monitor (DXGI duplication)".to_string(),
            })
        }
    }
}

impl CaptureSource for DxgiSource {
    fn try_next(&self) -> Result<Option<(ID3D11Texture2D, i64)>> {
        unsafe {
            let mut frame_info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut resource: Option<IDXGIResource> = None;
            match self
                .duplication
                .AcquireNextFrame(0, &mut frame_info, &mut resource)
            {
                Ok(()) => {}
                Err(error) if error.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(None),
                Err(error) => return Err(error.into()),
            }
            let resource = resource.ok_or("duplication returned no resource")?;
            let texture: ID3D11Texture2D = resource.cast()?;
            // Release the frame lock immediately; our COM reference keeps the texture alive.
            let _ = self.duplication.ReleaseFrame();
            // LastPresentTime is already in the QPC epoch (100 ns units): verified against
            // QueryPerformanceCounter on the target machine (dxgi-test probe). The very
            // first frame after duplication starts can carry 0 — callers guard for that.
            Ok(Some((texture, frame_info.LastPresentTime)))
        }
    }
    fn width(&self) -> i32 {
        self.width
    }
    fn height(&self) -> i32 {
        self.height
    }
    fn label(&self) -> &str {
        &self.label
    }
    fn close(&self) -> Result<()> {
        Ok(()) // dropping the duplication releases the output
    }
}

/// WGC first, Desktop Duplication as the logged fallback. The recorder calls this per
/// session, so a failed source is retried from the top on every rebuild.
pub fn start_capture_source(
    device: &ID3D11Device,
    filter: Option<&str>,
) -> Result<Box<dyn CaptureSource>> {
    match WgcSource::start(device, filter) {
        Ok(source) => Ok(Box::new(source)),
        Err(error) => {
            println!("capture   : WGC unavailable ({error}); trying Desktop Duplication");
            Ok(Box::new(DxgiSource::start(device)?))
        }
    }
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

/// Step 1 pacing probe: capture for a while and report delivery cadence.
pub fn capture(seconds: f64, filter: Option<&str>) -> Result<CaptureStats> {
    with_apartment(|| capture_inner(seconds, filter))
}

fn capture_inner(seconds: f64, filter: Option<&str>) -> Result<CaptureStats> {
    let gpu = GpuContext::new()?;
    let source = WgcSource::start(&gpu.device, filter)?;

    let started = Instant::now();
    let mut times: Vec<i64> = Vec::new();
    let mut latest: Option<ID3D11Texture2D> = None;
    while started.elapsed().as_secs_f64() < seconds {
        match source.try_next()? {
            Some((texture, timestamp)) => {
                times.push(timestamp);
                latest = Some(texture);
            }
            None => std::thread::sleep(Duration::from_millis(2)),
        }
    }

    let nonblack_pct = match &latest {
        Some(texture) => unsafe { nonblack_share(&gpu.device, &gpu.context, texture)? },
        None => 0.0,
    };
    source.close()?;

    let gaps: Vec<f64> = times
        .windows(2)
        .map(|pair| (pair[1] - pair[0]) as f64 / 10_000.0)
        .collect();
    let span_seconds = match (times.first(), times.last()) {
        (Some(first), Some(last)) => (last - first) as f64 / 10_000_000.0,
        _ => 0.0,
    };

    Ok(CaptureStats {
        window: source.label,
        width: source.width,
        height: source.height,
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
/// The recording path never calls this.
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
