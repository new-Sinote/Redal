---
name: windows-native-media
description: Native Windows capture, GPU and hardware encoding for Rust — Windows Graphics Capture, DXGI Desktop Duplication, D3D11 interop, BGRA→NV12 without CPU copies, Media Foundation hardware encoders (NVENC / AMF / Quick Sync via MFT), WASAPI system and per-process loopback plus microphone, COM/WinRT lifetime and HRESULT discipline. Use for any screen-capture, frame-conversion, encoder-discovery, encoder-configuration or audio-capture work in Rust on Windows, and when a capture or encode path fails, stalls or drops frames.
---

# Windows Native Media (Rust)

Everything here is **Windows-platform C APIs** reached through the `windows` / `windows-core`
crates (or raw FFI). There is no cross-platform shortcut that meets this project's budget:
a clip recorder must move frames GPU→GPU→encoder with zero CPU readbacks.

## Documentation protocol (mandatory)

Before writing code against a Windows API you have not used in this exact form:

1. Search the Microsoft Learn MCP (`learn.microsoft.com/api/mcp`) for the interface name, then
   read the **full** reference page — parameters, return values, remarks, minimum OS.
2. Read the paired conceptual page (e.g. *Screen capture* for WGC, *Media Foundation
   Transforms* for MFTs). The Remarks section is where the real constraints live.
3. Check the minimum supported client for the exact overload (WGC has 1809 / 1903 / 2004
   tiers; process-loopback audio is 2004+).
4. Do not trust blog posts, Stack Overflow, or this skill over the current Learn page. When
   they disagree, the Learn page wins and the discrepancy should be noted in a code comment.

Authoritative entry points:

| Area | URL |
| --- | --- |
| Windows Graphics Capture | `https://learn.microsoft.com/windows/uwp/audio-video-camera/screen-capture` |
| `Windows.Graphics.Capture` namespace | `https://learn.microsoft.com/uwp/api/windows.graphics.capture` |
| DXGI Desktop Duplication | `https://learn.microsoft.com/windows/win32/direct3ddxgi/desktop-dup-api` |
| D3D11 video processing | `https://learn.microsoft.com/windows/win32/medfound/d3d11-video-processing` |
| Media Foundation Transforms | `https://learn.microsoft.com/windows/win32/medfound/media-foundation-transforms` |
| Hardware MFT enumeration | `https://learn.microsoft.com/windows/win32/medfound/hardware-mfts` |
| WASAPI loopback | `https://learn.microsoft.com/windows/win32/coreaudio/loopback-recording` |
| Process loopback | `https://learn.microsoft.com/windows/win32/coreaudio/process-loopback-capture` |
| COM in Win32 | `https://learn.microsoft.com/windows/win32/com/component-object-model--com--portal` |

## Non-negotiables

1. **No CPU frame copies on the hot path.** Capture surface → (GPU convert) → encoder texture.
   `Map`/`UpdateSubresource` from a capture texture is a design bug, not an optimization.
2. **Every capture frame is `Close`d promptly.** WGC frame pools hand out a bounded number of
   buffers; not closing stalls delivery silently.
3. **Every `HRESULT` is checked** and every `ComPtr`/interface is released in reverse order of
   acquisition, including on every error path.
4. **COM apartment is explicit.** Call `CoInitializeEx`/`RoInitialize` once per thread, and
   never marshal an STA object to a worker thread. WGC/WinRT prefers MTA for capture threads.
5. **Device loss is a normal event**, not an exception: `DXGI_ERROR_DEVICE_REMOVED`,
   `DXGI_ERROR_DEVICE_RESET`, `DXGI_ERROR_ACCESS_LOST`, driver update, resolution change,
   monitor hot-plug, RDP session, fullscreen-exclusive game.
6. **Hardware encoder capability is discovered, never assumed.** Enumerate and probe; keep a
   software/fallback path selectable at runtime.

## Reference map

| File | Covers |
| --- | --- |
| `references/wgc-capture.md` | Frame pool lifecycle, sessions, resize, cursor, recovery |
| `references/dxgi-duplication.md` | Desktop Duplication, access loss, differences from WGC |
| `references/d3d11-gpu.md` | Device creation, BGRA→NV12, video processor, hybrid GPUs |
| `references/mf-encoders.md` | MFT discovery, async MFTs, D3D manager, codec config |
| `references/wasapi-audio.md` | System/process loopback, mic, formats, QPC timestamps |
| `references/com-winrt-safety.md` | HRESULT patterns, lifetimes, threading, safe wrappers |
| `references/triage.md` | Symptom → cause table for capture/encode/audio failures |

## Capture: choose the path

| Requirement | Use |
| --- | --- |
| Per-window capture, modern Windows 10 1809+ | **WGC** (`GraphicsCaptureItem`) |
| Full-monitor, lowest latency, Win8.1+ | **DXGI Desktop Duplication** |
| Borderless-fullscreen game, exclusive fullscreen | Desktop Duplication (WGC fails or shows a black frame on many exclusive-fullscreen titles) |
| Protected/DRM content | Neither — it is black by design; do not inject hooks |
| Cross-GPU laptop (iGPU panel, dGPU game) | WGC with the item's device, or Duplication on the game's output; see `d3d11-gpu.md` |

Ship WGC as the primary path and Duplication as the fallback, behind one `CaptureSource`
trait so the encoder pipeline never learns which is active.

## The shape of a correct capture→encode frame

```text
WGC frame / Duplication surface   (ID3D11Texture2D, BGRA8, GPU)
        │  same D3D11 device + immediate context
        ▼
VideoProcessorBlt → NV12 texture (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE)
        │  no Map(), no staging texture
        ▼
MFCreateVideoSampleFromSurface / MFCreateDXGISurfaceBuffer
        │  IMFMediaBuffer holds the texture reference
        ▼
IMFTransform::ProcessInput   (hardware MFT, DXGI device manager attached)
        │  async: METransformNeedInput / METransformHaveOutput
        ▼
ProcessOutput → IMFSample (encoded bitstream, 100ns timestamps)
        ▼
Encoded-packet ring buffer  →  see the realtime-media-pipeline skill
```

The boundary between this skill and `realtime-media-pipeline` is the **encoded `IMFSample`**.
Nothing above that line should know about GOPs, ring buffers or MP4; nothing below it should
touch D3D11 or WASAPI directly.

## Core rules that prevent the classic bugs

**WGC**
- Create `Direct3D11CaptureFramePool` and the session on the *same* `ID3D11Device` that will
  convert the frames. Cross-device copies are the usual cause of "works but drops to 20 fps".
- Handle `FrameArrived` on one serialized callback (`CreateFreeThreaded` or a dedicated
  dispatcher); never hold more unfreed frames than the pool has buffers, and close each frame
  exactly once.
- On `SizeChanged`, call `Recreate` from the `FrameArrived` handler, inside a lock, or the pool
  throws `E_ACCESSDENIED`/deadlocks.
- `GraphicsCaptureSession.IsSupported()` gates the API; `IsCursorCaptureEnabled` is 1903+.
- Ask for the smallest frame you can encode: set `MinUpdateInterval` when capturing a monitor
  you will encode at 30/60 fps.

**D3D11**
- Create with `D3D11_CREATE_DEVICE_BGRA_SUPPORT` (required for WGC interop) and prefer
  `D3D11_CREATE_DEVICE_VIDEO_SUPPORT` for the video processor path.
- Flip-model / BGRA surfaces cannot be read with `Map`; use a video processor blit.
- `ID3D11Device` is thread-safe; `ID3D11DeviceContext` is **not**. One context per thread, or
  protect it. Encoders need the immediate context for internal work.

**Media Foundation**
- `MFStartup` once per process with `MF_VERSION`, pair with `MFShutdown`.
- Async MFTs require `MF_TRANSFORM_ASYNC_UNLOCK` before `SetInputType`.
- Attach the encoder to the capture device with `MFCreateDXGIDeviceManager` +
  `MFT_MESSAGE_SET_D3D_MANAGER`; otherwise every frame is copied to system memory.
- Output is usually **length-prefixed AVCC**, not Annex-B. Muxers for `avc1` want AVCC; some
  tools want Annex-B. Normalize at the muxer boundary, never mid-pipeline.

**WASAPI**
- Loopback capture is a *render* endpoint captured with `AUDCLNT_STREAMFLAGS_LOOPBACK`.
- Loopback is **not sample-rate converted**: you get the endpoint mix format (commonly
  48 kHz, 32-bit float, stereo). Convert once, in the audio thread, to your pipeline format.
- Every audio buffer carries a `pu64QPCPosition`; that is the only correct sync anchor.
- Per-process capture needs `ActivateAudioInterfaceAsync` with the process-loopback virtual
  device and `AUDIOCLIENT_ACTIVATION_PARAMS` (Windows 10 2004+).

## Verification (do not skip)

- Capture a known-content window at 1080p60 for 60 s; assert frame count ≈ expected ±1%,
  measure p99 frame interval, and confirm zero `Map` calls on capture textures.
- Run with the target game in **borderless** and **exclusive** fullscreen; record which path
  was used and whether it recovered on alt-tab.
- Force device loss (`dxcap`/driver restart, or unplug a secondary monitor); assert the
  recorder rebuilds within a bounded time and the ring buffer is not silently emptied.
- For audio, verify A/V start offset with `ffprobe -show_packets` (see
  `realtime-media-pipeline/references/verification.md`). A/V drift is measured, never eyeballed.

## Hardware notes for this project's target machine

RTX 5070 (Blackwell, driver 596.49) on an i5-14400F. The CPU has **no integrated graphics**,
so Intel Quick Sync is *not* available; AMD AMF is not present. NVENC is the only hardware
encoder. The code must still enumerate MFTs and fall back gracefully — never hardcode
"NVIDIA", and never assume a machine has any hardware encoder at all.

If you are unsure whether a vendor MFT supports a codec/profile/rate-control combination,
**enumerate and probe it** (`MFTEnumEx` + `SetOutputType` with a candidate `IMFMediaType`)
instead of guessing from the GPU name. See `references/mf-encoders.md`.
