"""Step 6 analysis: PresentMon CSVs + telemetry -> tables + H1-H7 verdicts.

Reads only raw results in bench/results/step6/ (sidecar JSONs + presentmon CSVs +
nvidia-smi telemetry + probe process sampler). Writes bench/results/step6-analysis.md.
Definitions are pinned in docs/ai/STEP-6-METHOD.md §6; this script implements them.
"""
import csv
import json
import math
import os
import statistics
import sys
from collections import defaultdict

RESULTS = sys.argv[1] if len(sys.argv) > 1 else "bench/results/step6"

TH_AVG = -1.0      # H1 %
TH_P1 = -3.0       # H2 %
TH_P01 = -6.0      # H3 %
TH_P99_MS = 1.5    # H4 ms
TH_STUTTER = 2     # H5 count

def pm_rows(path):
    with open(path, newline="") as f:
        return list(csv.DictReader(f))

def fnum(v):
    try:
        return float(v)
    except (TypeError, ValueError):
        return None

def pass_metrics(path):
    rows = pm_rows(path)
    dts = []
    times = []
    dropped = 0
    for r in rows:
        dt = fnum(r.get("MsBetweenPresents"))
        # PresentMon 2.6.1 default CSV has no Dropped column; frames that were not
        # displayed have NA in MsBetweenDisplayChange (verified on this build).
        displayed = r.get("MsBetweenDisplayChange") not in (None, "NA", "")
        if dt is None or dt <= 0:
            continue
        if not displayed:
            dropped += 1
            continue
        dts.append(dt)
        times.append(fnum(r.get("TimeInMs")) or 0.0)
    if not dts:
        return None
    dts_sorted = sorted(dts)
    n = len(dts)
    def pct(p):
        k = min(n - 1, max(0, int(round(p * (n - 1)))))
        return dts_sorted[k]
    def low_fps(frac):
        k = max(1, int(round(frac * n)))
        worst = dts_sorted[-k:]
        return 1000.0 / (sum(worst) / len(worst))
    median_dt = statistics.median(dts)
    stutter_thresh = max(25.0, 2 * median_dt)
    return {
        "n": n,
        "avg_fps": 1000.0 / (sum(dts) / n),
        "p1_fps": low_fps(0.01),
        "p01_fps": low_fps(0.001),
        "p99_ms": pct(0.99),
        "p999_ms": pct(0.999),
        "stutter": sum(1 for d in dts if d > stutter_thresh),
        "dropped": dropped,
        "_dts": dts,
        "_times": times,
    }

def pooled_metrics(passes):
    dts = [d for p in passes for d in p["_dts"]]
    if not dts:
        return None
    dts_sorted = sorted(dts)
    n = len(dts)
    def pct(p):
        k = min(n - 1, max(0, int(round(p * (n - 1)))))
        return dts_sorted[k]
    def low_fps(frac):
        k = max(1, int(round(frac * n)))
        worst = dts_sorted[-k:]
        return 1000.0 / (sum(worst) / len(worst))
    return {
        "n": n,
        "avg_fps": 1000.0 / (sum(dts) / n),
        "p1_fps": low_fps(0.01),
        "p01_fps": low_fps(0.001),
        "p99_ms": pct(0.99),
        "p999_ms": pct(0.999),
        "stutter_per_pass": sum(p["stutter"] for p in passes) / max(1, len(passes)),
    }

def telemetry_stats(path):
    if not os.path.exists(path):
        return {}
    rows = list(csv.DictReader(open(path)))
    # nvidia-smi CSV headers carry leading spaces and version-dependent names:
    # match by substring instead of exact keys.
    def col(substr):
        vals = []
        for r in rows:
            for k, raw in r.items():
                if k and substr in k and raw is not None:
                    v = fnum(raw.strip().replace(" W", "").replace(" MiB", "").replace(" %", "").replace(" MHz", ""))
                    if v is not None:
                        vals.append(v)
                    break
        return vals
    clocks = col("clocks.current.sm")
    temps = col("temperature.gpu")
    enc = col("utilization.encoder")
    return {
        "clock_median": statistics.median(clocks) if clocks else None,
        "temp_max": max(temps) if temps else None,
        "encoder_mean": (sum(enc) / len(enc)) if enc else None,
        "encoder_max": max(enc) if enc else None,
    }

def proc_stats(path):
    if not os.path.exists(path):
        return {}
    rows = list(csv.DictReader(open(path)))
    if len(rows) < 2:
        return {}
    cpu = [fnum(r["cpu_s"]) for r in rows]
    elapsed = [fnum(r["elapsed_s"]) for r in rows]
    ws = [fnum(r["ws_mb"]) for r in rows]
    priv = [fnum(r["private_mb"]) for r in rows]
    handles = [fnum(r["handles"]) for r in rows]
    wall = elapsed[-1] - elapsed[0]
    cpu_pct = ((cpu[-1] - cpu[0]) / wall * 100.0) if wall > 0 else 0.0
    return {
        "cpu_pct_core": cpu_pct,
        "ws_median": statistics.median(ws),
        "ws_max": max(ws),
        "private_median": statistics.median(priv),
        "handles_first": handles[0],
        "handles_last": handles[-1],
    }

def main():
    sidecars = []
    for name in sorted(os.listdir(RESULTS)):
        if name.endswith(".json") and name != "env.json":
            with open(os.path.join(RESULTS, name)) as f:
                sidecars.append(json.load(f))
    groups = defaultdict(list)
    for sc in sidecars:
        key = (sc["scene_mode"], sc["exclusive"])
        groups[key].append(sc)

    out = ["# Step 6 analysis (generated from raw data by bench/analyze-step6.py)", ""]
    env_path = os.path.join(RESULTS, "env.json")
    if os.path.exists(env_path):
        env = json.load(open(env_path))
        out.append(f"Environment: commit `{env.get('commit')}`, driver {env.get('driver')}, "
                   f"OS build {env.get('os_build')}, HAGS HwSchMode={env.get('hags_hwschedmode')}, "
                   f"GameMode={env.get('game_mode_allow')}, GameBar={env.get('game_bar_enabled')}, "
                   f"Defender RT-disabled={env.get('defender_rtp_disabled')}, power: {env.get('power_scheme')}")
        out.append(f"VRR/G-Sync: {env.get('vrr_gsync')}")
        out.append("")

    for (scene_mode, exclusive), scs in sorted(groups.items()):
        out.append(f"## Scene: {scene_mode} exclusive={exclusive}")
        out.append("")
        # per-pass metrics + throttle discards
        per_cfg = defaultdict(list)
        discarded = []
        tele_by_cfg = defaultdict(list)
        proc_by_cfg = defaultdict(list)
        for sc in sorted(scs, key=lambda s: (s["config"], s["round"])):
            pm_path = os.path.join(RESULTS, f"{sc['id']}.presentmon.csv")
            if not os.path.exists(pm_path):
                out.append(f"- {sc['id']}: MISSING presentmon csv")
                continue
            m = pass_metrics(pm_path)
            if m is None:
                out.append(f"- {sc['id']}: no usable frames")
                continue
            tele = telemetry_stats(os.path.join(RESULTS, f"{sc['id']}.nvsmi.csv"))
            proc = proc_stats(os.path.join(RESULTS, f"{sc['id']}.proc.csv"))
            clock_ok = True
            m["_tele"] = tele
            m["_proc"] = proc
            m["_id"] = sc["id"]
            per_cfg[sc["config"]].append(m)
            if tele.get("clock_median"):
                tele_by_cfg[sc["config"]].append(tele["clock_median"])
        # throttle rule per config set
        retained = {}
        for cfg, passes in per_cfg.items():
            clocks = tele_by_cfg.get(cfg, [])
            set_median = statistics.median(clocks) if clocks else None
            keep = []
            for m in passes:
                tele = m["_tele"]
                bad = False
                if set_median and tele.get("clock_median"):
                    if abs(tele["clock_median"] - set_median) / set_median > 0.05:
                        bad = True
                if tele.get("temp_max") is not None and tele["temp_max"] > 83:
                    bad = True
                if bad:
                    discarded.append(m["_id"])
                else:
                    keep.append(m)
            retained[cfg] = keep
        if discarded:
            out.append(f"Discarded (throttle rule): {', '.join(discarded)}")
            out.append("")

        pooled = {cfg: pooled_metrics(passes) for cfg, passes in retained.items() if passes}
        # noise floor from config 1 pass medians
        def spread_rel(vals):
            if len(vals) < 2:
                return 0.0
            med = statistics.median(vals)
            return (max(vals) - min(vals)) / med * 100.0 if med else 0.0
        nf = {}
        if 1 in retained and len(retained[1]) >= 2:
            for key in ("avg_fps", "p1_fps", "p01_fps"):
                nf[key] = spread_rel([p[key] for p in retained[1]])
            nf["p99_ms"] = spread_rel([p["p99_ms"] for p in retained[1]])
        out.append("### Pooled metrics per configuration")
        out.append("")
        out.append("| cfg | passes | frames | avg FPS | 1% low | 0.1% low | p99 ms | p99.9 ms | stutter/pass |")
        out.append("|---|---|---|---|---|---|---|---|---|")
        for cfg in sorted(pooled):
            p = pooled[cfg]
            out.append(f"| {cfg} | {len(retained[cfg])} | {p['n']} | {p['avg_fps']:.2f} | "
                       f"{p['p1_fps']:.2f} | {p['p01_fps']:.2f} | {p['p99_ms']:.2f} | "
                       f"{p['p999_ms']:.2f} | {p['stutter_per_pass']:.1f} |")
        out.append("")
        if nf:
            out.append("### Noise floor (config 1 pass spread, %): " +
                       ", ".join(f"{k}={v:.2f}" for k, v in sorted(nf.items())))
            out.append("")

        def verdict(cfg, label):
            if cfg not in pooled or 1 not in pooled:
                out.append(f"- {label}: NOT RUN (config {cfg} or baseline missing)")
                return
            b = pooled[1]
            c = pooled[cfg]
            out.append(f"### {label} (config {cfg} vs baseline 1)")
            rows = [
                ("H1 avg FPS %", (c["avg_fps"] / b["avg_fps"] - 1) * 100, TH_AVG, "avg_fps"),
                ("H2 1% low %", (c["p1_fps"] / b["p1_fps"] - 1) * 100, TH_P1, "p1_fps"),
                ("H3 0.1% low %", (c["p01_fps"] / b["p01_fps"] - 1) * 100, TH_P01, "p01_fps"),
            ]
            for name, delta, th, key in rows:
                nf_v = nf.get(key, 0.0)
                if abs(delta) <= nf_v or nf_v > abs(th):
                    verdict = "INCONCLUSIVE (within noise floor)"
                else:
                    verdict = "PASS" if delta >= th else "FAIL"
                out.append(f"- {name}: {delta:+.2f}% (threshold {th}%, noise floor ±{nf_v:.2f}%) -> **{verdict}**")
            p99_delta_ms = c["p99_ms"] - b["p99_ms"]
            p99_delta_pct = (c["p99_ms"] / b["p99_ms"] - 1) * 100 if b["p99_ms"] else float("nan")
            nf99 = nf.get("p99_ms", 0.0)
            if abs(p99_delta_pct) <= nf99 or nf99 > 9.0:
                v4 = "INCONCLUSIVE (within noise floor)"
            else:
                v4 = "PASS" if p99_delta_ms <= TH_P99_MS else "FAIL"
            out.append(f"- H4 p99 frame time: {p99_delta_ms:+.2f} ms ({p99_delta_pct:+.1f}%) -> **{v4}**")
            st_delta = c["stutter_per_pass"] - b["stutter_per_pass"]
            v5 = "PASS" if st_delta <= TH_STUTTER else "FAIL"
            out.append(f"- H5 stutter/pass delta: {st_delta:+.1f} (threshold +{TH_STUTTER}) -> **{v5}**")
            out.append("")

        verdict(2, "Recording")
        verdict(3, "Idle detection (presence cost)")
        verdict(5, "Medal")

        # Redal own metrics (H6/H7) from retained cfg2 passes
        enc_vals = []
        cpu_vals = []
        for m in retained.get(2, []):
            if m["_tele"].get("encoder_mean") is not None:
                enc_vals.append(m["_tele"]["encoder_mean"])
            if m["_proc"].get("cpu_pct_core") is not None:
                cpu_vals.append(m["_proc"]["cpu_pct_core"])
        if cpu_vals:
            med_cpu = statistics.median(cpu_vals)
            out.append(f"- H6 Redal CPU while recording: median {med_cpu:.2f}% of one core -> "
                       f"**{'PASS' if med_cpu <= 5.0 else 'FAIL'}** (per-pass: {[round(v,2) for v in cpu_vals]})")
        if enc_vals:
            med_enc = statistics.median(enc_vals)
            out.append(f"- H7 GPU encoder utilization: median {med_enc:.1f}% -> "
                       f"**{'PASS' if med_enc <= 12.0 else 'FAIL'}** (per-pass means: {[round(v,1) for v in enc_vals]})")
        out.append("")

        # Config 4 save windows
        if 4 in retained and 2 in pooled:
            out.append("### Config 4 save windows (3 saves/pass, frames in [T-1s, T+2s] per save)")
            base = pooled[2]
            for sc in sorted(scs, key=lambda s: s["round"]):
                if sc["config"] != 4:
                    continue
                pm_path = os.path.join(RESULTS, f"{sc['id']}.presentmon.csv")
                if not os.path.exists(pm_path):
                    continue
                m = pass_metrics(pm_path)
                if m is None:
                    continue
                # TimeInMs is ms since PresentMon start (incl. 20 s delay); save offsets
                # are seconds since pass launch (~1.5 s before PresentMon start).
                lines = []
                for off in sc.get("saves_offset_s", []):
                    t_ms = (off - 1.5) * 1000.0
                    window = [d for d, t in zip(m["_dts"], m["_times"]) if t_ms - 1000 <= t <= t_ms + 2000]
                    if window:
                        w_sorted = sorted(window)
                        p99 = w_sorted[min(len(w_sorted) - 1, int(round(0.99 * (len(w_sorted) - 1))))]
                        lines.append(f"save@{off:.0f}s p99={p99:.2f}ms frames={len(window)}")
                out.append(f"- {sc['id']}: " + "; ".join(lines) +
                           f" (cfg2 pooled p99={base['p99_ms']:.2f}ms)")
            out.append("")

        out.append("### Per-pass detail")
        out.append("")
        out.append("| pass | avg | 1% | 0.1% | p99 | p99.9 | stut | enc% | cpu% | ws med MB |")
        out.append("|---|---|---|---|---|---|---|---|---|---|")
        for cfg in sorted(per_cfg):
            for m in per_cfg[cfg]:
                disc = " (DISCARDED)" if m["_id"] in discarded else ""
                enc = m["_tele"].get("encoder_mean")
                cpu = m["_proc"].get("cpu_pct_core")
                ws = m["_proc"].get("ws_median")
                out.append(f"| {m['_id']}{disc} | {m['avg_fps']:.1f} | {m['p1_fps']:.1f} | "
                           f"{m['p01_fps']:.1f} | {m['p99_ms']:.2f} | {m['p999_ms']:.2f} | "
                           f"{m['stutter']} | {enc if enc is None else round(enc,1)} | "
                           f"{cpu if cpu is None else round(cpu,2)} | {ws if ws is None else round(ws,0)} |")
        out.append("")

    text = "\n".join(out)
    print(text)
    with open(os.path.join(RESULTS, "step6-analysis.md"), "w") as f:
        f.write(text)

if __name__ == "__main__":
    main()
