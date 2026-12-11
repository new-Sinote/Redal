//! Step 6 Phase D generator (measurement tooling, not part of Redal).
//!
//! Flashes a fullscreen window white for 100 ms every 2.371 s and emits a 440 Hz burst
//! through the default render endpoint at the same QPC instants. One QPC origin drives
//! both, so a recording of this tool measures the *recorder's* A/V offset without any
//! playback-rig skew. Audio emission times account for the WASAPI output latency
//! (`IAudioClient::GetLatency`) plus the queued buffer duration.
#![allow(unsafe_op_in_unsafe_fn)] // the D3D11/WASAPI boundary

use std::error::Error;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use windows::Win32::Foundation::{HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, PCWSTR, PWSTR};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Flash period in 100 ns units: 2.371 s (non-frame-aligned at 60 fps by design).
const FLASH_PERIOD_100NS: i64 = 23_710_000;
/// Flash/beep duration in 100 ns units: 100 ms.
const FLASH_LEN_100NS: i64 = 1_000_000;

fn qpc_100ns() -> i64 {
    unsafe {
        let mut counter = 0i64;
        let _ = windows::Win32::System::Performance::QueryPerformanceCounter(&mut counter);
        let mut freq = 0i64;
        let _ = windows::Win32::System::Performance::QueryPerformanceFrequency(&mut freq);
        if freq <= 0 {
            counter
        } else {
            (counter as i128 * 10_000_000 / freq as i128) as i64
        }
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_DESTROY {
        PostQuitMessage(0);
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn in_flash(t_100ns: i64, origin_100ns: i64) -> bool {
    let phase = (t_100ns - origin_100ns).rem_euclid(FLASH_PERIOD_100NS);
    phase < FLASH_LEN_100NS
}

fn sine_at(t_100ns: i64) -> f32 {
    let seconds = t_100ns as f64 / 10_000_000.0;
    (2.0 * std::f64::consts::PI * 440.0 * seconds).sin() as f32 * 0.5
}

fn audio_thread(origin_100ns: i64, stop: Arc<AtomicBool>) -> Result<()> {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        );
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
        if let Ok(id) = device.GetId() {
            eprintln!("flashsrc: render endpoint {}", unsafe {
                id.to_string().unwrap_or_default()
            });
            CoTaskMemFree(Some(id.0 as *const _));
        }
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
        let mix = client.GetMixFormat()?;
        let is_float = (*mix).wFormatTag == 3
            || ((*mix).wFormatTag == 0xFFFE
                && unsafe { *((mix as *const u8).add(24) as *const u16) } == 3);
        let (rate, channels, bits) = (
            (*mix).nSamplesPerSec,
            (*mix).nChannels.max(1) as usize,
            (*mix).wBitsPerSample,
        );
        let event = CreateEventW(None, false, false, PCWSTR::null())?;
        let init = client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
            0,
            0,
            mix,
            None,
        );
        CoTaskMemFree(Some(mix as *mut _));
        init?;
        let render: IAudioRenderClient = client.GetService()?;
        client.SetEventHandle(event)?;
        client.Start()?;
        let buffer_frames = client.GetBufferSize()?;
        let latency_100ns = client.GetStreamLatency().unwrap_or(0);
        eprintln!(
            "flashsrc: rate={rate} buffer_frames={buffer_frames} stream_latency={:.1}ms",
            latency_100ns as f64 / 10_000.0
        );
        let frame_100ns = 10_000_000f64 / rate as f64;
        while !stop.load(Ordering::SeqCst) {
            WaitForSingleObject(event, 100);
            loop {
                let padding = client.GetCurrentPadding()?;
                let available = buffer_frames.saturating_sub(padding);
                if available == 0 {
                    break;
                }
                // Re-anchor per packet: the next sample written is emitted after the
                // currently queued audio plus the device latency. Accumulating a
                // free-running timeline instead drifted by the device-clock skew.
                let packet_start_t =
                    qpc_100ns() + latency_100ns + (padding as f64 * frame_100ns) as i64;
                let data = render.GetBuffer(available)?;
                let bytes_per_sample = (bits as usize / 8).max(1);
                let frame_bytes = bytes_per_sample * channels;
                for frame in 0..available as i64 {
                    let t = packet_start_t + (frame as f64 * frame_100ns) as i64;
                    let value = if in_flash(t, origin_100ns) {
                        sine_at(t)
                    } else {
                        0.0
                    };
                    for channel in 0..channels {
                        let offset = (frame as usize) * frame_bytes + channel * bytes_per_sample;
                        let sample =
                            std::slice::from_raw_parts_mut(data.add(offset), bytes_per_sample);
                        if is_float && bytes_per_sample == 4 {
                            sample.copy_from_slice(&value.to_le_bytes());
                        } else {
                            let scaled = (value.clamp(-1.0, 1.0) * 32767.0).round() as i16;
                            let bytes = scaled.to_le_bytes();
                            let n = bytes_per_sample.min(bytes.len());
                            sample[..n].copy_from_slice(&bytes[..n]);
                        }
                    }
                }
                render.ReleaseBuffer(available, 0)?;
            }
        }
        let _ = client.Stop();
        windows::Win32::Foundation::CloseHandle(event).ok();
        Ok(())
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let seconds: f64 = args
        .windows(2)
        .find(|pair| pair[0] == "--seconds")
        .and_then(|pair| pair[1].parse().ok())
        .unwrap_or(630.0);
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        );
        run(seconds)
    }
}

unsafe fn run(seconds: f64) -> Result<()> {
    // ---- audio thread first: its clock origin must precede the first flash ----
    let origin = qpc_100ns();
    let stop = Arc::new(AtomicBool::new(false));
    let audio_stop = Arc::clone(&stop);
    let audio = std::thread::Builder::new()
        .name("flashsrc-audio".into())
        .spawn(move || {
            let result = audio_thread(origin, audio_stop).map_err(|error| error.to_string());
            if let Err(error) = &result {
                eprintln!("flashsrc: audio failed ({error})");
            }
            result
        })?;

    // ---- fullscreen flash window ----
    let instance = windows::Win32::System::LibraryLoader::GetModuleHandleW(None)?;
    let class_name = PWSTR::from_raw(
        "RedalFlashSrc"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect::<Vec<u16>>()
            .leak()
            .as_mut_ptr(),
    );
    let mut atom = std::mem::zeroed::<WNDCLASSEXW>();
    atom.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
    atom.lpfnWndProc = Some(wnd_proc);
    atom.hInstance = HINSTANCE(instance.0);
    atom.lpszClassName = PCWSTR(class_name.0);
    if RegisterClassExW(&atom) == 0 {
        return Err("RegisterClassExW failed".into());
    }
    let width = GetSystemMetrics(SM_CXSCREEN);
    let height = GetSystemMetrics(SM_CYSCREEN);
    let hwnd = CreateWindowExW(
        WINDOW_EX_STYLE(0),
        class_name,
        PWSTR::from_raw(
            "FlashSrc"
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect::<Vec<u16>>()
                .leak()
                .as_mut_ptr(),
        ),
        WS_POPUP | WS_VISIBLE,
        0,
        0,
        width,
        height,
        None,
        None,
        Some(HINSTANCE(instance.0)),
        None,
    )?;
    if hwnd.0.is_null() {
        return Err("CreateWindowExW failed".into());
    }

    let factory: IDXGIFactory2 = CreateDXGIFactory1::<IDXGIFactory1>()?.cast()?;
    let mut device: Option<ID3D11Device> = None;
    let mut context_opt: Option<ID3D11DeviceContext> = None;
    D3D11CreateDevice(
        None,
        D3D_DRIVER_TYPE_HARDWARE,
        windows::Win32::Foundation::HMODULE::default(),
        D3D11_CREATE_DEVICE_FLAG(0),
        Some(&[D3D_FEATURE_LEVEL_11_0]),
        D3D11_SDK_VERSION,
        Some(&mut device),
        None,
        Some(&mut context_opt),
    )?;
    let device = device.ok_or("no D3D11 device")?;
    let context = context_opt.ok_or("no immediate context")?;
    let desc = DXGI_SWAP_CHAIN_DESC1 {
        Width: width as u32,
        Height: height as u32,
        Format: DXGI_FORMAT_R8G8B8A8_UNORM,
        Stereo: windows::core::BOOL(0),
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        BufferCount: 2,
        Scaling: DXGI_SCALING_STRETCH,
        SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
        AlphaMode: DXGI_ALPHA_MODE_IGNORE,
        Flags: 0,
    };
    let swapchain: IDXGISwapChain1 =
        factory.CreateSwapChainForHwnd(&device, hwnd, &desc, None, None)?;
    let back_buffer: ID3D11Texture2D = swapchain.GetBuffer(0)?;
    let mut rtv: Option<ID3D11RenderTargetView> = None;
    device.CreateRenderTargetView(&back_buffer, None, Some(&mut rtv))?;
    let rtv = rtv.ok_or("no render target view")?;
    context.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);

    println!("flashsrc: origin_qpc_100ns={origin} seconds={seconds}");
    let started = Instant::now();
    let mut msg = MSG::default();
    let mut frames = 0u64;
    loop {
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            if msg.message == WM_QUIT {
                break;
            }
            let _ = TranslateMessage(&msg);
            let _ = DispatchMessageW(&msg);
        }
        if started.elapsed().as_secs_f64() >= seconds {
            break;
        }
        let now = qpc_100ns();
        let color = if in_flash(now, origin) {
            [1.0, 1.0, 1.0, 1.0]
        } else {
            [0.0, 0.0, 0.0, 1.0]
        };
        context.ClearRenderTargetView(&rtv, &color);
        swapchain.Present(1, DXGI_PRESENT(0)).ok()?;
        frames += 1;
    }
    stop.store(true, Ordering::SeqCst);
    let _ = audio.join();
    println!("flashsrc: done frames={frames}");
    Ok(())
}
