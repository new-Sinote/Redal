# Step 2 gate report — blocked: the NVIDIA Media Foundation encoder will not read D3D11 surfaces

Date: 2026-12-11. Machine: RTX 5070 12 GB, driver 596.49, Windows 11 Pro 26300 x64.

Labels: **Verified** = produced by a command in this session and its output was read.
**Reported** = a document or third party says so, not reproduced here.
**Unverified** = believed, not measured.

## The gate question

> Does the hardware H.264 MFT accept the capture device's textures with no CPU frame copy?

**Answer: no. Verified — the gate fails on this machine.**

Zero-copy through Media Foundation is **not available here**. Per the Step 2 instruction
("If the MFT refuses the capture device's textures, STOP and report options (including native
NVENC) with evidence — Do not add a hidden CPU copy to make it work"), the step stops at this
gate.

## What is built and working

| Piece | State |
|---|---|
| `crates/probe/src/gpu.rs` — `GpuContext` (D3D11 `BGRA_SUPPORT \| VIDEO_SUPPORT`, multithread protected), `Nv12Converter` (video processor, 4 rotating NV12 output textures, BT.709 studio output) | **Verified**: runs, `assert_nv12()` passes on all slots |
| `crates/probe/src/encoder.rs` — `GpuEncoder`: async unlock, DXGI device manager on the same device, `MFT_MESSAGE_SET_D3D_MANAGER`, input type cloned from the MFT's own offer list, `MFCreateDXGISurfaceBuffer` samples, non-blocking event pump, drain | **Verified**: configures, reaches `ProcessInput` |
| `crates/probe/src/capture.rs` — `WgcSource` refactored to take a caller-owned `ID3D11Device`, so capture and encode share one device; non-blocking `try_next()`; Step 1 `capture()` pacing probe now runs on `GpuContext` | **Verified**: monitor 2560×1440 frames arrive as `ID3D11Texture2D` on that device |
| `probe d3d-input` — surface/codec acceptance matrix | **Verified**: see below |
| `probe zero-copy [secs] [title\|--monitor]` — the gate command (60 Hz tick loop, static-scene re-submit, keyframe/GOP accounting) | **Verified**: runs and reports the refusal; cannot proceed past it |

## Measurement: every D3D11 surface shape is refused

The MFT is **NVIDIA H.264 Encoder MFT**. All of the following are **Verified** by
`probe d3d-input` and `probe zero-copy`:

| Finding | Result |
|---|---|
| `MF_SA_D3D11_AWARE` on the transform | `TRUE` |
| `MFT_MESSAGE_SET_D3D_MANAGER` (device manager on the `ID3D11Device`) | accepted (returns `S_OK`) |
| Input types offered *after* the manager is attached | NV12, 420O, ARGB32 (HEVC MFT adds P010, etc.) |
| `SetInputType` with the MFT's own offered NV12 / ARGB32 type | accepted |
| `MFCreateDXGISurfaceBuffer` + `SetCurrentLength(GetMaxLength())` | both succeed (error text proves the failing call is `ProcessInput`) |
| `ProcessInput` — video-processor NV12 (`RENDER_TARGET\|VIDEO_ENCODER`), 1920×1080 | **`0xC00D6D76` MF_E_UNSUPPORTED_D3D_TYPE** |
| `ProcessInput` — raw decoder-shaped NV12 (`D3D11_BIND_DECODER`) | **`0xC00D6D76`** |
| `ProcessInput` — WGC pool texture, BGRA, `MFVideoFormat_ARGB32` | **`0xC00D6D76`** |
| Same NV12 surface against the **HEVC** MFT | **`0xC00D6D76`** |
| Same NV12 surface against the **AV1** MFT | **`0xC00D6D76`** |
| Creating NV12 with `RENDER_TARGET\|DECODER` | `E_INVALIDARG` (not even allowed on this device) |
| Message order manager→types vs types→manager | identical refusal (both tested) |
| Step 1 system-memory path after all changes | **unchanged**: 180 frames → 180 packets, 52,898 B — identical to Probe A2 |

Ruled out by measurement, not by argument: surface bind flags (7 combinations), texture misc flags
(shared / keyed-mutex), the media type (offered vs hand-built), the order of the device-manager
message, the device object handed to `ResetDevice` (`ID3D11Device` and `IDXGIDevice`), sample
buffer length, the codec (H.264 / HEVC / AV1), and the input format (NV12 / ARGB32).

The video processor is not the cause: a plain WGC BGRA texture with ARGB32 fails the same way.
The capture device is not the cause: capture and the MFT share one device by construction.

## Environment evidence for the options

| Item | Value | Label |
|---|---|---|
| `C:\Windows\System32\nvEncodeAPI64.dll` | present, file version 32.0.15.9649 | **Verified** |
| Driver NVENC API | ffmpeg logs `Loaded Nvenc version 13.0` | **Verified** |
| GPU NVENC codecs | H.264 / HEVC / AV1 (`probe encoders`, 3 hardware MFTs) | **Verified** |
| ffmpeg `h264_nvenc` | fails in this ffmpeg build (needs API 13.1, driver exposes 13.0) — a build mismatch, not a driver fault | **Verified** |

## Options

### A. Native NVENC SDK (`nvEncodeAPI64.dll`) — recommended

Give NVENC the D3D11 texture directly (`NV_ENC_DEVICE_TYPE_DIRECTX11`,
`NV_ENC_INPUT_TEXTURE` + `nvEncodeAPICreateInstance`). This is the path OBS and ffmpeg use.

- Evidence it can work here: DLL present, API 13.0, GPU advertises all three codecs (above).
- Cost: an FFI layer (roughly 600–900 lines of `unsafe` with `// SAFETY:` per boundary) or an
  audited crate — which then needs the `cargo-deny` license check and a maintainer review.
  Must bind to the **13.0** struct version this driver exposes.
- Risk: medium and well-trodden; the whole GPU-resident design (WGC → video processor → texture)
  stays exactly as built. Only the encoder attachment changes.
- Not measured yet: whether our own FFI path produces packets — that is the new gate.

### B. D3D9 / DXVA2 device manager for the MF MFT

The MF encoder may be DXVA2-based despite advertising D3D11 awareness. Would need a D3D9Ex device
plus `DXVA2CreateDirect3DDeviceManager9`, and a D3D11→D3D9 shared-surface handoff (an extra GPU
copy on the hot path).

- **Unverified** — not attempted; roughly 100 lines of new FFI to even learn the answer.
- Risk: high; legacy API, extra copy, and it may fail for the same reason.

### C. CPU readback into the MFT

Explicitly forbidden by the Step 2 instruction. Listed only so the rejection is on record.

### D. Software encode (MF x264)

Fails the hardware-encode requirement (§10.3). Rejected.

## What Step 2 still owes (deferred by this gate, not silently skipped)

1. 1080p60 capture → muxide MP4 recording path.
2. §6 benchmark harness: ≥5 min CPU / GPU-encoder / RAM baselines.
3. A first PresentMon run (no clipper vs recording) — **PresentMon is not installed** on this
   machine, so this cannot run yet.
4. The 54.1 fps pacing re-measurement against a known-refresh-rate animated source (164 Hz
   monitor, 6.10 ms interval; 16.67 ms `MinUpdateInterval` ⇒ quantisation to 18.3 ms is the
   standing hypothesis).
5. The static-scene policy test (fixed 60 Hz tick + last-frame re-submit + bounded GOP). The code
   is written; it cannot be measured without a working encode path.
6. `LICENSE-MIT` / `LICENSE-APACHE` and the README license wording.

## Quality gates on this tree

`cargo fmt --all --check` exit 0 · `cargo clippy --workspace --all-targets -- -D warnings` exit 0 ·
`cargo nextest run --workspace` 2 passed · `cargo deny check licenses bans sources` →
`bans ok, licenses ok, sources ok` · `cargo machete .` clean. All **Verified**.

## Open questions (one batch)

1. Approve option A (native NVENC) — this changes the encoder provider named in §9, so it needs an
   explicit decision.
2. H.264 default, or AV1 default (this GPU encodes all three)?
3. Should the MF MFT stay behind the encoder trait as a fallback for other machines, or be dropped?
4. PresentMon is absent: approve a portable download (no install) for the §6 baseline, or defer the
   benchmark to Step 3?
