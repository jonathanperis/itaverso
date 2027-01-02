#!/usr/bin/env python3
"""Build docs/grid/coverage.geojson (the phase areas) from cached OpenStreetMap data.

Usage:  python3 tools/grid/build_coverage.py [--fetch]

Reads tools/grid/cache/overpass1.json and overpass2.json (the answers to
query1.overpassql and query2.overpassql). --fetch downloads them again from the
Overpass API (two requests, polite User-Agent); without it, no network is used.

Method (all in the camera image plane, see docs/grid.md):
  1. Rasterise the image plane at RES metres.
  2. Strip = from the mainland coastline (minus a sea margin) up to the inland
     edge: SP-55 plus a margin, pushed further inland around OSM place nodes
     (bairros) that sit just north of SP-55. Land must be inside the Itanhaém
     municipal boundary.
  3. The Rio Itanhaém is a barrier: a flood fill from Cama de Anchieta tells
     the west bank (Praia dos Sonhos side) from the east bank (Centro side).
  4. Cut lines across the coast (constant image X) split the strip into the
     phase areas. The forest band above the strip plus a corridor along the
     river upstream form the Phase 6 river / Atlantic Forest edge area.
  5. Trace each area's raster outline and write it as lon/lat polygons.

Data (c) OpenStreetMap contributors, ODbL 1.0.
"""

from bisect import bisect_left, bisect_right
import json
import math
import os
import sys
import time
import urllib.parse
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import itaverso_grid as g  # noqa: E402

ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
OUT = os.path.join(ROOT, "docs", "grid", "coverage.geojson")
CACHE = os.path.join(HERE, "cache")
UA = "itaverso-research (github.com/jonathanperis)"
ENDPOINT = "https://overpass-api.de/api/interpreter"

C = g.P["coverage"]
RES = C["rasterM"]
S45 = math.sin(g.TILT)  # ground distance along the view -> image Y


def fetch():
    for n in (1, 2):
        with open(os.path.join(HERE, f"query{n}.overpassql"), encoding="utf-8") as fh:
            body = urllib.parse.urlencode({"data": fh.read()}).encode()
        req = urllib.request.Request(ENDPOINT, data=body, headers={"User-Agent": UA})
        with urllib.request.urlopen(req, timeout=300) as r:
            data = r.read()
        with open(os.path.join(CACHE, f"overpass{n}.json"), "wb") as fh:
            fh.write(data)
        time.sleep(5)


def load():
    els = []
    for n in (1, 2):
        with open(os.path.join(CACHE, f"overpass{n}.json"), encoding="utf-8") as fh:
            els += json.load(fh)["elements"]
    return els


def img(p):
    x, y, _ = g.lonlat_to_image(p["lon"], p["lat"], 0.0)
    return x, y


def col_crossings(lines, col_x):
    """Per-column Y crossings for sorted `col_x` via bisect_left, O((E + C) log nx)."""
    out = [[] for _ in range(len(col_x))]
    for pts in lines:
        for (x1, y1), (x2, y2) in zip(pts, pts[1:]):
            if x1 == x2:
                continue
            xlo, xhi = (x1, x2) if x1 < x2 else (x2, x1)
            c0 = bisect_left(col_x, xlo)
            c1 = bisect_left(col_x, xhi)
            if c0 < c1:
                dx = x2 - x1
                dy = y2 - y1
                for i in range(c0, c1):
                    out[i].append(y1 + dy * (col_x[i] - x1) / dx)
    return out


def inside(pt, ring):
    x, y = pt
    c = False
    for k in range(len(ring)):
        x1, y1 = ring[k - 1]
        x2, y2 = ring[k]
        if (y1 > y) != (y2 > y) and x < (x2 - x1) * (y - y1) / (y2 - y1) + x1:
            c = not c
    return c


def join_ways(ways):
    """Join member ways (lists of points) end to end into closed rings using an endpoint index."""
    segs = [list(w) for w in ways if w]
    active = [True] * len(segs)
    by_end = {}
    for idx, s in enumerate(segs):
        by_end.setdefault(s[0], []).append(idx)
        if s[-1] != s[0]:
            by_end.setdefault(s[-1], []).append(idx)

    rings = []
    for seed in range(len(segs)):
        if not active[seed]:
            continue
        active[seed] = False
        ring = list(segs[seed])
        while ring[0] != ring[-1]:
            cand = by_end.get(ring[-1])
            nxt = None
            if cand:
                for idx in cand:
                    if active[idx]:
                        active[idx] = False
                        nxt = idx
                        break
            if nxt is None:
                break  # open ring: close it straight
            w = segs[nxt]
            ring += w[1:] if w[0] == ring[-1] else w[::-1][1:]
        rings.append(ring)
    return rings


def seg_dist(p, a, b):
    ax, ay = a
    bx, by = b
    dx, dy = bx - ax, by - ay
    L = dx * dx + dy * dy
    t = 0 if L == 0 else max(0, min(1, ((p[0] - ax) * dx + (p[1] - ay) * dy) / L))
    return math.hypot(p[0] - ax - t * dx, p[1] - ay - t * dy)


def main():
    if "--fetch" in sys.argv:
        fetch()
    els = load()
    ways = {e["id"]: e for e in els if e["type"] == "way"}
    muni = next(e for e in els if e["type"] == "relation" and e["id"] == C["municipalityRelation"])
    member_ids = {m["ref"] for m in muni["members"] if m["type"] == "way"}

    outer = [[(p["lon"], p["lat"]) for p in m["geometry"]]
             for m in muni["members"] if m["type"] == "way" and m["role"] == "outer"]
    rings = join_ways(outer)
    muni_ring = max(rings, key=len)
    muni_img = [img({"lon": lo, "lat": la}) for lo, la in muni_ring]

    coast, islands = [], []
    for w in ways.values():
        if w.get("tags", {}).get("natural") != "coastline":
            continue
        pts = [img(p) for p in w["geometry"]]
        if w["geometry"][0] == w["geometry"][-1]:
            if w["id"] in member_ids:  # islands that belong to Itanhaém
                islands.append(pts)
        else:
            coast.append(pts)
    sp55 = [[img(p) for p in w["geometry"]] for w in ways.values()
            if w.get("tags", {}).get("highway") == "trunk"
            and "Manoel da N" in w.get("tags", {}).get("name", "")]
    river_way = ways[C["riverWay"]]
    river = [img(p) for p in river_way["geometry"]][::-1]  # mouth first
    river_ll = [(p["lon"], p["lat"]) for p in river_way["geometry"]][::-1]

    places = []
    for e in els:
        t = e.get("tags", {})
        if e["type"] == "node" and t.get("place") in ("suburb", "quarter", "neighbourhood"):
            p = img(e)
            if inside(p, muni_img):
                places.append((t.get("name"), p))

    xs = [p[0] for p in muni_img]
    X0 = math.floor(min(x for pts in coast for x, _ in pts if min(xs) <= x <= max(xs)) / RES) * RES
    X1 = math.ceil(max(xs) / RES) * RES
    nx = int((X1 - X0) / RES)
    col_x = [X0 + (i + 0.5) * RES for i in range(nx)]

    # per column: seaward and inland limits via bisect_left segment indexing
    sea_margin = C["seaMarginM"] * S45
    coast_cols = col_crossings(coast, col_x)
    sp55_cols = col_crossings(sp55, col_x)
    y_sea = [min(ys) if ys else None for ys in coast_cols]
    y_road = [max(rs) if rs else None for rs in sp55_cols]
    # fill SP-55 gaps by linear interpolation via bisect_left
    known = [i for i, v in enumerate(y_road) if v is not None]
    if not known:
        raise RuntimeError("No SP-55 crossings found across coverage columns")
    for i in range(nx):
        if y_road[i] is None:
            pos = bisect_left(known, i)
            if pos == 0:
                y_road[i] = y_road[known[0]]
            elif pos == len(known):
                y_road[i] = y_road[known[-1]]
            else:
                lo, hi = known[pos - 1], known[pos]
                y_road[i] = y_road[lo] + (y_road[hi] - y_road[lo]) * (i - lo) / (hi - lo)
    y_p2 = [r + C["inlandMarginM"] * S45 for r in y_road]  # Phase 2 inland limit
    y_top = list(y_p2)
    bumps = []
    for name, (px, py) in places:
        i = int((px - X0) / RES)
        if not 0 <= i < nx:
            continue
        north = (py - y_road[i]) / S45
        if 0 < north <= C["placeMaxNorthOfRoadM"]:
            bumps.append(name)
            peak = py + C["placeRadiusM"] * S45
            for k in range(nx):
                d = abs(col_x[k] - px)
                if d <= C["placeRadiusM"] * 2:
                    w = 1.0 if d <= C["placeRadiusM"] else 2 - d / C["placeRadiusM"]
                    y_top[k] = max(y_top[k], y_p2[k] + (peak - y_p2[k]) * w)
    y_band = [t + C["forestBandM"] * S45 for t in y_top]

    # islands lower the seaward limit in their columns
    y_low = [None if s is None else s - sea_margin for s in y_sea]
    island_cols = col_crossings(islands, col_x)
    for k, ys in enumerate(island_cols):
        if ys and y_low[k] is not None:
            y_low[k] = min(y_low[k], min(ys) - sea_margin)

    # river corridor (ground metres along the river from the mouth)
    along = [0.0]
    for (a, b), (c, d) in zip(river_ll, river_ll[1:]):
        dx = (c - a) * 111320 * math.cos(math.radians(b))
        dy = (d - b) * 110574
        along.append(along[-1] + math.hypot(dx, dy))
    river_up = [p for p, s in zip(river, along) if s <= C["riverUpstreamM"]]
    river_ground = [(x, y / S45) for x, y in river_up]

    Y0 = math.floor(min(v for v in y_low if v is not None) / RES) * RES - RES
    Y1 = math.ceil(max(max(y_band), max(y for _, y in river_up) + C["riverHalfWidthM"] * S45) / RES) * RES
    ny = int((Y1 - Y0) / RES)

    # barrier: river line + a straight line from the mouth to the bottom
    barrier = set()
    for (x1, y1), (x2, y2) in zip(river, river[1:]):
        n = max(1, int(math.hypot(x2 - x1, y2 - y1) / (RES / 5)))
        for s in range(n + 1):
            x, y = x1 + (x2 - x1) * s / n, y1 + (y2 - y1) * s / n
            barrier.add((int((x - X0) // RES), int((y - Y0) // RES)))
    mx, my = river[0]
    for j in range(0, int((my - Y0) // RES) + 1):
        barrier.add((int((mx - X0) // RES), j))

    # precompute municipality Y-crossings once per column i and X-index river segments
    muni_ys = [[] for _ in range(nx)]
    for k in range(len(muni_img)):
        x1, y1 = muni_img[k - 1]
        x2, y2 = muni_img[k]
        if x1 == x2:
            continue
        xlo, xhi = (x1, x2) if x1 < x2 else (x2, x1)
        c0 = bisect_left(col_x, xlo)
        c1 = bisect_left(col_x, xhi)
        if c0 < c1:
            dx = x2 - x1
            dy = y2 - y1
            for i in range(c0, c1):
                muni_ys[i].append(y1 + dy * (col_x[i] - x1) / dx)

    river_hw = C["riverHalfWidthM"]
    river_hw_pad = river_hw + 1e-9
    river_col_segs = [[] for _ in range(nx)]
    for a, b in zip(river_ground, river_ground[1:]):
        ax, ay = a
        bx, by = b
        xlo = (ax if ax < bx else bx) - river_hw_pad
        xhi = (ax if ax > bx else bx) + river_hw_pad
        ylo = (ay if ay < by else by) - river_hw_pad
        yhi = (ay if ay > by else by) + river_hw_pad
        c0 = bisect_left(col_x, xlo)
        c1 = bisect_right(col_x, xhi)
        if c0 < c1:
            seg = (a, b, ylo, yhi)
            for i in range(c0, c1):
                river_col_segs[i].append(seg)

    # classify
    STRIP, BAND, RIVER = 1, 2, 3
    kind = {}
    for i, x in enumerate(col_x):
        if y_low[i] is None:
            continue
        ys_col = muni_ys[i]
        if not ys_col:
            continue
        ys_col.sort()
        m_ys = len(ys_col)
        y_sea_probe = y_sea[i] + RES
        sea_land_ok = (bisect_right(ys_col, y_sea_probe) & 1) == 1
        col_segs = river_col_segs[i]
        max_col_yg = max(s[3] for s in col_segs) if col_segs else None
        y_lo = y_low[i]
        y_tp = y_top[i]
        y_bd = y_band[i]
        p = 0
        j0 = max(0, math.floor((y_lo - Y0) / RES - 0.5) - 1)
        for j in range(j0, ny):
            y = Y0 + (j + 0.5) * RES
            if y < y_lo:
                continue
            if y <= y_sea_probe:
                if not sea_land_ok:
                    continue
            else:
                while p < m_ys and ys_col[p] <= y:
                    p += 1
                if not (p & 1):
                    continue
            if y <= y_tp:
                kind[(i, j)] = STRIP
            elif y <= y_bd:
                kind[(i, j)] = BAND
            else:
                if max_col_yg is None:
                    break
                gy = y / S45
                if gy > max_col_yg:
                    break
                gp = (x, gy)
                if any(ylo <= gy <= yhi and seg_dist(gp, a, b) <= river_hw for a, b, ylo, yhi in col_segs):
                    kind[(i, j)] = RIVER

    # flood fill the west bank from Cama de Anchieta
    sx, sy = img(C["westSeed"])
    seed = (int((sx - X0) // RES), int((sy - Y0) // RES))
    west = {seed}
    stack = [seed]
    while stack:
        i, j = stack.pop()
        for q in ((i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)):
            if q not in west and kind.get(q) == STRIP and q not in barrier:
                west.add(q)
                stack.append(q)

    cuts = C["cutsX"]
    areas = {a["key"]: a for a in C["areas"]}
    label = {}
    for (i, j), k in kind.items():
        x, y = col_x[i], Y0 + (j + 0.5) * RES
        if k in (BAND, RIVER):
            label[(i, j)] = "river-forest"
            continue
        in_p2 = y <= y_p2[i]
        if (i, j) in west:
            if in_p2 and x >= cuts["sonhosWest"]:
                label[(i, j)] = "sonhos-boca"
            elif x >= cuts["cibratelWest"]:
                label[(i, j)] = "inner-ring"
            else:
                label[(i, j)] = "south-strip"
        else:
            if in_p2 and x <= cuts["centroEast"]:
                label[(i, j)] = "centro"
            else:
                label[(i, j)] = "inner-ring"

    # merge specks (components under MIN_SPECK pixels) into their main neighbour
    MIN_SPECK = 40
    seen = set()
    for start in list(label):
        if start in seen:
            continue
        comp, stack, lab = [start], [start], label[start]
        seen.add(start)
        while stack:
            i, j = stack.pop()
            for q in ((i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)):
                if q not in seen and label.get(q) == lab:
                    seen.add(q)
                    comp.append(q)
                    stack.append(q)
        if len(comp) < MIN_SPECK:
            around = {}
            for i, j in comp:
                for q in ((i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)):
                    if q in label and label[q] != lab:
                        around[label[q]] = around.get(label[q], 0) + 1
            for c in comp:
                if around:
                    label[c] = max(around, key=around.get)
                else:
                    del label[c]

    feats = []
    for key, a in areas.items():
        cells = {c for c, l in label.items() if l == key}
        polys = trace(cells)
        coords = []
        for poly in polys:
            rings_ll = []
            for ring in poly:
                ll = [g.px_to_lonlat((X0 + i * RES) / g.MPP, -(Y0 + j * RES) / g.MPP) for i, j in ring]
                rings_ll.append([[round(lo, 6), round(la, 6)] for lo, la in ll])
            coords.append(rings_ll)
        feats.append({
            "type": "Feature",
            "properties": {"name": a["name"], "phase": a["phase"], "issue": a["issue"],
                           "tiles": None, "areaKm2Ground": round(len(cells) * RES * RES / S45 / 1e6, 2),
                           "note": a["note"]},
            "geometry": {"type": "MultiPolygon", "coordinates": coords},
        })
    fc = {
        "type": "FeatureCollection",
        "name": "itaverso-coverage",
        "attribution": "Derived from OpenStreetMap data (c) OpenStreetMap contributors, ODbL 1.0",
        "osmTimestamp": json.load(open(os.path.join(CACHE, "overpass1.json"), encoding="utf-8"))["osm3s"]["timestamp_osm_base"],
        "features": feats,
    }
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "w", encoding="utf-8") as fh:
        json.dump(fc, fh, ensure_ascii=False, separators=(",", ":"))
        fh.write("\n")
    print(f"raster {nx} x {ny} at {RES} m; places pushing the inland edge: {', '.join(sorted(bumps))}")
    for f in feats:
        p = f["properties"]
        print(f"{p['issue']:>4} {p['name']}: {p['areaKm2Ground']} km2 ground, "
              f"{len(f['geometry']['coordinates'])} polygon(s)")
    print(f"wrote {os.path.relpath(OUT, ROOT)}")


def trace(cells):
    """Outline a set of raster cells as polygons of corner coordinates.
    Returns [[outer, hole, ...], ...] with outer rings counter-clockwise in
    image space (x right, y up), i.e. GeoJSON's right-hand rule after projection
    keeps the orientation because the image -> lon/lat map preserves handedness."""
    edges = {}
    for i, j in cells:
        for a, b, n in (((i, j), (i + 1, j), (i, j - 1)), ((i + 1, j), (i + 1, j + 1), (i + 1, j)),
                        ((i + 1, j + 1), (i, j + 1), (i, j + 1)), ((i, j + 1), (i, j), (i - 1, j))):
            if n not in cells:
                edges.setdefault(a, []).append(b)
    rings = []
    while edges:
        start = next(iter(edges))
        ring = [start]
        cur = start
        prev_dir = None
        while True:
            outs = edges[cur]
            if len(outs) > 1 and prev_dir is not None:
                # at a pinch point, turn left first to keep rings simple
                def turn(b):
                    d = (b[0] - cur[0], b[1] - cur[1])
                    return -(prev_dir[0] * d[1] - prev_dir[1] * d[0])
                outs.sort(key=turn)
            nxt = outs.pop(0)
            if not outs:
                del edges[cur]
            prev_dir = (nxt[0] - cur[0], nxt[1] - cur[1])
            cur = nxt
            if cur == start:
                break
            ring.append(cur)
        # drop collinear points
        simp = []
        for k in range(len(ring)):
            a, b, c = ring[k - 1], ring[k], ring[(k + 1) % len(ring)]
            if (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]) != 0:
                simp.append(b)
        if len(simp) >= 3:
            simp.append(simp[0])
            rings.append(simp)

    def area(r):
        return sum(r[k][0] * r[k + 1][1] - r[k + 1][0] * r[k][1] for k in range(len(r) - 1)) / 2

    outers = [r for r in rings if area(r) > 0]
    holes = [r for r in rings if area(r) < 0]
    polys = [[o] for o in outers]
    for h in holes:
        hx = (h[0][0] + h[1][0]) / 2 + 0.25, (h[0][1] + h[1][1]) / 2 + 0.25
        for poly in sorted(polys, key=lambda p: abs(area(p[0]))):
            if inside(hx, poly[0]):
                poly.append(h)
                break
    return polys


if __name__ == "__main__":
    main()
