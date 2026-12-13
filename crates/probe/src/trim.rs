//! Lossless keyframe trim: parse an MP4's sample tables, cut on keyframes,
//! and re-mux the original packets with muxide. No decoding, no generation
//! loss — the output packets are the input packets (AVCC lengths converted
//! back to Annex-B, with SPS/PPS re-inserted before keyframes).
//!
//! Start snaps *down* to the keyframe at or before the requested start
//! (cutting later than a keyframe would leave undecodable leading frames);
//! end snaps to the first frame at/after the requested end.

use std::error::Error;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Debug, Clone)]
pub struct TrimInfo {
    pub output_bytes: u64,
    pub start_s: f64,
    pub end_s: f64,
    pub video_packets: usize,
    pub audio_packets: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum TrackKind {
    Video,
    Audio,
    #[default]
    Other,
}

#[derive(Debug, Clone)]
struct Sample {
    offset: u64,
    size: u32,
    /// Presentation time (stts decode time + ctts offset).
    pts_s: f64,
    /// Decode time (stts cumulative only).
    dts_s: f64,
    dur_s: f64,
    keyframe: bool,
}

#[derive(Debug, Clone, Default)]
struct Track {
    kind: TrackKind,
    timescale: u32,
    width: u32,
    height: u32,
    sample_rate: u32,
    channels: u16,
    sps: Vec<Vec<u8>>,
    pps: Vec<Vec<u8>>,
    aac_profile: u8,
    /// Sample sizes in file order.
    sizes: Vec<u32>,
    /// Chunk file offsets in order.
    chunks: Vec<u64>,
    /// (first_chunk, samples_per_chunk) 1-based runs.
    stsc: Vec<(u32, u32)>,
    /// (count, delta) cumulative timeline in timescale units.
    stts: Vec<(u32, u32)>,
    /// (count, composition offset) presentation offsets; empty = pts == dts.
    ctts: Vec<(u32, i64)>,
    /// 1-based keyframe sample numbers; empty = all keyframes.
    stss: Vec<u32>,
    samples: Vec<Sample>,
}

/// Trim `input` into `output` (must not exist). Returns what actually landed
/// after keyframe snapping.
pub fn trim(input: &Path, output: &Path, start_s: f64, end_s: f64) -> Result<TrimInfo> {
    if output.exists() {
        return Err(format!("output already exists: {}", output.display()).into());
    }
    if !start_s.is_finite() || !end_s.is_finite() || start_s < 0.0 || end_s <= start_s {
        return Err(format!("invalid trim range {start_s}..{end_s}").into());
    }
    let mut file = File::open(input)?;
    let len = file.metadata()?.len();
    let mut tracks = Vec::new();
    find_tracks(&mut file, 0, len, &mut tracks)?;
    let video_idx = tracks
        .iter()
        .position(|t| t.kind == TrackKind::Video)
        .ok_or("no video track")?;
    build_samples(&mut tracks[video_idx])?;
    let video = tracks[video_idx].clone();

    // Snap start down to a keyframe, end up to a frame boundary.
    let start_sample = (0..video.samples.len())
        .rev()
        .find(|&i| {
            let s = &video.samples[i];
            s.keyframe && s.pts_s <= start_s + 1e-6
        })
        .ok_or("no keyframe at or before start")?;
    let start_pts = video.samples[start_sample].pts_s;
    let end_pts = video
        .samples
        .iter()
        .find(|s| s.pts_s >= end_s - 1e-6)
        .map_or_else(
            || video.samples.last().map_or(0.0, |s| s.pts_s + s.dur_s),
            |s| s.pts_s,
        );
    if end_pts <= start_pts {
        return Err("trim range is empty after keyframe snapping".into());
    }
    // Decode-order slice covering every frame whose *presentation* time is in
    // [start_pts, end_pts): B-frame reordering means the last in-window frame
    // by presentation can sit after out-of-window frames in decode order, so
    // extend to the maximum decode index in the window.
    let decode_end = video
        .samples
        .iter()
        .enumerate()
        .filter(|(_, s)| s.pts_s >= start_pts - 1e-9 && s.pts_s < end_pts - 1e-9)
        .map(|(i, _)| i + 1)
        .max()
        .unwrap_or(start_sample);
    let chosen: Vec<&Sample> = video.samples[start_sample..decode_end].iter().collect();
    if chosen.is_empty() {
        return Err("trim range is empty after keyframe snapping".into());
    }

    let audio_idx = tracks.iter().position(|t| t.kind == TrackKind::Audio);
    let mut audio = match audio_idx {
        Some(i) => {
            build_samples(&mut tracks[i])?;
            Some(tracks[i].clone())
        }
        None => None,
    };

    let tmp = output.with_extension("trim-tmp.mp4");
    let audio_packets = write_trimmed(
        &mut file,
        &video,
        &chosen,
        audio.as_mut(),
        start_pts,
        end_pts,
        &tmp,
    )?;
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::rename(&tmp, output)?;
    Ok(TrimInfo {
        output_bytes: output.metadata().map(|m| m.len()).unwrap_or(0),
        start_s: start_pts,
        end_s: end_pts,
        video_packets: chosen.len(),
        audio_packets,
    })
}

#[derive(Debug, Clone)]
pub struct ExportInfo {
    pub output_bytes: u64,
    pub duration_s: f64,
    pub video_bitrate: u32,
    pub over_target: bool,
}

/// Re-encode export sized for `target_bytes` (Discord-style share size):
/// lossless-trim first, then decode + hardware-encode at a bitrate derived
/// from the target, carrying the trimmed AAC track across unchanged.
/// `over_target` is reported honestly if CBR still overshoots.
pub fn export_under(
    input: &Path,
    output: &Path,
    start_s: f64,
    end_s: f64,
    target_bytes: u64,
) -> Result<ExportInfo> {
    if output.exists() {
        return Err(format!("output already exists: {}", output.display()).into());
    }
    let trimmed_tmp = output.with_extension("export-trim.mp4");
    let _ = std::fs::remove_file(&trimmed_tmp);
    let trim_info = trim(input, &trimmed_tmp, start_s, end_s)?;
    let result = export_inner(&trimmed_tmp, output, &trim_info, target_bytes);
    let _ = std::fs::remove_file(&trimmed_tmp);
    result
}

fn export_inner(
    trimmed: &Path,
    output: &Path,
    trim_info: &TrimInfo,
    target_bytes: u64,
) -> Result<ExportInfo> {
    let mut file = File::open(trimmed)?;
    let len = file.metadata()?.len();
    let mut tracks = Vec::new();
    find_tracks(&mut file, 0, len, &mut tracks)?;
    let video = tracks
        .iter()
        .find(|t| t.kind == TrackKind::Video)
        .ok_or("trimmed file has no video track")?
        .clone();
    let audio_track = tracks.iter().find(|t| t.kind == TrackKind::Audio).cloned();

    let duration_s = trim_info.end_s - trim_info.start_s;
    let audio_bitrate: u32 = if audio_track.is_some() { 128_000 } else { 0 };
    let video_bitrate = (((target_bytes as f64 * 8.0) / duration_s.max(0.1)) as u32)
        .saturating_sub(audio_bitrate)
        .clamp(200_000, 12_000_000);
    let fps = avg_fps(&video) as u32;
    let (width, height) = (video.width, video.height);
    let expected_frames = video.samples.len() as u32;

    // Audio packets from the trimmed file, ADTS-wrapped, in file order.
    let mut audio_packets: Vec<(f64, Vec<u8>)> = Vec::new();
    if let Some(at) = &audio_track {
        for s in &at.samples {
            let raw = read_sample(&mut file, s)?;
            audio_packets.push((s.pts_s, adts_wrap(&raw, at)));
        }
    }
    drop(file);

    let mut decoder = crate::thumb::FrameDecoder::new(trimmed)?;
    let frame_dur_100ns = 10_000_000_i64 / i64::from(fps.max(1));
    let mut first_pts: Option<i64> = None;
    let mut source =
        |_index: u32| -> Result<Option<windows::Win32::Media::MediaFoundation::IMFSample>> {
            match decoder.next_frame()? {
                Some((nv12, pts)) => {
                    let base = *first_pts.get_or_insert(pts);
                    Ok(Some(crate::mf::make_nv12_sample_from_bytes(
                        width,
                        height,
                        &nv12,
                        pts - base,
                        frame_dur_100ns,
                    )?))
                }
                None => Ok(None),
            }
        };
    // Buffer encoded packets, then mux. The system-memory MFT may emit
    // B-frames despite the zero-B codecapi request (property unsupported on
    // this MFT — verified), and muxide's write_video_with_dts desyncs its
    // sample table from chunk data on reorder streams (verified twice).
    // So: decode-order packets with decode timestamps via write_video.
    // Exact when pts == dts (our recorder's zero-B clips); for B-frame
    // sources presentation is approximated by decode time (<= 2 frames).
    let mut packets: Vec<(i64, Vec<u8>, bool)> = Vec::new();
    let mut sink = |packet: crate::mf::Packet<'_>| -> Result<()> {
        packets.push((packet.pts_100ns, packet.data.to_vec(), packet.keyframe));
        Ok(())
    };
    crate::mf::encode_frames_h264(
        width,
        height,
        fps.max(1),
        video_bitrate,
        expected_frames,
        &mut source,
        &mut sink,
    )?;

    let out_tmp = output.with_extension("export-tmp.mp4");
    let _ = std::fs::remove_file(&out_tmp);
    let out_file = File::create(&out_tmp)?;
    let mut builder = muxide::api::MuxerBuilder::new(out_file).video(
        muxide::api::VideoCodec::H264,
        width,
        height,
        f64::from(fps.max(1)),
    );
    if let Some(at) = &audio_track {
        builder = builder.audio(
            muxide::api::AudioCodec::Aac(muxide::api::AacProfile::Lc),
            at.sample_rate,
            at.channels,
        );
    }
    let mut muxer = builder.build()?;
    let mut audio_iter = audio_packets.into_iter().peekable();
    for (i, (_pts, data, keyframe)) in packets.iter().enumerate() {
        let secs = i as f64 / f64::from(fps.max(1));
        muxer.write_video(secs, data, *keyframe)?;
        while let Some(&(a_secs, _)) = audio_iter.peek() {
            if a_secs <= secs {
                let (_, adata) = audio_iter.next().unwrap();
                muxer.write_audio(a_secs, &adata)?;
            } else {
                break;
            }
        }
    }
    for (a_secs, data) in audio_iter {
        muxer.write_audio(a_secs, &data)?;
    }
    muxer.finish()?;

    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::rename(&out_tmp, output)?;
    let bytes = output.metadata().map(|m| m.len()).unwrap_or(0);
    Ok(ExportInfo {
        output_bytes: bytes,
        duration_s,
        video_bitrate,
        over_target: bytes > target_bytes,
    })
}

fn write_trimmed(
    file: &mut File,
    video: &Track,
    chosen: &[&Sample],
    audio: Option<&mut Track>,
    start_pts: f64,
    end_pts: f64,
    tmp: &Path,
) -> Result<usize> {
    let fps = avg_fps(video);
    let out = File::create(tmp)?;
    let mut builder = muxide::api::MuxerBuilder::new(out).video(
        muxide::api::VideoCodec::H264,
        video.width,
        video.height,
        fps,
    );
    if let Some(at) = audio.as_ref() {
        builder = builder.audio(
            muxide::api::AudioCodec::Aac(muxide::api::AacProfile::Lc),
            at.sample_rate,
            at.channels,
        );
    }
    let mut muxer = builder.build()?;

    let mut audio_iter: Vec<(f64, Vec<u8>)> = Vec::new();
    if let Some(at) = audio {
        for s in &at.samples {
            if s.pts_s + s.dur_s <= start_pts || s.pts_s >= end_pts {
                continue;
            }
            let raw = read_sample(file, s)?;
            let secs = (s.pts_s - start_pts).max(0.0);
            audio_iter.push((secs, adts_wrap(&raw, at)));
        }
    }
    let audio_packets = audio_iter.len();
    let mut audio_iter = audio_iter.into_iter().peekable();

    // Feed decode-order packets with decode timestamps (the recorder's own
    // pattern in save.rs). Redal's encoder is configured zero B-pictures, so
    // pts == dts and this is exact for our clips. Foreign B-frame clips lose
    // their ctts (pixels/reference structure stay intact; presentation is
    // approximated by decode time) — muxide's with_dts path desyncs its
    // sample table from chunk data on such streams (verified on tone80.mp4).
    let dts_base = chosen.first().map_or(0.0, |s| s.dts_s);
    for (i, sample) in chosen.iter().enumerate() {
        let secs = sample.pts_s - start_pts;
        if i > 0 {
            while let Some(&(a_secs, _)) = audio_iter.peek() {
                if a_secs <= secs {
                    let (_, data) = audio_iter.next().unwrap();
                    muxer.write_audio(a_secs, &data)?;
                } else {
                    break;
                }
            }
        }
        let raw = read_sample(file, sample)?;
        let annexb = avcc_to_annexb(&raw, sample.keyframe, video);
        muxer.write_video(sample.dts_s - dts_base, &annexb, sample.keyframe)?;
    }
    for (a_secs, data) in audio_iter {
        muxer.write_audio(a_secs, &data)?;
    }
    muxer.finish()?;
    Ok(audio_packets)
}

fn avg_fps(track: &Track) -> f64 {
    let total_dur: f64 = track.samples.iter().map(|s| s.dur_s).sum();
    let n = track.samples.len() as f64;
    if total_dur > 0.0 && n > 0.0 {
        (n / total_dur).round().max(1.0)
    } else {
        30.0
    }
}

fn read_sample(file: &mut File, sample: &Sample) -> Result<Vec<u8>> {
    file.seek(SeekFrom::Start(sample.offset))?;
    let mut buf = vec![0u8; sample.size as usize];
    file.read_exact(&mut buf)?;
    Ok(buf)
}

/// AVCC -> Annex-B. Keyframe samples get SPS/PPS prefixed when the sample
/// itself does not already carry them.
fn avcc_to_annexb(raw: &[u8], keyframe: bool, track: &Track) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len() + 64);
    let mut has_sps = false;
    let mut pos = 0;
    let mut nal_types = Vec::new();
    while pos + 4 <= raw.len() {
        let len = u32::from_be_bytes(raw[pos..pos + 4].try_into().unwrap()) as usize;
        pos += 4;
        if len == 0 || pos + len > raw.len() {
            break;
        }
        let nal = &raw[pos..pos + len];
        if !nal.is_empty() {
            let ty = nal[0] & 0x1f;
            if ty == 7 {
                has_sps = true;
            }
            nal_types.push(ty);
            out.extend_from_slice(&[0, 0, 0, 1]);
            out.extend_from_slice(nal);
        }
        pos += len;
    }
    if keyframe && !has_sps {
        let mut prefixed = Vec::new();
        for sps in &track.sps {
            prefixed.extend_from_slice(&[0, 0, 0, 1]);
            prefixed.extend_from_slice(sps);
        }
        for pps in &track.pps {
            prefixed.extend_from_slice(&[0, 0, 0, 1]);
            prefixed.extend_from_slice(pps);
        }
        prefixed.extend_from_slice(&out);
        return prefixed;
    }
    let _ = nal_types;
    out
}

/// Wrap a raw AAC frame (MP4 style) in an ADTS header for muxide.
fn adts_wrap(raw: &[u8], track: &Track) -> Vec<u8> {
    let sr_index = match track.sample_rate {
        96000 => 0,
        88200 => 1,
        64000 => 2,
        48000 => 3,
        44100 => 4,
        32000 => 5,
        24000 => 6,
        22050 => 7,
        16000 => 8,
        12000 => 9,
        11025 => 10,
        8000 => 11,
        _ => 4,
    };
    let frame_len = raw.len() + 7;
    let mut out = Vec::with_capacity(frame_len);
    out.extend_from_slice(&[0xFF, 0xF1]);
    out.push(
        ((track.aac_profile - 1) << 6) | ((sr_index as u8) << 2) | ((track.channels >> 2) as u8),
    );
    out.push(((track.channels as u8 & 3) << 6) | (((frame_len >> 11) & 0x03) as u8));
    out.push(((frame_len >> 3) & 0xFF) as u8);
    out.push(((frame_len & 0x07) << 5) as u8 | 0x1F);
    out.push(0xFC);
    out.extend_from_slice(raw);
    out
}

fn build_samples(track: &mut Track) -> Result<()> {
    // Timeline from stts.
    let timescale = f64::from(track.timescale.max(1));
    let mut pts_units: Vec<u64> = Vec::with_capacity(track.sizes.len());
    let mut durs_units: Vec<u32> = Vec::with_capacity(track.sizes.len());
    let mut acc: u64 = 0;
    for &(count, delta) in &track.stts {
        for _ in 0..count {
            pts_units.push(acc);
            durs_units.push(delta);
            acc += u64::from(delta);
        }
    }
    while pts_units.len() < track.sizes.len() {
        pts_units.push(acc);
        durs_units.push(0);
    }

    // Presentation = decode + ctts composition offset (B-frame reordering).
    let mut comp_units: Vec<i64> = Vec::with_capacity(track.sizes.len());
    if track.ctts.is_empty() {
        comp_units.resize(track.sizes.len(), 0);
    } else {
        for &(count, offset) in &track.ctts {
            comp_units.extend(std::iter::repeat_n(offset, count as usize));
        }
        comp_units.truncate(track.sizes.len());
        comp_units.resize(track.sizes.len(), 0);
    }

    // Samples-per-chunk runs (stsc) -> chunk index per sample.
    let mut chunk_of: Vec<usize> = Vec::with_capacity(track.sizes.len());
    let mut chunk_idx = 0usize; // 0-based
    let mut in_chunk = 0u32;
    for _ in 0..track.sizes.len() {
        loop {
            let per = track
                .stsc
                .iter()
                .rev()
                .find(|&&(first, _)| u64::from(first) <= chunk_idx as u64 + 1)
                .map_or(1, |&(_, per)| per.max(1));
            if in_chunk < per {
                break;
            }
            chunk_idx += 1;
            in_chunk = 0;
        }
        chunk_of.push(chunk_idx);
        in_chunk += 1;
    }

    // File offset per sample: chunk offset + preceding sizes in that chunk.
    let mut offsets = vec![0u64; track.sizes.len()];
    let mut within: std::collections::HashMap<usize, u64> = std::collections::HashMap::new();
    for (i, &size) in track.sizes.iter().enumerate() {
        let chunk = chunk_of[i];
        let base = track.chunks.get(chunk).copied().unwrap_or(0);
        let within_off = within.entry(chunk).or_insert(0);
        offsets[i] = base + *within_off;
        *within_off += u64::from(size);
    }

    let all_key = track.stss.is_empty() || track.kind == TrackKind::Audio;
    track.samples = track
        .sizes
        .iter()
        .enumerate()
        .map(|(i, &size)| Sample {
            offset: offsets[i],
            size,
            pts_s: (pts_units[i] as i64 + comp_units[i]) as f64 / timescale,
            dts_s: pts_units[i] as f64 / timescale,
            dur_s: f64::from(durs_units[i]) / timescale,
            keyframe: all_key || track.stss.contains(&((i + 1) as u32)),
        })
        .collect();
    Ok(())
}

// ------------------------------------------------------------------ parsing

fn read_header(file: &mut File, offset: u64) -> Result<Option<(u64, [u8; 4], u64)>> {
    file.seek(SeekFrom::Start(offset))?;
    let mut head = [0u8; 8];
    if file.read_exact(&mut head).is_err() {
        return Ok(None);
    }
    let mut size = u64::from(u32::from_be_bytes(head[0..4].try_into().unwrap()));
    let mut header_len = 8u64;
    if size == 1 {
        let mut big = [0u8; 8];
        file.read_exact(&mut big)?;
        size = u64::from_be_bytes(big);
        header_len = 16;
    } else if size == 0 {
        size = u64::MAX;
    }
    if size < header_len {
        return Ok(None);
    }
    Ok(Some((size, head[4..8].try_into().unwrap(), header_len)))
}

fn read_payload(file: &mut File, start: u64, end: u64, max: usize) -> Result<Vec<u8>> {
    file.seek(SeekFrom::Start(start))?;
    let want = (end - start).min(max as u64) as usize;
    let mut buf = vec![0u8; want];
    let read = file.read(&mut buf)?;
    buf.truncate(read);
    Ok(buf)
}

fn find_tracks(file: &mut File, start: u64, end: u64, tracks: &mut Vec<Track>) -> Result<()> {
    let mut offset = start;
    while offset + 8 <= end {
        let Some((size, kind, header_len)) = read_header(file, offset)? else {
            return Ok(());
        };
        let box_end = offset.saturating_add(size).min(end);
        let payload = offset + header_len;
        match &kind {
            b"moov" => find_tracks(file, payload, box_end, tracks)?,
            b"trak" => {
                let mut track = Track::default();
                parse_trak(file, payload, box_end, &mut track)?;
                build_samples(&mut track)?;
                tracks.push(track);
            }
            _ => {}
        }
        if box_end <= offset {
            return Ok(());
        }
        offset = box_end;
    }
    Ok(())
}

type BoxVisitor<'a> = dyn FnMut(&mut File, &[u8; 4], u64, u64) -> Result<()> + 'a;

fn container_walk(file: &mut File, start: u64, end: u64, visit: &mut BoxVisitor<'_>) -> Result<()> {
    let mut offset = start;
    while offset + 8 <= end {
        let Some((size, kind, header_len)) = read_header(file, offset)? else {
            return Ok(());
        };
        let box_end = offset.saturating_add(size).min(end);
        visit(file, &kind, offset + header_len, box_end)?;
        if box_end <= offset {
            return Ok(());
        }
        offset = box_end;
    }
    Ok(())
}

fn parse_trak(file: &mut File, start: u64, end: u64, track: &mut Track) -> Result<()> {
    let parse_mdia = |file: &mut File, start: u64, end: u64, track: &mut Track| -> Result<()> {
        container_walk(file, start, end, &mut |file, kind, payload, box_end| {
            match kind {
                b"mdhd" => {
                    let body = read_payload(file, payload, box_end, 32)?;
                    // version byte decides: v0 timescale at 12 (language at 20),
                    // v1 (64-bit timestamps) timescale at 20. Length does not decide.
                    if body.len() >= 24 {
                        let at = if body[0] == 1 { 20 } else { 12 };
                        track.timescale = u32::from_be_bytes(body[at..at + 4].try_into().unwrap());
                    }
                }
                b"hdlr" => {
                    let body = read_payload(file, payload, box_end, 12)?;
                    // version/flags(4) pre_defined(4) handler_type(4)
                    if body.len() >= 12 {
                        track.kind = match &body[8..12] {
                            b"vide" => TrackKind::Video,
                            b"soun" => TrackKind::Audio,
                            _ => TrackKind::Other,
                        };
                    }
                }
                b"minf" => {
                    let inner = |file: &mut File, s: u64, e: u64, t: &mut Track| -> Result<()> {
                        container_walk(file, s, e, &mut |file, k2, p2, e2| {
                            if k2 == b"stbl" {
                                parse_stbl(file, p2, e2, t)?;
                            }
                            Ok(())
                        })
                    };
                    inner(file, payload, box_end, track)?;
                }
                _ => {}
            }
            Ok(())
        })
    };
    container_walk(file, start, end, &mut |file, kind, payload, box_end| {
        if kind == b"mdia" {
            parse_mdia(file, payload, box_end, track)?;
        }
        Ok(())
    })
}

fn parse_stbl(file: &mut File, start: u64, end: u64, track: &mut Track) -> Result<()> {
    container_walk(file, start, end, &mut |file, kind, payload, box_end| {
        match kind {
            b"stsz" => {
                let body = read_payload(file, payload, box_end, 8)?;
                if body.len() >= 8 {
                    let sample_size = u32::from_be_bytes(body[4..8].try_into().unwrap());
                    if sample_size > 0 {
                        track.sizes = vec![sample_size; 0]; // filled from count below
                        let body2 = read_payload(file, payload, box_end, 12)?;
                        if body2.len() >= 12 {
                            let count = u32::from_be_bytes(body2[8..12].try_into().unwrap());
                            track.sizes = vec![sample_size; count as usize];
                        }
                    } else if box_end - payload > 12 {
                        let count_body = read_payload(file, payload, box_end, 12)?;
                        let count = u32::from_be_bytes(count_body[8..12].try_into().unwrap());
                        track.sizes = Vec::with_capacity(count as usize);
                        let mut off = payload + 12;
                        for _ in 0..count {
                            let b = read_payload(file, off, box_end, 4)?;
                            if b.len() < 4 {
                                break;
                            }
                            track.sizes.push(u32::from_be_bytes(b.try_into().unwrap()));
                            off += 4;
                        }
                    }
                }
            }
            b"stco" | b"co64" => {
                let body = read_payload(file, payload, box_end, 8)?;
                if body.len() >= 8 {
                    let count = u32::from_be_bytes(body[4..8].try_into().unwrap());
                    let wide = kind == b"co64";
                    track.chunks = Vec::with_capacity(count as usize);
                    let mut off = payload + 8;
                    for _ in 0..count {
                        if wide {
                            let b = read_payload(file, off, box_end, 8)?;
                            if b.len() < 8 {
                                break;
                            }
                            track.chunks.push(u64::from_be_bytes(b.try_into().unwrap()));
                            off += 8;
                        } else {
                            let b = read_payload(file, off, box_end, 4)?;
                            if b.len() < 4 {
                                break;
                            }
                            track
                                .chunks
                                .push(u64::from(u32::from_be_bytes(b.try_into().unwrap())));
                            off += 4;
                        }
                    }
                }
            }
            b"stsc" => {
                let body = read_payload(file, payload, box_end, 8)?;
                if body.len() >= 8 {
                    let count = u32::from_be_bytes(body[4..8].try_into().unwrap());
                    track.stsc = Vec::with_capacity(count as usize);
                    let mut off = payload + 8;
                    for _ in 0..count {
                        let b = read_payload(file, off, box_end, 12)?;
                        if b.len() < 12 {
                            break;
                        }
                        track.stsc.push((
                            u32::from_be_bytes(b[0..4].try_into().unwrap()),
                            u32::from_be_bytes(b[4..8].try_into().unwrap()),
                        ));
                        off += 12;
                    }
                }
            }
            b"stts" => {
                let body = read_payload(file, payload, box_end, 8)?;
                if body.len() >= 8 {
                    let count = u32::from_be_bytes(body[4..8].try_into().unwrap());
                    track.stts = Vec::with_capacity(count as usize);
                    let mut off = payload + 8;
                    for _ in 0..count {
                        let b = read_payload(file, off, box_end, 8)?;
                        if b.len() < 8 {
                            break;
                        }
                        track.stts.push((
                            u32::from_be_bytes(b[0..4].try_into().unwrap()),
                            u32::from_be_bytes(b[4..8].try_into().unwrap()),
                        ));
                        off += 8;
                    }
                }
            }
            b"ctts" => {
                let body = read_payload(file, payload, box_end, 8)?;
                if body.len() >= 8 {
                    let version = body[0];
                    let count = u32::from_be_bytes(body[4..8].try_into().unwrap());
                    track.ctts = Vec::with_capacity(count as usize);
                    let mut off = payload + 8;
                    for _ in 0..count {
                        let b = read_payload(file, off, box_end, 8)?;
                        if b.len() < 8 {
                            break;
                        }
                        let n = u32::from_be_bytes(b[0..4].try_into().unwrap());
                        let offset = if version == 1 {
                            i64::from(i32::from_be_bytes(b[4..8].try_into().unwrap()))
                        } else {
                            i64::from(u32::from_be_bytes(b[4..8].try_into().unwrap()))
                        };
                        track.ctts.push((n, offset));
                        off += 8;
                    }
                }
            }
            b"stss" => {
                let body = read_payload(file, payload, box_end, 8)?;
                if body.len() >= 8 {
                    let count = u32::from_be_bytes(body[4..8].try_into().unwrap());
                    track.stss = Vec::with_capacity(count as usize);
                    let mut off = payload + 8;
                    for _ in 0..count {
                        let b = read_payload(file, off, box_end, 4)?;
                        if b.len() < 4 {
                            break;
                        }
                        track.stss.push(u32::from_be_bytes(b.try_into().unwrap()));
                        off += 4;
                    }
                }
            }
            b"stsd" => parse_stsd(file, payload, box_end, track)?,
            _ => {}
        }
        Ok(())
    })
}

fn parse_stsd(file: &mut File, payload: u64, end: u64, track: &mut Track) -> Result<()> {
    // version/flags(4) entry_count(4), then sample entries.
    let head = read_payload(file, payload, end, 8)?;
    if head.len() < 8 {
        return Ok(());
    }
    let count = u32::from_be_bytes(head[4..8].try_into().unwrap());
    let mut off = payload + 8;
    for _ in 0..count {
        let Some((size, kind, header_len)) = read_header(file, off)? else {
            return Ok(());
        };
        let entry_end = off.saturating_add(size).min(end);
        let entry_payload = off + header_len;
        match &kind {
            b"avc1" | b"hev1" | b"hvc1" => {
                let body = read_payload(file, entry_payload, entry_end, 28)?;
                // VisualSampleEntry: reserved(6)+ref(2)+predef(2)+reserved(2)
                // +pre_defined[3](12)+width(2)+height(2): width at offset 24.
                if body.len() >= 28 {
                    track.width = u32::from(u16::from_be_bytes(body[24..26].try_into().unwrap()));
                    track.height = u32::from(u16::from_be_bytes(body[26..28].try_into().unwrap()));
                }
                container_walk(file, entry_payload + 78, entry_end, &mut |file, k, p, e| {
                    if k == b"avcC" {
                        parse_avcc(file, p, e, track)?;
                    }
                    Ok(())
                })?;
            }
            b"mp4a" => {
                let body = read_payload(file, entry_payload, entry_end, 28)?;
                // AudioSampleEntry v0: reserved(6)+ref(2)+version/revision/vendor(8)
                // +channels(2) at 16 +sample_size/predef/reserved(6)+sample_rate(4, 16.16) at 24.
                if body.len() >= 28 {
                    track.channels = u16::from_be_bytes(body[16..18].try_into().unwrap());
                    let sr = u32::from_be_bytes(body[24..28].try_into().unwrap());
                    track.sample_rate = sr >> 16;
                }
                container_walk(file, entry_payload + 28, entry_end, &mut |file, k, p, e| {
                    if k == b"esds" {
                        track.aac_profile = parse_esds_profile(file, p, e).unwrap_or(2);
                    }
                    Ok(())
                })?;
            }
            _ => {}
        }
        if entry_end <= off {
            return Ok(());
        }
        off = entry_end;
    }
    Ok(())
}

fn parse_avcc(file: &mut File, start: u64, end: u64, track: &mut Track) -> Result<()> {
    let body = read_payload(file, start, end, 4096)?;
    // configVersion, profile, compat, level, lenSizeMinusOne, numSPS(5 bits)
    if body.len() < 7 {
        return Ok(());
    }
    let num_sps = usize::from(body[5] & 0x1f);
    let mut pos = 6usize;
    track.sps.clear();
    track.pps.clear();
    for _ in 0..num_sps {
        if pos + 2 > body.len() {
            return Ok(());
        }
        let len = u16::from_be_bytes(body[pos..pos + 2].try_into().unwrap()) as usize;
        pos += 2;
        if pos + len > body.len() {
            return Ok(());
        }
        track.sps.push(body[pos..pos + len].to_vec());
        pos += len;
    }
    if pos >= body.len() {
        return Ok(());
    }
    let num_pps = usize::from(body[pos]);
    pos += 1;
    for _ in 0..num_pps {
        if pos + 2 > body.len() {
            return Ok(());
        }
        let len = u16::from_be_bytes(body[pos..pos + 2].try_into().unwrap()) as usize;
        pos += 2;
        if pos + len > body.len() {
            return Ok(());
        }
        track.pps.push(body[pos..pos + len].to_vec());
        pos += len;
    }
    Ok(())
}

/// Minimal esds descriptor walk to the AudioSpecificConfig (tag 0x05);
/// returns the AAC object type (profile+1 encoding: LC = 2).
fn parse_esds_profile(file: &mut File, start: u64, end: u64) -> Option<u8> {
    let body = read_payload(file, start, end, 256).ok()?;
    // version/flags(4), then descriptors: tag, expandable length, payload.
    let mut pos = 4usize;
    while pos + 2 < body.len() {
        let tag = body[pos];
        pos += 1;
        let mut len = 0usize;
        for _ in 0..4 {
            if pos >= body.len() {
                return None;
            }
            let b = body[pos];
            pos += 1;
            len = (len << 7) | usize::from(b & 0x7f);
            if b & 0x80 == 0 {
                break;
            }
        }
        if tag == 0x05 {
            // AudioSpecificConfig: object_type(5 bits), sampling_frequency_index(4 bits from top)
            let asc = *body.get(pos)?;
            let object_type = asc >> 3;
            return Some(if (1..=4).contains(&object_type) {
                object_type
            } else {
                2
            });
        }
        pos += len;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adts_header_shape() {
        let track = Track {
            sample_rate: 48000,
            channels: 2,
            aac_profile: 2,
            ..Default::default()
        };
        let out = adts_wrap(&[1, 2, 3], &track);
        assert_eq!(out.len(), 10);
        assert_eq!(out[0], 0xFF);
        assert_eq!(out[1], 0xF1);
        // frame length 10 must be recoverable from the header bits
        let len = ((usize::from(out[3] & 0x03)) << 11)
            | (usize::from(out[4]) << 3)
            | (usize::from(out[5]) >> 5);
        assert_eq!(len, 10);
    }

    #[test]
    fn avcc_becomes_annexb_with_sps_prefix_on_keyframes() {
        let mut raw = Vec::new();
        raw.extend_from_slice(&3u32.to_be_bytes());
        raw.extend_from_slice(&[0x65, 0xAA, 0xBB]); // IDR slice NAL
        let track = Track {
            sps: vec![vec![0x67, 0x01]],
            pps: vec![vec![0x68, 0x02]],
            ..Default::default()
        };
        let out = avcc_to_annexb(&raw, true, &track);
        assert!(out.starts_with(&[0, 0, 0, 1, 0x67, 0x01, 0, 0, 0, 1, 0x68, 0x02]));
        assert!(out.ends_with(&[0x65, 0xAA, 0xBB]));
        let plain = avcc_to_annexb(&raw, false, &track);
        assert!(plain.starts_with(&[0, 0, 0, 1, 0x65]));
    }

    #[test]
    fn export_under_target_on_recorder_clip_if_present() {
        // Dev-machine fixture only (same skip rule as the thumbnail test).
        let src = Path::new("../../target/probe-zero.mp4");
        if !src.exists() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("redal-export-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let output = dir.join("export.mp4");
        let info = export_under(src, &output, 0.5, 4.0, 1_000_000).unwrap();
        assert!(output.exists());
        assert!(
            info.output_bytes <= 1_100_000,
            "bytes {} over the 1 MB test target",
            info.output_bytes
        );
        assert!(
            crate::library::duration_s(&output)
                .unwrap()
                .is_some_and(|d| d > 2.0)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn trim_on_real_muxide_file_if_present() {
        let dir = std::env::temp_dir().join(format!("redal-trim-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("in.mp4");
        let output = dir.join("out.mp4");
        // Build a tiny 3 s clip (60 frames @60fps, keyframe every 1 s) with muxide.
        // SPS/PPS below are real (1920x1080, Main profile) because muxide
        // requires them on the first frame; slice payloads are dummy bytes —
        // nothing decodes this file, trim only re-muxes packets.
        const SPS: &[u8] = &[
            0x67, 0x4d, 0x40, 0x2a, 0x95, 0xa0, 0x1e, 0x00, 0x89, 0xf9, 0x70, 0x11, 0x00, 0x00,
            0x03, 0x03, 0xe8, 0x00, 0x1d, 0x4c, 0x00, 0xf1, 0xc2, 0xaa, 0x0,
        ];
        const PPS: &[u8] = &[0x68, 0xee, 0x3c, 0x80];
        let fake_frame = |key: bool| -> Vec<u8> {
            let mut v = Vec::new();
            if key {
                v.extend_from_slice(&[0, 0, 0, 1]);
                v.extend_from_slice(SPS);
                v.extend_from_slice(&[0, 0, 0, 1]);
                v.extend_from_slice(PPS);
            }
            v.extend_from_slice(&[0, 0, 0, 1]);
            v.push(if key { 0x65 } else { 0x41 });
            v.extend_from_slice(&[0xAA; 32]);
            v
        };
        {
            let file = File::create(&input).unwrap();
            let mut muxer = muxide::api::MuxerBuilder::new(file)
                .video(muxide::api::VideoCodec::H264, 1920, 1080, 60.0)
                .build()
                .unwrap();
            for i in 0..180 {
                muxer
                    .write_video(i as f64 / 60.0, &fake_frame(i % 60 == 0), i % 60 == 0)
                    .unwrap();
            }
            muxer.finish().unwrap();
        }
        let info = trim(&input, &output, 1.2, 2.6).unwrap();
        // Start snaps down to the 1.0 s keyframe; end snaps to ~2.6 s frame boundary.
        assert!((info.start_s - 1.0).abs() < 0.05, "start {}", info.start_s);
        assert!(info.end_s > 2.5 && info.end_s <= 2.65, "end {}", info.end_s);
        assert!(info.video_packets >= 90 && info.video_packets <= 97);
        let written = crate::library::duration_s(&output).unwrap();
        assert!(written.is_some_and(|d| (d - (info.end_s - info.start_s)).abs() < 0.1));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
