//! Step 1 feasibility probes. Throwaway-friendly by design: every command answers one question.
//!
//!   probe encoders            Probe A1 - list Media Foundation hardware video encoders
//!
//! Later commands (A2 encode, B capture, C mux) are added as the probes land.

mod mf;

use std::error::Error;
use std::path::PathBuf;

use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::core::PWSTR;

fn main() {
    let mut args = std::env::args().skip(1);
    let command = args.next().unwrap_or_else(|| "help".to_string());

    let result = match command.as_str() {
        "encoders" => enumerate_encoders(),
        "encode" => {
            let path = args
                .next()
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("probe-out.h264"));
            encode(&path)
        }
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

fn usage() {
    println!("usage: probe <command>");
    println!("  encoders        list Media Foundation hardware video encoder MFTs");
    println!("  encode [file]   encode 3 s of synthetic 1080p60 NV12 to raw H.264");
}

fn encode(path: &std::path::Path) -> Result<(), Box<dyn Error>> {
    let stats = mf::encode_h264(path, 1920, 1080, 60, 180)?;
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
    println!("file      : {}", path.display());
    Ok(())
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
