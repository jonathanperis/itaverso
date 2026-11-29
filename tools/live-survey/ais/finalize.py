#!/usr/bin/env python3
"""Recompute AIS coverage stats from the recorder JSONL (see record.mjs).

Usage: python3 tools/live-survey/ais/finalize.py recordings/ais.jsonl
"""
import json, os, statistics as st, sys
from collections import Counter, defaultdict
from datetime import datetime, timezone, timedelta

ITA_BOX = (-24.35, -23.95, -47.10, -46.55)       # Itaverso map box
ANCHORAGE = (-24.20, -23.95, -46.45, -46.10)     # Santos anchorage / approach (rough)
BRT = timezone(timedelta(hours=-3))
POS = {"PositionReport", "StandardClassBPositionReport", "ExtendedClassBPositionReport"}


def inb(b, la, lo):
    return la is not None and b[0] <= la <= b[1] and b[2] <= lo <= b[3]


def ship_kind(code):
    if code is None: return "unknown"
    c = int(code)
    return {30: "fishing", 31: "towing", 32: "towing", 35: "military", 36: "sailing", 37: "pleasure",
            50: "pilot", 51: "SAR", 52: "tug", 53: "port tender", 55: "law enforcement"}.get(c) or (
        "cargo" if 70 <= c <= 79 else "tanker" if 80 <= c <= 89 else "passenger" if 60 <= c <= 69 else
        "high-speed" if 40 <= c <= 49 else "WIG" if 20 <= c <= 29 else "other" if c else "unknown")


def main(path):
    if not os.path.exists(path):  # record.mjs only creates the file when a message arrives
        print(f"No AIS records: {path} does not exist (no message was received).")
        return
    n = 0; t0 = t1 = None
    types = Counter(); kind = {}; names = {}
    pos_t = defaultdict(list); in_ita = set(); in_anc = set(); hourly = defaultdict(set); hourly_ita = defaultdict(set)
    moving = set(); classb = set()
    for line in open(path):
        try: r = json.loads(line)
        except ValueError: continue
        n += 1; t0 = t0 or r["t"]; t1 = r["t"]
        m = r.get("mmsi"); types[r["type"]] += 1
        if r.get("name"): names[m] = r["name"]
        if r.get("Type"): kind[m] = r["Type"]  # 0 = "not available": don't overwrite a known type
        if r["type"] in POS:
            pos_t[m].append(r["t"])
            if "ClassB" in r["type"]: classb.add(m)
            hr = datetime.fromtimestamp(r["t"], BRT).strftime("%H"); hourly[hr].add(m)
            if inb(ITA_BOX, r.get("lat"), r.get("lon")): in_ita.add(m); hourly_ita[hr].add(m)
            if inb(ANCHORAGE, r.get("lat"), r.get("lon")): in_anc.add(m)
            if (r.get("Sog") or 0) > 1: moving.add(m)
    if not n:
        print(f"No AIS records in {path}: nothing to summarize.")
        return
    hrs = (t1 - t0) / 3600
    f = lambda t: datetime.fromtimestamp(t, timezone.utc).strftime("%Y-%m-%d %H:%M UTC")
    ivals = [st.median([b - a for a, b in zip(ts, ts[1:])]) for ts in pos_t.values() if len(ts) > 2]
    print("## Recording\n\n| Item | Value |\n|---|---|")
    print(f"| Window | {f(t0)} → {f(t1)} ({hrs:.1f} h) |")
    print(f"| Messages | {n} ({n / max(hrs, 1e-9) / 60:.1f}/min) |")
    print("| Message types | " + ", ".join(f"{k} {v}" for k, v in types.most_common()) + " |")
    print(f"| Unique vessels with a position (whole box) | {len(pos_t)} (class B: {len(classb)}, moving >1 kn at some point: {len(moving)}) |")
    print(f"| … inside the Itanhaém map box | {len(in_ita)} |")
    print(f"| … in the Santos anchorage/approach | {len(in_anc)} |")
    if ivals:
        ivals.sort()
        print(f"| Per-vessel median interval between position reports (s), median / p90 | {ivals[len(ivals)//2]:.0f} / {ivals[int(len(ivals)*.9)]:.0f} |")
    print("\n## Vessel kinds (from static data; 'unknown' = no static message received)\n\n| Kind | All | In Itanhaém box |\n|---|---|---|")
    ka = Counter(ship_kind(kind.get(m)) for m in pos_t); ki = Counter(ship_kind(kind.get(m)) for m in in_ita)
    for k, v in ka.most_common():
        print(f"| {k} | {v} | {ki.get(k, 0)} |")
    print("\n## Unique vessels per local hour (BRT)\n\n| Hour | Whole box | Itanhaém box |\n|---|---|---|")
    for h in sorted(hourly):
        print(f"| {h}h | {len(hourly[h])} | {len(hourly_ita[h])} |")


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "recordings/ais.jsonl")
