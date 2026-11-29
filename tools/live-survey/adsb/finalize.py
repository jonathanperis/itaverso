#!/usr/bin/env python3
"""Recompute ADS-B coverage stats from a recorder JSONL file (see record.py).

Prints Markdown tables: poll health, unique aircraft, hourly counts, altitude
profile (wide circle vs. Itanhaém box), lowest altitudes seen near SDIM and
near GRU/CGH/Santos, and source types (ADS-B / MLAT / TIS-B / Mode S).

Usage: python3 tools/live-survey/adsb/finalize.py recordings/adsb.jsonl
"""
import json, math, sys
from collections import Counter, defaultdict
from datetime import datetime, timezone, timedelta

BOX = (-24.35, -23.95, -47.10, -46.55)  # Itaverso map: Peruíbe..Mongaguá + offshore
AIRPORTS = {  # OurAirports (public domain)
    "SDIM Itanhaém": (-24.159729, -46.790604, 13),
    "SDIM Itanhaém (30 km)": (-24.159729, -46.790604, 13, 30),
    "SBST Santos/Guarujá": (-23.928192, -46.300195, 13),
    "SBSP Congonhas (CGH)": (-23.627657, -46.654601, 2631),
    "SBGR Guarulhos (GRU)": (-23.431274, -46.469954, 2461),
}  # lat, lon, field elevation ft[, radius km (default 15)]
BRT = timezone(timedelta(hours=-3))
ALT_BINS = [(-1, 0, "ground"), (1, 1000, "1–1,000 ft"), (1000, 3000, "1,000–3,000"), (3000, 6000, "3,000–6,000"),
            (6000, 10000, "6,000–10,000"), (10000, 20000, "10,000–20,000"), (20000, 30000, "20,000–30,000"),
            (30000, 99999, "≥ 30,000")]


def km(a, b):
    la1, lo1, la2, lo2 = map(math.radians, (*a, *b))
    h = math.sin((la2 - la1) / 2) ** 2 + math.cos(la1) * math.cos(la2) * math.sin((lo2 - lo1) / 2) ** 2
    return 12742 * math.asin(math.sqrt(h))


def alt(x):
    v = x.get("alt_baro")
    if v == "ground":
        return 0
    return v if isinstance(v, (int, float)) else x.get("alt_geom")


def in_box(x):
    return BOX[0] <= x["lat"] <= BOX[1] and BOX[2] <= x["lon"] <= BOX[3]


def main(path):
    polls = errs = 0
    t_first = t_last = None
    seen_all, seen_box = set(), set()
    hourly = defaultdict(set)
    hourly_box = defaultdict(set)
    per_poll = []
    min_alt_ac = {}           # hex -> lowest altitude (wide circle)
    min_alt_box = {}          # hex -> lowest altitude inside the box
    near = {k: set() for k in AIRPORTS}        # airport -> hexes seen within range
    near_ground = {k: set() for k in AIRPORTS}  # airport -> hexes seen on the ground
    near_air = {k: {} for k in AIRPORTS}        # airport -> hex -> (lowest airborne alt, dist km, callsign then)
    src = Counter()
    coast = {}  # hex -> (lowest airborne altitude on the coastal plain / sea (lat <= -23.90), callsign then)
    pos_age = []
    flights = {}
    for line in open(path):
        try:
            r = json.loads(line)
        except ValueError:
            continue
        polls += 1
        t_first = t_first or r["t"]
        t_last = r["t"]
        if "err" in r:
            errs += 1
            continue
        hr = datetime.fromtimestamp(r["t"], BRT).strftime("%H")
        n = 0
        for x in r.get("ac", []):
            if "lat" not in x or x.get("seen_pos", 0) > 60:
                continue
            h = x["hex"]
            n += 1
            seen_all.add(h)
            hourly[hr].add(h)
            src[x.get("type", "?")] += 1
            pos_age.append(x.get("seen_pos", 0))
            if x.get("flight") and "@" not in x["flight"]:
                flights[h] = x["flight"].strip()
            cs = flights.get(h, h)  # callsign at this position, not the airframe's last one
            a = alt(x)
            if a is None:
                continue
            min_alt_ac[h] = min(a, min_alt_ac.get(h, 1e9))
            if x["lat"] <= -23.90 and a > 0 and a < coast.get(h, (1e9,))[0]:
                coast[h] = (a, cs)
            if in_box(x):
                seen_box.add(h)
                hourly_box[hr].add(h)
                min_alt_box[h] = min(a, min_alt_box.get(h, 1e9))
            for k, p in AIRPORTS.items():
                d = km((x["lat"], x["lon"]), p[:2])
                if d <= (p[3] if len(p) > 3 else 15):
                    near[k].add(h)
                    if a <= 0:
                        near_ground[k].add(h)
                    else:  # keep the lowest airborne point separately, so a landing doesn't hide the approach
                        prev = near_air[k].get(h)
                        if prev is None or a < prev[0]:
                            near_air[k][h] = (a, round(d, 1), cs)
        per_poll.append(n)
    hours = (t_last - t_first) / 3600 if polls else 0
    f = lambda t: datetime.fromtimestamp(t, timezone.utc).strftime("%Y-%m-%d %H:%M UTC")
    print(f"## Recording\n\n| Item | Value |\n|---|---|")
    print(f"| Window | {f(t_first)} → {f(t_last)} ({hours:.1f} h) |")
    print(f"| Polls / errors | {polls} / {errs} |")
    if per_poll:
        print(f"| Aircraft per poll (60 nm circle) | mean {sum(per_poll)/len(per_poll):.1f}, max {max(per_poll)} |")
    print(f"| Unique aircraft, 60 nm circle | {len(seen_all)} |")
    print(f"| Unique aircraft, Itanhaém box | {len(seen_box)} |")
    if pos_age:
        pos_age.sort()
        print(f"| Position age (s), median / p95 | {pos_age[len(pos_age)//2]:.1f} / {pos_age[int(len(pos_age)*.95)]:.1f} |")
    cl = sorted(coast.values())
    print(f"| Aircraft seen south of lat −23.90 (coast + sea, below the Serra do Mar) | {len(cl)}; airborne below 3,000 ft: {sum(v < 3000 for v, _ in cl)} |")
    print("| Lowest 5 there (callsign baro ft) | " + ("; ".join(f"{c} {v}" for v, c in cl[:5]) or "–") + " |")
    tot = sum(src.values()) or 1
    print("| Source mix (position reports) | " + ", ".join(f"{k} {v*100/tot:.0f}%" for k, v in src.most_common()) + " |")

    print("\n## Unique aircraft per local hour (BRT)\n\n| Hour | 60 nm circle | Itanhaém box |\n|---|---|---|")
    for hr in sorted(hourly):
        print(f"| {hr}h | {len(hourly[hr])} | {len(hourly_box[hr])} |")

    print("\n## Altitude profile (lowest altitude per aircraft)\n\n| Band (baro ft) | 60 nm circle | Itanhaém box |\n|---|---|---|")
    for lo, hi, name in ALT_BINS:
        c1 = sum(lo < v <= hi if lo >= 0 else v <= 0 for v in min_alt_ac.values())
        c2 = sum(lo < v <= hi if lo >= 0 else v <= 0 for v in min_alt_box.values())
        print(f"| {name} | {c1} | {c2} |")

    print("\n## Low-altitude coverage near airports (within 15 km unless noted)\n")
    print("Altitudes are barometric (ft above MSL, 0 = on the ground); 'airborne < 1,500 ft above field' subtracts field elevation.\n")
    print("| Airport | Aircraft seen | On ground | Airborne < 1,500 ft above field | Lowest airborne height above field (ft) | Lowest 5 airborne (callsign, baro ft @ km from field) |\n|---|---|---|---|---|---|")
    for k, m in near.items():
        elev = AIRPORTS[k][2]
        lows = sorted(near_air[k].values())
        air = [a - elev for a, _, _ in lows]
        low5 = "; ".join(f"{c} {a} @ {d}" for a, d, c in lows[:5]) or "–"
        low_air = sum(1 for v in air if v < 1500)
        print(f"| {k} | {len(m)} | {len(near_ground[k])} | {low_air} | {air[0] if air else '–'} | {low5} |")


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "recordings/adsb.jsonl")
