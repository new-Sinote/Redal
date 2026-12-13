# Prototype report — overnight run 2026-12-14 (autonomous, user asleep)

**Deliverable:** `C:\RustyMedal\prototype\redal.exe` (8.4 MB) — ObsLite engine (MIT, pin
`93d96d8`) + Redal patches, built and verified on this rig tonight. Launch it, play, press
**Ctrl+Alt+B** to save the last seconds, **Ctrl+Alt+R** to start/stop a recording. Clips land in
your Videos folder. Settings: `%APPDATA%\obs-lite\settings.json` (created on first change/exit).

## Verified tonight (commands actually run)

- Upstream build from pin: `cargo build --release` in `ObsLite/` — clean, 4m21s.
- Spike selftest (`--selftest 20 spike.mp4 replay`, then 12 s and 6 s reruns on patched builds):
  replay file 3.82 s, **first video packet keyframe (`K__`)**, `ffmpeg` decode exit 0 for both
  the recording and the replay, every run.
- **Our probe trim + ≤10 MB export read their MP4 and decode clean** (trim 0.5–2.5 s → 2.52 s,
  1.5 MiB, decode exit 0; export → 1.8 MiB, decode exit 0). No defrag step needed for
  cleanly-stopped files.
- Upstream test suite on patched code: **237 passed, 0 failed, 5 ignored** (`cargo test --release`).
- GUI end-to-end: window titled **Redal**; Controls show **Stop Replay Buffer** active and
  status bar `Replay buffer active` with no user action (replay-on-at-launch works — screenshot
  `replica-obslite/screens/S01-main-replaying.png`; note the app hides itself from capture by
  default, which is why verification used a portable `hide_from_capture:false` settings file,
  since removed). **Ctrl+Alt+B saved `Replay 2026-12-14 01-08-43.mp4`** (4.25 MB, 11.4 s,
  keyframe-first, decode exit 0) into Videos.
- Final binary: selftest exit 0 + replay decode clean; GUI launch responding, title `Redal`.

## Measured (honest numbers, this rig: RTX 5070, 2560×1440@60 capture)

- Buffer running, window covered, screen constantly changing (agent UI active): **9.6 % of one
  core** over 30 s, WS 187→190 MB, handles 882. Preview-on busy-screen sample: 5.9 %/20 s.
- The plan's <1 %-idle aspiration is **not met** under a busy 1440p60 screen with the buffer
  encoding every frame. Static-screen idle was not measured tonight. Perf tuning (Phase 7 in
  plan v4) remains open: candidates are lower default replay bitrate/resolution and encoder
  start-lag handling; do not trust vendor numbers (see BASELINE.md rule).

## Not verified tonight (do not mistake the prototype for these)

- **Per-app audio runtime**: code path present upstream + test suite green, but the GUI
  Application-Audio flow was not driven (no app-audio source was added in the smoke test).
  This was our old Step 5 blocker — verify first thing in Phase 4.
- **Webcam frame-1 fix (#303)**: implemented (latest camera picture seeded into the encoder at
  creation via `RecordConfig.overlay_seed`, drawn by the first `push_frame`), but no camera
  device was available to test here. Verify: record with webcam, extract frame 1, check overlay.
- **Exclusive-fullscreen game**: no game was launched; the DXGI-duplication path is exercised
  for display capture but not against a real exclusive-fullscreen title.
- **Trim on a force-killed fragment**: only cleanly-stopped files were trimmed tonight.
- **Long soak on the new engine**: longest GUI run ~minutes. The 30 min → 3 h soaks are Phase 7.

## Patches carried on branch `redal-prototype` in `ObsLite/` (uncommitted in RustyMedal; clone is excluded from the RustyMedal index)

Committed in the clone as the prototype patch stack — inspect with `git -C ObsLite log --oneline main..redal-prototype`:

1. `Cargo.toml`: standalone `[workspace]` (clone lives inside RustyMedal tree) + `[[bin]] name="redal"`.
2. `src/app.rs`: replay buffer starts at launch (`App::new` → `start_replay`); session seeds overlay from latest camera frame.
3. `src/capture.rs`: `RecordConfig.overlay_seed` field.
4. `src/win/capture.rs`: seed `push_overlay` right after encoder creation, before first `push_frame` (fix #303).
5. `src/media.rs`: replay `Ring` byte cap (`seconds × 4 MB/s + 32 MB`, whole-keyframe-interval eviction, byte accounting on all paths).
6. `src/config.rs`: default `save_replay` hotkey `Ctrl+Alt+B`.
7. `src/main.rs`: window title `Redal`; `src/linux/capture.rs`: test-literal field update.

## Rule changes made tonight (per user instruction, user asleep)

- `AGENTS.md`: overnight/unattended rule — never ask, decide+log+continue, shutdown at goal end.
- `opencode.json`: work tools allowed; `question` denied.
- `docs/ai/PROJECT-STATE.md`: rewritten for adoption direction, soak stopped/superseded, model
  routing corrected. `docs/ai/BASELINE.md`: probe baseline numbers.
- Pre-adoption snapshot: commit `402ba9b`, tag `pre-adoption`.

## Next steps when you're back (plan v4 order)

1. Drive the per-app audio GUI flow + a real exclusive-fullscreen game capture (closes spike musts).
2. Verify webcam frame-1 with a camera; trim a force-killed fragment.
3. Proper Phase 2 adoption into the RustyMedal workspace (vendor tree, `redal-clips` seam) —
   tonight's prototype intentionally kept the clone standalone to get you a binary by morning.
4. Perf pass against the 9.6 % number before calling anything "stable" beyond tonight's checks.
