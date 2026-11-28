#!/usr/bin/env python3
"""Count Microsoft Global ML Building Footprints inside the Itanhaém boundary.

Downloads one quadkey tile (zoom 9, ~21 MB) and the municipality polygon
(OSM relation 298298 via polygons.openstreetmap.fr), caches both in ./cache
(git-ignored), and reports feature count plus the attribute keys present.
Only counts and attribute names are printed; no geometry is stored in git.

Usage:  python3 -I ms_footprints_count.py [--refresh]
Data license: ODbL 1.0 (Microsoft). Boundary: (c) OpenStreetMap contributors, ODbL.
"""
import csv
import gzip
import io
import json
import pathlib
import sys
import time
import urllib.request
from collections import Counter

UA = "itaverso-research (github.com/jonathanperis)"
HERE = pathlib.Path(__file__).resolve().parent
CACHE = HERE / "cache"
LINKS = "https://minedbuildings.z5.web.core.windows.net/global-buildings/dataset-links.csv"
QUADKEY = "210311123"  # covers the whole municipality at zoom 9
POLY = "https://polygons.openstreetmap.fr/get_poly.py?id=298298&params=0"


def cached(url: str, name: str, refresh: bool) -> bytes:
    CACHE.mkdir(exist_ok=True)
    p = CACHE / name
    if refresh or not p.exists():
        req = urllib.request.Request(url, headers={"User-Agent": UA})
        with urllib.request.urlopen(req, timeout=300) as r:
            p.write_bytes(r.read())
        time.sleep(1)
    return p.read_bytes()


def parse_poly(text: str):
    """Osmosis .poly -> list of (is_hole, [(lon, lat), ...])."""
    rings, cur, hole = [], None, False
    for line in text.splitlines()[1:]:
        s = line.strip()
        if not s:
            continue
        if s == "END":
            if cur is None:
                break
            rings.append((hole, cur))
            cur = None
        elif cur is None:
            hole, cur = s.startswith("!"), []
        else:
            lon, lat = map(float, s.split())
            cur.append((lon, lat))
    return rings


def inside_ring(x, y, ring):
    c = False
    for (x1, y1), (x2, y2) in zip(ring, ring[1:] + ring[:1]):
        if (y1 > y) != (y2 > y) and x < (x2 - x1) * (y - y1) / (y2 - y1) + x1:
            c = not c
    return c


def inside(x, y, rings):
    outer = any(inside_ring(x, y, r) for hole, r in rings if not hole)
    return outer and not any(inside_ring(x, y, r) for hole, r in rings if hole)


def main() -> None:
    refresh = "--refresh" in sys.argv
    links = cached(LINKS, "ms_links.csv", refresh).decode()
    row = next(r for r in csv.DictReader(io.StringIO(links)) if r["QuadKey"] == QUADKEY and r["Location"] == "Brazil")
    print(f"tile {QUADKEY}: {row['Url']}\nsize {row['Size']}  uploaded {row['UploadDate']}")
    rings = parse_poly(cached(POLY, "itanhaem.poly", refresh).decode())
    xs = [x for _, r in rings for x, _ in r]
    ys = [y for _, r in rings for _, y in r]
    bbox = (min(xs), min(ys), max(xs), max(ys))
    raw = gzip.decompress(cached(row["Url"], f"ms_{QUADKEY}.geojsonl.gz", refresh))
    n_tile = n_in = 0
    keys, heights = Counter(), Counter()
    for line in raw.splitlines():
        if not line.strip():
            continue
        n_tile += 1
        f = json.loads(line)
        x, y = f["geometry"]["coordinates"][0][0]
        if not (bbox[0] <= x <= bbox[2] and bbox[1] <= y <= bbox[3]) or not inside(x, y, rings):
            continue
        n_in += 1
        props = f.get("properties", {})
        keys.update(props.keys())
        h = props.get("height", -1)
        heights["unknown (-1)" if h in (-1, None) else "known"] += 1
    print(f"features in tile: {n_tile}\nfeatures inside Itanhaém: {n_in}")
    print("property keys:", dict(keys))
    print("height:", dict(heights))


if __name__ == "__main__":
    main()
