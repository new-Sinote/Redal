# Media Foundation hardware encoders (MFT)

Media Foundation is the vendor-neutral path: NVIDIA NVENC, AMD AMF and Intel Quick Sync all
expose a hardware **Media Foundation Transform** in `MFT_CATEGORY_VIDEO_ENCODER`. Encode
through the MFT interface and the same pipeline works on all three, plus Microsoft's software
encoders as a fallback.

Do **not** call `nvEncodeAPI64.dll` / AMF / oneVPL directly in this project. Vendor SDKs add
three code paths, three sets of headers and three failure modes for no capability gain over
their MFTs. (Direct NVENC can shave a little latency; treat it as a later, measured option.)

## Discovery

```rust
let mut activates: *mut Option<IMFActivate> = null_mut();
let mut count = 0u32;
MFTEnumEx(
    MFT_CATEGORY_VIDEO_ENCODER,
    MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_SORTANDFILTER,
    Some(&in_info),          // MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: MFVideoFormat_NV12 }
    Some(&out_info),         // e.g. MFVideoFormat_H264
    &mut activates,
    &mut count,
)?;
```

- Enumerate per codec; do not assume one adapter's support equals another's.
- `MFT_ENUM_FLAG_HARDWARE` returns vendor MFTs only. `MFT_ENUM_FLAG_SYNCMFT |
  MFT_ENUM_FLAG_ASYNCMFT | MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_SORTANDFILTER` lets you
  build a preference list.
- The friendliest enumeration: `MFTEnumEx` with `MFMediaType_Video` / `MFVideoFormat_NV12`
  input and the target subtype output, then rank by `MF_TRANSFORM_ASYNC` presence and vendor.
- Vendor names are not API: log `MFT_FRIENDLY_NAME_Attribute`, match on capabilities, not
  strings.

## Activate and unlock

```rust
let transform: IMFTransform = activate.ActivateObject()?;

// Async MFTs must be unlocked before setting types.
if let Ok(_) = transform.GetAttributes()?.GetUINT32(&MF_TRANSFORM_ASYNC) {
    transform.GetAttributes()?.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1)?;
}
```

Async hardware MFTs expose `IMFMediaEventGenerator` (QI it). You drive them with events, not
with blocking `ProcessInput`/`ProcessOutput` loops:

| Event | Meaning | Action |
| --- | --- | --- |
| `METransformNeedInput` | Wants a frame; `MF_EVENT_MFT_INPUT_STREAM_ID` names the stream | `ProcessInput` |
| `METransformHaveOutput` | Output ready | `ProcessOutput` until `MF_E_TRANSFORM_NEED_MORE_INPUT` |
| `METransformDrainComplete` | Drain finished | Flush tail, stop |
| `METransformMarker` | Passed through from your marker | Ignore or log |

Sync MFTs (software) return `MF_E_TRANSFORM_NEED_MORE_INPUT` from `ProcessOutput` when they
need more input. Both shapes must be handled by the same state machine.

## Attach the D3D11 device (this is the whole performance story)

Without this, every frame is downloaded to system memory.

```rust
let (mut token, mut manager): (u32, Option<IMFDXGIDeviceManager>) = (0, None);
MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
manager.ResetDevice(&d3d_device)?;
transform.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, token as usize)?;
```

Check `MF_SA_D3D11_AWARE` on the transform's attributes first; if absent, the MFT will copy
bandwidth through the CPU and you should say so in logs.

Provide input as a GPU-backed sample:

```rust
let buffer = MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, &nv12_texture, 0, false)?;
let sample = MFCreateSample()?;
sample.AddBuffer(&buffer)?;
sample.SetSampleTime(pts_100ns)?;            // presentation time
sample.SetSampleDuration(frame_duration)?;
```

(`MFCreateVideoSampleFromSurface` is the older shortcut; `MFCreateDXGISurfaceBuffer` gives
explicit control. Either is fine — do not `MFCreateMemoryBuffer` + `CopySubresourceRegion`.)

## Media types

Input (one only):

```text
MF_MT_MAJOR_TYPE     = MFMediaType_Video
MF_MT_SUBTYPE        = MFVideoFormat_NV12
MF_MT_FRAME_SIZE     = (width << 32) | height   // must be even; many NVENC caps are 3840 wide
MF_MT_FRAME_RATE     = (num << 32) | den
MF_MT_PIXEL_ASPECT_RATIO = 1:1
MF_MT_INTERLACE_MODE = MFVideoInterlace_Progressive
MF_MT_YUV_MATRIX     = MFVideoTransferMatrix_BT709
```

Output:

```text
MF_MT_MAJOR_TYPE = MFMediaType_Video
MF_MT_SUBTYPE    = MFVideoFormat_H264 | MFVideoFormat_HEVC | MFVideoFormat_AV1
MF_MT_AVG_BITRATE = bits per second
MF_MT_MPEG2_PROFILE = eAVEncH264VProfile_High (H.264) / eAVEncH265VProfile_Main_420_8 (HEVC)
```

- Enumerate supported output types with `GetOutputAvailableType` and pick the best match rather
  than forcing one. `MF_E_NO_MORE_TYPES` on invalid input type is the usual symptom of an
  unsupported profile/resolution/rate combination.
- Hardware encoders often cap resolution and fps (e.g. 4096×2304 for some NVENC generations,
  8K for newer). Probe `GetOutputAvailableType`; do not hardcode.

## Codec configuration via `ICodecAPI`

```rust
let api: ICodecAPI = transform.cast()?;
let mut v = VARIANT::from(3u32);
api.SetValue(&CODECAPI_AVEncMPVGOPSize, &v)?;
```

High-value settings for a clipper:

| Setting | Why |
| --- | --- |
| `CODECAPI_AVEncMPVGOPSize` | Bounded GOP → bounded ring buffer seek distance. 1–2 s (60–120 frames at 60 fps). |
| `CODECAPI_AVEncMPVDefaultBPictureCount = 0` | No B-frames → PTS == DTS, simpler muxing, lower latency |
| `CODECAPI_AVLowLatencyMode = true` | Reduces encoder lookahead (may reduce quality) |
| `CODECAPI_AVEncCommonRateControlMode` | `CBR` for predictable clip size, `VBR`/`Quality` for quality |
| `CODECAPI_AVEncCommonMeanBitRate` | Target bitrate |
| `CODECAPI_AVEncCommonMaxBitRate` | VBR ceiling |
| `CODECAPI_AVEncVideoForceKeyFrame` | Force IDR at clip start (see pipeline skill) |
| `CODECAPI_AVEncH264CABACEnable` | CABAC on for compression efficiency |

Always query `api.IsSupported(&GUID)` before setting; unsupported settings return
`E_NOTIMPL` or are ignored, and the pipeline must not assume they took effect.

## Output samples

- Output is typically **AVCC** (4-byte length prefixes) for H.264/HEVC. MF's own MPEG-4 sink
  expects that. A custom muxer must write `avcC`/`hvcC` accordingly.
- `MFSampleExtension_CleanPoint` (or `MFSampleExtension_...` IDR flag on some MFTs) marks
  keyframes. Do not infer keyframes from NAL inspection alone unless you parse the bitstream;
  prefer the sample attribute, and fall back to parsing IDR NAL types for AV1/HEVC where the
  attribute is inconsistent across vendors.
- `ProcessOutput` returning `MF_E_TRANSFORM_STREAM_CHANGE` means the MFT changed its output
  type (common after the first frame or on rate-control changes). Re-read
  `GetOutputAvailableType` and `SetOutputType` before continuing.

## Drain, flush, stop

```text
MFT_MESSAGE_NOTIFY_END_OF_STREAM   (per stream)
MFT_MESSAGE_COMMAND_DRAIN
... ProcessOutput until METransformDrainComplete / MF_E_TRANSFORM_NEED_MORE_INPUT ...
MFT_MESSAGE_COMMAND_FLUSH          (on abrupt stop or seek)
```

On clip save you do **not** drain — the ring buffer already holds encoded packets. Drain only
when stopping the recorder or closing the current GOP intentionally.

## Fallbacks

1. Hardware MFT for the requested codec on the requested adapter.
2. Hardware MFT for H.264 (most universally available) instead of HEVC/AV1.
3. Microsoft software encoder (`MFT_ENUM_FLAG_SYNCMFT`, e.g. "Microsoft H264 Video Encoder
   MFT") at a lower resolution/fps.
4. Explicit error surfaced to the UI — never a silent black clip.

Log the chosen MFT's friendly name, vendor ID (`MFT_ENUM_HARDWARE_VENDOR_ID_Attribute`),
codec, profile, resolution and bitrate at startup; that log line answers most bug reports.

## Verification

- [ ] `MFTEnumEx` finds a hardware encoder for H.264 and (if supported) HEVC/AV1.
- [ ] `MF_SA_D3D11_AWARE` is set — otherwise frames are being copied.
- [ ] Encode 300 frames; assert output sample count, monotonic PTS, ≥1 keyframe per GOP.
- [ ] `ProcessOutput` handles `MF_E_TRANSFORM_NEED_MORE_INPUT` and `STREAM_CHANGE`.
- [ ] Force device loss mid-encode; encoder is rebuilt and the session continues.
