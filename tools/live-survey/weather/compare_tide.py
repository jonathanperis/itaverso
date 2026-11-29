#!/usr/bin/env python3
"""Compare Open-Meteo Marine sea_level_height_msl with DHN/CHM tide-table extremes for Santos.

For every DHN high/low in dhn_santos_2026-07.csv, find the Open-Meteo hourly
extreme of the same kind within +-3 h (parabolic interpolation between hours)
and report the time and height differences. Heights are compared after
removing the mean datum offset (DHN chart datum vs Open-Meteo mean sea level).

Usage: python3 tools/live-survey/weather/compare_tide.py [--lat -23.99 --lon -46.30]
"""
import argparse, csv, json, os, statistics as st, urllib.request
from datetime import datetime, timedelta

UA = "itaverso-research (github.com/jonathanperis)"
HERE = os.path.dirname(os.path.abspath(__file__))


def load_dhn():
    rows = [r for r in csv.reader(open(os.path.join(HERE, "dhn_santos_2026-07.csv"))) if r and not r[0].startswith("#")]
    hdr, data = rows[0], rows[1:]
    out = [dict(zip(hdr, r)) for r in data]
    for i, r in enumerate(out):
        r["t"] = datetime.fromisoformat(r["time"])
        for k in ("tabua", "surge", "total"):
            r[k] = float(r[k])
    # kind = high if above both neighbours' mean, else low
    for i, r in enumerate(out):
        nb = [out[j]["tabua"] for j in (i - 1, i + 1) if 0 <= j < len(out)]
        r["kind"] = "high" if r["tabua"] > st.mean(nb) else "low"
    return out


def fetch_om(lat, lon, start, end):
    url = ("https://marine-api.open-meteo.com/v1/marine?latitude=%s&longitude=%s&hourly=sea_level_height_msl"
           "&timezone=America%%2FSao_Paulo&start_date=%s&end_date=%s&cell_selection=sea" % (lat, lon, start, end))
    req = urllib.request.Request(url, headers={"User-Agent": UA})
    d = json.load(urllib.request.urlopen(req, timeout=30))
    h = d["hourly"]
    return [datetime.fromisoformat(t) for t in h["time"]], h["sea_level_height_msl"], (d["latitude"], d["longitude"])


def om_extreme(times, vals, t, kind, win=3):
    best = None
    for i in range(1, len(vals) - 1):
        if abs((times[i] - t).total_seconds()) > win * 3600:
            continue
        a, b, c = vals[i - 1], vals[i], vals[i + 1]
        if None in (a, b, c):
            continue
        if (kind == "high" and b >= a and b >= c) or (kind == "low" and b <= a and b <= c):
            den = a - 2 * b + c
            off = 0.5 * (a - c) / den if den else 0.0
            v = b - 0.25 * (a - c) * off
            cand = (times[i] + timedelta(hours=off), v)
            if best is None or abs((cand[0] - t).total_seconds()) < abs((best[0] - t).total_seconds()):
                best = cand
    return best


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--lat", default="-23.99")
    ap.add_argument("--lon", default="-46.30")
    a = ap.parse_args()
    dhn = load_dhn()
    # one extra day each side, so extremes near midnight keep their full +-3 h window and a following hour
    times, vals, cell = fetch_om(a.lat, a.lon, (dhn[0]["t"] - timedelta(days=1)).date(), (dhn[-1]["t"] + timedelta(days=1)).date())
    pairs = []
    for r in dhn:
        m = om_extreme(times, vals, r["t"], r["kind"])
        if m:
            pairs.append((r, m))
    off_tab = st.mean(r["tabua"] - m[1] for r, m in pairs)
    off_tot = st.mean(r["total"] - m[1] for r, m in pairs)
    print(f"Open-Meteo cell {cell}; matched {len(pairs)}/{len(dhn)} DHN extremes")
    print(f"datum offset (DHN chart datum - OM MSL): tabua {off_tab:+.2f} m, total {off_tot:+.2f} m\n")
    print("| DHN time | kind | DHN tábua (m) | DHN+surge (m) | OM time | dt (min) | OM+offset (m) | err vs tábua (m) | err vs total (m) |")
    print("|---|---|---|---|---|---|---|---|---|")
    dts, e_tab, e_tot = [], [], []
    for r, (mt, mv) in pairs:
        dt = (mt - r["t"]).total_seconds() / 60
        et, eo = mv + off_tab - r["tabua"], mv + off_tot - r["total"]
        dts.append(dt); e_tab.append(et); e_tot.append(eo)
        print(f"| {r['t']:%m-%d %H:%M} | {r['kind']} | {r['tabua']:.2f} | {r['total']:.2f} | {mt:%m-%d %H:%M} | {dt:+.0f} | {mv + off_tab:.2f} | {et:+.2f} | {eo:+.2f} |")
    rms = lambda x: (sum(v * v for v in x) / len(x)) ** 0.5
    print(f"\ntiming: mean {st.mean(dts):+.0f} min, mean |dt| {st.mean(abs(d) for d in dts):.0f} min, max |dt| {max(abs(d) for d in dts):.0f} min")
    print(f"height RMS error: vs tábua {rms(e_tab):.2f} m, vs tábua+surge {rms(e_tot):.2f} m")


if __name__ == "__main__":
    main()
