# Timestamps, QPC and A/V synchronization

## The clock

`QueryPerformanceCounter` (QPC) is the only clock that matters. It is monotonic, has
sub-microsecond resolution, and is the time base Media Foundation and WASAPI already use.

- QPC ticks → 100 ns units: `qpc * 10_000_000 / frequency`, using `i128`/`u128` to avoid
  overflow.
- WASAPI's `pu64QPCPosition` is **already in 100 ns units**.
- `DXGI_OUTDUPL_FRAME_INFO::LastPresentTime` is a raw `QueryPerformanceCounter` value; convert
  it with `qpc * 10_000_000 / frequency` (do not treat it as 100 ns).
- WGC's `Direct3D11CaptureFrame::SystemRelativeTime` is relative to session start, in 100 ns.
  Convert once: `pts = session_start_qpc + system_relative_time`.

Do not use `Instant::now()`, `SystemTime`, or frame counters as media time.

## One origin

```rust
struct Clock { t0: i64 }   // QPC at StartCapture, 100 ns

impl Clock {
    fn pts(&self, qpc_100ns: i64) -> MediaTs { MediaTs(qpc_100ns - self.t0) }
}
```

Video PTS and audio PTS are both computed against the same `t0`. The muxer later rebases both
by the same `clip_start`. Because both operations are subtractions of the same constant, drift
between the two tracks is structurally impossible unless one of the sources lies.

Sources lie in exactly two ways:

1. Audio timestamps taken from the moment the buffer was *received* rather than
   `pu64QPCPosition`.
2. Video timestamps taken from a frame counter (`n / fps`) rather than capture time. Frame
   counters drift against real time whenever the compositor drops or repeats a frame.

## Durations and deltas

- Give each video packet a duration: `next.pts - this.pts`, or `1/fps` when B-frames are
  disabled and the rate is constant.
- Give the last packet of a clip a duration covering the requested end (bounded by one frame
  interval) so `ffprobe` reports the right duration.
- Audio packet duration: `frames_in_packet / sample_rate` in 100 ns. Never assume 1024 samples.

## DTS vs PTS

- No B-frames: `dts == pts`. Muxing is trivial and `ctts` is not needed.
- With B-frames: encoder output arrives in decode order, `dts <= pts`, and the muxer needs
  `stts` (decode deltas) plus `ctts` (composition offsets). Getting this wrong yields stutter
  or reordering in players while looking fine in a single-frame check.

For this project: disable B-frames. It costs a few percent bitrate and buys a pipeline where
"timestamps go backwards" cannot happen.

## Rebasing for a clip

```text
clip_start = pts of the chosen keyframe
video[i].pts -= clip_start
video[i].dts -= clip_start
audio[j].pts -= clip_start
```

- Do not clamp negatives per track. If any value is negative after rebasing, the selection is
  wrong (audio before `clip_start`, or a packet from the previous epoch).
- The muxer's track timescale must represent these values without loss: use 90000 for video
  (common, divides 100 ns acceptably) or 10_000_000 for exactness; 48000 for audio.
  Rounding to a coarse timescale (e.g. 1000) visibly jitters 60 fps timing.

## Audio priming and gaps

- AAC encoders delay output by their priming samples (commonly 1024, sometimes 2048). If you
  ignore it, audio lands ~21 ms late and every clip "feels" slightly off.
- Every 1024-sample AAC frame is 21.333 ms at 48 kHz — a value that does not divide evenly into
  1 ms, so do all audio math in samples or 100 ns, never milliseconds.
- On `AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY` or device switch, insert silence of the measured
  gap (`dev_pos` delta) rather than letting the timeline compress.

## Measuring sync

Automated, per clip:

```bash
ffprobe -v error -show_entries packet=stream_index,pts_time,dts_time,flags \
        -of csv=p=0 clip.mp4 | head -n 5
ffprobe -v error -show_entries stream=index,start_time,duration,codec_name \
        -of json clip.mp4
ffprobe -v error -select_streams a -show_entries packet=pts_time -of csv=p=0 clip.mp4 | head -n 1
```

Acceptance:

- `|video.first_pts - audio.first_pts| < 1/fps` (≈16.7 ms at 60 fps).
- The difference is the same at the end of a 10-minute clip (no drift).
- No negative `dts_time` after rebasing.

If audio is consistently early/late by a fixed amount, fix the origin (priming) — do not add a
fudge constant. A constant that works at 48 kHz will be wrong at 44.1 kHz.

## Long-run drift test

Record 10 minutes with a metronome/tone that has an audible click every second, then compare
click positions with a waveform viewer or:

```bash
ffmpeg -i clip.mp4 -af "aresample=async=1:first_pts=0" -f null -
```

`aresample=async` reports how much it had to stretch (`astats`/log). Any sustained correction
means the audio clock and video clock diverged.

## Rules of thumb

| Thing | Value |
| --- | --- |
| Time unit | 100 ns integers (`i64` covers ±29,000 years) |
| Video timescale | 90000 or 10_000_000 |
| Audio timescale | sample rate (48000) |
| AAC frame | 1024 samples = 213,333 × 100 ns |
| Max acceptable A/V offset | one frame interval |
| Clock source | QPC only |
