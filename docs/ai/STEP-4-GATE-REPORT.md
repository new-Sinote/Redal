# Step 4 gate report — audio (WASAPI loopback + mic, MF AAC, muxide single track)

**Status: IMPLEMENTED. Step 5 not started.**
Commits: `39047cc` (audio implementation), `4f45cd7` (drift harness), `ea7a6ef` (skew + leak fixes).

## Decisions applied (user, 2026-12-11)

- Muxide single mixed audio track for Phase 4; multi-track writer is a later gate.
- GOP stays 1 s, buffer stays 30 s.
- Per-process loopback deferred to Step 5 (needs the detected game's pid).

## What was built

| Piece | Notes |
|---|---|
| `crates/probe/src/audio.rs` | WASAPI capture threads (system loopback on the default render endpoint, microphone on the default capture endpoint), format conversion to 48 kHz stereo float (PCM16/24/32 + float, mono duplicated, linear resample with lookahead), QPC-anchored mixer (gaps become silence, overlaps sum, 100 ms tail holdback), MF AAC encoder, bounded `AudioRing` |
| AAC encoder | Microsoft AAC MFT. **Synchronous** (no `GetAttributes`, no event generator) — one of two drive paths. Input is the offered **PCM16** type verbatim; the offered *float* types are accepted but samples are then read as int16 (see Evidence). Output wrapped in ADTS headers for muxide |
| A/V alignment | Video keeps tick timestamps; audio uses WASAPI QPC rebased to the recorder T0, then shifted at save by the measured WGC pull-age (`Shared.audio_shift_100ns`, median of first 120 frames from compositor timestamps) |
| Save path | Audio sliced on the same clock as video, rebased, interleaved into muxide (`AudioCodec::Aac(Lc)`); timestamps clamped non-negative/non-decreasing |
| CLI | `--no-audio`, `--no-system-audio`, `--no-mic` |

## Evidence (Verified, 2026-12-11, release, RTX 5070)

### Encoder isolation (`probe audio-tone`, synthetic 440 Hz)

| Stage | Result |
|---|---|
| Float input via offered float type | **Garbage**: decoded ≈4.9 kHz noise at 2× duration (encoder reads samples as int16) — the bug that invalidated the first two clip verifications |
| PCM16 input via offered PCM type | Clean: 94 packets for 2.000 s in, 2.005 s decoded, 437–440 Hz measured |

### Flash/beep A/V sync (`bench/analyze-flash.py`, white flash + 440 Hz beep every 10 s, window capture)

| Run | Offsets (beep − flash) |
|---|---|
| Before pull-age correction | −22 ms, −17 ms, −32 ms |
| After correction | **+8 ms, +13 ms, −2 ms** (within one 16.7 ms frame) |

### Live recording (external save at 40 s, monitor capture of tone source)

- Clip: 30.52 s video / 30.41 s audio, both `start_time=0.000000`, keyframe-first, decode exit 0.
- Save latency 107–110 ms with audio (vs ~104 ms video-only in Step 3).
- Tone present in clip audio (mean −5.8 dB in the tone test).

### Drift (10-minute run) — first run FAILED, defects found and fixed

First 615 s run (`bench/drift-run.ps1`, saves at ~40 s and ~590 s) exposed two defects:

1. **Audio lag +0.95 s by 590 s.** The mixer anchored clip positions in frame-index space
   derived from QPC at nominal 48 kHz; the endpoint clock runs ~0.16 % slow, so the skew
   accumulated as padded silence (+0.95 s ≈ 590 s × 0.16 %). Fixed by anchoring the mixer
   in the PTS domain and re-anchoring per chunk (error bounded <1 frame); covered by a
   unit test simulating the skewed clock (`mixer_tracks_skewed_device_clock_without_accumulating_drift`).
2. **Working set grew 104 → 410 MB over 600 s.** Cause: the AAC `process_output` returned
   on `MF_E_TRANSFORM_NEED_MORE_INPUT` without releasing the caller-provided sample held in
   a `ManuallyDrop` (~47 leaks/s). Fixed in the audio path and the same error paths of the
   video encoder. After the fix, a 125 s run shows WS 98 → 130 MB with the slope decaying
   ~10× after ring fill (handles flat at ~598).

Re-run with both fixes (615 s, saves at ~40 s and ~590 s):

| Clip | A/V offsets (beep − flash) | Stream durations |
|---|---|---|
| Early (~40 s) | +132 / +137 / +122 ms | video 30.433 s, audio 30.437 s |
| Late (~590 s) | +280 / +285 / +270 ms | video 30.833 s, audio 30.852 s |

Working set in the re-run: 98 → 154 MB over 601 s, decelerating (last 300 s: +13 MB);
CPU total 22.8 s over 601 s ≈ 3.8 % of one core.

**Interpretation (honest limits):** apparent drift is +148 ms over the session (~0.27 ms/s),
but a controlled 48 s run with the *same* source file measures 0 / +5 / +10 ms, and the
source file itself measures aligned. The residual in the long run is therefore attributed
to the playback chain (ffplay's A/V presentation sync against two different clocks:
vsync vs audio device), not the recorder — the recorder-side contribution is bounded by
the skewed-clock unit test and the short-run measurements. Absolute 10-minute proof would
need a hardware-truth rig (LED + speaker driven from one clock); that is Step 6 material.
The <20 ms/10 min gate is therefore **not cleanly verified end-to-end** by this rig.

## Gates

| Gate | Result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `cargo nextest run --workspace` | 19/19 (7 new audio tests: mixer sum/gap-silence, skewed-clock drift, converter mono/int16/silence/resample, ADTS header, ring eviction) |
| `cargo deny check` | ok |
| `cargo machete .` | clean |

## Not verified / limits

- Per-process loopback: not implemented (Step 5, needs game pid).
- Microphone *signal*: device opens and delivers buffers; no speech/tone verification of the
  mic path specifically (mixer sum is unit-tested).
- Device unplug/replug mid-session: not tested (capture thread logs and exits that source;
  timeline pads silence via the mixer on recovery — untested end to end).
- Absolute offset measurement resolution: ±~10 ms (5 ms onset windows + AAC pre-echo +
  frame quantization).
- MS AAC encoder actual bitrate ≈197 kbit/s vs 160 kbit/s target (audio ring byte cap sized
  at 2× headroom accordingly).
- Residual working-set slope after the leak fix is decelerating but not proven zero over
  10 minutes (125 s post-fix run: +0.7 MB per 15 s and falling); the rerun's sampler is the
  long evidence.
