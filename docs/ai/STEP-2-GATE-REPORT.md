# Step 2 gate report - VERIFIED: zero-copy GPU-resident encode works

**Status:** gate passed on 2026-12-11. The earlier negative finding in this file
("the NVIDIA Media Foundation encoder will not read D3D11 surfaces") is **RETRACTED**. It was our
bug, not a driver or hardware limitation.

## Decision request (non-interactive; recommended default stated)

1. **Approve Step 3** (the §6 benchmark harness is already built and running, see below).
   Recommended: yes.
2. **Option A (native NVENC) stays NOT approved.** Its approval condition was "the control fails or
   cannot run". The control worked, and the direct Media Foundation path now works. The MF provider
   remains the single provider; no `nvEncodeAPI64.dll` loading, no new crate, no vendored headers.
   Recommended: keep as is.
3. **Accept the measured shape**: 1080p60, 12 Mbit/s, 1 s GOP (60 frames), NV12 on the encoder's own
   device, no CPU readback. Recommended: accept for Step 3.
4. **Decide the clip trigger path next** (Step 4): the ring buffer currently buffers encoded packets
   in memory only; disk spooling is not written yet. Recommended: defer to Step 4 as planned.

## The gate question

Can the NVIDIA Media Foundation H.264 MFT accept an `ID3D11Texture2D` (NV12) directly, so the
capture → convert → encode path keeps every frame on the GPU?

**Answer: yes. Verified on this machine, this driver, this build.**

## Root cause of the previous failure

`GpuEncoder::new` (and therefore `probe zero-copy`) never called `MFStartup`. The MFT activated, the
media types negotiated, and `SetInputType` returned `S_OK` - but the DXGI device manager could not
hand the device to the MFT, and the first `ProcessInput` failed with
`MF_E_UNSUPPORTED_D3D_TYPE` (`0xC00D6D76`), which reads as a driver/hardware limitation and is not.

One-line fix: `MFStartup(MF_VERSION, MFSTARTUP_FULL)` before the device is created, paired with
`MFShutdown` at the end. After it, every wiring variant that was previously refused is accepted:

| Wiring | Before `MFStartup` | After |
|---|---|---|
| baseline (manager after types) | `0xC00D6D76` | **ACCEPTED** |
| manager-first | `0xC00D6D76` | **ACCEPTED** |
| control's exact media types | `0xC00D6D76` | **ACCEPTED** |
| no pixel-aspect-ratio | `0xC00D6D76` | **ACCEPTED** |
| wait for `METransformNeedInput` | `0xC00D6D76` | **ACCEPTED** |
| skip BEGIN_STREAMING | `0xC00D36B5` | `0xC00D36B5` (correctly required) |

So the media types, device flags, bind flags, sample construction, message order and the async
contract were never the problem. They are all irrelevant to this failure, which is why the earlier
bisect found nothing.

## Second bug found while measuring: a 10x clock error

`zero_copy` built its tick from `Duration::from_nanos(10_000_000_000 / FPS)`, which is 166.7 ms, not
16.7 ms. The "fixed 60 Hz cadence" policy was therefore running at 6 Hz: 60 frames in 10 s, 600
duplicates of the same picture, and a 1 s of stream time spread over 10 s of wall clock. Fixed to
`1_000_000_000 / FPS`. This would have silently produced 10x-slow clips in the shipped product.

Also fixed: the idle branch of the loop was draining the WGC frame pool and discarding the frames,
so the next tick found nothing and re-submitted the previous texture (546 of 600 frames duplicated).
The pool is now left alone between ticks.

## The control experiment (this is what forced the retraction)

1. `mmozeiko/wcap` (Unlicense / public domain) was cloned to `tools/wcap` - outside the repo, not
   vendored, no code copied in - and built with the local MSVC wrapper.
2. Scripted run (`tools/control-wcap.ps1`): `ffplay` fullscreen `testsrc2` 1920x1080@164 as the
   animated source, wcap configured `HardwareEncoder=1`, `VideoCodec=H264`, `VideoProfile=High`,
   1920x1080, 60 fps, 12000 kbps, audio off.
3. Result: `C:\Users\Me\Videos\20261211_150957.mp4`, 14,405,275 B, `h264/High/1920x1080`,
   `nb_frames=572`, ~59.97 fps, decoder exit 0 with zero error lines, `utilization.encoder` 6-9 %,
   wcap CPU 0.86 s for the whole run. **The third-party control records successfully through NVENC.**
4. The control goes through `IMFSinkWriter` + `MF_SINK_WRITER_D3D_MANAGER`. Reproducing that route
   byte for byte in `probe sink-path` accepted our own NV12 textures in all four device/bind
   combinations and produced decodable 1920x1080 frames.
5. Re-diffing the direct route against it produced identical negotiated types, identical sample
   construction, identical manager - and the only remaining difference was the missing platform
   start. That is the fix above.

Note: `IMFSinkWriter` reports encoder errors asynchronously. `WriteSample` returns `S_OK` for a
surface the encoder will reject; the real `0xC00D6D76` only appears at `Finalize`. A half-size
texture is "accepted" by `WriteSample` for the same reason. Never treat `WriteSample` `S_OK` as
proof of acceptance.

## Verified measurement after the fix

`probe zero-copy 10` against the primary monitor (2560x1440) showing a full-screen 164 Hz animated
source, 10 s:

```
capture   : primary monitor (2560x1440)
encoder   : NVIDIA H.264 Encoder MFT
d3d11 mft : aware+manager=true  input accepted=true
nv12 slots: 4
captured  : 552 WGC frames in 10.02 s
submitted : 600 (duplicate 48, dropped tick 0)
packets   : 600  keyframes 10  max GOP 60 frames
pts span  : 9.983 s (encoder timestamps)
bytes out : 14991516 (11.97 Mbit/s)
verify    : input buffer wraps our NV12 texture = true
time ms   : pump 156  pull 83  convert 21  submit 190  (total 449)
```

- **Zero-copy, Verified:** the sample's DXGI buffer was unwrapped with `IMFDXGIBuffer::GetResource`
  and compared by pointer to the texture we submitted - same object. No `Map`, no staging texture,
  no readback anywhere on the path.
- **Throughput, Verified:** 552 real captures into 600 encoded frames - the 48 duplicates are the
  animated source presenting at 55 Hz against a 60 Hz tick, which is expected.
- **File, Verified:** muxide wrote `target/probe-zero.mp4`; `ffprobe` reports
  `h264/1920x1080/60-1`, `nb_read_frames=600`, `duration=9.999956`, 14,994,683 B. Full decode with
  `ffmpeg -f rawvideo -pix_fmt yuv420p NUL` exits 0 with zero error lines, and the decoded luma
  varies frame to frame (126.28 -> 123.17), so it is real moving content, not a frozen frame.
- **GOP, Verified:** 10 keyframes over 600 frames, max GOP 60 = exactly 1 s at 60 fps.
- **Cost, Verified (bench harness):** the recorder process averaged **6.2 % of one CPU core**
  (peak 11.7 %), **90.3 MB** working set, **7.1 % GPU encoder** utilisation (peak 8 %) over 14 s.
  Total in-loop CPU work measured inside the probe: 449 ms of 10 s.

## Item 5(a) - the 54.1 fps re-measure, answered

Ran `probe capture` against a fully animated 1920x1080@164 `testsrc2` source on the 164 Hz primary
monitor:

```
frames    : 330
span      : 5.982 s
effective : 55.0 fps
gap ms    : min 18.2  mean 18.2  max 18.2
non-black : 100.0% of sampled pixels
```

`min = mean = max = 18.2 ms` on animated content is a quantised clock, not content-driven pacing.
18.2 ms is 3 x 6.10 ms of a 164 Hz panel, i.e. WGC is delivering every third vblank regardless of
what is on screen. **The 54.1 fps figure was DWM/WGC quantisation, not the source content.**
This is consistent with the earlier 16.67 ms `MinUpdateInterval` observation.

## Item 5(b) - static-scene policy, now measured

The policy is: a fixed 60 Hz tick advances timestamps regardless of capture, the last NV12 texture is
re-submitted when WGC delivers nothing, and `MF_MT_MAX_KEYFRAME_SPACING` bounds the GOP in frames.

Measured in the run above: the source presented at 55 Hz, so 48 of 600 frames (8 %) were
re-submissions of the last texture, and the encoder still produced 1 s GOPs and a correct 9.98 s
timeline. **Verified for the "some ticks have no new frame" case.**

**Not verified: a truly static screen for minutes.** No run yet where WGC stops delivering
altogether. The residual risk is unchanged from the design note: if WGC stops delivering *and* the
tick loop stalls for any reason, the GOP grows in wall-clock time up to the frame cap. The frame cap
(60) means the worst case is bounded at 1 s of stream time, not unbounded; the open question is what
the *display* timestamps look like across a long freeze. This needs a deliberate 2-5 minute static
run before the buffer is trusted for real play sessions.

## Benchmark harness and PresentMon

- **PresentMon 2.6.1** (tag `v2.6.1`), portable x64 exe from the official Intel `GameTechDev/PresentMon`
  GitHub release, downloaded to `tools/presentmon/PresentMon-2.6.1-x64.exe` (**outside** the repo,
  `tools/` is git-ignored; never committed).
  - size 980,320 B
  - **SHA-256 `809C339627136CB618B1C702A330045614D90BED42A9A4C74F0D817D8142845A`**
  - Authenticode status `Valid`, signer `CN=Intel Corporation, O=Intel Corporation, S=California, C=US`
- **`bench/harness.ps1`** (dev tooling, never shipped). Per run it writes two CSVs into
  `bench/results/` (already git-ignored): PresentMon frame timing, and one row per second of
  CPU seconds, CPU % of one core, working set, private bytes, thread count, GPU utilisation,
  GPU **encoder** utilisation and GPU memory. Rows are appended and flushed one at a time, so a
  long session that is killed keeps every sample it took. `-Seconds 0` means "until Ctrl+C".
- **Validated, Verified:** a 5 s run against `ffplay` produced 416 PresentMon frame rows
  (avg `MsBetweenPresents` 11.93 ms) and 5 sampler rows; a 14 s run against `probe zero-copy`
  produced the recorder cost figures quoted above.

## What was not run, and why

- **No real game, no anti-cheat title.** As instructed, VALORANT was never launched. All measurements
  use `ffplay testsrc2`, a repeatable synthetic animated source.
- **No clipper-vs-clipper comparison.** Medal and OBS (NVENC) comparisons are Step 6 work, and no
  baseline exists in `bench/results/` yet.
- **No long static-scene run** (see 5(b)).
- **No `CODECAPI_AVEncVideoForceKeyFrame` clip-start forcing** - deferred to Step 3/4 as planned;
  the current path relies on the 1 s GOP for clip alignment.
- **HEVC and AV1 not encoded** through this path. The MFTs enumerate and the H.264 path is verified;
  the other two remain UNTESTED by design.

## Providers (§9)

One provider on this machine: **Media Foundation hardware MFT (NVIDIA H.264/HEVC/AV1)**. The MF
provider is the product path. The AMD/Intel MFT path is the same code and remains **UNTESTED** - no
such hardware here. Native NVENC (`nvEncodeAPI64.dll`) is **not** added; the MF provider covers the
NVIDIA device and keeps the codec behind the same interface.

## Quality gates on this tree

| Gate | Result |
|---|---|
| `cargo fmt --all --check` | pass (clean) |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass, zero warnings |
| `cargo nextest run --workspace` | 2 tests, 2 passed |
| `cargo deny check` | advisories ok, bans ok, licenses ok, sources ok |
| `cargo machete .` | no unused dependencies |

Diagnostic scaffolding used for the bisect (`wcap-path`, `sink-path`, `direct-bisect`, the `Wiring`
knobs, `surface_sample`) was removed after the fix; the winning wiring is the only path left.

## Open questions

1. **Long static scene** - run 2-5 minutes of a frozen screen before trusting the buffer. Recommended
   default: do it at the start of Step 3, since the harness is ready.
2. **Duplicate-frame bitrate** - re-submitting the last texture costs real bits (48/600 frames, 8 %).
   With 1 s GOP that is acceptable. Recommended: keep, revisit only if a static clip looks
   bitrate-starved.
3. **Ring buffer residency** - the buffer is in memory only. Recommended: keep, it is Step 4.
