#!/usr/bin/env python3
"""Summarise the ARTESP (ex-EMTU) GTFS feed for lines that stop in Itanhaém.

Finds the newest GTFS zip through the ARTESP CKAN API, caches it under
./cache (git-ignored), and prints, for every route with at least one stop
inside the Itanhaém bounding box: agency, route, trip counts per service,
shape availability, first/last departures.

Usage:  python3 -I artesp_gtfs_itanhaem.py [--refresh]
License of the data: CC-BY (ARTESP open data portal). Attribute "ARTESP".
"""
import csv
import io
import json
import pathlib
import sys
import time
import urllib.request
import zipfile
from collections import Counter, defaultdict

UA = "itaverso-research (github.com/jonathanperis)"
CKAN = "https://dadosabertos.artesp.sp.gov.br/api/3/action/package_show?id=gtfs"
HERE = pathlib.Path(__file__).resolve().parent
CACHE = HERE / "cache"
# Generous box around the Itanhaém municipality (lat_min, lat_max, lon_min, lon_max).
BOX = (-24.33, -24.05, -47.05, -46.62)


def get(url: str) -> bytes:
    req = urllib.request.Request(url, headers={"User-Agent": UA})
    with urllib.request.urlopen(req, timeout=180) as r:
        body = r.read()
    time.sleep(1)
    return body


def latest_zip(refresh: bool) -> pathlib.Path:
    CACHE.mkdir(exist_ok=True)
    meta = json.loads(get(CKAN))["result"]
    res = [r for r in meta["resources"] if r.get("format", "").lower() == "zip"]
    res.sort(key=lambda r: r.get("created") or "", reverse=True)
    newest = res[0]
    path = CACHE / f"artesp_gtfs_{newest['id']}.zip"
    if refresh or not path.exists():
        path.write_bytes(get(newest["url"]))
    print(f"resource: {newest['url']}\ncreated: {newest.get('created')}  license: {meta.get('license_title')}")
    return path


def rows(z: zipfile.ZipFile, name: str):
    if name not in z.namelist():
        return []
    with z.open(name) as f:
        return list(csv.DictReader(io.TextIOWrapper(f, encoding="utf-8-sig")))


def main() -> None:
    z = zipfile.ZipFile(latest_zip("--refresh" in sys.argv))
    print("files:", ", ".join(sorted(z.namelist())))
    agencies = {a["agency_id"]: a["agency_name"] for a in rows(z, "agency.txt")}
    stops = rows(z, "stops.txt")
    inside = {
        s["stop_id"]
        for s in stops
        if s.get("stop_lat") and BOX[0] <= float(s["stop_lat"]) <= BOX[1] and BOX[2] <= float(s["stop_lon"]) <= BOX[3]
    }
    print(f"agencies: {len(agencies)}  stops: {len(stops)}  stops in Itanhaém box: {len(inside)}")
    trips = {t["trip_id"]: t for t in rows(z, "trips.txt")}
    trip_hits, first_dep = set(), {}
    with z.open("stop_times.txt") as f:
        for st in csv.DictReader(io.TextIOWrapper(f, encoding="utf-8-sig")):
            if st["stop_id"] in inside:
                trip_hits.add(st["trip_id"])
            if st.get("stop_sequence") in ("0", "1") and st.get("departure_time"):
                first_dep.setdefault(st["trip_id"], st["departure_time"])
    routes = {r["route_id"]: r for r in rows(z, "routes.txt")}
    freq = {f["trip_id"] for f in rows(z, "frequencies.txt")}
    cal = {c["service_id"]: c for c in rows(z, "calendar.txt")}
    per_route = defaultdict(lambda: {"trips": Counter(), "shape": False, "deps": [], "freq": 0})
    for tid in trip_hits:
        t = trips[tid]
        pr = per_route[t["route_id"]]
        pr["trips"][t["service_id"]] += 1
        pr["shape"] |= bool(t.get("shape_id"))
        pr["freq"] += tid in freq
        if tid in first_dep:
            pr["deps"].append(first_dep[tid])
    print(f"routes touching Itanhaém: {len(per_route)}\n")
    print("| route | name | agency | trips by service_id | shapes | first-last departure | frequencies.txt trips |")
    print("|---|---|---|---|---|---|---|")
    for rid, pr in sorted(per_route.items(), key=lambda kv: routes[kv[0]].get("route_short_name", "")):
        r = routes[rid]
        deps = sorted(pr["deps"])
        span = f"{deps[0]}-{deps[-1]}" if deps else "-"
        svc = ", ".join(f"{k}:{v}" for k, v in sorted(pr["trips"].items()))
        print(
            f"| {r.get('route_short_name','')} | {r.get('route_long_name','')} | {agencies.get(r.get('agency_id'), r.get('agency_id'))} "
            f"| {svc} | {'yes' if pr['shape'] else 'no'} | {span} | {pr['freq']} |"
        )
    if cal:
        starts = sorted(c["start_date"] for c in cal.values())
        ends = sorted(c["end_date"] for c in cal.values())
        print(f"\ncalendar: {len(cal)} services, start {starts[0]}..{starts[-1]}, end {ends[0]}..{ends[-1]}")
        for sid, c in sorted(cal.items())[:20]:
            days = "".join(d[0] if c[d] == "1" else "." for d in ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"])
            print(f"  {sid}: {days}")


if __name__ == "__main__":
    main()
