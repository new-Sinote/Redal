//! Step 6 deterministic present-loop scene (measurement tooling, not part of Redal).
//!
//! Modes:
//! - `cpu`: 640x360 borderless, trivial clear, fixed iteration-count FNV work per frame
//!   spread over (logical cores - 1) worker threads + main thread. Work volume is
//!   calibrated once at startup to ~6 ms/frame and frozen (iteration counts are printed).
//! - `gpu`: 2560x1440 borderless, heavy pixel shader tuned for ~110 fps with
//!   `Present(0,0)` + tearing allowed (no vsync quantization).
//! `--exclusive` (gpu mode): DXGI exclusive fullscreen instead of borderless.
//!
//! Self-terminates after `--seconds`. Prints frame count + achieved fps at exit.
#![allow(unsafe_op_in_unsafe_fn)] // the D3D11/DXGI boundary

use std::error::Error;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct3D::Fxc::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::Com::CoCreateInstance;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, PCSTR, PCWSTR, PWSTR};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const WINDOW_CLASS: &str = "RedalStep6Scene";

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

fn parse_arg(args: &[String], name: &str) -> Option<String> {
    args.windows(2)
        .find(|pair| pair[0] == name)
        .map(|pair| pair[1].clone())
}

fn has_flag(args: &[String], name: &str) -> bool {
    args.iter().any(|arg| arg == name)
}

/// Fixed iteration-count hash work. `black_box` keeps the optimizer from deleting it.
fn hash_work(iterations: u64, seed: u64) -> u64 {
    let mut h = seed ^ 0x9E37_79B9_7F4A_7C15;
    for _ in 0..iterations {
        h ^= h << 13;
        h ^= h >> 7;
        h ^= h << 17;
        h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    }
    std::hint::black_box(h)
}

fn calibrate_iterations(target_ms: f64) -> u64 {
    let started = Instant::now();
    let probe = hash_work(1_000_000, 1);
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    let per_ms = 1_000_000.0 / elapsed_ms.max(0.001);
    let _ = probe;
    (per_ms * target_ms) as u64
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mode = parse_arg(&args, "--mode").unwrap_or_else(|| "cpu".to_string());
    let seconds: f64 = parse_arg(&args, "--seconds")
        .and_then(|value| value.parse().ok())
        .unwrap_or(170.0);
    let exclusive = has_flag(&args, "--exclusive");
    let gpu_mode = mode == "gpu";

    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        );
        run(mode.as_str(), seconds, exclusive, gpu_mode)
    }
}

unsafe fn run(mode: &str, seconds: f64, exclusive: bool, gpu_mode: bool) -> Result<()> {
    // ---- window ----
    let instance = windows::Win32::System::LibraryLoader::GetModuleHandleW(None)?;
    let class_name = PWSTR::from_raw(
        WINDOW_CLASS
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
    let (width, height, style) = if gpu_mode {
        (
            GetSystemMetrics(SM_CXSCREEN),
            GetSystemMetrics(SM_CYSCREEN),
            WS_POPUP | WS_VISIBLE,
        )
    } else {
        (640, 360, WS_OVERLAPPEDWINDOW | WS_VISIBLE)
    };
    let hwnd = CreateWindowExW(
        WINDOW_EX_STYLE(0),
        class_name,
        PWSTR::from_raw(
            format!("Scene-{mode}")
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect::<Vec<u16>>()
                .leak()
                .as_mut_ptr(),
        ),
        style,
        100,
        100,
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

    // ---- device + swapchain ----
    let factory: IDXGIFactory2 = CreateDXGIFactory1::<IDXGIFactory1>()?.cast()?;
    let tearing_allowed = factory
        .cast::<IDXGIFactory5>()
        .and_then(|f5| {
            f5.CheckFeatureSupport(DXGI_FEATURE_PRESENT_ALLOW_TEARING, std::ptr::null_mut(), 0)
        })
        .is_ok();
    let mut immediate_context: Option<ID3D11DeviceContext> = None;
    let mut device: Option<ID3D11Device> = None;
    D3D11CreateDevice(
        None,
        D3D_DRIVER_TYPE_HARDWARE,
        windows::Win32::Foundation::HMODULE::default(),
        D3D11_CREATE_DEVICE_FLAG(0),
        Some(&[D3D_FEATURE_LEVEL_11_0]),
        D3D11_SDK_VERSION,
        Some(&mut device),
        None,
        Some(&mut immediate_context),
    )?;
    let device = device.ok_or("no D3D11 device")?;
    let context = immediate_context.ok_or("no immediate context")?;

    let mut swapchain_flags = DXGI_SWAP_CHAIN_FLAG(0);
    if tearing_allowed {
        swapchain_flags |= DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING;
    }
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
        Flags: swapchain_flags.0 as u32,
    };
    let _ = tearing_allowed;
    let swapchain: IDXGISwapChain1 =
        factory.CreateSwapChainForHwnd(&device, hwnd, &desc, None, None)?;
    if exclusive {
        match swapchain.SetFullscreenState(true, None) {
            Ok(()) => println!("scene: exclusive fullscreen active"),
            Err(error) => {
                println!("scene: exclusive fullscreen unavailable ({error}); borderless continues")
            }
        }
    }
    let back_buffer: ID3D11Texture2D = swapchain.GetBuffer(0)?;
    let mut rtv: Option<ID3D11RenderTargetView> = None;
    device.CreateRenderTargetView(&back_buffer, None, Some(&mut rtv))?;
    let rtv = rtv.ok_or("no render target view")?;

    // ---- GPU-mode shader (compiled once) ----
    let (vertex_shader, pixel_shader) = if gpu_mode {
        let vs_src = "float4 main(uint id: SV_VertexID) : SV_POSITION { float2 p = float2((id<<1)&2, id&2); return float4(p*2.0-1.0, 0, 1); }";
        let ps_src = r#"
            cbuffer Params { int iters; };
            RWTexture2D<uint> storage;
            float4 main(float4 pos : SV_POSITION) : SV_Target {
                // Dependent load+store chain through a UAV: each iteration reads and
                // writes memory addressed by the previous value, so the work has
                // observable side effects and cannot be optimized away (plain trig and
                // read-only load loops were both eliminated by the compiler — measured
                // via disassembly: empty loop body).
                float acc = frac(pos.x * 0.001 + pos.y * 0.0007);
                [loop]
                for (int i = 0; i < iters; i++) {
                    int idx = int(abs(frac(acc) * 1023.0));
                    uint2 coord = uint2(idx, idx >> 2);
                    uint old = storage[coord];
                    acc += float(old) * 0.0001 + sin(acc * 12.0 + float(i) * 0.01) * 0.001;
                    storage[coord] = uint(abs(frac(acc) * 255.0)) + uint(i);
                }
                float v = abs(frac(acc) - 0.5) * 2.0;
                return float4(v, v * 0.8, 1.0 - v * 0.5, 1.0);
            }"#;
        let compile = |src: &str, target: &str| -> Result<ID3DBlob> {
            let mut blob: Option<ID3DBlob> = None;
            let mut errors: Option<ID3DBlob> = None;
            D3DCompile(
                src.as_ptr() as *const core::ffi::c_void,
                src.len(),
                PCSTR::null(),
                None,
                None::<&windows::Win32::Graphics::Direct3D::ID3DInclude>,
                PCSTR(b"main\0".as_ptr()),
                PCSTR(target.as_bytes().as_ptr()),
                0,
                0,
                &mut blob,
                Some(std::ptr::addr_of_mut!(errors)),
            )?;
            blob.ok_or_else(|| "D3DCompile produced no blob".into())
        };
        let vs_blob = compile(vs_src, "vs_5_0\0")?;
        let ps_blob = compile(ps_src, "ps_5_0\0")?;
        let mut vs: Option<ID3D11VertexShader> = None;
        let vs_bytes = unsafe {
            std::slice::from_raw_parts(
                vs_blob.GetBufferPointer() as *const u8,
                vs_blob.GetBufferSize(),
            )
        };
        device.CreateVertexShader(
            vs_bytes,
            None::<&ID3D11ClassLinkage>,
            Some(std::ptr::addr_of_mut!(vs)),
        )?;
        let mut ps: Option<ID3D11PixelShader> = None;
        let ps_bytes = unsafe {
            std::slice::from_raw_parts(
                ps_blob.GetBufferPointer() as *const u8,
                ps_blob.GetBufferSize(),
            )
        };
        device.CreatePixelShader(
            ps_bytes,
            None::<&ID3D11ClassLinkage>,
            Some(std::ptr::addr_of_mut!(ps)),
        )?;
        (
            vs.ok_or("vertex shader creation failed")?,
            ps.ok_or("pixel shader creation failed")?,
        )
    } else {
        // CPU mode renders a trivial clear; dummy shaders are never bound.
        let mut blob: Option<ID3DBlob> = None;
        let mut errors: Option<ID3DBlob> = None;
        D3DCompile(
            b"float4 main() : SV_Target { return float4(0.1, 0.1, 0.2, 1); }".as_ptr()
                as *const core::ffi::c_void,
            b"float4 main() : SV_Target { return float4(0.1, 0.1, 0.2, 1); }".len(),
            PCSTR::null(),
            None,
            None::<&windows::Win32::Graphics::Direct3D::ID3DInclude>,
            PCSTR(b"main\0".as_ptr()),
            PCSTR(b"ps_5_0\0".as_ptr()),
            0,
            0,
            &mut blob,
            Some(std::ptr::addr_of_mut!(errors)),
        )?;
        let blob = blob.ok_or("dummy shader compile failed")?;
        let blob_bytes = unsafe {
            std::slice::from_raw_parts(blob.GetBufferPointer() as *const u8, blob.GetBufferSize())
        };
        let mut ps: Option<ID3D11PixelShader> = None;
        device.CreatePixelShader(
            blob_bytes,
            None::<&ID3D11ClassLinkage>,
            Some(std::ptr::addr_of_mut!(ps)),
        )?;
        let mut vs: Option<ID3D11VertexShader> = None;
        let mut vs_blob: Option<ID3DBlob> = None;
        D3DCompile(
            b"float4 main() : SV_POSITION { return float4(0, 0, 0, 1); }".as_ptr()
                as *const core::ffi::c_void,
            b"float4 main() : SV_POSITION { return float4(0, 0, 0, 1); }".len(),
            PCSTR::null(),
            None,
            None::<&windows::Win32::Graphics::Direct3D::ID3DInclude>,
            PCSTR(b"main\0".as_ptr()),
            PCSTR(b"vs_5_0\0".as_ptr()),
            0,
            0,
            &mut vs_blob,
            Some(std::ptr::addr_of_mut!(errors)),
        )?;
        let vs_blob = vs_blob.ok_or("dummy vs compile failed")?;
        let vs_bytes = unsafe {
            std::slice::from_raw_parts(
                vs_blob.GetBufferPointer() as *const u8,
                vs_blob.GetBufferSize(),
            )
        };
        device.CreateVertexShader(
            vs_bytes,
            None::<&ID3D11ClassLinkage>,
            Some(std::ptr::addr_of_mut!(vs)),
        )?;
        (vs.ok_or("dummy vs")?, ps.ok_or("dummy ps")?)
    };

    // No backface culling: the fullscreen triangle's winding must not cull it away.
    let mut rasterizer: Option<ID3D11RasterizerState> = None;
    let rs_desc = D3D11_RASTERIZER_DESC {
        FillMode: D3D11_FILL_SOLID,
        CullMode: D3D11_CULL_NONE,
        FrontCounterClockwise: false.into(),
        DepthBias: 0,
        DepthBiasClamp: 0.0,
        SlopeScaledDepthBias: 0.0,
        DepthClipEnable: false.into(),
        ScissorEnable: false.into(),
        MultisampleEnable: false.into(),
        AntialiasedLineEnable: false.into(),
    };
    device.CreateRasterizerState(&rs_desc, Some(&mut rasterizer))?;
    if let Some(rs) = &rasterizer {
        context.RSSetState(Some(rs));
    }
    // Runtime iteration count uniform (a compile-time constant loop was optimized away).
    let mut param_buffer: Option<ID3D11Buffer> = None;
    let mut storage_uav: Option<ID3D11UnorderedAccessView> = None;
    if gpu_mode {
        let cb_desc = D3D11_BUFFER_DESC {
            ByteWidth: 16,
            Usage: D3D11_USAGE_DYNAMIC,
            BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
            CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
            MiscFlags: 0,
            StructureByteStride: 0,
        };
        let initial = [520i32, 0, 0, 0];
        let subresource = D3D11_SUBRESOURCE_DATA {
            pSysMem: initial.as_ptr() as *const core::ffi::c_void,
            SysMemPitch: 16,
            SysMemSlicePitch: 16,
        };
        device.CreateBuffer(&cb_desc, Some(&subresource), Some(&mut param_buffer))?;
        context.PSSetConstantBuffers(0, Some(&[param_buffer.clone()]));
        // Random-access texture for the dependent-load loop (deterministic seed).
        let mut pixels = vec![0u8; 1024 * 1024 * 4];
        let mut state = 0x1234_5678u32;
        for byte in pixels.iter_mut() {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            *byte = (state >> 24) as u8;
        }
        let tex_desc = D3D11_TEXTURE2D_DESC {
            Width: 1024,
            Height: 1024,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_R32_UINT,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_UNORDERED_ACCESS.0 as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let mut storage_texture: Option<ID3D11Texture2D> = None;
        device.CreateTexture2D(&tex_desc, None, Some(&mut storage_texture))?;
        let storage_texture = storage_texture.ok_or("storage texture creation failed")?;
        let mut uav: Option<ID3D11UnorderedAccessView> = None;
        device.CreateUnorderedAccessView(&storage_texture, None, Some(&mut uav))?;
        storage_uav = uav;
        let _ = pixels;
    }
    // Pixel-shader UAVs bind through the combined OM call (D3D11 has no PSSetUAVs).
    if let Some(uav) = &storage_uav {
        let uav_array = [Some(uav.clone())];
        context.OMSetRenderTargetsAndUnorderedAccessViews(
            Some(&[Some(rtv.clone())]),
            None,
            0,
            1,
            Some(uav_array.as_ptr()),
            None,
        );
    } else {
        context.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
    }
    let viewport = D3D11_VIEWPORT {
        TopLeftX: 0.0,
        TopLeftY: 0.0,
        Width: width as f32,
        Height: height as f32,
        MinDepth: 0.0,
        MaxDepth: 1.0,
    };
    context.RSSetViewports(Some(&[viewport]));

    // ---- CPU-mode workers (fixed iteration counts, frame-synchronized) ----
    let logical_cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let worker_count = if gpu_mode {
        0
    } else {
        logical_cores.saturating_sub(1).max(1)
    };
    let iterations_each = if gpu_mode {
        0
    } else {
        // ~6 ms of work PER THREAD per frame: every core stays busy for the whole frame,
        // so a recorder genuinely contends for CPU. (Dividing by thread count instead
        // made the scene DWM-paced at ~164 Hz with idle cores — measured in Step 6
        // Phase B run 1 and corrected before the recorded runs.)
        calibrate_iterations(6.0)
    };
    println!(
        "scene: mode={mode} exclusive={exclusive} tearing={tearing_allowed} workers={worker_count} iters_each={iterations_each} size={width}x{height}"
    );
    let frame_goal = std::sync::Arc::new(AtomicU64::new(0));
    let mut workers = Vec::new();
    for worker_id in 0..worker_count {
        let goal = std::sync::Arc::clone(&frame_goal);
        workers.push(
            std::thread::Builder::new()
                .name(format!("scene-worker-{worker_id}"))
                .spawn(move || {
                    let mut seen = 0u64;
                    loop {
                        let target = goal.load(Ordering::SeqCst);
                        if target == u64::MAX {
                            break;
                        }
                        if target != seen {
                            seen = target;
                            hash_work(iterations_each, 0x1000 + seen * 31 + worker_id as u64);
                        } else {
                            std::hint::spin_loop();
                        }
                    }
                })
                .expect("spawn scene worker"),
        );
    }

    // ---- main loop ----
    let started = Instant::now();
    let deadline_secs = seconds;
    let mut frames = 0u64;
    let mut msg = MSG::default();
    loop {
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            if msg.message == WM_QUIT {
                break;
            }
            let _ = TranslateMessage(&msg);
            let _ = DispatchMessageW(&msg);
        }
        if started.elapsed().as_secs_f64() >= deadline_secs {
            break;
        }
        if !gpu_mode {
            frame_goal.store(frames + 1, Ordering::SeqCst);
            hash_work(iterations_each, 0xABC0 + frames * 31);
        } else {
            context.VSSetShader(Some(&vertex_shader), None);
            context.PSSetShader(Some(&pixel_shader), None);
            context.IASetInputLayout(None);
            context.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.Draw(3, 0);
        }
        if !gpu_mode {
            context.ClearRenderTargetView(&rtv, &[0.08, 0.08, 0.16, 1.0]);
        }
        swapchain.Present(0, DXGI_PRESENT(0)).ok()?;
        frames += 1;
        if exclusive && frames == 120 {
            // Retry once the window has been presenting for a while (the mode switch is
            // refused immediately after creation on this machine — measured).
            match swapchain.SetFullscreenState(true, None) {
                Ok(()) => println!("scene: exclusive fullscreen active (retry)"),
                Err(error) => println!(
                    "scene: exclusive fullscreen unavailable ({error}); borderless continues"
                ),
            }
        }
    }
    frame_goal.store(u64::MAX, Ordering::SeqCst);
    for worker in workers {
        let _ = worker.join();
    }
    let elapsed = started.elapsed().as_secs_f64();
    println!(
        "scene: done mode={mode} frames={frames} elapsed={elapsed:.2}s fps={:.2}",
        frames as f64 / elapsed.max(0.001)
    );
    let _ = RECT::default();
    Ok(())
}
