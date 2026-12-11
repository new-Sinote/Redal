//! Step 1/2 feasibility probes. Throwaway-friendly by design: every command answers one question.
//!
//!   probe encoders            Probe A1 - list Media Foundation hardware video encoders
//!   probe encode [file]       Probe A2 - encode synthetic 1080p60 frames to raw H.264
//!   probe mux [file]          Probe C  - same packets through muxide into MP4
//!   probe capture [secs] [t]  Probe B  - WGC frame pacing of a window or --monitor
//!   probe zero-copy [secs]    Step 2   - capture -> GPU NV12 -> MFT, no CPU frame copy

mod capture;
mod encoder;
mod gpu;
mod mf;

use std::error::Error;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_DECODER, D3D11_BIND_RENDER_TARGET, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
    ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_NV12, DXGI_SAMPLE_DESC};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::core::PWSTR;

const WIDTH: u32 = 1920;
const HEIGHT: u32 = 1080;
const FPS: u32 = 60;
const FRAMES: u32 = 180;
const BITRATE: u32 = 12_000_000;
/// Two seconds between keyframes, in encoded frames. The cadence is fixed, so this is also
/// the worst-case lead-in a saved clip needs before its start point.
const GOP_FRAMES: u32 = FPS * 2;
/// 1080p60, two-second GOP: the shape every Step 2 measurement uses.
const SETTINGS: encoder::Settings = encoder::Settings {
    width: WIDTH,
    height: HEIGHT,
    fps: FPS,
    bitrate: BITRATE,
    gop_frames: GOP_FRAMES,
};

fn main() {
    let mut args = std::env::args().skip(1);
    let command = args.next().unwrap_or_else(|| "help".to_string());

    let result = match command.as_str() {
        "encoders" => enumerate_encoders(),
        "encode" => encode(&default_path(&mut args, "probe-out.h264")),
        "mux" => mux(&default_path(&mut args, "probe-out.mp4")),
        "capture" => capture(
            args.next()
                .and_then(|value| value.parse().ok())
                .unwrap_or(3.0),
            args.next(),
        ),
        "zero-copy" => zero_copy(
            args.next()
                .and_then(|value| value.parse().ok())
                .unwrap_or(5.0),
            args.next(),
        ),
        "d3d-input" => d3d_input(),
        "help" | "--help" | "-h" => {
            usage();
            Ok(())
        }
        other => {
            eprintln!("unknown command: {other}");
            usage();
            std::process::exit(2);
        }
    };

    if let Err(error) = result {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn default_path(args: &mut impl Iterator<Item = String>, fallback: &str) -> PathBuf {
    args.next()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(fallback))
}

fn usage() {
    println!("usage: probe <command> [file]");
    println!("  encoders        list Media Foundation hardware video encoder MFTs");
    println!("  encode [file]   encode 3 s of synthetic 1080p60 NV12 to raw H.264 (Annex-B)");
    println!("  mux [file]      encode the same frames and mux them into MP4");
    println!("  capture [secs] [title]  WGC-capture a window (default: foreground, 3 s)");
    println!("                  [--monitor]  capture the primary monitor instead");
    println!("  zero-copy [secs] [title]  capture -> GPU NV12 -> hardware MFT, no CPU copy");
    println!("                  [--monitor]  default target is the primary monitor");
    println!("  d3d-input       which D3D11 surface flags the hardware MFT accepts");
}

/// Probe A2: raw hardware encode, no container.
fn encode(path: &Path) -> Result<(), Box<dyn Error>> {
    let mut file = File::create(path)?;
    let stats = mf::encode_h264(WIDTH, HEIGHT, FPS, FRAMES, |packet| {
        file.write_all(packet.data)?;
        Ok(())
    })?;
    file.flush()?;

    print_stats(&stats);
    println!("file      : {}", path.display());
    Ok(())
}

/// Probe C: the same hardware packets, muxed into MP4 by muxide.
fn mux(path: &Path) -> Result<(), Box<dyn Error>> {
    let file = File::create(path)?;
    let mut muxer = muxide::api::MuxerBuilder::new(file)
        .video(muxide::api::VideoCodec::H264, WIDTH, HEIGHT, FPS as f64)
        .build()?;

    let mut written = 0u32;
    let stats = mf::encode_h264(WIDTH, HEIGHT, FPS, FRAMES, |packet| {
        let pts_seconds = packet.pts_100ns as f64 / 10_000_000.0;
        muxer.write_video(pts_seconds, packet.data, packet.keyframe)?;
        written += 1;
        Ok(())
    })?;
    muxer.finish()?;

    print_stats(&stats);
    println!("muxed     : {written} frames");
    println!("file      : {}", path.display());
    Ok(())
}

/// Step 2: the gate question. Capture on the encoder's own device, convert BGRA→NV12 with the
/// video processor, and hand the NV12 texture to the MFT through the DXGI device manager.
/// If the MFT will not take the texture, this reports that and stops — no CPU fallback.
fn zero_copy(seconds: f64, target: Option<String>) -> Result<(), Box<dyn Error>> {
    capture::with_apartment(|| {
        // Required: without it the device manager cannot hand the device to the MFT, and
        // ProcessInput fails with MF_E_UNSUPPORTED_D3D_TYPE.
        unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL)? };
        let gpu = gpu::GpuContext::new()?;
        let source =
            capture::WgcSource::start(&gpu.device, target.as_deref().or(Some("--monitor")))?;
        let converter = gpu::Nv12Converter::new(
            &gpu,
            source.width.max(1) as u32,
            source.height.max(1) as u32,
            WIDTH,
            HEIGHT,
            FPS,
            4,
        )?;
        converter.assert_nv12()?;
        let mut encoder =
            encoder::GpuEncoder::new(&gpu, &SETTINGS, &MFVideoFormat_NV12, encoder::Codec::H264)?;

        println!(
            "capture   : {} ({}x{})",
            source.label, source.width, source.height
        );
        println!("encoder   : {}", encoder.name);
        println!(
            "d3d11 mft : aware+manager={}  input accepted={}",
            encoder.d3d11_aware, encoder.gpu_input
        );
        println!("nv12 slots: {}", converter.slots());
        if !encoder.gpu_input {
            return Err(
                "MFT rejected the D3D11 input type: zero-copy is not available on this path".into(),
            );
        }

        let mut packets = 0u64;
        let mut keyframes = 0u64;
        let mut bytes = 0u64;
        let mut since_key = 0u64;
        let mut max_gop = 0u64;
        let mut first_pts = i64::MIN;
        let mut last_pts = 0i64;
        // The clip itself: the same zero-copy packets, muxed in-process.
        let clip_path = Path::new("target/probe-zero.mp4");
        let mut muxer = muxide::api::MuxerBuilder::new(File::create(clip_path)?)
            .video(muxide::api::VideoCodec::H264, WIDTH, HEIGHT, FPS as f64)
            .build()?;
        let mut mux_error: Option<String> = None;
        let mut sink = |packet: encoder::EncodedPacket| {
            if first_pts == i64::MIN {
                first_pts = packet.pts_100ns;
            }
            last_pts = packet.pts_100ns;
            bytes += packet.data.len() as u64;
            since_key += 1;
            if packet.keyframe {
                keyframes += 1;
                max_gop = max_gop.max(since_key);
                since_key = 0;
            }
            packets += 1;
            if mux_error.is_none() {
                let pts_seconds = packet.pts_100ns as f64 / 10_000_000.0;
                if let Err(error) = muxer.write_video(pts_seconds, &packet.data, packet.keyframe) {
                    mux_error = Some(error.to_string());
                }
            }
        };

        let frame_duration = 10_000_000 / FPS as i64;
        // 1e9 ns per second / fps. A 60 Hz tick is 16_666_666 ns.
        let tick = Duration::from_nanos(1_000_000_000 / FPS as u64);
        let started = Instant::now();
        let mut next_tick = Instant::now();
        let mut pts = 0i64;
        let mut slot = 0usize;
        let mut last_slot = None;
        let mut captured = 0u64;
        let mut duplicates = 0u64;
        let mut skipped = 0u64;
        let mut sent = 0u64;
        // Where the wall clock actually goes, in ms.
        let mut t_pump = 0.0f64;
        let mut t_pull = 0.0f64;
        let mut t_convert = 0.0f64;
        let mut t_submit = 0.0f64;
        let mut t_iter = 0u64;
        let mut t_iter_total = 0.0f64;

        while started.elapsed().as_secs_f64() < seconds {
            let probe_iter = Instant::now();
            let probe_t = Instant::now();
            let _ = encoder.pump(&mut sink)?;
            t_pump += probe_t.elapsed().as_secs_f64() * 1000.0;
            let now = Instant::now();
            if now >= next_tick {
                if encoder.wants_input() {
                    let probe_t = Instant::now();
                    let next_frame = source.try_next()?;
                    t_pull += probe_t.elapsed().as_secs_f64() * 1000.0;
                    match next_frame {
                        Some((texture, _compositor_time)) => {
                            captured += 1;
                            slot = (slot + 1) % converter.slots();
                            let probe_t = Instant::now();
                            converter
                                .convert(&texture, slot)
                                .map_err(|error| format!("video-processor blit: {error}"))?;
                            t_convert += probe_t.elapsed().as_secs_f64() * 1000.0;
                            let probe_t = Instant::now();
                            encoder
                                .submit(converter.output(slot), pts)
                                .map_err(|error| format!("MFT ProcessInput: {error}"))?;
                            t_submit += probe_t.elapsed().as_secs_f64() * 1000.0;
                            last_slot = Some(slot);
                            sent += 1;
                        }
                        None => match last_slot {
                            // Static scene: re-submit the last NV12 texture so the stream keeps
                            // a fixed cadence and the GOP stays bounded in wall-clock time.
                            Some(previous) => {
                                let probe_t = Instant::now();
                                encoder.submit(converter.output(previous), pts)?;
                                t_submit += probe_t.elapsed().as_secs_f64() * 1000.0;
                                duplicates += 1;
                                sent += 1;
                            }
                            None => skipped += 1,
                        },
                    }
                } else {
                    skipped += 1;
                }
                // PTS always advances with wall-clock time, even when a frame is dropped.
                pts += frame_duration;
                next_tick += tick;
                if next_tick <= now {
                    next_tick = now + tick;
                }
            } else {
                // Leave the pool alone: draining here discards frames the next tick wanted.
                // Holding nothing means the pool replaces its own latest frame.
                std::thread::sleep(Duration::from_millis(1));
                t_iter += 1;
            }
            t_iter_total += probe_iter.elapsed().as_secs_f64() * 1000.0;
        }

        encoder.drain(&mut sink)?;
        source.close()?;
        muxer.finish()?;
        if let Some(error) = mux_error {
            return Err(format!("muxide rejected a packet: {error}").into());
        }

        let elapsed = started.elapsed().as_secs_f64();
        println!("captured  : {captured} WGC frames in {elapsed:.2} s");
        println!("submitted : {sent} (duplicate {duplicates}, dropped tick {skipped})");
        println!("packets   : {packets}  keyframes {keyframes}  max GOP {max_gop} frames");
        if packets > 1 {
            println!(
                "pts span  : {:.3} s (encoder timestamps)",
                (last_pts - first_pts) as f64 / 10_000_000.0
            );
        }
        println!(
            "bytes out : {} ({:.2} Mbit/s)",
            bytes,
            bytes as f64 * 8.0 / elapsed / 1_000_000.0
        );
        println!(
            "verify    : input buffer wraps our NV12 texture = {}",
            encoder.input_is_our_texture
        );
        println!(
            "time ms   : pump {t_pump:.0}  pull {t_pull:.0}  convert {t_convert:.0}  submit {t_submit:.0}  (total {:.0})  iters {t_iter}  body {t_iter_total:.0}",
            t_pump + t_pull + t_convert + t_submit
        );
        if packets == 0 {
            return Err("no encoded packets: the GPU path produced nothing".into());
        }
        Ok(())
    })
}

/// Which input surface will the hardware H.264 MFT accept on a D3D11 device?
/// A real decoder pool hands the encoder NV12 surfaces with `D3D11_BIND_DECODER`, which is not
/// what a video-processor output can carry — so both shapes are measured here.
fn d3d_input() -> Result<(), Box<dyn Error>> {
    capture::with_apartment(|| {
        let gpu = gpu::GpuContext::new()?;
        let source = capture::WgcSource::start(&gpu.device, Some("--monitor"))?;
        let (width, height) = (source.width.max(1) as u32, source.height.max(1) as u32);
        let mut frame = None;
        let deadline = Instant::now() + Duration::from_secs(5);
        while frame.is_none() && Instant::now() < deadline {
            frame = source.try_next()?;
            if frame.is_none() {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        let (capture_texture, _) = frame.ok_or("no captured frame within 5 s")?;
        source.close()?;
        println!("capture   : {width}x{height} BGRA, on the encoder's own device");

        let converter = gpu::Nv12Converter::new(&gpu, width, height, WIDTH, HEIGHT, FPS, 1)?;
        converter.convert(&capture_texture, 0)?;
        // Same NV12 surface, one encoder per codec: is this refusal H.264-specific or global?
        for codec in encoder::Codec::ALL {
            try_surface(
                &gpu,
                &format!("nv12/vproc {codec:?}"),
                converter.output(0),
                &MFVideoFormat_NV12,
                codec,
            );
        }
        try_surface(
            &gpu,
            "argb32/wgc H264",
            &capture_texture,
            &MFVideoFormat_ARGB32,
            encoder::Codec::H264,
        );

        for (label, bind) in [
            (
                "nv12/raw rt|dec",
                (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_DECODER.0) as u32,
            ),
            ("nv12/raw dec", D3D11_BIND_DECODER.0 as u32),
        ] {
            match raw_nv12(&gpu, WIDTH, HEIGHT, bind) {
                Ok(texture) => try_surface(
                    &gpu,
                    label,
                    &texture,
                    &MFVideoFormat_NV12,
                    encoder::Codec::H264,
                ),
                // A decoder-shaped surface may not even be creatable here; that is a result too.
                Err(error) => println!("{label:18} : create failed: {error}"),
            }
        }
        Ok(())
    })
}

/// One encoder per case, one real surface: does `ProcessInput` take it?
fn try_surface(
    gpu: &gpu::GpuContext,
    label: &str,
    texture: &ID3D11Texture2D,
    subtype: &windows::core::GUID,
    codec: encoder::Codec,
) {
    let (width, height) = unsafe {
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        texture.GetDesc(&mut desc);
        (desc.Width, desc.Height)
    };
    let attempt = (|| -> Result<(), Box<dyn Error>> {
        let mut encoder = encoder::GpuEncoder::new(
            gpu,
            &encoder::Settings {
                width,
                height,
                ..SETTINGS
            },
            subtype,
            codec,
        )?;
        encoder.submit(texture, 0)?;
        Ok(())
    })();
    match attempt {
        Ok(()) => println!("{label:20} : ACCEPTED"),
        Err(error) => println!("{label:20} : {error}"),
    }
}

fn raw_nv12(
    gpu: &gpu::GpuContext,
    width: u32,
    height: u32,
    bind: u32,
) -> Result<ID3D11Texture2D, Box<dyn Error>> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_NV12,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: bind,
        CPUAccessFlags: 0,
        MiscFlags: 0,
    };
    unsafe {
        let mut texture = None;
        gpu.device
            .CreateTexture2D(&desc, None, Some(&mut texture))?;
        Ok(texture.ok_or("raw NV12 texture was not created")?)
    }
}

/// Probe B: WGC capture of the current foreground window.
fn capture(seconds: f64, filter: Option<String>) -> Result<(), Box<dyn Error>> {
    let stats = capture::capture(seconds, filter.as_deref())?;
    println!("window    : {}", stats.window);
    println!("item size : {}x{}", stats.width, stats.height);
    println!("frames    : {}", stats.frames);
    println!("span      : {:.3} s", stats.span_seconds);
    if stats.frames > 1 {
        let fps = (stats.frames - 1) as f64 / stats.span_seconds.max(f64::EPSILON);
        println!("effective : {fps:.1} fps");
        println!(
            "gap ms    : min {:.1}  mean {:.1}  max {:.1}",
            stats.min_gap_ms, stats.mean_gap_ms, stats.max_gap_ms
        );
    }
    println!("non-black : {:.1}% of sampled pixels", stats.nonblack_pct);
    Ok(())
}

fn print_stats(stats: &mf::EncodeStats) {
    println!("encoder   : {}", stats.encoder);
    println!(
        "geometry  : {}x{} @ {} fps",
        stats.width, stats.height, stats.fps
    );
    println!("frames in : {}", stats.frames_in);
    println!("packets   : {}", stats.packets_out);
    println!(
        "bytes out : {} ({:.1} KiB)",
        stats.bytes_out,
        stats.bytes_out as f64 / 1024.0
    );
    println!("elapsed   : {} ms", stats.elapsed_ms);
}

/// Probe A1: is an NVIDIA H.264 hardware encoder actually exposed on this driver?
fn enumerate_encoders() -> Result<(), Box<dyn Error>> {
    unsafe {
        MFStartup(MF_VERSION, MFSTARTUP_FULL)?;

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

        println!("hardware video-encoder MFTs: {count}");

        if !activates.is_null() && count > 0 {
            let list = std::slice::from_raw_parts(activates, count as usize);
            for (index, activate) in list.iter().enumerate() {
                let Some(activate) = activate else { continue };

                let mut name = PWSTR::null();
                let mut length: u32 = 0;
                activate.GetAllocatedString(
                    &MFT_FRIENDLY_NAME_Attribute,
                    &mut name,
                    &mut length,
                )?;
                let name_text = name.to_string()?;
                CoTaskMemFree(Some(name.0 as *const _));

                let activation = activate.ActivateObject::<IMFTransform>();
                let state = match &activation {
                    Ok(_) => "ok".to_string(),
                    Err(error) => format!("failed: 0x{:08X}", error.code().0 as u32),
                };
                println!("  {}. {name_text}  -> activate {state}", index + 1);
            }
            CoTaskMemFree(Some(activates as *const _));
        }

        MFShutdown()?;
    }

    Ok(())
}
