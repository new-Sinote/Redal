---
name: realtime-media-pipeline
description: Design and debug real-time video/audio recording pipelines — encoded-packet ring buffers, GOP and keyframe alignment, H.264/HEVC/AV1 bitstream handling, AVCC vs Annex-B, QPC timestamp synchronization, AAC audio, MP4 muxing with and without FFmpeg, lossless stream-copy trimming, bounded queues, backpressure, thread-safe snapshots, device-loss recovery and long-session reliability. Use when buffering, saving, muxing, trimming, synchronizing or timing recordings, when a clip starts grey or drifts, or when memory/CPU grows over a long session.
---

# Real-time Media Pipeline

This skill owns **everything after the encoder**. Its input is a stream of encoded packets
(`(data, pts, dts, is_keyframe, duration)`), plus PCM audio, and its jobs are: buffer them with
bounded memory, start a clip on a keyframe, mux a valid MP4 without re-encoding, and keep
video and audio on one clock.

If frames are not encoding correctly, that is the `windows-native-media` skill. If the clip is
corrupt, badly timed, huge, or the buffer grows without limit, it is here.

## The five stages (keep them separate)

```text
1 capture    frames (GPU)          → windows-native-media
2 encode     frames → packets      → windows-native-media (MFT)
3 buffer     packets in RAM        → THIS SKILL  (ring buffer, GOP index)
4 select     clip window           → THIS SKILL  (keyframe snap, trim)
5 mux        packets → MP4         → THIS SKILL  (container, timestamps)
        audio: capture → AAC → packets → joined at mux
```

Responsibilities must not leak. The ring buffer must not know about D3D11; the muxer must not
call the encoder; the encoder must not know that a ring buffer exists.

## Non-negotiables

1. **Bounded memory, always.** Every queue has a byte budget, a packet budget *and* a duration
   budget. On overflow, drop the **oldest whole GOP** — never a partial one, never the newest.
2. **A clip starts on a keyframe.** Snap the requested start back to the last IDR. If you
   cannot, request one from the encoder (`CODECAPI_AVEncVideoForceKeyFrame`) and wait for it.
3. **Timestamps are 100 ns QPC, from one origin.** Video PTS and audio PTS come from the same
   `T0`. Wall-clock `Instant` is never a media timestamp.
4. **No re-encoding when saving or trimming.** Stream copy only. Re-encoding is a separate,
   explicit export feature.
5. **One clock, two tracks.** The muxer rebases both tracks to the same clip start; it never
   independently normalizes them.
6. **Every packet is either fully in the buffer or fully out.** No partially-written frames on
   the save path; take a snapshot under a lock, then mux outside it.
7. **The writer never blocks capture.** Saving is done from a snapshot on a writer thread with
   its own bounded queue.

## Reference map

| File | Covers |
| --- | --- |
| `references/ring-buffer.md` | Packet ring design, GOP index, budgets, snapshots |
| `references/gop-and-bitstream.md` | Keyframes, IDR, AVCC vs Annex-B, NAL parsing, SPS/PPS |
| `references/timestamps-sync.md` | QPC, PTS/DTS, B-frames, rebasing, drift, A/V |
| `references/mp4-muxing.md` | Box structure, avcC/hvcC, edit lists, no-FFmpeg muxing |
| `references/audio-aac.md` | PCM normalization, AAC config, priming delay, sync |
| `references/threading-reliability.md` | Queues, backpressure, device loss, 8-hour sessions |
| `references/verification.md` | ffprobe/ffmpeg assertions for every clip |

## Packet model

```rust
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct MediaTs(pub i64);          // 100 ns units, QPC-derived

pub struct Packet {
    pub data: Arc<[u8]>,              // encoded bytes, immutable once created
    pub pts: MediaTs,                 // presentation time
    pub dts: MediaTs,                 // == pts when B-frames are disabled
    pub duration: MediaTs,
    pub keyframe: bool,
    pub bytes: u32,
    pub seq: u64,                     // monotonic, for gap detection
}
```

- `Arc<[u8]>` (or a pooled buffer handle) lets a clip snapshot take a cheap reference instead
  of copying megabytes. The muxer writes from the same buffers the live pipeline may still hold.
- Include `seq` so the muxer can detect a drop instead of silently producing a gap.
- Do not store decoded frames here. By this stage everything is compressed.

## Clip selection algorithm

```text
requested_start (QPC) ──► find last packet with pts <= start and keyframe == true
                          │
                          ├─ found            → clip_start = that packet's pts
                          └─ not found         → force IDR, wait, retry with timeout
requested_end ──► first packet with pts >= end (or "now" if no end)
clip = packets[clip_start ..= end], audio sliced by clip_start/end
```

Then rebase: `new_pts = pts - clip_start`, `new_dts = dts - clip_start`. Audio uses the same
`clip_start`, so the two tracks stay aligned by construction.

A clip that begins at a P-frame decodes as garbage until the next IDR. This is the single most
common "my clip starts with a glitch" bug.

## Saving

```text
snapshot(&ring) -> Vec<Packet> (Arc clones)   [lock held: microseconds]
        │
        ▼
writer thread: mux(video_packets, audio_pcm) -> file
        │
        ▼
fsync, validate size, emit ClipSaved { path, duration, bytes }
```

- Snapshot under a `Mutex`/`RwLock` for pointer copies only; muxing happens after the lock is
  released.
- Open the output file with `File::create` in the clips directory, write to `temp.mp4`, then
  `rename` — a crash mid-save must not leave a half-MP4 that the library indexes.
- Record the clip's metadata (game, start time, duration, codec) in the library index only
  after the rename succeeds.

## Long-session rules

- Ring duration is a product decision (e.g. 5 minutes) and must map to a hard byte cap:
  `bytes ≈ bitrate/8 × seconds`. At 20 Mbit/s, 5 minutes ≈ 750 MB. Enforce the cap even if the
  duration budget says otherwise.
- Recycle buffers; do not allocate a new `Vec` per packet at 60 fps for hours.
- Every 30–60 s, assert: ring bytes ≤ cap, queue depths bounded, no packet seq gaps beyond the
  configured drop policy, handle count flat.
- Log a heartbeat with encoder fps, queue depth, ring bytes, drop count, and last keyframe age.
  This is how you diagnose a 3-hour-old session after the fact.

## Failure modes and required behavior

| Failure | Required behavior |
| --- | --- |
| Ring cap exceeded | Drop oldest GOP(s), increment drop counter, keep recording |
| No keyframe in window | Force IDR; if unsupported, extend start backward; last resort: refuse with message |
| Audio device changed | Re-init capture, insert silence for the gap, continue the timeline |
| Encoder device lost | Rebuild encoder, emit IDR, continue; do not truncate the ring |
| Disk full / write error | Keep the temp file, surface error, do not delete the ring |
| Player rejects clip | Fail validation before reporting success (see `verification.md`) |
| Save requested while ring is empty | Return `NoData`, never write a 0-byte MP4 |

## Scope boundary: FFmpeg

FFmpeg is a **development and verification tool** for this project, not a runtime dependency.
The runtime muxer is implemented in Rust (or the `muxide` crate, H.264-only at the time of
writing — verify) or uses Media Foundation's MPEG-4 sink. `ffprobe` is used in tests and CI to
prove the output is correct. Never shell out to `ffmpeg` from the recorder.

## Verification summary

Every saved clip must pass, automatically:

1. `ffprobe` parses it and reports the expected codec, resolution, fps and both streams.
2. First video packet is a keyframe.
3. `duration ≈ requested` within one frame.
4. Audio and video `start_time` differ by < one frame, and the difference does not grow with
   clip length.
5. `ffmpeg -v error -i clip.mp4 -f null -` exits 0 (decodes with no errors).

Details and exact commands: `references/verification.md`.
