//! Clip save: rebase timestamps, mux a ring snapshot with muxide, write, rename.
//!
//! Nothing here touches the encoder or the capture device, and nothing here holds the ring
//! lock. The caller passes an immutable [`Snapshot`], so a long save can never stall capture.
#![allow(unsafe_op_in_unsafe_fn)] // the GlobalMemoryStatusEx / GetLocalTime boundary

use std::error::Error;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

use crate::audio::{AudioPacket, CHANNELS, SAMPLE_RATE};
use crate::ring::Snapshot;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Clone, Debug)]
pub struct SaveConfig {
    pub folder: PathBuf,
    /// First part of the file name, so a user can tell their clips apart.
    pub prefix: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// A save is refused below this much free physical memory, so we never push the machine
    /// into paging while the ring (which is what the user actually wants) is still in RAM.
    pub min_free_mb: u64,
}

pub struct SavedClip {
    pub path: PathBuf,
    pub packets: usize,
    pub duration_s: f64,
    pub bytes: u64,
    pub first_is_keyframe: bool,
    /// Engine + file-write time inside the mux loop, and the metadata + rename after it, so a
    /// latency report can name stages instead of guessing.
    pub mux_ms: u64,
    pub rename_ms: u64,
    /// AAC packets written (0 when the audio ring was empty or audio was disabled).
    pub audio_packets: usize,
}

/// Free physical memory, or `None` if the query failed (then the save is allowed).
pub fn free_mb() -> Option<u64> {
    let mut status = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    match unsafe { GlobalMemoryStatusEx(&mut status) } {
        Ok(()) => Some(status.ullAvailPhys / (1024 * 1024)),
        Err(_) => None,
    }
}

/// Snapshot → MP4 in `config.folder`, with a fresh timestamped name.
/// `audio_shift_100ns` is the measured WGC pull-age: audio content times are shifted by it
/// onto the video tick clock (see `Shared::audio_shift_100ns` in app.rs).
pub fn save(
    snapshot: Snapshot,
    audio: &[AudioPacket],
    audio_shift_100ns: i64,
    config: &SaveConfig,
) -> Result<SavedClip> {
    fs::create_dir_all(&config.folder)?;
    let destination = unique_path(&config.folder, &config.prefix)?;
    write_clip(snapshot, audio, audio_shift_100ns, config, &destination)
}

/// Snapshot → MP4 at an explicit path (used by the `zero-copy` regression probe).
pub fn write_clip(
    snapshot: Snapshot,
    audio: &[AudioPacket],
    audio_shift_100ns: i64,
    config: &SaveConfig,
    destination: &Path,
) -> Result<SavedClip> {
    let start = snapshot
        .packets
        .iter()
        .position(|packet| packet.keyframe)
        .ok_or(
            "snapshot contains no keyframe: refusing to write a clip that does not start on one",
        )?;
    let packets = &snapshot.packets[start..];
    let base = packets[0].pts_100ns;
    let first_is_keyframe = packets[0].keyframe;
    let duration_s = ((packets[packets.len() - 1].pts_100ns
        + packets[packets.len() - 1].duration_100ns
        - base) as f64)
        / 10_000_000.0;
    if duration_s < 0.5 {
        return Err(format!("clip would be {duration_s:.3} s, below the 0.5 s minimum").into());
    }

    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    // Audio slice on the same clock: packets overlapping [base, end], rebased like video.
    // A packet straddling `base` starts at 0 (muxide rejects negative and decreasing pts);
    // at most one AAC frame (21 ms) of shift, measured in the Step 4 gate run.
    let clip_end = packets[packets.len() - 1].pts_100ns + packets[packets.len() - 1].duration_100ns;
    let mut audio_slice: Vec<(f64, &[u8])> = Vec::new();
    for packet in audio {
        let effective_pts = packet.pts_100ns + audio_shift_100ns;
        if effective_pts + packet.duration_100ns <= base || effective_pts >= clip_end {
            continue;
        }
        let seconds = ((effective_pts - base).max(0) as f64) / 10_000_000.0;
        if let Some((last_seconds, _)) = audio_slice.last() {
            if seconds < *last_seconds {
                continue;
            }
        }
        audio_slice.push((seconds, packet.data.as_slice()));
    }
    let audio_packets = audio_slice.len();

    // Write beside the destination, then rename: a half-written clip never carries a real name.
    let temp = destination.with_extension("tmp");
    let mux_started = std::time::Instant::now();
    {
        let file = File::create(&temp)?;
        let mut builder = muxide::api::MuxerBuilder::new(file).video(
            muxide::api::VideoCodec::H264,
            config.width,
            config.height,
            config.fps as f64,
        );
        if audio_packets > 0 {
            builder = builder.audio(
                muxide::api::AudioCodec::Aac(muxide::api::AacProfile::Lc),
                SAMPLE_RATE,
                CHANNELS,
            );
        }
        let mut muxer = builder.build()?;
        let mut audio_iter = audio_slice.into_iter().peekable();
        for (index, packet) in packets.iter().enumerate() {
            // Rebase to zero: the clip starts at 0, whatever the encoder clock said.
            let seconds = (packet.pts_100ns - base) as f64 / 10_000_000.0;
            if index > 0 {
                // Interleave: audio due by now goes out before this video frame. The first
                // video frame is written before any audio (muxide requires that order).
                while let Some(&(audio_seconds, data)) = audio_iter.peek() {
                    if audio_seconds > seconds {
                        break;
                    }
                    muxer.write_audio(audio_seconds, data)?;
                    audio_iter.next();
                }
            }
            muxer.write_video(seconds, packet.data.as_slice(), packet.keyframe)?;
        }
        for (audio_seconds, data) in audio_iter {
            muxer.write_audio(audio_seconds, data)?;
        }
        muxer.finish()?;
    }
    let mux_ms = mux_started.elapsed().as_millis() as u64;
    let rename_started = std::time::Instant::now();
    let bytes = fs::metadata(&temp)?.len();
    // rename() is MoveFileEx(MOVEFILE_REPLACE_EXISTING) on Windows: atomic on one volume.
    fs::rename(&temp, destination)?;
    let rename_ms = rename_started.elapsed().as_millis() as u64;

    Ok(SavedClip {
        path: destination.to_path_buf(),
        packets: packets.len(),
        duration_s,
        bytes,
        first_is_keyframe,
        mux_ms,
        rename_ms,
        audio_packets,
    })
}

fn unique_path(folder: &Path, prefix: &str) -> Result<PathBuf> {
    let stamp = timestamp();
    for attempt in 0..1000 {
        let name = if attempt == 0 {
            format!("{prefix}-{stamp}.mp4")
        } else {
            format!("{prefix}-{stamp}-{attempt}.mp4")
        };
        let path = folder.join(name);
        if !path.exists() {
            return Ok(path);
        }
    }
    Err("could not find a free clip name".into())
}

/// `20261211-163005-123`, local time, so a user can find the clip they just made.
fn timestamp() -> String {
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}-{:03}",
        now.wYear, now.wMonth, now.wDay, now.wHour, now.wMinute, now.wSecond, now.wMilliseconds
    )
}
