# Prompt: pick the auto-clip detection method for Redal (Valorant first)

Copy everything inside the fence to another AI. It is self-contained: context, constraints,
what is already known (to verify, not trust), deliverable format.

```text
You are a research engineer. Do extensive, source-backed research and then make ONE decision:
which auto-clip detection method should a specific Windows game recorder adopt for VALORANT?

## Our project (context you must design for)

Redal is a Windows-first, native-Rust, Medal-style game clipper (solo/small team, open source).
Current state: a working prototype exists (prototype/redal.exe) built on ObsLite's MIT engine
(pinned 93d96d8, patched) plus our own library/trim/export assets in a separate probe codebase
not yet integrated into the recorder UI.

Recorder facts you can rely on:
- Capture: WGC for windows, DXGI Desktop Duplication for displays/exclusive fullscreen;
  D3D11 GPU compositing; Media Foundation hardware H.264 encode (NVENC on this rig) + AAC;
  in-process MP4 mux, fragmented while recording (crash-safe), finalized on stop.
- Replay buffer: encoded packets in RAM, duration-bounded (default 20 s, max 600 s) AND
  byte-capped by our patch (whole-keyframe-interval eviction); clips always start on an IDR.
- Preview pipeline already produces downscaled CPU preview frames at a configurable fps
  (default 5) from the capture session.
- Audio: WASAPI system loopback, microphone, and per-app loopback (one game's audio isolated
  from Discord etc.), all timestamped on one QPC clock (i64, 100 ns units) shared with video.
- Tray app, global hotkeys (Ctrl+Alt+R record toggle, Ctrl+Alt+B save replay), settings JSON.
- Target rig: Windows 11, RTX 5070, i5-14400F (no iGPU), 2560x1440 @ 60 capture target.
- Hard project rules: no game injection/hooking/DLL loading into the game, no reading game
  memory, no synthesized input, no FFmpeg at runtime (dev/verification only), frames stay
  GPU-resident on the encode hot path (small bounded low-fps region copies for analysis are
  acceptable if justified), near-zero idle CPU when the game is not running, bounded memory
  everywhere, permissive licensing only for new dependencies (MIT/Apache/BSD/Zlib; GPL-2.0
  for our own code), clips folder is the source of truth (no database).

## What we are deciding

The ONE primary detection method for automatic Valorant highlight clips in v1, plus at most
one supporting signal. Events wanted, ranked: Kill, Ace/4K/3K/2K, First Blood, Death,
Knife Kill; later (not v1-critical): Assist, Clutch, Thrifty, Flawless, spike events.
Assume no Riot partnership, no Riot API production key, no Overwolf approval. Assume the
user plays Competitive/Unrated/Swiftplay on default HUD unless they changed it, English UI
unless stated otherwise.

## Findings so far (verify independently - do not take these on faith)

1. Riot has NO official Valorant Live Client Data API (the 127.0.0.1:2999 LCD API is League
   of Legends only; a Riot dev-relations feature request #618 asks for Valorant support).
2. Official Valorant API = content/match/ranked/status only; no timeline endpoint, and
   personal/dev keys get no access (production-key pitch process only).
3. Riot began blocking unknown-app game-memory access in VALORANT from 2026-10-06
   (approved tools grace period to Apr 2027); memory reading is off the table regardless.
4. Riot Valorant game policy: unapproved = real-time-advantage overlays/data and map-blocking
   overlays; approved-with-opt-in = player stats, training/reflection tools, stream-assist.
5. Shipped pixel-based implementations converge on the killfeed: Clipit (Rust/MIT, 4 fps
   770x290 corner branch from WGC capture, yellow top/bottom portrait-edge identity,
   round-end +40 s deferred save, tuned on 40 clips), OwnClips (yellow-outline
   kill/death/assist + user-calibrated killfeed box + ShooterGame.log match boundaries),
   Segra's ValorantIntegration.cs (yellow-edge color test + red/teal victim name-box +
   4-poll confirmation + KILLED BY OCR death confirm, but Compile-Removed at HEAD),
   Momento (reads killfeed afterwards, approximate context, beta), Aditor (no-ML templates +
   scoreboard digits, published accuracy reports, rejected an audio-fingerprint experiment).
6. WatchDog (thrtn70, GPL-2.0, WPF+embedded OBS) detects via Riot Client lockfile local API
   state-diffing (kills/health/roundKills/spikePlanted fields) with WebSocket + polling
   fallback, then delayed buffer save with cooldown. Its assumed payload schema matches no
   documented Riot presence/LCD shape and its tests use synthetic JSON only - efficacy
   against the real API is unverified.
7. Overwolf GEP delivers structured Valorant events (kill_feed with attacker/victim/weapon/
   headshot/assists, kill/death/assist counters, round_phase, scoreboard alive states,
   spike_defused/detonated, planted_location) but requires formal Riot+Overwolf approval;
   private Valorant apps are no longer accepted.
8. Medal (closed) lists Kill/2K/3K/4K/Ace/Death/Assist/Knife Kill/First Blood/Clutch/
   Thrifty/Flawless for Valorant, claims standard Windows graphics capture with no memory
   reads; staff confirms multikill clips finalize after round/match end and detection breaks
   on Valorant patches until Medal updates; streamer mode interferes with detection.

## Methods to compare (cover all, add any you find that shipped)

A. Structured vendor events (Overwolf GEP class)
B. Riot Client local API via lockfile (state-diffing; full-event and splitting-only variants)
C. Official Riot API post-match data
D. Killfeed vision - yellow-border identity (Clipit/Segra/OwnClips/Momento class)
E. HUD OCR/template parsing (killfeed name OCR, scoreboard digits, banner templates)
F. ML vision (YOLO-style kill-banner detection)
G. Audio cue detection (kill-confirm onsets/pitch templates; generic audio-classifier fallback)
H. Session recording + offline analysis (full-match capture, detect afterwards)
I. Game log tailing (ShooterGame.log state lines) as event or gating signal
J. Any other shipped method you can evidence (e.g. publisher partnerships, replay-file parsing)

## Evaluation criteria (score every method on each, with evidence)

1. Accuracy evidence: precision/recall or equivalent, sample sizes, who measured it
   (vendor claim vs author-tuned vs published holdout). Flag unverified claims explicitly.
2. Timestamp accuracy and latency from event to saved clip.
3. False-positive/negative modes and their guards (teammate kills, spectating, menus,
   replays, spike/Clove/Phoenix edge cases, streamer mode, HUD scale/aspect/language).
4. Patch fragility: what breaks when Valorant's UI/API changes, and observed breakage history.
5. Anti-cheat and ToS exposure: memory/injection/input/overlay/real-time-advantage analysis
   against Riot's published policy and the Oct 2026 memory-access block. Assume Vanguard.
6. Runtime cost in OUR engine: added CPU/GPU at 2560x1440@60 with buffer running (baseline
   today: ~6-10% of one core busy-screen; detector must stay near noise, zero when idle),
   extra RAM, interaction with our preview pipeline and per-app audio taps.
7. Implementation complexity in Rust against our existing modules (preview frames, per-app
   PCM with QPC times, replay ring range-save, settings/tray/hotkeys): estimate honestly,
   including calibration UX needed for HUD variance.
8. Maintenance burden per Valorant patch and per Windows update.
9. License/reuse: what may be adapted (patterns vs code) under MIT/GPL-2.0/GPL-3.0/none.
10. Event coverage against our ranked list, especially Assist and Clutch feasibility.

## Deliverable (exactly this structure)

1. EXECUTIVE PICK: the single primary method (name it), one paragraph why it wins for THIS
   project/rig/rules, and the single supporting signal if any (or "none").
2. COMPARISON TABLE: every method x criteria 1-10 summarized in cells, confidence column
   (verified / vendor-claim / author-claim / unknown) per row.
3. RUNNER-UP: second-best method and the specific conditions under which it would beat the
   pick (e.g. if pixel detection fails its accuracy gate in spike).
4. REJECTED METHODS: each rejected method with the decisive evidence (not vibes).
5. SPIKE PLAN: a time-boxed bench experiment on one Windows PC before product code -
   practice range -> deathmatch -> custom match protocol, dataset labeling method,
   precision/recall targets, timestamp-error target, kill criteria that would overturn
   the pick, and the exact measurements to record.
6. IMPLEMENTATION SKETCH: how the pick maps onto our modules (which existing frames/taps
   feed it, what new thread/state machine, how clips are named/saved, settings surface),
   plus the first three implementation steps in order.
7. RISKS AND UNKNOWNS: what could invalidate the pick, what evidence is missing, and what
   you could not verify. List sources with URLs; prefer primary sources (Riot, Microsoft,
   vendor docs, repository code) over summaries, and label every load-bearing claim.

Rules: cite sources for load-bearing claims; distinguish verified facts from assumptions;
do not recommend anything requiring game memory access, injection, input synthesis, or
unofficial credential handling without flagging it as a hard risk; do not invent accuracy
numbers. If evidence is insufficient for a confident pick, say so and name the experiment
that would resolve it.
```
