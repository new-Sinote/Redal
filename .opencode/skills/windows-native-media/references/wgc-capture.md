# Windows Graphics Capture (WGC)

## Minimum versions

| Feature | Minimum |
| --- | --- |
| `Windows.Graphics.Capture` (window + monitor items) | Windows 10 1809 (17763) |
| `IsCursorCaptureEnabled` | Windows 10 1903 |
| `GraphicsCaptureItem.TryCreateFromDisplayId` | Windows 10 2004 / 11 |
| `IncludeSecondaryWindows`, `IsBorderRequired` | Windows 11 |

Always gate with `GraphicsCaptureSession::IsSupported()` and return a typed
`CaptureError::Unsupported` — do not silently fall back to a black frame.

## Object graph

```text
ID3D11Device ──► IDirect3DDevice (WinRT) ──► Direct3D11CaptureFramePool
                                                     │
GraphicsCaptureItem (window / monitor / display) ─────┼──► GraphicsCaptureSession
                                                     │
                                              FrameArrived ──► Direct3D11CaptureFrame
```

- `GraphicsCaptureItem` is created by:
  - `IGraphicsCaptureItemInterop::CreateForWindow(hwnd)` — most common for a game window.
  - `IGraphicsCaptureItemInterop::CreateForMonitor(hmonitor)` — whole monitor.
  - `GraphicsCaptureItem::TryCreateFromDisplayId` — modern Win11 displays.
- The interop interface lives in `Windows.Graphics.Capture.Interop.h` and is obtained with
  `RoGetActivationFactory(RuntimeClass_Windows_Graphics_Capture_GraphicsCaptureItem, IID_...)`.

## Creating the pool correctly

```rust
// 2 buffers: lowest latency that still lets one frame be processed while another arrives.
let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
    &d3d_device,        // IDirect3DDevice built from the SAME ID3D11Device
    DirectXPixelFormat::B8G8R8A8UIntNormalized,
    2,                  // numberOfBuffers
    item.Size()?,       // current item size
)?;

let session = pool.CreateCaptureSession(&item)?;
session.SetIsCursorCaptureEnabled(true)?;     // 1903+
session.SetIsBorderRequired(false)?;          // Win11 only — wrap in cfg/OS check
session.StartCapture()?;
```

Rules:

1. **One pool, one session, one `FrameArrived` handler.** Serialize the handler.
2. `CreateFreeThreaded` delivers on a system thread — good for recorders, but every callback
   must be re-entrancy safe.
3. Do not call `Recreate` from more than one thread; guard with a `Mutex<PoolState>`.
4. `session.Close()` and `pool.Close()` on stop; dropping without closing can leave the capture
   indicator on and leak a D3D device reference.

## Frame handling

```rust
let frame = pool.TryGetNextFrame()?;           // or from the event arg
let surface: IDirect3DSurface = frame.Surface()?;
let access: IDirect3DDxgiInterfaceAccess = surface.cast()?;
let texture: ID3D11Texture2D = access.GetInterface()?;   // GPU texture, BGRA8
// ... enqueue texture (ref-counted) to the converter ...
frame.Close()?;            // MUST happen, ideally right after the copy/enqueue
```

- `frame.SystemRelativeTime()` is the presentation time relative to `StartCapture`. Use it for
  the video timeline; do not use wall clock for frame timing.
- `frame.Close()` returns the buffer to the pool. Holding three frames with a 2-buffer pool
  deadlocks delivery.
- The texture is only valid while the frame is alive if you keep the frame; if you `Close`
  immediately, ensure the encoder/convert path has already taken its own reference (the
  texture is ref-counted, but the capture surface may be recycled — copy/blit before Close,
  or retain the frame until the blit completes).

## Resize and monitor changes

`SizeChanged` fires when the window changes size or moves monitors with different DPI.
The correct sequence, inside `FrameArrived`:

```rust
if frame.ContentSize() != current_size {
    pool.Recreate(&d3d_device, format, 2, frame.ContentSize())?;
    current_size = frame.ContentSize();
}
```

Recreating outside the frame callback, or while a frame is in flight, produces
`E_ACCESSDENIED` / stalls. After recreation, the encoder must re-configure its input size
(a new `IMFMediaType` with `MF_MT_FRAME_SIZE`), which for hardware MFTs usually means draining
and re-creating the encoder. Flag that as `PipelineEvent::FormatChanged`.

## What WGC will not capture

- DRM / protected content: black or an error. There is no supported bypass.
- Windows with `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)`: excluded by design.
- Some exclusive-fullscreen games: the item may return a black frame, or the window capture
  stops. Detect near-uniform black frames over N seconds and switch to Desktop Duplication.
- Elevated windows from a non-elevated process: the capture may be blocked; run at the same
  integrity level or capture the monitor instead.
- The capture indicator/border: Win11 lets you hide the border (`IsBorderRequired(false)`),
  but there is no supported way to hide the system capture indicator on Win10. Do not try.

## Timing and frame rate

- `pool.MinUpdateInterval` (100 ns `TimeSpan`) throttles delivery. For a 60 fps target set
  ~16_666_667; for 30 fps ~33_333_333. Leaving it at 0 captures at the compositor rate
  (often 60–240 Hz) and wastes encoder bandwidth.
- Duplicate frames still arrive; deduplicate by comparing `SystemRelativeTime` deltas and by
  a cheap 8×8 downsample hash if you need to suppress static content (only if the encoder is
  the bottleneck — normally let the encoder's frame-rate control handle it).

## Verification checklist

- [ ] `IsSupported()` checked, typed error otherwise.
- [ ] Pool/session created on the encoder's D3D device.
- [ ] Every `FrameArrived` closes its frame exactly once.
- [ ] `Recreate` tested at 100%→150% DPI and across two monitors with different refresh rates.
- [ ] Alt-tab, minimize, restore, and monitor unplug each recover without a restart.
- [ ] No staging texture / `Map` in the capture path (assert with a counter in debug builds).
