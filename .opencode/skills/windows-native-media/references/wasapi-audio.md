# WASAPI: system, per-process and microphone capture

## Endpoint selection

```rust
CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?; // IMMDeviceEnumerator
let devices: IMMDeviceCollection = enumerator.EnumAudioEndpoints(EDataFlow::eRender, DEVICE_STATE_ACTIVE)?;
let device: IMMDevice = devices.Item(0)?;
let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
```

- **Loopback** = capture from an `eRender` (playback) endpoint with
  `AUDCLNT_STREAMFLAGS_LOOPBACK`. The default render device is `eRender` + `eConsole`.
- Microphone = `eCapture` endpoint, no loopback flag.
- Watch `IMMNotificationClient` for device changes; the default endpoint can switch mid-session
  (headphones plugged in). Treat it as `AudioEvent::DeviceChanged` and re-initialize.

## System loopback (shared mode)

```rust
let mix = client.GetMixFormat()?;             // WAVEFORMATEX* — owns memory, free with CoTaskMemFree
client.Initialize(
    AUDCLNT_SHAREMODE_SHARED,
    AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
    0,                                        // buffer duration: 0 with EVENTCALLBACK
    0,
    mix,
    None,
)?;
let capture: IAudioCaptureClient = client.GetService()?;
client.SetEventHandle(event)?;                // CreateEventW
client.Start()?;
```

Facts that cause wasted days:

1. Loopback ignores your requested format — you always get the shared-mode mix format. Calling
   `Initialize` with anything else returns `AUDCLNT_E_UNSUPPORTED_FORMAT`.
2. When nothing is playing, loopback delivers **silent** buffers
   (`AUDCLNT_BUFFERFLAGS_SILENT`) or no buffers at all depending on the driver. Do not treat
   "no data" as device failure; decide whether the clip timeline advances on silence.
3. Loopback packets are typically 10 ms. At 48 kHz that is 480 frames — do not assume fixed size.
4. Event-driven loopback works on Windows 10+; on older systems the event may not fire when the
   render stream is idle. If you support older OSes, use a polling/`GetNextPacketSize` loop with
   a timeout.

## Per-process loopback (Windows 10 2004+)

Captures audio from one process tree (the game) instead of the whole desktop.

```rust
let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
    ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
    Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
        ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
            TargetProcessId: pid,
            ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
        },
    },
};
let prop = PROPVARIANT::from_blob(/* AUDIOCLIENT_ACTIVATION_PARAMS bytes */);
// ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, &prop, handler)
```

- Uses `ActivateAudioInterfaceAsync`, not `IMMDevice::Activate`.
- Then `Initialize` with `AUDCLNT_STREAMFLAGS_LOOPBACK` (+ event callback) and a format you may
  negotiate; the virtual endpoint accepts the shared format.
- The capture ends when the target process exits — map to `AudioEvent::SourceLost`, not an error.
- `PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE` also exists (2004+); include-mode is the
  right semantic for "record this game".

Trade-off: process loopback is cleaner for a clipper (no Discord/music/notification bleed) but
is per-process, so a game that spawns audio in a helper process needs the tree include mode.

## Microphone

- `eCapture` endpoint, `AUDCLNT_STREAMFLAGS_EVENTCALLBACK`, and honor
  `IAudioClient::GetDevicePeriod` (default and minimum). Requesting shorter than minimum returns
  `AUDCLNT_E_INVALID_DEVICE_PERIOD`.
- Mic formats vary wildly (16 kHz mono 16-bit headsets, 48 kHz stereo float USB mics). Always
  convert to the pipeline format rather than renegotiating the encoder.
- `IAudioClient3` (Win10) lets you request a smaller buffer via `InitializeSharedAudioStream` for
  lower latency; optional.

## Formats and conversion

Pipeline canonical format: **48 kHz, 32-bit float, stereo** (matches AAC input and most
hardware).

| Incoming | Convert |
| --- | --- |
| 44.1 kHz float | resample 44.1→48 (band-limited; naive linear is audible on music) |
| 16-bit PCM | `s16 as f32 / 32768.0` |
| 24-bit PCM packed | sign-extend 3 bytes → i32 → scale |
| 5.1 / 7.1 (`WAVEFORMATEXTENSIBLE`, `dwChannelMask`) | downmix with the standard matrix, not a flat average |
| Mono | duplicate to both channels |

Do the conversion in the audio thread into a fixed ring of `f32` frames, then hand
`Arc<[f32]>`-style buffers to the AAC encoder thread. Never allocate per packet.

## Timestamps: the only correct anchor

```rust
capture.GetBuffer(&mut data, &mut frames, &mut flags, &mut dev_pos, &mut qpc_pos)?;
// qpc_pos is in 100-nanosecond QPC units, for the FIRST frame in the buffer
```

- Frame *i* of the buffer starts at `qpc_pos + i * 10_000_000 / sample_rate`.
- The system clock (`QueryPerformanceCounter`) uses the same unit — `QPC / 10` is a 100 ns
  timestamp, directly usable as an MF sample time.
- Never use `Instant::now()` at the moment you receive the buffer: that is scheduling jitter,
  not the audio clock, and it will drift against video.
- `dev_pos` is the endpoint position in frames; use it to detect gaps
  (`AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY`) and pad silence rather than compressing time.

## A/V synchronization

1. Establish one `T0` QPC (100 ns) when recording starts.
2. Video PTS = captured frame's QPC − T0.
3. Audio PTS = first audio frame's QPC − T0.
4. Both are then rebased to the clip start when saving.
5. Verify with `ffprobe -show_packets`: the first video and audio packet `dts_time` difference
   should be < one frame duration (≈16.7 ms at 60 fps).

If audio starts *before* the first video frame, the muxer must encode that with an edit list or
by starting the audio track at a positive offset — blanket "shift audio by −40 ms" constants are
a symptom of a broken clock, not a fix.

## Verification

- [ ] Loopback captures music/game audio with no resampling artifacts at 44.1 kHz sources.
- [ ] Silence (nothing playing) produces either silence buffers or no buffers, and neither breaks
      the timeline.
- [ ] Process loopback ends cleanly when the target exits.
- [ ] Unplugging headphones mid-recording re-initializes without a gap > 100 ms or a crash.
- [ ] Measured A/V offset < 1 frame over a 10-minute recording (drift test, not a one-shot).
