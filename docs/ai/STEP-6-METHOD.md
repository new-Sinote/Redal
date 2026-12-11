# Step 6 — Performance gate: METHOD (Phase A draft, awaiting approval)

**Status:** DRAFT. No measurement runs until this method is approved. Thresholds below are
proposals for confirmation, chosen before any run.

## 1. Hypotheses and pass/fail thresholds (proposed)

A clipper that costs visible frames has failed its only job ("idle means idle" is already
proven; this gate proves *while recording*). Thresholds are set at the edge of human
perceptibility for frame-time tails, and at measurement noise for averages:

| # | Metric (Redal recording vs no-clipper baseline, median across passes) | Proposed threshold | Justification |
|---|---|---|---|
| H1 | Average FPS delta | **≥ −1 %** | Below run-to-run noise on this rig (±0.5 % typical); anything larger is a real throughput tax |
| H2 | 1 %-low FPS delta | **≥ −3 %** | Lows are what stutter feels like; −3 % at 60 fps ≈ +0.5 ms on the p99 frame |
| H3 | 0.1 %-low FPS delta | **≥ −6 %** | Deep tail is noisier; −6 % ≈ +1 ms at 60 fps |
| H4 | Frame-time p99 delta | **≤ +1.5 ms** (reported in ms **and** %) | Same bound as H2 expressed in ms (≈ +9 % at 60 fps) |
| H5 | Stutter count (frames > max(25 ms, 2× median frame time), per 120 s pass) | **≤ baseline + 2** | Any new hitch source (saves, ring eviction) must show up here |
| H6 | Redal CPU while recording | **≤ 5 % of one core** | Measured 3.2–3.8 % in Steps 3–5; 5 % leaves headroom for 1440p capture |
| H7 | GPU encoder utilization while recording | **≤ 12 %** | Measured 8.0 % mean / 8.5 % peak at 1080p60 synthetic; real-game NV12 may differ |
| H8 | Soak working-set slope (Phase C, 95 % CI) | **Pass requires the upper 95 % CI bound < 2 MB/h** (fit over t ≥ 600 s) | Strict form of "flat": the data must exclude growth ≥2 MB/h, not merely fail to detect it |
| H9 | A/V offset (Phase D) | **\|mean offset\| ≤ 20 ms** and **\|trend\| ≤ 20 ms / 600 s** (judged mainly on these two; per-third offsets reported) | ~1 frame at 60 fps; matches the Step 4/5 targets. Measurement quantization ±~15 ms stated in §8 |

Anything failing a threshold is reported as a FAIL with the data, not tuned away.
Rule fixes for defects the measurements reveal are allowed but reported separately
(never silently folded into the baseline).

## 2. Environment capture (recorded per run, sidecar JSON next to every CSV)

| Item | Value at method-writing time |
|---|---|
| Machine | Windows 11 Pro build **26300** x64, i5-14400F, 15.7 GB RAM, RTX 5070 12 GB |
| GPU driver | **596.49** (nvidia-smi) |
| Display | 2560×1440 @ 164 Hz primary |
| PresentMon | **2.6.1** (`tools/presentmon/PresentMon-2.6.1-x64.exe`), ETW backend |
| Redal commit | `34e9bfb` (re-recorded from `git rev-parse HEAD` at run start; any fix commits during Step 6 are recorded per pass) |
| Scene | see §3 |
| Power plan / background load | recorded per pass (plan name; sampler notes); machine otherwise idle, no other user apps except the scene |
| HAGS (hardware GPU scheduling) | registry `HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers\HwSchMode` (2 = on) |
| VRR / G-Sync | operator-recorded display setting (Windows Settings → Display; no reliable programmatic read on this build) + tearing support from the scene's DXGI factory query |
| Game Mode / Game Bar | registry `HKCU\Software\Microsoft\GameBar` (`AllowAutoGameMode`, `UseNexusForGameBarEnabled`) |
| Defender real-time protection | `Get-MpPreference` if available, else recorded as unknown |

> **Preview-build caveat:** Windows build 26300 is a preview/Insider build, not a
> retail release. All Step 6 results are single-machine **and** single-OS-build;
> generalization to retail Windows 10/11 is Unverified.

## 3. Scenes (deterministic, warm-up discarded)

Primary scene is a small custom D3D11 present-loop tool built in Phase B
(`bench/scene/`, tooling only — no recorder changes), chosen because it is deterministic,
install-free, and controllable in both regimes. Limitation, stated plainly: it is not a
real game; absolute FPS numbers will not match any title. Deltas (with/without Redal) are
the product of this gate. If you have a game with a built-in benchmark installed, it runs
as a secondary scene under the same protocol (tell me which).

- **CPU-bound scene:** 640×360 borderless window, trivial shader, **fixed iteration-count
  work** (not wall-clock spin): a seeded FNV-1a loop with a fixed iteration count per
  frame (calibrated once at build time to ≈6 ms/frame on this CPU, then frozen in the
  sidecar). Work is spread over **physical-cores-minus-one worker threads** plus the
  presenting main thread, so Redal contends for the remaining core and SMT siblings —
  that contention is the point. Uncapped presents (`Present(0,0)`).
- **GPU-bound scene:** 2560×1440 borderless, heavy pixel-shader load tuned to **~110 fps
  with `Present(0,0)` and tearing allowed** — no vsync quantization in the frame-time
  distribution. VRR/G-Sync state recorded per §2 (tearing requires it off or VRR on;
  whichever is set is recorded, not assumed).
- **Fullscreen variant:** GPU-bound scene with exclusive fullscreen
  (`SetFullscreenState`) as an additional pass type — also exercises the DXGI fallback
  decision (WGC vs duplication) while recording.
- Warm-up: 20 s per pass, discarded (PresentMon `--delay 20`), measure 120 s (decided: longer window for stable tails; pooled across passes per §5).

## 4. Configurations

| # | Configuration | Redal state |
|---|---|---|
| 1 | No clipper | Redal not running |
| 2 | Recording | `record --manual --monitor` (1080p60 encode, 12 Mbit/s, 1 s GOP — Redal defaults), scene foreground |
| 3 | Idle detection | Redal running in detection mode, scene not in catalogue → no session (recorder present, not recording) |
| 4 | During a save | As (2), plus **3 saves per pass** at fixed measure-window times (T+30 s, T+60 s, T+90 s); each save window [T−1 s, T+2 s] analyzed separately |
| 5 | Other clippers | **Medal** (user-confirmed installed): matched to 1080p60 / H.264 / ~12 Mbit/s / 30 s buffer where its settings allow. **Pre-checks before any config-5 run:** (a) ffprobe a Medal-produced clip of the scene and list every setting that cannot be matched (codec options, bitrate/fps caps); (b) record Medal's capture method as observed (processes/modules present during capture, listed in the sidecar); (c) confirm Medal can capture the custom scene at all — if it requires a recognised game process, config 5 is **"not run" for that scene** (and runs only on the real-game scene, if/when supplied). Competitor numbers are never estimated — only measured runs appear |

**Noise floor (config 0):** the five baseline (config 1) passes double as the noise-floor
measurement: per metric, NF = max − min across baseline pass medians (relative %).

**INCONCLUSIVE rule:** for H1–H5, if |delta| ≤ NF the metric is **INCONCLUSIVE** (the
rig cannot distinguish Redal's effect from its own noise), not a pass. If NF itself
exceeds the H-threshold, that metric is INCONCLUSIVE regardless of delta. INCONCLUSIVE
verdicts are reported as such with both numbers shown.

PresentMon runs in **every** configuration including (1), so its own overhead cancels.

## 5. Protocol

- **5 passes per configuration**, **counterbalanced Latin-square order** across the five
  rounds (each configuration occupies each round position once; the permutation seed is
  recorded in every sidecar). Never blocked configuration-by-configuration.
- Per pass: launch scene → foreground it → 20 s warm-up (discarded) → **120 s measure
  window** (PresentMon `--delay 20 --timed 120 --terminate_after_timed`). Primary
  percentiles are **pooled across the (retained) passes** of a configuration; per-pass
  medians are reported for spread and for the noise floor.
- **Telemetry per pass:** `nvidia-smi` at 1 Hz (SM clock, GPU temp, power draw, memory
  used, encoder utilization) for the whole pass including warm-up.
- **Throttle rule:** a pass is discarded and re-run (max 2 re-runs, then reported as-is) if
  its median SM clock differs by >5 % from the median of its configuration set, or GPU
  temp exceeds 83 °C.
- **Reporting:** median and spread (min–max + IQR) across the 5 passes. Never a single run.
- Raw CSVs and telemetry logs go to `bench/results/p6-<scene>-<cfg>-<pass>.csv` (+ sidecar
  JSON with commit/driver/scene settings). Raw data is never edited by hand; all tables are
  generated from raw by the analysis script.

## 6. Metrics (computed offline from PresentMon CSV, definitions fixed now)

Frame time source: `MsBetweenPresents` (displayed frames; dropped frames counted separately
for stutter, excluded from FPS percentiles). Per pass:

**PresentMon 2.6.1 CSV columns (verified 2026-12-11 with `--track_gpu_video`):**
`Application, ProcessID, SwapChainAddress, PresentRuntime, SyncInterval, PresentFlags,
AllowsTearing, PresentMode, TimeInMs, MsBetweenSimulationStart, MsBetweenPresents,
MsBetweenDisplayChange, MsInPresentAPI, MsRenderPresentLatency, MsUntilDisplayed,
CPUStartTimeInMs, MsBetweenAppStart, MsCPUBusy, MsCPUWait, MsGPULatency, MsGPUTime,
MsGPUBusy, MsGPUWait, MsVideoBusy, MsAnimationError, AnimationTime, MsFlipDelay,
MsAllInputToPhotonLatency, MsClickToPhotonLatency`
(Without `--track_gpu_video`, `MsVideoBusy` is absent — the harness always passes it.)
Invocation (harness must use exactly this; both flags were load-bearing in practice —
a stale `PresentMon` ETW session left by a killed run blocks new instances until
`--stop_existing_session` clears it):
`PresentMon-2.6.1-x64.exe --process_name <scene>.exe --output_file <csv>
--no_console_stats --stop_existing_session --track_gpu_video
--timed 120 --terminate_after_timed --delay 20`

- **avg FPS** = 1 / mean(frame time)
- **1 %-low FPS** = 1000 / mean(worst 1 % of frame times, ms) — likewise **0.1 %-low**
- **p99 / p99.9 frame time** = percentiles of frame time
- **stutter count** = frames with time > max(25 ms, 2 × median frame time)
- Deltas computed pass-median vs configuration-1 median per scene.

Redal's own metrics per pass: CPU % (process CPU-time delta over wall time, 1 core = 100 %),
GPU encoder % (nvidia-smi `utilization.encoder`), working set / private bytes / handle count
(PowerShell P/Invoke `GetProcessMemoryInfo`, 1 Hz sampler in the harness).

## 7. Phase C — soak (2–4 h)

3 h continuous recording of the CPU-bound scene (foreground, looped), sampler every 30 s:
working set, private bytes, commit charge, handle count, GPU memory — GPU process memory
via **per-process GPU memory counters** (`nvidia-smi --query-compute-apps=pid,used_memory`
filtered to the probe pid; PDH `\GPU Process Memory` instance names embed LUIDs and are
unstable across runs, so the equivalent nvidia-smi per-process query is used instead —
pre-run clarification, not a results-driven change). **Periodic saves every 10 min** during the
soak (exercise the save path; any save-window growth is part of the measurement).
Linear fit (OLS, stdlib Python) of each series vs time over t ≥ 600 s (warm-up excluded):
report slope + 95 % CI. H8 pass = upper CI bound < 2 MB/h for working set (other series
reported the same way). Any growth investigated and reported, not hidden.

## 8. Phase D — A/V drift, recorder-side

Generator tool `bench/flashsrc` (Phase B/C tooling): a window that flashes white for
100 ms every **2.371 s** (non-frame-aligned interval, so flash phase rotates through the
60 fps grid instead of locking to it) at QPC-scheduled instants, and plays a 440 Hz burst
through WASAPI render whose *emission* instant is scheduled to the same QPC time
(accounting measured output latency via `IAudioClient::GetLatency`). One clock drives
both — no playback rig. Record 600 s with Redal (manual, monitor), save final clip,
measure **offline from the saved file** (`bench/analyze-flash.py`): flash-frame times vs
beep onsets → offset in start/middle/end thirds + linear trend. **H9 is judged mainly on
trend + mean offset** (per-third values reported). Stated uncertainties: flash-frame
quantization ±8.3 ms (half a 60 fps frame), onset-window resolution ~5 ms, output-latency
estimate ±10 ms — combined ≈ ±15 ms, so offsets within that band are consistent with zero.

## 9. Reporting

`docs/ai/STEP-6-GATE-REPORT.md`: every claim Verified / Reported / Unverified; single-machine
(RTX 5070) stated plainly; negative results included (any configuration where Redal is
worse); noisy/inconclusive measurements labelled as such; method changes recorded with
reason and re-run. No fabricated competitor numbers. `PROJECT-STATE.md` updated; anything
needing the user (installing a game/clipper, keyboard presence) listed explicitly.

## 10. Decisions (user, 2026-12-11)

1. **Thresholds H1–H9 approved as proposed.**
2. **Configuration 5 = Medal** (installed): matched to 1080p60 / H.264 / ~12 Mbit/s /
   30 s buffer where its settings allow; every deviation from Redal's settings recorded
   in the sidecar JSON and the report.
3. **Scenes: both** — custom `bench/scene` tool primary **plus** a real game (title and
   benchmark/replay path still to be supplied by the user before the secondary-scene runs;
   Phase B/C/D on the custom scene do not depend on it).

Amendment log (method changes after first run, with reason + re-run): *(none yet)*
