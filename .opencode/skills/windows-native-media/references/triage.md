# Triage: capture and encode symptoms

Use this before changing code. Each row is a *measured* cause, not a guess; the check column
tells you how to confirm it.

## Capture

| Symptom | Usual cause | Confirm |
| --- | --- | --- |
| All-black frames | DRM/protected content; exclusive fullscreen; wrong swapchain | Check window vs monitor capture; try duplication |
| Recorder freezes after ~1 s | Frames not `Close`d; pool exhausted | Log frames acquired vs closed |
| `E_ACCESSDENIED` on `Recreate` | Recreate outside `FrameArrived`, or size 0 | Log size and call site |
| 20 fps on a 60 fps game | Cross-device copy; staging texture; CPU conversion | ETW/GPUView; assert no `Map` |
| Cursor missing | Duplication (cursor not composited) or 1903 flag off | Check path and `IsCursorCaptureEnabled` |
| Black after alt-tab | Session lost; item invalidated | Recreate item + session on focus |
| Black after resolution change | Pool not recreated for new size | `SizeChanged` logging |
| Capture works, encode is green | BGRA/NV12 channel order or colour matrix mismatch | Freeze-frame colour test |
| Duplication `NOT_CURRENTLY_AVAILABLE` | Another process (OBS, another clip tool) holds it | Close other capture apps |
| WGC works on one monitor, not another | Per-adapter device mismatch (hybrid GPU) | Compare adapter LUIDs |

## Encoding

| Symptom | Usual cause | Confirm |
| --- | --- | --- |
| Encoder not found | Codec/profile/resolution unsupported; queried wrong subtype | `MFTEnumEx` + `GetOutputAvailableType` |
| `MF_E_INVALIDMEDIATYPE` | Odd dimensions, unsupported profile, non-NV12 input | Log all `MF_MT_*` attributes |
| encode fps ~ CPU-bound | No `MFT_MESSAGE_SET_D3D_MANAGER`; MFT not D3D-aware | Check `MF_SA_D3D11_AWARE` |
| Stutter every 2 s | Lookahead/B-frames, or ring buffer backpressure | Set `BPictureCount=0`, measure queue depth |
| `MF_E_NOTACCEPTING` | `ProcessInput` before `NeedInput` | Fix state machine |
| Only first frame encoded | Not handling `MF_E_TRANSFORM_STREAM_CHANGE` | Log ProcessOutput HRESULTs |
| Clip starts with a grey/green frame | Clip starts on a P-frame; no IDR | See pipeline skill, GOP alignment |
| Clip audio drift over 10 min | Using wall clock instead of QPC | Compare `dts_time` endpoints |
| Big quality swings | VBR without max bitrate, or CBR too low | Set rate control + max |

## Audio

| Symptom | Usual cause | Confirm |
| --- | --- | --- |
| Silence captured | Endpoint is not `eRender`, or nothing playing | Check flow + default device |
| `AUDCLNT_E_UNSUPPORTED_FORMAT` | Requested format instead of `GetMixFormat` | Log the WAVEFORMATEX |
| Crackling | Buffer too small, missed events, CPU spike | Check `GetDevicePeriod`, drop count |
| Robotic/double-speed audio | Sample rate mismatch (44.1 treated as 48) | Assert pipeline rate |
| A/V offset constant | Two independent clocks | Measure with ffprobe |
| Audio continues after device unplug, then dies | No `IMMNotificationClient` | Log device change |
| Process loopback silent | Wrong PID / child process owns audio | Try include-tree mode |

## Process-level

| Symptom | Usual cause | Confirm |
| --- | --- | --- |
| Handles climb forever | Leaked `IMFSample`/textures/frame objects | `Get-Process` handle count over 10 min |
| Memory climbs | Ring buffer unbounded; retained encoded packets | Log buffer bytes |
| CPU 10%+ when idle | Polling duplication in a tight loop; `MinUpdateInterval` 0 | Measure with PresentMon/WPA |
| Crash on exit | COM objects dropped after `CoUninitialize` | Ensure guards outlive objects |
| Works in debug, fails in release | Timing/UB in unsafe; aliasing | Miri for pure-Rust parts; careful review |

## Escalation

If a symptom is not in this table:

1. Reproduce with a minimal harness (fixed colour pattern, no game).
2. Capture an ETW trace (`wpr -start GeneralProfile -start GPU`) or WPA CPU/GPU timeline.
3. Compare against the Microsoft Learn Remarks section for the failing call.
4. Only then change the design. Do not add retries to hide a deterministic bug.
