# Clip verification with ffprobe / ffmpeg

FFmpeg is a development and test dependency only. It is used to prove the muxer and timestamps
are correct; it must never be required at runtime.

## The automated gate (every clip in debug builds)

Run these after every save in `#[cfg(debug_assertions)]` and in CI for golden clips.

### 1. Container parses and both streams exist

```bash
ffprobe -v error -print_format json -show_format -show_streams clip.mp4
```

Assert:

- `format.format_name` contains `mp4`
- exactly one `video` stream and (if audio enabled) one `audio` stream
- `video.codec_name` in {h264, hevc, av1}
- `video.width`/`height` match the requested capture
- `video.r_frame_rate` ≈ target (allow 60/1 vs 59.94)
- `format.duration` ≈ requested duration ± 1 frame

### 2. First frame is a keyframe

```bash
ffprobe -v error -select_streams v:0 -show_frames \
        -read_intervals "%+#1" -show_entries frame=key_frame,pict_type -of csv=p=0 clip.mp4
```

Expected `1,I`. If the first frame is `P`, clip selection snapped to the wrong packet.

### 3. Decodes cleanly

```bash
ffmpeg -v error -i clip.mp4 -f null -
```

Exit code 0 and **no output on stderr**. Any "Invalid NAL", "error while decoding",
"moov atom not found" or "non-existing PPS" means the file is broken regardless of what a player
does.

### 4. Timestamps are monotonic and aligned

```bash
ffprobe -v error -show_entries packet=stream_index,pts_time,dts_time,flags \
        -of csv=p=0 clip.mp4 | head -n 12
ffprobe -v error -select_streams v:0 -show_entries packet=pts_time -of csv=p=0 clip.mp4
ffprobe -v error -select_streams a:0 -show_entries packet=pts_time -of csv=p=0 clip.mp4
```

Assert:

- `dts_time` never decreases
- first video `pts_time` ≥ 0 (after rebasing) and < 0.1
- `|first_video_pts - first_audio_pts| < 1/fps`
- keyframe flag (`K_`) appears at least once per GOP

### 5. Duration and A/V drift

```bash
ffprobe -v error -show_entries stream=index,codec_type,start_time,duration \
        -of csv=p=0 clip.mp4
```

Assert `|audio.duration - video.duration| < 0.05 s` for a clip of several minutes. If audio is
shorter, packets were dropped; if longer, a gap was encoded as time rather than silence.

### 6. Frame count sanity

```bash
ffprobe -v error -count_frames -select_streams v:0 \
        -show_entries stream=nb_read_frames -of csv=p=0 clip.mp4
```

Expected ≈ `duration × fps`. A 20% shortfall means the ring evicted more than expected, or the
encoder dropped frames without counting them.

## Manual checks that catch what ffprobe cannot

### Colour correctness

```bash
ffmpeg -v error -ss 0 -i clip.mp4 -frames:v 1 -f rawvideo -pix_fmt rgb24 - | \
  ffmpeg -v error -f rawvideo -pix_fmt rgb24 -s 1920x1080 -i - -vf scale=1:1 -f rawvideo -pix_fmt rgb24 -
```

Record with a known solid colour (e.g. RGB 255,0,0 window). The decoded average should be within
a few units. A green/blue cast means BT.601 vs BT.709 or BGRA channel order is wrong.

### Freeze/tear check

```bash
ffmpeg -v error -i clip.mp4 -vf "freezedetect=n=0.001:d=0.5" -map 0:v -f null -
```

`freezedetect` logs segments where the picture is static. Some freezes are legitimate (paused
game); an unexpected freeze at the clip start usually means the first frames were replayed or
the ring returned duplicate packets.

### Audio waveform and sync

```bash
ffmpeg -v error -i clip.mp4 -af "astats=metadata=1:reset=1" -f null - 2>&1 | tail -n 40
```

Look for `Peak level` ≈ 0 dBFS (clipping) or `-inf` (silence) and for a DC offset. For sync,
record a 1 Hz click and compare the first click's timestamp in the decoded video and audio
streams.

## Golden-file tests

Commit 3 short clips (2 s each) produced by the pipeline:

1. static colour, no audio
2. motion + tone, both streams
3. clip that crosses a resolution-constrained epoch boundary (must fail to be produced, or be
   split)

Run the checks above on every CI build against the **current** muxer output, not the committed
files — the committed files are references for expected `ffprobe` JSON.

## Thresholds to treat as failures

| Condition | Verdict |
| --- | --- |
| `ffmpeg -f null -` prints anything | fail |
| first video frame not keyframe | fail |
| `|a_start - v_start| > 1/fps` | fail |
| duration off by > 2 frames | fail |
| decode errors | fail |
| clip < 0.5 s or 0 bytes | fail (return NoData) |
| peak level 0.0 dBFS sustained | warn (clipping) |
| audio duration differs > 50 ms | fail |
