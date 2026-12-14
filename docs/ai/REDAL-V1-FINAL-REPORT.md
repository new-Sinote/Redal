# Redal v1 — final report (2026-12-14)

Engine: ObsLite clone `C:\RustyMedal\ObsLite`, branch `redal-prototype`, HEAD `c2a8443`.
Deliverable: `prototype\redal.exe` SHA-256 `8ECF094F3E51B3F5C44D8511311EE85E66B1E85C09AAE0B81EF88AAE639390B9` (clone HEAD `c2a8443`).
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

## Addendum (2026-12-14, post-restart verification round)

- **Restart/shutdown sequence verified via event log:** boot 06:52:12 → EventLog stopped
  06:52:19 (post-restart task fired, self-deleted, shut the PC down). Next boot 07:29 was a
  manual power-on.
- **Webcam frame-1 seeding PASS (substitute):** no camera hardware on this rig, so the
  dev selftest now passes a synthetic magenta seed frame (`781b263`). `--selftest 6 …
  webcam`: frame 1 contains 20,520 magenta px (640×360 scale), identical to frame 180 —
  the overlay is present from the first recorded frame (upstream #303 fix works).
- **Fullscreen capture PASS (substitute):** ffplay testsrc2 fullscreen (borderless) on the
  primary display; replay save while fullscreen covered Redal: 15.07 s, keyframe-first,
  decode exit 0, frame mean luma 125.1, stdev 63.5 (real moving content, not black).
  True DXGI exclusive-fullscreen (flip-model) remains untested — no exclusive-mode app here.
- **Controlled perf A/B (`bench/ab-controlled.ps1`, fixed testsrc2 fullscreen scene):**
  defaults (native 1440p60, clip on) 5.9–7.4 % of one core across repeats; fps30 saves only
  ~0.4 % (sandwich A2/B2/A3: 5.90 / 5.59 / 6.11 %); earlier inversions were post-boot
  background load. **No default changed** — no variant showed a reliable, material gain.
- Deliverable exe refreshed to clone HEAD `781b263`:
  SHA-256 `4B53111F9E90143B3BCD37AC96A5A1C8519CE1F36A7D2BE81E09431D1AB082CE`.

- **Medal-style UI reskin, approach B (theme + Library grid), user-approved 2026-12-14; pass 2
  same day:** clone `c2a8443`. Theme: measured near-black ramp (`#161617` page, `#1F1F20` cards),
  **fully black-and-white chrome** — white `#F2F2F2` primary fills with `#161617` text, `#313131`
  selected rows, 8 px widget radii, Medal padding (16 px page, 12 px gaps, 14 px cards).
  **No capture mirror in the main window:** a replay-buffer card (Save/Start, Library, hotkey)
  is the home view; "Preview" in the menu bar restores the capture, and the auto-clip detector
  keeps 1080p-reference frames while hidden. Library: 760 px modal, 3-column grid of rounded
  thumbnails (duration badge, name, size), background decode on one MF thread with per-thread
  COM init, cache pruned on rescan, detail row below. GUI evidence in `bench/reskin/`.
  Gates: 270 tests / 0 failed / 5 ignored, clippy `-D warnings` clean. Deliverable refreshed:
  SHA-256 `8ECF094F3E51B3F5C44D8511311EE85E66B1E85C09AAE0B81EF88AAE639390B9`.

## Not verified (needs the real thing)

- Live Valorant killfeed detection accuracy (tested against the synthetic substitute only).
- Riot Client lockfile lane against a running client (schema probe will disable it if the
  shape differs; off by default).
- True exclusive-fullscreen (DXGI flip-model) capture; webcam seeding on a physical camera
  (substitute-tested above).
- The reskin's live click-through was verified headlessly (egui input tests), because synthetic
  mouse input stopped reaching windows in this session; the full Medal shell (approach C:
  sidebar/pages, clip detail, editor) was explicitly out of scope.

## Substitutions used instead of Valorant

Synthetic topmost killfeed window (Segra geometry, kill/death timeline), ffplay sine-tone app
for per-process audio, force-kill for crash repair. Valorant itself was not run.
