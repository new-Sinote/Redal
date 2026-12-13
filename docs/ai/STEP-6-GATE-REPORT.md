# Step 6 gate report — performance (PresentMon baseline, soak, drift)

**Status: IN PROGRESS — Phases B and D complete; Phase C soak pending at time of writing.
Fill-in happens before this report is finalized. Step 7 not started.**

Commits: method `ff84cb9`; tooling `8b36e1d`; harness/analysis fixes `16f87d0`, `af45c87`,
`c4671a9`. Recorder code under test: unchanged since Step 5 (`7a5bbff` + merge `34e9bfb`);
no recorder features were added or changed in Step 6.

Every claim below is labelled **Verified** (measured here), **Reported** (documented
elsewhere), or **Unverified**. Results are **single-machine** (RTX 5070, Windows 11
preview build 26300) and do not generalize to other hardware or retail Windows.

## Rig incidents (method amendments before reruns, per protocol)

1. **Invalid first CPU run:** PowerShell `-File` argument binding collapsed
   `-Configs 1,2,3,4` into a single pass labelled `c1234` (5 identical recording passes,
   no baseline). Detected from pass IDs; data quarantined in
   `bench/results/step6-invalid-cfgbind/`, excluded. Harness fixed to parse CSV text
   (`16f87d0`) and re-run.
2. **CPU scene initially DWM-paced, not CPU-saturating:** splitting calibrated work
   across threads made the scene present at display rate with idle cores. Fixed to
   per-thread fixed iteration counts (all cores busy); CPU scene re-run (`c4671a9`).
3. **Cfg3 occlusion (first CPU run):** the windowed CPU scene lost foreground after
   Redal launched; only 2.5 % of presents were displayed. Fixed with a foreground-keeper
   job; CPU scene re-run. GPU scene (fullscreen popup) was never occluded (99.8 %
   displayed in all configs).
4. **Phase D rig defects (two invalid runs):** (a) VoiceMeeter in the audio path added
   ~290 ms latency (run discarded); (b) generator audio scheduling accumulated device
   clock skew (step +125 ms). Fixed scheduling (per-packet re-anchor); final run below.
5. **PresentMon hang (tooling check):** a stale `PresentMon` ETW session left by a killed
   run blocks new instances; the pinned invocation uses `--stop_existing_session
   --terminate_after_timed` (method §6).

## Phase B — PresentMon gate (custom scene, configs 1–4; config 5 Medal not run)

### GPU-bound scene (2560×1440, ~110 fps, tearing presents)

| Metric | Baseline (cfg1 pooled) | Recording (cfg2) | Delta | Verdict (locked thresholds) |
|---|---|---|---|---|
| Avg FPS | 109.28 | 108.16 | **−1.02 %** | **FAIL** (threshold −1.0 %; noise floor ±0.46 %) |
| 1 %-low FPS | 83.20 | 101.27 | +21.7 % | INCONCLUSIVE (noise floor ±47 % — baseline pass r0 cold outlier 60.2 vs ~100–107 all other passes) |
| 0.1 %-low FPS | 45.88 | 73.58 | +60.4 % | INCONCLUSIVE (noise floor ±125 %) |
| p99 frame time | 9.31 ms | 9.43 ms | +0.11 ms (+1.2 %) | INCONCLUSIVE (within noise floor) |
| Stutter/pass | 1.4 | 0.4 | −1.0 | PASS |
| Redal CPU (H6) | — | median 3.68 % core | — | PASS (≤5 %) |
| GPU encoder (H7) | — | median 6.9 % | — | PASS (≤12 %) |

Per-pass medians (robustness view, not the locked pooled verdict): 1 %-low baseline
100.0 vs recording 101.7 (+1.7 %); the pooled baseline tail is dragged by the single
cold pass r0. The −1 % average delta is consistent across all five recording passes
(107.9–108.5 vs 109.1–109.6 fps) — a real, marginal ~1 % average cost on this scene,
mechanistically consistent with ~7 % GPU encoder contention. **Verified.**
Save windows (config 4, 15 saves): p99 9.29–9.47 ms vs recording pooled 9.43 ms —
no save spikes. **Verified.**

### CPU-bound scene (640×360, fixed-iteration work on all cores)

| Metric | Baseline | Recording | Delta | Verdict |
|---|---|---|---|---|
| Avg FPS | 152.08 | 186.03 | +22.3 % | INCONCLUSIVE (noise floor ±3.6 %; see rig note) |
| 1 %-low FPS | 100.89 | 93.68 | −7.15 % | INCONCLUSIVE (noise floor ±9.1 %) |
| 0.1 %-low FPS | 75.36 | 63.94 | −15.2 % | INCONCLUSIVE (noise floor ±21 %) |
| p99 frame time | 8.96 ms | 9.25 ms | +0.29 ms (+3.2 %) | INCONCLUSIVE (within noise floor) |
| Stutter/pass | 0.0 | 0.4 | +0.4 | PASS |
| Redal CPU (H6) | — | median 2.43 % core | — | PASS (per-pass max 6.23 %, first pass startup-inclusive) |
| GPU encoder (H7) | — | median 6.8 % | — | PASS |

**Rig note (Verified):** average FPS *rises* ~22 % when Redal records on this scene in
both runs — DWM composition pacing changes when WGC monitor capture is active, so
average FPS on the CPU scene is not a valid recorder-cost signal in this rig (the
pre-fix saturated scene showed the same artifact). Tail metrics (the perceptually
relevant ones) show no significant recording cost, but the noise floor exceeds the
thresholds, so H1–H4 are INCONCLUSIVE rather than PASS. Save windows (healthy passes):
p99 8.3–13.7 ms vs pooled recording 9.25 ms; two passes' save windows were occluded by
the `probe save` console (17–19 frames) and are excluded above — no solve spikes in the
remaining 9 windows. Idle-detection presence cost (cfg3): avg +12.6 % (same DWM
artifact), tails within noise — presence cost is below this rig's resolution; the
direct idle measurement from Steps 3/5 (0.016 s CPU over 18–45 s) remains the evidence
for idle cost.

## Phase C — Soak (3 h)

PENDING — filled in on completion (slope + 95 % CI per series; H8 verdict).

## Phase D — A/V drift (recorder-side, 300 s run after rig fixes)

Third run (VoiceMeeter closed, per-packet re-anchored scheduling), 30 s clip saved at
~290 s: flash/beep offsets **+197…+220 ms, mean ≈ +210 ms, trend ≈ 0 ms over the clip**
(first→last −0.0 ms; thirds ≈ +209/+208/+207 ms). **Verified.**
Interpretation: the constant term is generator emission latency (the render endpoint
reports 0 ms stream latency; actual hardware/engine latency ≈200 ms is unmeasured by
the device), not recorder drift. The **trend — the recorder-side drift signal — is
zero within measurement resolution** over the clip, and the absolute recorder offset is
bounded by the Step 4/5 ffplay-rig measurements (−22 ms → corrected +6 ms mean) rather
than by this generator. H9: **trend PASS; mean offset INCONCLUSIVE (generator-bound)**.
A self-calibrating generator (loopback-timestamped emission) would be needed to split
the constant; not run.

## Configuration 5 (Medal) — NOT RUN for the custom scene

Pre-checks (method §4): Medal launches (5 processes + MedalEncoder, dxgi loaded), but
produces **no clip** of `bench/scene.exe` across two attempts (F8/F9 after foreground
activation) — Medal does not recognise the custom scene process. Per the amended
method, config 5 is "not run" for this scene. It remains runnable only against the
real-game secondary scene, which is still pending user nomination. No Medal numbers
appear anywhere in this report; none were estimated. **Verified (pre-check outcome).**

## Not run / needs the user

- Real-game secondary scene (both PresentMon configs and Medal config 5): needs a game
  title + benchmark/replay path from the user.
- Exclusive-fullscreen variant: `SetFullscreenState` returns
  `DXGI_ERROR_NOT_CURRENTLY_AVAILABLE (0x887A0022)` on this build even after warm-up
  retries; passes ran borderless with the failure logged per pass. **Verified unavailable here.**
- VRR/G-Sync state: not programmatically readable on this build; recorded as operator
  check. Defender real-time state: `Get-MpPreference` unavailable in this shell →
  recorded `unknown`.
- Tray clicks, elevated hotkey: carried over UNVERIFIED from Step 3.
