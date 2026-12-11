# D3D11, GPU interop and BGRA→NV12

## Device creation

```rust
let mut device = None;
let mut context = None;
let mut level = D3D_FEATURE_LEVEL_11_0;
D3D11CreateDevice(
    None,                       // adapter: None = default; enumerate to choose explicitly
    D3D_DRIVER_TYPE_HARDWARE,   // UNKNOWN only when pAdapter is non-NULL; NULL needs HARDWARE
    HMODULE::default(),
    D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
    &[D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_1],
    D3D11_SDK_VERSION,
    Some(&mut device),
    Some(&mut level),
    Some(&mut context),
)?;
```

- `D3D11_CREATE_DEVICE_BGRA_SUPPORT` — required for WGC interop and for BGRA textures.
- `D3D11_CREATE_DEVICE_VIDEO_SUPPORT` — required for `ID3D11VideoDevice` video processor,
  which is the efficient BGRA→NV12 path.
- `D3D11_CREATE_DEVICE_DEBUG` only with the Graphics Tools optional feature installed.
- On machines with multiple adapters, pass the adapter that owns the captured surface. Mixing
  adapters without shared textures is the #1 cause of "capture works, encode gets garbage".

## What owns what

| Object | Thread-safe | Notes |
| --- | --- | --- |
| `ID3D11Device` | yes | Create textures/views from any thread |
| `ID3D11DeviceContext` (immediate) | **no** | Exactly one thread at a time |
| `ID3D11Texture2D` | yes (ref-counted) | Held alive by COM refs |
| `ID3D11VideoDevice`/`VideoContext` | context is not | Same discipline as the context |
| MFT with D3D manager | no | Drive from the encoder thread only |

Use one **capture/compose thread** owning the immediate context, and one **encoder thread**.
If the encoder MFT is given the same device via `MF_TRANSFORM... MFT_MESSAGE_SET_D3D_MANAGER`,
Media Foundation will use the device internally; do not concurrently use the immediate context
for your own blits and expect ordering. Serialize the encoder's `ProcessInput` with your blit,
or give the encoder its own device.

## BGRA→NV12: the only two acceptable methods

### 1. Video processor (preferred, hardware)

```rust
let vp_dev: ID3D11VideoDevice = device.cast()?;
let mut desc = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
    InputFrameRate: rate, OutputFrameRate: rate,
    InputWidth: w, InputHeight: h, OutputWidth: w, OutputHeight: h,
    Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
};
let enumerator = vp_dev.CreateVideoProcessorEnumerator(&desc)?;
let mut flags = 0u32;
enumerator.CheckVideoProcessorFormat(DXGI_FORMAT_NV12, &mut flags)?;
// flags & D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_OUTPUT must be set
```

Then `CreateVideoProcessor`, `CreateVideoProcessorOutputView` on the NV12 texture,
`CreateVideoProcessorInputView` on the BGRA texture, `VideoProcessorSetStreamFrameFormat`,
`VideoProcessorSetStreamColorSpace` (BT.709), `VideoProcessorSetOutputColorSpace`, and
`VideoProcessorBlt`.

- This is a real GPU blit with correct chroma downsampling and range handling.
- Check `CheckVideoProcessorFormat` for `DXGI_FORMAT_NV12` output; if unsupported, fall back to
  a compute shader.
- Keep the enumerator/processor objects alive; recreating them per frame costs milliseconds.

### 2. Compute shader (portable)

- Create one `DXGI_FORMAT_NV12` texture with `D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE`.
- Create an `R8_UNORM` RTV for the Y plane (plane 0) and an `R8G8_UNORM` RTV for UV (plane 1)
  using plane-slice views: `D3D11_TEX2D_RTV1` with `PlaneSlice = 0|1` (d3d11_3.h), or
  `D3D11_TEX2D_ARRAY_RTV` with `FirstArraySlice = plane` on older SDKs. Plain `D3D11_TEX2D_RTV`
  has only `MipSlice` and cannot select a plane.
- Dispatch: sample BGRA, convert RGB→YCbCr (BT.709 limited range), write Y per pixel and
  average 2×2 blocks for U/V.
- Do the 2×2 average with 4 bilinear taps or manual loads; nearest-neighbour chroma causes
  visible colour fringing on thin text, which is exactly what game HUDs are full of.

Avoid: `CopyResource` BGRA→NV12 (formats differ), CPU `Map` + swscale, `UpdateSubresource`
of a CPU-converted buffer.

## Colour space correctness

An encoder expects the NV12 to already be in the matrix/range the container claims:

| Property | Value for SDR HD |
| --- | --- |
| Matrix | BT.709 (`MF_MT_YUV_MATRIX = MFVideoTransferMatrix_BT709`) |
| Primaries | BT.709 |
| Transfer | BT.709 |
| Range | limited (16–235 / 16–240) unless you explicitly set full range |

If you convert BGRA→NV12 assuming BT.601 and tag the stream BT.709, skin tones shift and
greens go wrong. Pick one and set both the conversion constants and the `IMFMediaType`
attributes from the same config struct.

## Hybrid GPUs

- The captured surface lives on the adapter that renders the window. A dGPU-encoded stream on
  an iGPU-rendered surface requires a cross-adapter copy.
- Cross-adapter: create the NV12 texture with `D3D11_RESOURCE_MISC_SHARED_KEYEDMUTEX` on the
  producer device, open it on the encoder device with `OpenSharedResource1`, and synchronize
  with the keyed mutex. This works but adds a full-frame copy and latency.
- Prefer: capture with the device of the window's adapter (WGC item has no adapter, but the
  D3D device you pass determines where frames land — you can create a device on the game's
  adapter via `IDXGIAdapter` enumeration and `D3D11CreateDevice(adapter, ...)`).
- Always check `IDXGIDevice::GetAdapter` and log the LUIDs; "wrong GPU" bugs are otherwise
  invisible.

## Resource budgets

- Capture textures: 2–4 in flight, pooled by (w,h,format). Do not allocate per frame.
- NV12 textures: same pool; `D3D11_USAGE_DEFAULT`, `D3D11_BIND_RENDER_TARGET |
  D3D11_BIND_SHADER_RESOURCE`, optionally `D3D11_BIND_VIDEO_ENCODER` if required.
- Encoder input textures: 2–3 ring to overlap encode with present.
- Total GPU memory for a 1080p NV12 ring of 6 ≈ 6 × 3 MB ≈ 18 MB. At 4K ≈ 74 MB. Bound it.

## Device loss

`GetDeviceRemovedReason()` returns the cause. Handle by tearing down the entire graphics stack
(pool, duplication, converter, encoder, textures) and rebuilding with backoff. Keep the ring
buffer's already-encoded packets if possible; they are independent of the device.

## Verification

- [ ] `CheckVideoProcessorFormat(NV12)` result logged at startup.
- [ ] A frozen clock test: red/blue/green bars at 1080p; compare decoded frame colours with
      `ffmpeg -i clip.mp4 -frames:v 1 -f rawvideo -pix_fmt rgb24 -` and a known RGB triple.
- [ ] No `Map`/`UpdateSubresource` on any capture or NV12 texture.
- [ ] Adapter LUIDs of capture device and encoder device logged and equal on single-GPU machines.
