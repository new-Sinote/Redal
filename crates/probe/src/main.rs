//! Step 1 feasibility probes. Throwaway-friendly by design: every command answers one question.
//!
//!   probe encoders            Probe A1 - list Media Foundation hardware video encoders
//!   probe encode [file]       Probe A2 - encode synthetic 1080p60 frames to raw H.264
//!   probe mux [file]          Probe C  - same packets through muxide into MP4

mod capture;
mod mf;

use std::error::Error;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::core::PWSTR;

const WIDTH: u32 = 1920;
const HEIGHT: u32 = 1080;
const FPS: u32 = 60;
const FRAMES: u32 = 180;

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
