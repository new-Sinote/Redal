# Redal v1 — final report (2026-12-14)

Engine: ObsLite clone `C:\RustyMedal\ObsLite`, branch `redal-prototype`, HEAD `b5ec98d`.
Deliverable: `prototype\redal.exe` SHA-256 `4113E7771AC0651CACD6C63207971E7E369EAD06258C573AEF7AD4A6AC4409B5`.
Workspace crate `crates/redal-clips` (library scan, MF first-frame thumbnails, lossless trim,
≤10 MB re-encode export) committed in this repo at `6c23a37`.

## Features delivered

- Replay-first recorder on the ObsLite engine: WGC + DXGI-duplication capture, D3D11 BGRA→NV12,
  Media Foundation hardware encode (NVENC on this rig), WASAPI system/mic/per-app audio,
  GOP-aligned ring with byte + duration caps, Ctrl+Alt+B replay save (default hotkey), tray,
  hotkeys, settings.
- Library window over the clips folder: scan, first-frame thumbnail, rename, two-step delete,
  lossless trim, ≤10 MB export.
- Valorant auto-clip (vision lane primary): yellow-border killfeed parser on the preview frame
  (Segra geometry, 4-poll confirmation, enemy/team name-box gate), Kill/FirstBlood/Death saves
  ([at−12 s, at+4 s], 5 s cooldown), Ace/{n}K round milestones saved once per round. Experimental
  Riot lockfile lane is schema-probe-gated and **off by default**; its events save only when the
  toggle is on.

## Verification evidence (this rig: i5-14400F, RTX 5070, 2560×1440)

| Check | Result |
|---|---|
| Clone `cargo test --release` | 267 passed, 0 failed, 5 ignored |
| Clone clippy `--release --all-targets -D warnings` | clean |
| Workspace fmt / clippy / nextest / deny / machete | clean; 33/33 tests pass |
| Synthetic killfeed E2E (`bench/sim-killfeed.ps1`) | First Blood 14.8 s, 3K 14.0 s, Kill ×2, Death 13.8 s, Ace 39.9 s — all decode-clean, first packet keyframe (`K__`) |
| Crash-repair (`bench/test-crash-repair.ps1`) | PASS — force-kill mid-recording, relaunch repaired, 9.0 s file decodes, `last_recording` cleared |
| Per-app audio (`bench/test-per-app-audio.ps1`) | PASS — ffplay tone captured via process loopback with system audio off: AAC track, mean −24.1 dB |
| Library thumbnail (GUI) | Renders real first frame after allocated-rect fix (`b5ec98d`) |
| Soak 30 min (`bench/redal-soak/samples.csv`) | WS plateau 273–294 MB after ring fill, handles flat 951→955, threads flat — no leak |
| Perf A/B (`bench/ab-perf.ps1`) | Noise-dominated on the uncontrolled desktop; defaults measured 7.8–13.4 % of one core at 1440p60 (soak steady-state 12.5 %). No default change made on unreliable data |

Two auto-clip root causes found by the env-gated diagnostics (`REDAL_AUTOCLIP_LOG=1`):
window-sized preview downscale averaged the yellow borders away (fixed: preview width floor at
1080p height while the lane is on), and sim yellow (238,222,96) missed the published
`g>=r-15` predicate by one unit (detector widened to `r-25`, regression test added). Clone
commit `b0f863d`.

## Not verified (needs the real thing)

- Live Valorant killfeed detection accuracy (tested against the synthetic substitute only).
- Riot Client lockfile lane against a running client (schema probe will disable it if the
  shape differs; off by default).
- Exclusive-fullscreen capture path, webcam frame-1 seeding on hardware cameras.
- Sustained perf under a controlled moving scene (A/B above was desktop-noise-bound).

## Substitutions used instead of Valorant

Synthetic topmost killfeed window (Segra geometry, kill/death timeline), ffplay sine-tone app
for per-process audio, force-kill for crash repair. Valorant itself was not run.
