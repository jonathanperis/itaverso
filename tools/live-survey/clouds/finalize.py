#!/usr/bin/env python3
"""Summarize the GIBS freshness recording (see freshness.py).

Usage: python3 tools/live-survey/clouds/finalize.py recordings/gibs.jsonl
"""
import json, sys
from collections import defaultdict
from datetime import datetime, timezone


def pct(v, p):
    v = sorted(v); return v[min(len(v) - 1, int(len(v) * p))]


def main(path):
    lag = defaultdict(list); phase = defaultdict(list); back = defaultdict(int); last = {}; times = defaultdict(set); errs = defaultdict(int); t0 = t1 = None
    for line in open(path):
        try: r = json.loads(line)
        except ValueError: continue
        t0 = t0 or r["t"]; t1 = r["t"]
        if "lag_min" in r:
            lag[r["layer"]].append(r["lag_min"])
            # Itanhaém, late November: sunrise ~05:10 and sunset ~18:40 BRT (UTC-3), i.e. day ~08:10-21:40 UTC
            m = (datetime.fromtimestamp(r["t"], timezone.utc).hour * 60 + datetime.fromtimestamp(r["t"], timezone.utc).minute)
            phase[(r["layer"], "day" if 490 <= m < 1300 else "night")].append(r["lag_min"])
            times[r["layer"]].add(r["image_time"])
            if r["layer"] in last and r["image_time"] < last[r["layer"]]:
                back[r["layer"]] += 1  # "default" served an older image than the previous sample
            last[r["layer"]] = r["image_time"]
        else:
            errs[r["layer"]] += 1
    f = lambda t: datetime.fromtimestamp(t, timezone.utc).strftime("%Y-%m-%d %H:%M UTC")
    print(f"Window {f(t0)} → {f(t1)} ({(t1 - t0) / 3600:.1f} h)\n")
    print("| Layer | Samples | Errors | Lag min / median / p90 / max (min) | Distinct image times seen | New image every (min, median) | Older 'default' than previous sample |")
    print("|---|---|---|---|---|---|---|")
    for k, v in lag.items():
        ts = sorted(datetime.strptime(x, "%Y-%m-%dT%H:%M:%SZ") for x in times[k])
        steps = sorted((b - a).total_seconds() / 60 for a, b in zip(ts, ts[1:]))
        step = steps[len(steps) // 2] if steps else float("nan")
        print(f"| {k} | {len(v)} | {errs[k]} | {min(v):.0f} / {pct(v, .5):.0f} / {pct(v, .9):.0f} / {max(v):.0f} | {len(ts)} | {step:.0f} | {back[k]} |")
    print("\n| Layer | Night samples | Night lag median / p90 / max (min) | Day samples | Day lag median / p90 / max (min) |")
    print("|---|---|---|---|---|")
    for k in lag:
        cells = []
        for ph in ("night", "day"):
            v = phase[(k, ph)]
            cells += [str(len(v)), f"{pct(v, .5):.0f} / {pct(v, .9):.0f} / {max(v):.0f}" if v else "n/a"]
        print(f"| {k} | " + " | ".join(cells) + " |")


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "recordings/gibs.jsonl")
