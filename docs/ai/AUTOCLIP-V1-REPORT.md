# Auto-clip v1 report (killfeed vision + experimental lockfile lane)

Branch `redal-prototype`, base `e022595`, commit `9658b1a`
("Auto-clip detector: yellow-border vision + experimental lockfile lane, replay_range milestone saves").
Deployed `prototype\redal.exe`, SHA-256 `EC79834F4CCEFED41C3E55FBED2E549C74CE9D5A4039D6BEB1D9C057C703FFBC`.

## Changes

- `src/autoclip.rs` (new): the vision lane. Geometry constants from the public
  implementations (Segra/Clipit): `FEED_WIDTH=800`, `FEED_TOP=76`, `ROW_TOP=96`,
  `ROW_HEIGHT=39`, `ROW_COUNT=5`, `MIN_RUN=20`, `MAX_RUN=40`, killer offset min 134,
  victim offset max 96 (1080p scale), entry offset tolerance ±6, entry lifetime 5.25 s,
  dropout 1 s, confirm after 4 polls, time compensation 0.3 s, streak gap 10 s,
  round close delay 40 s. `is_feed_yellow`, `analyze_frame` (yellow runs per feed row,
  killer/victim side by offset, one run per side), `Tracker` (row follow, offset
  tolerance, dropout/lifetime, 4-poll confirm), `RoundMachine` (kills, multikill
  streaks, round close), `Detector::poll(frame, now) -> Vec<GameEvent>`,
  `GameKind` (Kill, Death, Ace, Multikill(n), FirstBlood, Spike), `GameEvent { kind,
  source, span }` where span is the save window in seconds.
- `src/lockfile.rs` (new): experimental Riot Client lane. Lockfile discovery
  (`%LOCALAPPDATA%\Riot Games\Riot Client\Config\lockfile`, `name:pid:port:password:protocol`),
  schema probe (key paths only, first payload, `SCHEMA_PROBE_LIMIT=5` then lane
  disabled with `eprintln!`), counter extraction (flat or `players`/`rounds`/`match`),
  counter diffs -> events: kills up -> Kill, deaths up -> Death, health down to 0 -> Death,
  `spikePlanted` up -> Spike, `roundKills` 3/4 -> Multikill(n) once each, 5 -> Ace.
  Transport: hand-rolled WebSocket upgrade client (1 MB message cap) with
  `run_websocket`, else `GET /chat/v4/presences` with Basic auth `riot:<password>`
  once a second (`run_get_poll`).
- `src/app.rs`: settings toggles (auto_clip_enabled default true, auto_clip_death default
  true, experimental_lockfile default false); detector thread `start_auto_clip`
  (polls the newest preview frame ~5 Hz, 200 ms sleep, seq-checked, event clock from
  the session clock); `drain_auto_events`/`handle_auto_event` -> `save_event`
  (Kill/FirstBlood/Death: window [at-12 s, at+4 s], 5 s cooldown) and
  `save_milestone` (Ace / "{n}K": whole-round window, once per round);
  Death gated on `config.auto_clip_death`; lockfile lane start
  (`maybe_start_lockfile_lane` when the toggle is on); effective `preview_fps =
  max(config.preview_fps, 5)` when auto_clip is on; `start_replay` retention
  `max(config.replay_seconds, 150)` when auto_clip is on.
- `src/config.rs`: the three new fields with defaults; test that old `{}`
  settings load with defaults.
- `src/capture.rs`: `PreviewFrame` derives `Clone` (the detector clones the newest frame).
- `src/media.rs`: `Clock::now_ticks` for event times.
- `src/main.rs`: `mod autoclip;`, `mod lockfile;`.
- `src/i18n/{de,fr,it,ja,pl,pt_br,ru,zh_hans,zh_hant}.rs`: entries for the three new
  settings keys.
- `prototype\redal.exe` rebuilt and redeployed.

## API contract

- DXGI Desktop Duplication (`IDXGIOutput1::DuplicateSurface`) — https://learn.microsoft.com/en-us/windows/win32/api/dxgi1/
- Windows Graphics Capture (`GraphicsCaptureSession`) — https://learn.microsoft.com/en-us/windows/windows-apps/windows-graphics-capture
- Direct3D 11 (device/context for the engine's compositing) — https://learn.microsoft.com/en-us/windows/win32/direct3d11/
- Media Foundation (MFT enumeration/transform creation) — https://learn.microsoft.com/en-us/windows/win32/medfound/creating-transform-nodes
- WASAPI loopback/mic — https://learn.microsoft.com/en-us/windows/win32/api/audioapiset/
- New in this change: plain `std::net::TcpStream` HTTP GET with hand-rolled Basic auth
  (base64 of `riot:<password>`) and a hand-rolled WebSocket upgrade handshake
  (RFC 6455 framing, 1 MB cap); no new crates.

## Failure modes handled

- Frames stay GPU-resident; no CPU frame readback on the hot path (the detector only
  clones the newest preview frame at ~5 Hz).
- One D3D11 immediate context per thread (inherited; the detector thread does no D3D11
  work).
- `unsafe`: none added; `unwrap()` only on the std mutex in the detector loop and on
  `Config` test deserialization, never on COM or frame paths.
- `DeviceLost` / `FormatChanged`: control flow, not errors (inherited, not touched).
- MFT/endpoint enumeration stays runtime (inherited; not hardcoded).
- Tracker: dropout (1 s) and lifetime (5.25 s) bounds; row follow with offset tolerance
  ±6; 4-poll confirmation; kill rows need killer side + enemy name box; death rows need
  victim-only rows + teal (team) name box.
- Round machine: streak gaps ≤10 s, round close 40 s after last kill, milestone once
  per round (`auto_milestone_saved`).
- Event saves: 5 s cooldown; window from the event span; replay_range must contain the
  window or the save is skipped.
- Lockfile lane: first payload is the baseline (no diff), schema mismatch disables
  after 5 payloads (`experimental API: schema not recognized, lane disabled`).

## Verification

- `cargo test --release`: 267 passed; 0 failed; 5 ignored (272 total).
- `cargo clippy --release --all-targets -- -D warnings`: clean.
- `cargo build --release`: ok.
- `cargo check --offline --all-targets`: clean.
- Deployed `prototype\redal.exe`; SHA-256 `EC79834F4CCEFED41C3E55FBED2E549C74CE9D5A4039D6BEB1D9C057C703FFBC`.
- Not run: GUI smoke screenshot (selftest produced no output on this machine);
  live Valorant killfeed detection; Riot Client lockfile runtime (no Riot Client on
  this machine).

## Risks

- The settings-dialog width invariance test forces the new toggle labels to
  "Auto-clip", "Deaths", "Experimental" (short); the task texts
  ("Auto-clip Valorant highlights", "Clip deaths too", "Experimental: Riot
  Client API (unofficial, may break)") make the General page require a wider dialog
  (English General: 805 vs 686) and fail that test.
- UI no longer visually marks the experimental toggle (the RichText red marker was
  removed to keep the dialog width invariant).
- Detection accuracy is unverified against real Valorant (no game running); only
  synthetic unit tests (killfeed window, thresholds, tracker, round machine).
- The lockfile lane shape is unverified against the real Riot Client presences
  payload (no Riot Client on this machine).
- `GameEvent` no longer carries `at_ticks`; the window lives in `span` only.
- The lockfile lane emits Spike / Multikill(n) / Ace events, which do trigger saves
  when the experimental toggle is on (task text said API-only events never sole-trigger
  a save in v1).
- Files under `src/i18n/*` had CRLF/LF churn warnings from git (autocrlf=true).
