# DXGI Desktop Duplication (fallback path)

Use when WGC is unsupported, when the game runs exclusive-fullscreen, or as a cross-check when
WGC returns black frames. It duplicates one **output** (monitor), not a window.

## Acquire and lifecycle

```rust
// adapter → output → output1
let adapter: IDXGIAdapter = device_adapter;
let output: IDXGIOutput = adapter.EnumOutputs(i)?;
let output1: IDXGIOutput1 = output.cast()?;

let dup: IDXGIOutputDuplication = output1.DuplicateOutput(&device)?;
```

- Only **one** duplication per output across the whole system. A second call returns
  `DXGI_ERROR_NOT_CURRENTLY_AVAILABLE`.
- Duplication keeps the GPU in a "composed desktop" mode; it can add latency and can disable
  some display features. Release it when the recorder stops.

## Frame loop

```rust
match dup.AcquireNextFrame(16, &mut info, &mut resource) {
    Ok(()) => {
        let texture: ID3D11Texture2D = resource.cast()?;  // BGRA8 desktop image
        // ... blit/convert while the frame is acquired ...
        dup.ReleaseFrame()?;
    }
    Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => { /* no new desktop frame */ }
    Err(e) if e.code() == DXGI_ERROR_ACCESS_LOST => { /* rebuild */ }
    Err(e) => return Err(e.into()),
}
```

- `AcquireNextFrame` with a timeout ~ one frame interval. On timeout there is simply no
  change; do **not** emit a frame unless you are filling the timeline with duplicates.
- `ReleaseFrame` is mandatory before the next `AcquireNextFrame`; failing to release gives
  `DXGI_ERROR_INVALID_CALL` and eventually `ACCESS_LOST`.
- `DXGI_OUTDUPL_FRAME_INFO::LastPresentTime` is a raw `QueryPerformanceCounter` value, **not**
  100 ns. Convert with `last * 10_000_000 / qpc_frequency` before using it as a media timestamp,
  and never substitute the time you happened to wake up.
- `AccumulatedFrames` > 1 means you missed presents: the desktop has already advanced. For a
  recorder this is fine (you capture the latest), but it means your effective fps dropped.
  Log it; do not treat it as an error.

## Why `ACCESS_LOST` happens (all normal)

| Trigger | Recovery |
| --- | --- |
| UAC / secure desktop / lock screen | Recreate after the desktop returns |
| Resolution or display mode change | Recreate; re-read `DXGI_OUTPUT_DESC` |
| Exclusive-fullscreen app takes the display | Retry with backoff until it exits |
| Driver update / TDR (`DEVICE_REMOVED`) | Recreate device, then duplication |
| Fast user switch / RDP connect | Recreate |

Recovery pattern: `DuplicateOutput` in a loop with exponential backoff (100 ms → 2 s), max ~10 s,
then surface a UI state. Never busy-loop `DuplicateOutput`; it fails instantly and burns CPU.

## Cursor is not in the desktop image

Desktop Duplication gives you the desktop **without** the pointer. To match user expectation:

1. `dup.GetFramePointerShape(&mut shape_info, &mut shape_buffer)` returns the shape
   (monochrome or color, with alpha).
2. `info.PointerPosition` gives position and `Visible`.
3. Composite the cursor onto the BGRA surface with your video processor / a small alpha blit.

If the project's clips should show the cursor, this is required work, not an optional extra.
If not, skip compositing and document it.

## Differences from WGC that matter

| | WGC | Duplication |
| --- | --- | --- |
| Scope | window or monitor | monitor only |
| Cursor | optional, composited by OS | manual |
| Borderless game | yes | yes |
| Exclusive fullscreen | unreliable | works until mode switch |
| Overlapping windows | window only | whole desktop |
| Rotation | handled | rotated modes unsupported/incorrect |
| HDR | tone-mapped by OS | `DXGI_FORMAT_R16G16B16A16_FLOAT` when HDR active — must tone-map yourself |
| Protected content | black | black |

## HDR and wide gamut

When `DXGI_OUTPUT_DESC1::ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020` (HDR), the
duplicated surface is `R16G16B16A16_FLOAT` in scRGB/PQ depending on mode. Encoding that as
SDR NV12 requires a tone-map (PQ→BT.709, or scRGB→sRGB then BT.709). WGC gives an SDR-ish
surface more often. If HDR capture is out of scope, detect it and either disable HDR for the
session or record SDR-only with a clear message — do not encode PQ content as if it were SDR
(the clip will look washed out).

## Verification

- [ ] Start/stop 50 times; no leaked duplication (`DXGI_ERROR_NOT_CURRENTLY_AVAILABLE` on the
      51st start means you leaked).
- [ ] Lock/unlock, UAC prompt, resolution change (including 1440p→4K) each recover.
- [ ] Frame timestamps come from `LastPresentTime`, monotonic, and never go backwards.
- [ ] Missed-frame (`AccumulatedFrames>1`) rate and effective fps are logged.
