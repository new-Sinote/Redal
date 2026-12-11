# Step 1 gate report — feasibility probes

Date: 2026-12-11. Scope: Step 0 (repo hygiene) and Step 1 (probes) only, per SuperPrompt §10.
Evidence labels: **Verified** = measured on this machine in this session; **Reported** = from
documentation/vendor, not measured here; **Unverified** = not tested.

## Verdict

**GO on Media Foundation**, with one condition that is Step 2's job: the probes proved
hardware H.264 encoding and WGC GPU-texture capture *separately*. The GPU-resident path
(capture texture → D3D11 NV12 → MFT with a DXGI device manager, no system-memory copy) is
**not yet proven**. If Step 2 cannot attach the encoder to the capture device, the fallback is
to report it and re-evaluate native NVENC — not to silently accept CPU copies.

## Step 0 gate — Verified

| Criterion | Evidence |
|---|---|
| Repo has history | `git init` at `C:\RustyMedal`; root commit `baf1c76` (42 files, 4,371 insertions); branch `main` |
| `cargo check` passes on the workspace | `cargo check -p probe` exit 0 (`Finished dev profile`) |
| Nothing secret is tracked | `git grep` for `gho_`, `github_pat_`, `sk-`, private-key headers → no matches; `.gitignore` excludes `.env*` |
| `.gitignore` excludes build/media | `/target`, `*.mp4`, `*.h264`, `/clips`, `/vault/`, `/design/`, `/.agents/`, `/.obsidian/` |
| Toolchain pinned | `rust-toolchain.toml` channel `1.100.1` (rustup auto-installed it); components rustfmt, clippy |
| Permissive licenses only | `cargo deny check licenses bans sources` → `bans ok, licenses ok, sources ok` |
| Quality gates | `cargo fmt --all` exit 0; `cargo clippy --workspace --all-targets -- -D warnings` exit 0; `cargo nextest run --workspace` 2 passed; `cargo machete .` clean |

## Probe A1 — encoder enumeration — Verified

`probe encoders` → `MFTEnumEx(MFT_CATEGORY_VIDEO_ENCODER, HARDWARE | SORTANDFILTER)`:

```
hardware video-encoder MFTs: 3
  1. NVIDIA AV1 Encoder MFT   -> activate ok
  2. NVIDIA H.264 Encoder MFT -> activate ok
  3. NVIDIA HEVC Encoder MFT  -> activate ok
```

An NVIDIA H.264 hardware encoder is exposed on driver 596.49 and activates. H.264 is the
default target; HEVC/AV1 remain optional (as required, they are discovered, not assumed).

## Probe A2 — hardware encode — Verified

`probe encode` drives the NVIDIA H.264 MFT as an async MFT (`MF_TRANSFORM_ASYNC_UNLOCK`,
`METransformNeedInput` / `METransformHaveOutput`) with 180 synthetic 1920×1080 NV12 frames
at 60 fps, system memory in, Annex-B out.

```
frames in : 180    packets : 180    bytes out : 52,898 (51.7 KiB)
```

ffprobe: `h264 / Main / level 4.2 / 1920x1080 / nb_read_frames=180`.
`ffmpeg -f h264 -i probe-a.h264 -f null -` → exit 0 (zero decode errors).
3 keyframes; output is Annex-B (4-byte and 3-byte start codes observed).

**Do not read the 6.0 s wall time as encoder latency.** The synthetic frame generator is a
CPU pixel loop (2,073,600 luma writes per frame); it dominates the run. Encoder throughput is
not yet measured and is not required by this gate.

## Probe B — WGC capture — Verified (window and monitor)

`probe capture [secs] [title|--monitor]`. Frames are taken as
`IDirect3DSurface → IDirect3DDxgiInterfaceAccess → ID3D11Texture2D`, i.e. GPU textures.
One staging read-back at the end is diagnostic only; it samples the frame to prove content.

| Target | Content rate | Frames / span | Effective | Gap min / mean / max | Non-black |
|---|---|---|---|---|---|
| Window 1219×832 | ~25 Hz repaint | 92 / 2.945 s | 30.9 fps | 18.2 / 32.4 / 90.9 ms | 100 % |
| Window 1219×832 | ~100 Hz repaint | 144 / 2.982 s | 48.0 fps | 18.2 / 20.9 / 54.5 ms | 100 % |
| Primary monitor 2560×1440 | ~100 Hz repaint | 163 / 2.994 s | 54.1 fps | 18.2 / 18.5 / 66.7 ms | 97.7 % |

Pacing follows the window's update rate: a **static** window delivered exactly **1 frame in
3 s** (96.5 % non-black), which is WGC's content-driven delivery, not a stall. With
`MinUpdateInterval` set to 166,667 (100 ns units ≈ 16.67 ms) the monitor path delivered
54.1 fps, mean interval 18.5 ms — close to, but not at, the 60 fps ceiling.

`GraphicsCaptureSession::IsSupported()` returns true. Every frame is closed exactly once; the
pool uses 2 buffers; capture and pool share the D3D11 device that the encoder will use.

## Probe C — muxing — Verified

`probe mux` sends the same hardware packets (Annex-B, as emitted) to `muxide 0.5.0`.

Output: 54,293-byte MP4. ffprobe: `h264 / Main / 1920x1080 / r_frame_rate=60/1 /
avg_frame_rate=60/1 / nb_frames=180 / duration=3.000000`.
`ffmpeg -i probe-c.mp4 -f null -` → exit 0; `nb_read_frames=180`; keyframes at 0.0, 1.0, 2.0 s
(GOP = 60 frames, 1 s). No PTS reordering problem occurred: the MFT emitted monotonically
increasing sample times, so `write_video(pts, data, keyframe)` was sufficient
(`write_video_with_dts` unused).

muxide accepts Annex-B directly and builds `avcC` from the first keyframe's SPS/PPS — no AVCC
conversion by us. Dependency weight with `default-features = false` is anyhow, serde (+derive),
serde_json (+itoa, memchr, zmij), thiserror ≈ 10 crates including 3 proc-macro crates. That is
heavier than an MP4 muxer needs; options are recorded below, not decided.

## Crates used (checked this session)

| Crate | Version | License | Used for |
|---|---|---|---|
| `windows` | 0.101.0 | MIT OR Apache-2.0 | Win32/WinRT/COM bindings (MF, D3D11, WGC) |
| `muxide` | 0.5.0 | MIT OR Apache-2.0 | MP4 muxing probe |

All transitive licenses pass `cargo deny` with the permissive allow-list.

## Unverified / not tested

- GPU-resident encode: capture texture → D3D11 NV12 (VideoProcessorBlt) → MFT with
  `MFT_MESSAGE_SET_D3D_MANAGER`. Probe A2 used system memory; Probe B never fed the encoder.
- Encoder throughput and latency (the A2 timing is generator-bound).
- 60 fps ceiling: requested 60, measured 54.1 fps on the monitor (interval quantization
  suspected, not diagnosed).
- Exclusive-fullscreen game capture; DXGI Desktop Duplication fallback; device loss.
- Audio (WASAPI) and A/V sync — Step 4.
- HEVC/AV1 encode paths (enumerated only).
- `cargo miri` on the probe (it does not execute Win32 calls; not meaningful here).
- Whether the project license should be `MIT OR Apache-2.0` — still the provisional value
  carried from the README.

## Options for the muxer (Probe C outcome)

1. Keep `muxide`: H.264 MP4 verified, Annex-B in, active maintenance. Cost: 10 crates.
2. Swap for a lighter, lower-level `mp4` crate later if dependency weight matters.
3. Minimal in-house muxer: full control of GOP/timecode layout, but it is real work (stco/co64,
   avcC, mdat interleave) and only worth it if a measured need appears.
   Recommendation: stay on muxide through Step 2; revisit at Step 3 if the dependency cost shows.

## Gotchas worth keeping

- `TimeSpan` is 100 ns units. 16.67 ms = `166_667`, **not** `16_666_667` (that is 1.67 s and
  silently caps capture at 0.6 fps). This exact mistake was made and measured here.
- `EnumWindows` returns FALSE when the callback stops enumeration; windows-rs maps that to an
  error with a zeroed last-error ("The operation completed successfully"). Use your own found
  flag, not the return value.
- `BOX`/`BOOL` lives at `windows::core::BOOL`, not `Win32::Foundation`, in `windows` 0.101.

## Recommended Step 2 scope (awaiting approval)

1080p60 monitor capture → BGRA→NV12 on the GPU → hardware MFT attached to the capture device →
playable MP4 for several minutes, plus the benchmark harness (baseline CPU/GPU/RAM and the
first PresentMon comparison). The single question Step 2 must answer is the one Probe A2 and B
left open: **does the encoder accept our GPU textures without a CPU copy?**
