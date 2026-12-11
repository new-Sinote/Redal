# Step 5 gate report — game detection, sessions, recovery, DXGI fallback

**Status: IMPLEMENTED with one BLOCKED item (per-process loopback, below). Step 6 not started.**
Commit: `7a5bbff`.

## What was built

| Piece | Notes |
|---|---|
| `crates/probe/src/detect.rs` | Event-driven detection: `SetWinEventHook(EVENT_SYSTEM_FOREGROUND, WINEVENT_OUTOFCONTEXT)` on a message-pump thread + one-shot startup process scan + per-game process-handle waits. No polling anywhere. Catalogue/blacklist ported from WatchDog (GPL-2.0); space-containing entries kept (real image names can contain spaces). Genre dropped until the Phase 7 profile UI |
| Session loop (`app.rs`) | Recorder waits for a session (condvar), records, tears down, repeats. Each session start bumps the ring generation and clears the audio ring (Step 3.5 mechanisms now have their caller). Session errors rebuild the pipeline (bounded: 10 failures → give up). Manual mode (`--manual`, zero-copy) bypasses detection with unchanged semantics |
| DXGI fallback (`capture.rs`) | `CaptureSource` trait; WGC first, Desktop Duplication fallback (logged). WGC window destruction is an error → session rebuild instead of eternal duplicates |
| Audio during sessions | System loopback + mic as before (per-process blocked, below) |

## Evidence (Verified, 2026-12-11, release)

| Check | Result |
|---|---|
| Idle with no game | CPU total **0.016 s** (startup only) over 18–45 s; no capture/session activity |
| Fake game (`cs2.exe` = copied ffplay) | Session detected both via startup scan (already running) and via foreground hook (launched + focused after recorder start); save works (63 ms); killing the game ends the session and the recorder waits; recorder stayed alive throughout |
| Window destroyed mid-record (manual) | Clean exit `error: capture window was closed` (detection mode rebuilds via the same error path) |
| DXGI fallback standalone | `probe dxgi-test`: 331 frames/2 s at 2560×1440; `LastPresentTime` confirmed QPC-epoch (delta −3.9 ms vs QPC) — first frame can carry ts=0, pull-age calibration guards against out-of-range ages |
| Gates | fmt 0, clippy `-D warnings` clean, nextest 23/23 (4 new detection tests), deny ok, machete clean (windows-core direct dep added for the `implement!` macro; machete ignore comment in manifest) |

## BLOCKED: per-process loopback activation

`ActivateAudioInterfaceAsync` for process loopback fail-fasts this process
(`STATUS_FAIL_FAST_EXCEPTION 0xC0000374`) nondeterministically on the target machine:

- Reproduced target-independently (Explorer as target crashes too), with a
  macro-generated handler, a hand-written vtable handler, a stub callback, and a benign
  device path — every variant crashes inside/around the async call or its completion.
- Activation sometimes completed (callback + `GetActivateResult` hr=0 + cast) in early
  capture-thread runs, then crashed at release; later configurations crash inside the
  call itself. No fault dump obtainable (WER LocalDumps produced nothing in this
  environment; no debugger installed).
- The rest of the pipeline is proven: skipping activation falls back to system loopback
  and records/encodes cleanly (exit 0).

Sessions therefore use **system loopback** (desktop-wide audio) until a different
activation approach is found (candidates for a future spike: activation from a plain
message-pump STA thread as in Microsoft's sample, or a minimal COM object created
outside `windows-core`'s generated code). The activation code was removed rather than
left armed; the investigation history is in git (`39047cc`..`7a5bbff` era commits and
the Step 5 debugging below).

## Debugging findings worth keeping

1. **Wake-event lifetime bug (fixed):** the detection wake event was dropped (closed) when
   `spawn_detection` returned, so the detection thread waited on a dead handle and
   foreground events never woke it. Events now live in `DetectionHandle` for the threads'
   lifetime. Symptom was: hook callback fired, detection never reacted.
2. **Session semantics:** a session starts on foreground focus (or the startup scan if the
   game is already running) and ends when the tracked process exits. A game launched
   unfocused starts its session when first focused — by design, and it keeps idle at zero.

## Not verified

- Per-process loopback (blocked, above).
- Exclusive-fullscreen capture through the DXGI path in a real game (DXGI source proven
  standalone on the desktop; WGC→DXGI selection in-session not forced).
- Forced device loss (driver restart): recovery path is the same session-error rebuild
  proven by the window-close test, but not exercised with a real device removal.
- Tray clicks and elevated-window hotkey: still unverified (carry-over).
- Residual working-set slope from Step 4 (+13 MB over the last 300 s, decelerating):
  not re-measured in Step 5 sessions (shorter runs; handles were flat in the 125 s test).
