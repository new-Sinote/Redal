# Threading, backpressure, device loss and long sessions

## Thread topology

```text
capture thread      (MTA)  frame → GPU convert → enqueue
encode thread       (MTA)  dequeue frame → MFT ProcessInput / events → push packet
audio thread        (MTA)  WASAPI loopback/mic → convert → AAC → push packet
writer thread       (MTA)  snapshot → mux → file (on clip request)
UI process          (separate)  IPC status + commands
```

Four threads, no more, no thread pools on the hot path. Each owns its COM objects. The only
shared state is the ring buffer (mutex, pointer operations) and atomics for counters.

## Bounded queues everywhere

| Queue | Bound | On full |
| --- | --- | --- |
| frame → encode | 2–3 frames | Block up to N ms, then drop the **newest** frame and count it |
| encode → ring | ring byte cap | Evict oldest GOP |
| clip request → writer | 1 in flight, small backlog | Reject with "busy" |
| log/telemetry | 1024 lines | Drop oldest |

An unbounded `channel()` anywhere in the media path is a memory leak with extra steps.

## Backpressure policy

Dropping frames is correct under sustained overload; dropping *encoded* packets is not (it
corrupts the clip). Therefore:

1. If the encoder is slower than capture, drop input frames (and `AccumulatedFrames`/seq gaps
   count them). The clip remains valid, just lower fps.
2. If the write path is slower than encoding, the ring evicts old GOPs. The clip you requested
   may be shortened; report actual vs requested duration.
3. Never let the writer pull directly from the live ring under a long-held lock.

## Device loss

`DXGI_ERROR_DEVICE_REMOVED` / `_RESET` can arrive from any D3D call. The recovery state machine:

```text
EncoderHealthy
   └─(device lost)──► Recovering { attempts }
        ├─ release MFT, textures, converter
        ├─ D3D11CreateDevice (same adapter)
        ├─ re-create pool/duplication, converter, encoder, IDR
        └─ success ──► EncoderHealthy (new epoch)
```

- Bound attempts (e.g. 5 with backoff 200 ms → 3 s) and then surface `RecorderDegraded`.
- The ring buffer survives; encoded packets are CPU memory. Set `epoch += 1` and never span
  epochs when saving.
- On duplication, `ACCESS_LOST` is the same pattern with re-acquire only.

## Watchdog

A supervisor checks every second:

| Check | Action on failure |
| --- | --- |
| last video packet age > 3 s | log, try `ForceKeyFrame`, then restart capture |
| last audio packet age > 3 s | re-init audio endpoint |
| ring bytes > 95% cap | evict (should already happen), log warning |
| handle count grows > 10% over 5 min | dump thread/COM diagnostics |
| encoder queue depth stuck | restart encoder |

Do not restart the whole recorder for a single stalled stream; recover the stream.

## Memory

- Steady state at 1080p60, 20 Mbit/s, 5-minute ring: ~750 MB video + ~7 MB audio + frames
  (~20 MB GPU) + encoder buffers. Budget it explicitly and show it in settings.
- Allocate all frame/texture/packet containers at startup; no per-frame `Vec::new`.
- `Arc<[u8]>` payloads mean a snapshot costs refcounts, not copies. A 750 MB snapshot is
  ~18,000 atomic increments.
- If RSS grows during a session, ring it: hypothesize a leak (samples, textures, events),
  reproduce in 10 minutes, and measure — do not "add a GC".

## Real-time scheduling

- Windows is not an RTOS; you cannot guarantee frame deadlines. You can:
  - avoid page faults on the hot path (preallocate, `Vec::with_capacity`),
  - keep critical sections to pointer copies,
  - avoid `println!`/file I/O on capture/encode threads (use a bounded log channel),
  - use `thread::Builder::spawn` with names so ETW/WPA traces are readable.
- Optional: raise thread priority to `THREAD_PRIORITY_ABOVE_NORMAL` (not `TIME_CRITICAL` — that
  starves the system and can drop the game's frames, which is worse).
- Never call `sleep` on the encoder thread to "pace" it; the MFT events pace it.

## Long-session reliability checklist (8 hours)

- [ ] Memory plateau (ring at cap, RSS stable ±5%).
- [ ] Handle count plateau.
- [ ] No monotonic growth in `Vec` capacities (spot-check with `tracing` or a stats dump).
- [ ] Clips requested at hour 8 are as valid as at minute 1.
- [ ] Alt-tab, resolution change, monitor sleep/wake, lock/unlock survived.
- [ ] Clock drift: audio still in sync after 8 hours.
- [ ] Log file bounded (rotate at, say, 10 MB).

## Shutdown order

1. Stop accepting clip requests.
2. Stop capture; drain/close frames.
3. Drain encoder; close MFT.
4. Stop audio; close clients.
5. Finish pending save.
6. `MFShutdown`, `CoUninitialize`, drop COM objects.
7. Remove tray icon / unregister hotkeys.

Dropping COM objects after `CoUninitialize` causes crashes on exit that look random. Keep the
init guard alive until the last object is dropped (RAII ordering).
