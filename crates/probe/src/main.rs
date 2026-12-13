//! Redal media probes and the single-process recorder.
//!
//!   probe encoders            Probe A1 - list Media Foundation hardware video encoders
//!   probe encode [file]       Probe A2 - encode synthetic 1080p60 frames to raw H.264
//!   probe mux [file]          Probe C  - same packets through muxide into MP4
//!   probe capture [secs] [t]  Probe B  - WGC frame pacing of a window or --monitor
//!   probe d3d-input           Probe D  - which D3D11 surface flags the hardware MFT accepts
//!   probe record              Step 3   - the recorder: ring buffer, hotkey, tray, save
//!   probe save                tell a running recorder to save a clip, wait for the file
//!   probe zero-copy [secs]    Step 2 gate regression: record N s, save one clip, no CPU copy

mod app;
mod audio;
mod capture;
mod detect;
mod encoder;
mod gpu;
mod ring;
mod save;

use std::error::Error;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

// Clip modules moved to the redal-clips crate; these names keep the
// `library::` / `trim::` / `mf::` call sites unchanged.
use redal_clips::{library, mf, trim};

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
/// One second between keyframes, in encoded frames. The cadence is fixed, so this is also the
/// worst-case lead-in a saved clip needs, and the width of the ring's length window.
const GOP_FRAMES: u32 = FPS;
/// 1080p60, 1 s GOP, 12 Mbit/s: the accepted Step 2 shape. Every preset is a setting struct.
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
    let rest: Vec<String> = args.collect();

    let result = match command.as_str() {
        "encoders" => enumerate_encoders(),
        "encode" => encode(&default_path(
            &mut rest.clone().into_iter(),
            "probe-out.h264",
        )),
        "mux" => mux(&default_path(
            &mut rest.clone().into_iter(),
            "probe-out.mp4",
        )),
        "capture" => capture(
            rest.first()
                .and_then(|value| value.parse().ok())
                .unwrap_or(3.0),
            rest.get(1).cloned(),
        ),
        "d3d-input" => d3d_input(),
        "record" => parse_record(&rest).and_then(|options| app::run(&SETTINGS, options)),
        "zero-copy" => zero_copy(&rest),
        "save" => app::request_save_externally(),
        "audio-tone" => audio_tone(),
        "dxgi-test" => dxgi_test(),
        "proc-test" => proc_test(&rest),
        "startup" => app::startup_command(rest.first().map(String::as_str)),
        "library" => library_command(&rest),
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
    println!("usage: probe <command> [options]");
    println!("  encoders        list Media Foundation hardware video encoder MFTs");
    println!("  encode [file]   encode 3 s of synthetic 1080p60 NV12 to raw H.264 (Annex-B)");
    println!("  mux [file]      encode the same frames and mux them into MP4");
    println!("  capture [secs] [title]  WGC-capture a window (default: foreground, 3 s)");
    println!("                  [--monitor]  capture the primary monitor instead");
    println!("  d3d-input       which D3D11 surface flags the hardware MFT accepts");
    println!("  record          run the recorder: capture -> NV12 -> MFT -> ring buffer");
    println!("                  [--monitor] (default) or [--window <title fragment>]");
    println!("                  [--seconds N]  stop after N seconds (default: until Quit)");
    println!("                  [--clip-seconds N]  clip buffer length (default 30)");
    println!("                  [--folder PATH]  where clips are written");
    println!("                  [--prefix NAME]  clip file name prefix (default Redal)");
    println!("                  [--min-free-mb N]  refuse a save below N MiB free (default 512)");
    println!("  save            ask the running recorder for a clip and wait for the file");
    println!("  startup [on|off]  read or set start-with-Windows (HKCU Run key)");
    println!("  library [list]    list clips in the clips folder (newest first)");
    println!("                  [--folder PATH] (default ~/Videos/Redal) [--json]");
    println!("  library rename <old.mp4> <new-name> [--folder PATH]");
    println!("  library delete <file.mp4> [--yes] [--folder PATH]  (refuses without --yes)");
    println!(
        "  library trim <file.mp4> <start_s> <end_s> [--folder PATH]  lossless, keyframe-snapped"
    );
    println!("  library export <file.mp4> <start_s> <end_s> [--folder PATH]  re-encode to <=10 MB");
    println!("  zero-copy [secs]  Step 2 regression: record, then save target/probe-zero.mp4");
}

/// Step 7 library CLI: the same operations the future UI will drive.
/// `library [list] [--folder PATH] [--json]`, `library rename <old> <new>`,
/// `library delete <file> --yes`. Unknown flags are errors, like `record`.
fn library_command(args: &[String]) -> Result<(), Box<dyn Error>> {
    let mut folder: Option<PathBuf> = None;
    let mut json = false;
    let mut yes = false;
    let mut positional: Vec<String> = Vec::new();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--folder" => {
                folder = Some(PathBuf::from(
                    args.get(index + 1).ok_or("--folder needs a value")?,
                ));
                index += 2;
            }
            "--json" => {
                json = true;
                index += 1;
            }
            "--yes" => {
                yes = true;
                index += 1;
            }
            other if other.starts_with("--") => {
                return Err(format!("unknown library flag: {other}").into());
            }
            other => {
                positional.push(other.to_string());
                index += 1;
            }
        }
    }
    let folder = folder.unwrap_or_else(default_clips_folder);

    match positional.first().map(String::as_str).unwrap_or("list") {
        "list" => {
            let clips = library::scan(&folder)?;
            if json {
                println!("[");
                for (i, clip) in clips.iter().enumerate() {
                    let comma = if i + 1 < clips.len() { "," } else { "" };
                    println!(
                        "  {{\"name\":\"{}\",\"path\":\"{}\",\"bytes\":{},\"modified_unix\":{},\"duration_s\":{}}}{}",
                        json_escape(&clip.name),
                        json_escape(&clip.path.to_string_lossy()),
                        clip.bytes,
                        clip.modified_unix.map_or("null".into(), |v| v.to_string()),
                        clip.duration_s.map_or("null".into(), |v| format!("{v:.3}")),
                        comma
                    );
                }
                println!("]");
            } else {
                for clip in &clips {
                    let dur = clip
                        .duration_s
                        .map_or_else(|| "?".to_string(), |d| format!("{d:.1}s"));
                    println!(
                        "{}\t{}\t{:.1} MiB",
                        clip.name,
                        dur,
                        clip.bytes as f64 / (1024.0 * 1024.0)
                    );
                }
                println!("{} clip(s) in {}", clips.len(), folder.display());
            }
            Ok(())
        }
        "rename" => {
            let (old, new) = (
                positional
                    .get(1)
                    .ok_or("rename needs <old.mp4> <new-name>")?,
                positional
                    .get(2)
                    .ok_or("rename needs <old.mp4> <new-name>")?,
            );
            let to = library::rename(&folder, old, new)?;
            println!("renamed -> {}", to.display());
            Ok(())
        }
        "delete" => {
            let name = positional.get(1).ok_or("delete needs <file.mp4>")?;
            if !yes {
                return Err(format!("refusing to delete {name} without --yes").into());
            }
            let gone = library::delete(&folder, name)?;
            println!("deleted {}", gone.display());
            Ok(())
        }
        "trim" => {
            let (name, start, end) = (
                positional
                    .get(1)
                    .ok_or("trim needs <file.mp4> <start_s> <end_s>")?,
                positional
                    .get(2)
                    .ok_or("trim needs <file.mp4> <start_s> <end_s>")?
                    .parse::<f64>()?,
                positional
                    .get(3)
                    .ok_or("trim needs <file.mp4> <start_s> <end_s>")?
                    .parse::<f64>()?,
            );
            let input = folder.join(name);
            let stem = name.strip_suffix(".mp4").unwrap_or(name);
            let output = folder.join(format!("{stem}-{start}-{end}s.mp4"));
            let info = trim::trim(&input, &output, start, end)?;
            println!(
                "trimmed {}..{}s ({} packets video, {} audio) -> {} ({:.1} MiB)",
                info.start_s,
                info.end_s,
                info.video_packets,
                info.audio_packets,
                output.display(),
                info.output_bytes as f64 / (1024.0 * 1024.0)
            );
            Ok(())
        }
        "export" => {
            let (name, start, end) = (
                positional
                    .get(1)
                    .ok_or("export needs <file.mp4> <start_s> <end_s>")?,
                positional
                    .get(2)
                    .ok_or("export needs <file.mp4> <start_s> <end_s>")?
                    .parse::<f64>()?,
                positional
                    .get(3)
                    .ok_or("export needs <file.mp4> <start_s> <end_s>")?
                    .parse::<f64>()?,
            );
            let input = folder.join(name);
            let stem = name.strip_suffix(".mp4").unwrap_or(name);
            let output = folder.join(format!("{stem}-{start}-{end}s-export.mp4"));
            let info = trim::export_under(&input, &output, start, end, 10_000_000)?;
            println!(
                "exported {:.1}s at {:.2} Mbit/s video -> {} ({:.1} MiB{})",
                info.duration_s,
                info.video_bitrate as f64 / 1_000_000.0,
                output.display(),
                info.output_bytes as f64 / (1024.0 * 1024.0),
                if info.over_target {
                    " [OVER 10 MB target]"
                } else {
                    ""
                }
            );
            Ok(())
        }
        other => Err(format!(
            "unknown library subcommand: {other} (list|rename|delete|trim|export)"
        )
        .into()),
    }
}

fn default_clips_folder() -> PathBuf {
    library::default_folder()
}

fn json_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Options for `probe record`. Any unknown flag is an error, never a silent default.
fn parse_record(args: &[String]) -> Result<app::Options, Box<dyn Error>> {
    let mut options = app::Options::default();
    let mut index = 0;
    while index < args.len() {
        let flag = args[index].as_str();
        let value = |offset: usize| -> Result<&String, Box<dyn Error>> {
            args.get(index + offset)
                .ok_or_else(|| format!("{flag} needs a value").into())
        };
        match flag {
            "--monitor" => {
                options.target = None;
                index += 1;
            }
            "--window" => {
                options.target = Some(value(1)?.clone());
                index += 2;
            }
            "--seconds" => {
                options.seconds = Some(value(1)?.parse()?);
                index += 2;
            }
            "--clip-seconds" => {
                options.clip_seconds = value(1)?.parse()?;
                index += 2;
            }
            "--folder" => {
                options.folder = PathBuf::from(value(1)?);
                index += 2;
            }
            "--prefix" => {
                options.prefix = value(1)?.clone();
                index += 2;
            }
            "--min-free-mb" => {
                options.min_free_mb = value(1)?.parse()?;
                index += 2;
            }
            "--no-audio" => {
                options.audio_enabled = false;
                index += 1;
            }
            "--no-system-audio" => {
                options.system_audio = false;
                index += 1;
            }
            "--no-mic" => {
                options.mic_audio = false;
                index += 1;
            }
            "--manual" => {
                options.detect_games = false;
                index += 1;
            }
            other => return Err(format!("unknown option: {other}").into()),
        }
    }
    Ok(options)
}

/// Step 2 gate regression: the same zero-copy path, now through the ring buffer and the save
/// path, so re-running it proves the shipping pipeline rather than a parallel probe loop.
fn zero_copy(args: &[String]) -> Result<(), Box<dyn Error>> {
    let options = app::Options {
        seconds: Some(
            args.first()
                .and_then(|value| value.parse().ok())
                .unwrap_or(10.0),
        ),
        target: args.get(1).cloned(),
        out: Some(PathBuf::from("target/probe-zero.mp4")),
        detect_games: false,
        ..app::Options::default()
    };
    app::run(&SETTINGS, options)
}

/// Offline AAC isolation probe: feed a synthetic 440 Hz sine straight into the AAC encoder
/// and write the ADTS stream out, so encoder/ADTS bugs separate from capture/mixer bugs.
fn audio_tone() -> Result<(), Box<dyn Error>> {
    use std::io::Write;
    unsafe {
        windows::Win32::Media::MediaFoundation::MFStartup(
            windows::Win32::Media::MediaFoundation::MF_VERSION,
            windows::Win32::Media::MediaFoundation::MFSTARTUP_FULL,
        )?;
    }
    let mut encoder = audio::AacEncoder::new()?;
    println!("encoder   : {}", encoder.name);
    let mut file = std::fs::File::create("target/audio-tone.aac")?;
    let mut packets = 0u64;
    let mut sink = |packet: audio::AudioPacket| {
        packets += 1;
        let _ = file.write_all(&packet.data);
    };
    let frames_total = 48_000 * 2;
    let mut phase = 0f32;
    let step = 2.0 * std::f32::consts::PI * 440.0 / 48_000.0;
    let mut fed = 0usize;
    while fed < frames_total {
        let block = 1024usize.min(frames_total - fed);
        let mut pcm = Vec::with_capacity(block * 2);
        for _ in 0..block {
            let value = phase.sin() * 0.5;
            pcm.push(value);
            pcm.push(value);
            phase += step;
        }
        let pts = (fed as i64) * 10_000_000 / 48_000;
        encoder.submit(&pcm, pts, &mut sink)?;
        fed += block;
    }
    encoder.drain(&mut sink)?;
    println!("packets   : {packets}");
    Ok(())
}

/// Standalone Desktop Duplication check: pull frames for ~2 s and report arrival/timestamps.
fn dxgi_test() -> Result<(), Box<dyn Error>> {
    capture::with_apartment(|| {
        let gpu = gpu::GpuContext::new()?;
        let source = capture::DxgiSource::start(&gpu.device)?;
        println!(
            "dxgi      : {} ({}x{})",
            capture::CaptureSource::label(&source),
            capture::CaptureSource::width(&source),
            capture::CaptureSource::height(&source)
        );
        let started = std::time::Instant::now();
        let mut frames = 0u32;
        let mut first_ts = None;
        let mut last_ts = 0i64;
        while started.elapsed() < std::time::Duration::from_secs(2) {
            if let Some((_texture, ts)) = capture::CaptureSource::try_next(&source)? {
                if first_ts.is_none() {
                    first_ts = Some(ts);
                }
                last_ts = ts;
                frames += 1;
            } else {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
        let span_ms = (last_ts - first_ts.unwrap_or(last_ts)) as f64 / 10_000.0;
        println!("frames    : {frames} in 2 s, timestamp span {span_ms:.1} ms");
        println!(
            "epoch     : last frame vs QPC delta {:.1} ms (first ts {first_ts:?})",
            (last_ts - audio::qpc_100ns()) as f64 / 10_000.0
        );
        Ok(())
    })
}

/// Per-process loopback isolation probe: `probe proc-test <pid> [seconds]`.
fn proc_test(args: &[String]) -> Result<(), Box<dyn Error>> {
    let pid: u32 = args
        .first()
        .and_then(|value| value.parse().ok())
        .ok_or("usage: proc-test <pid> [seconds]")?;
    let seconds: u64 = args
        .get(1)
        .and_then(|value| value.parse().ok())
        .unwrap_or(4);
    let packets = capture::with_apartment(|| Ok(audio::probe_process_loopback(pid, seconds)))?;
    println!("proc-test   : pid {pid} encoded {packets} AAC packets in {seconds} s");
    Ok(())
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
