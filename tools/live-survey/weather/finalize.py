#!/usr/bin/env python3
"""Summarize the Open-Meteo sampler recording (see sample.py).

Usage: python3 tools/live-survey/weather/finalize.py recordings/weather.jsonl
"""
import json, sys
from collections import defaultdict
from datetime import datetime, timezone

f = lambda t: datetime.fromtimestamp(t, timezone.utc).strftime("%m-%d %H:%M")


def main(path):
    recs = [json.loads(l) for l in open(path) if l.strip()]
    errs = sum(1 for r in recs for k in ("forecast", "marine") if "err" in r.get(k, {}))
    print(f"Window {f(recs[0]['t'])} → {f(recs[-1]['t'])} UTC, {len(recs)} snapshots, {errs} errors\n")
    runs = defaultdict(dict)
    for r in recs:
        for m, d in r.get("meta", {}).items():
            if "last_run_initialisation_time" in d:
                runs[m][d["last_run_initialisation_time"]] = d["last_run_availability_time"]
    print("| Model | Runs seen | Run init → available (h), each run |\n|---|---|---|")
    for m, d in runs.items():
        print(f"| {m} | {len(d)} | " + ", ".join(f"{f(i)}→{(a - i) / 3600:.1f}" for i, a in sorted(d.items())) + " |")
    print("\n| Variable | Min | Max |\n|---|---|---|")
    for src, keys in (("forecast", ("temperature_2m", "cloud_cover", "cloud_cover_low", "visibility", "wind_speed_10m", "precipitation")),
                      ("marine", ("wave_height", "swell_wave_height", "sea_level_height_msl", "sea_surface_temperature"))):
        for k in keys:
            v = [r[src]["current"][k] for r in recs if r.get(src, {}).get("current") and r[src]["current"].get(k) is not None]
            if v:
                print(f"| {src}.{k} | {min(v)} | {max(v)} |")


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "recordings/weather.jsonl")
