"""Step 6 Phase C soak analysis: OLS slope + 95% CI per sampled series.

Reads bench/step6soak/samples.csv. Fit over t >= 600 s (warm-up excluded).
H8 pass = upper 95% CI bound of the working-set slope < 2 MB/h.
"""
import csv
import math
import statistics
import sys

PATH = sys.argv[1] if len(sys.argv) > 1 else "bench/step6soak/samples.csv"
WARMUP_S = 600

def ols(xs, ys):
    n = len(xs)
    mx = statistics.fmean(xs)
    my = statistics.fmean(ys)
    sxx = sum((x - mx) ** 2 for x in xs)
    sxy = sum((x - mx) * (y - my) for x, y in zip(xs, ys))
    slope = sxy / sxx if sxx else 0.0
    intercept = my - slope * mx
    resid = [y - (slope * x + intercept) for x, y in zip(xs, ys)]
    dof = max(1, n - 2)
    s2 = sum(r * r for r in resid) / dof
    se_slope = math.sqrt(s2 / sxx) if sxx else float("inf")
    # normal approximation (large n critical value ~1.96)
    lo = slope - 1.96 * se_slope
    hi = slope + 1.96 * se_slope
    return slope, lo, hi, se_slope

def main():
    rows = list(csv.DictReader(open(PATH)))
    data = {k: [] for k in ("elapsed_s", "cpu_s", "ws_mb", "private_mb", "handles", "gpu_mem_mb")}
    for r in rows:
        try:
            t = float(r["elapsed_s"])
        except (TypeError, ValueError):
            continue
        if t < WARMUP_S:
            continue
        for k in data:
            try:
                data[k].append(float(r[k]) if r[k] not in ("", None) else 0.0)
            except (TypeError, ValueError):
                data[k].append(0.0)
    xs = data["elapsed_s"]
    hours = max(xs) / 3600.0 if xs else 0
    print(f"samples={len(xs)} span={hours:.2f} h (fit over t>={WARMUP_S}s)")
    print()
    print("| series | slope | 95% CI | verdict |")
    print("|---|---|---|---|")
    verdicts = {}
    for series, unit in [("ws_mb", "MB/h"), ("private_mb", "MB/h"), ("handles", "/h"), ("gpu_mem_mb", "MB/h")]:
        ys = data[series]
        if len(ys) < 3:
            print(f"| {series} | insufficient samples | | |")
            continue
        slope, lo, hi, se = ols(xs, ys)
        slope_h = slope * 3600
        lo_h = lo * 3600
        hi_h = hi * 3600
        if series == "ws_mb":
            verdict = "PASS" if hi_h < 2.0 else "FAIL"
        elif series == "handles":
            verdict = "flat (CI includes 0)" if lo_h <= 0 <= hi_h else "GROWING"
        else:
            verdict = "flat (CI includes 0)" if lo_h <= 0 <= hi_h else "trend"
        verdicts[series] = verdict
        print(f"| {series} ({unit}) | {slope_h:+.3f} | [{lo_h:+.3f}, {hi_h:+.3f}] | {verdict} |")
    print()
    print(f"H8 (WS upper CI < 2 MB/h): **{verdicts.get('ws_mb', 'INSUFFICIENT DATA')}**")
    cpus = data["cpu_s"]
    if len(cpus) >= 2 and xs[-1] > xs[0]:
        cpu_pct = (cpus[-1] - cpus[0]) / (xs[-1] - xs[0]) * 100
        print(f"Recorder CPU over soak: {cpu_pct:.2f}% of one core (first->last sample)")

if __name__ == "__main__":
    main()
