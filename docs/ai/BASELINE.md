# Baseline — probe recorder numbers ObsLite/Redal must be compared against

Measured on this rig (RTX 5070 12 GB driver 596.49, i5-14400F no iGPU, Windows 11 26300,
Rust 1.100.1). Written 2026-12-14 during Phase 0 teardown. The Step 6 soak was stopped early
at user direction (engine adoption supersedes its gate); samples preserved untouched in
`bench/step6soak/samples.csv`.

| Metric | Probe recorder | Source |
|---|---|---|
| Recording CPU | 3.2 % of one core (Step 3); soak average 305.98 s CPU / 8,980 s = 3.41 % | `STEP-3-GATE-REPORT.md`; `bench/step6soak/samples.csv` final row `8980,305.98,338.5,374.4,565,0` |
| Working set | 131 MB steady (Step 3); soak drift 57.1 MB → 338.5 MB over 8,980 s (private 374.4 MB) — drift unexplained, superseded recorder so not pursued | Step 3; soak samples head/tail |
| Handles | flat ~565–570 for the whole soak | soak samples |
| Hotkey save | 51 ms, keyframe-first, decode clean | Step 3 |
| Duplicate frames | 36 % over 30 min (unexplained; canvas/CFR producer in the adopted engine is expected to beat it — measure, don't assume) | `docs/ai/PROJECT-STATE.md` (pre-2026-12-14 version) |
| Per-app audio | BLOCKED in probe (activation API fail-fasts) | `docs/ai/STEP-5-GATE-REPORT.md` |
| Step 7 export | `tone80.mp4` trim → 9.5 MiB, ffmpeg decode exit 0 | `docs/ai/STEP-7-REPORT.md` |

Gate rule for the adopted engine (plan v4): same scene script + sampler, relative comparison
against this table. Vendor-published perf numbers are not thresholds.
