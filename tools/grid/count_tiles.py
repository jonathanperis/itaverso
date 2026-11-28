#!/usr/bin/env python3
"""Count generation cells, pixels and model calls per phase area.

Usage:  python3 tools/grid/count_tiles.py [coverage.geojson] [--write] [--mpp=0.5]

Reads the phase-area polygons and tools/grid/params.json, projects the polygons
into the camera image plane (ground at h = 0), and counts the cells whose core
(cellPx x cellPx) overlaps an area. A cell that touches two areas is given to the
area with the larger share, so the totals never count a cell twice.
--write stores each area's count in the GeoJSON "tiles" property.
--mpp=N recounts with another ground resolution (what-if for the cost model, #17);
it cannot be combined with --write.
Python stdlib only; no network.
"""

import json
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import itaverso_grid as g  # noqa: E402

SAMPLES = 8  # 8 x 8 sample points per cell core (one per 28 m of image plane)


def rings_px(geom):
    polys = geom["coordinates"] if geom["type"] == "MultiPolygon" else [geom["coordinates"]]
    return [[[g.lonlat_to_px(lon, lat) for lon, lat in ring] for ring in poly] for poly in polys]


def inside(pt, ring):
    x, y = pt
    c = False
    for k in range(len(ring)):
        x1, y1 = ring[k - 1]
        x2, y2 = ring[k]
        if (y1 > y) != (y2 > y) and x < (x2 - x1) * (y - y1) / (y2 - y1) + x1:
            c = not c
    return c


def in_poly(pt, poly):
    return inside(pt, poly[0]) and not any(inside(pt, h) for h in poly[1:])


def shares(polys):
    """{(i, j): fraction of the cell's sample points inside the area}"""
    xs = [p[0] for poly in polys for p in poly[0]]
    ys = [p[1] for poly in polys for p in poly[0]]
    i0, j0 = g.px_to_cell(min(xs), min(ys))
    i1, j1 = g.px_to_cell(max(xs), max(ys))
    out = {}
    c = g.CELL_PX
    for i in range(i0, i1 + 1):
        for j in range(j0, j1 + 1):
            hit = 0
            for a in range(SAMPLES):
                for b in range(SAMPLES):
                    pt = ((i - 0.5 + (a + 0.5) / SAMPLES) * c, (j - 0.5 + (b + 0.5) / SAMPLES) * c)
                    if any(in_poly(pt, poly) for poly in polys):
                        hit += 1
            if hit:
                out[(i, j)] = hit / SAMPLES ** 2
    # vertices catch slivers thinner than the sample spacing
    for poly in polys:
        for x, y in poly[0]:
            out.setdefault(g.px_to_cell(x, y), 1 / SAMPLES ** 2)
    return out


def pyramid(cells):
    c = g.CELL_PX
    ii = [k[0] for k in cells]
    jj = [k[1] for k in cells]
    w = (max(ii) - min(ii) + 1) * c
    h = (max(jj) - min(jj) + 1) * c
    zmax = max(0, math.ceil(math.log2(max(w, h) / g.PYR_TILE_PX)))
    levels = []
    for z in range(zmax, -1, -1):
        s = 2 ** (z - zmax)
        lw, lh = math.ceil(w * s), math.ceil(h * s)
        # tiles that hold content (others are never written)
        occ = set()
        t = g.PYR_TILE_PX
        for i, j in cells:
            x0, y0 = (i - min(ii)) * c * s, (j - min(jj)) * c * s
            x1, y1 = x0 + c * s, y0 + c * s
            for tx in range(math.floor(x0 / t), math.ceil(x1 / t)):
                for ty in range(math.floor(y0 / t), math.ceil(y1 / t)):
                    occ.add((tx, ty))
        full = math.ceil(lw / g.PYR_TILE_PX) * math.ceil(lh / g.PYR_TILE_PX)
        levels.append((z, lw, lh, g.MPP / s, len(occ), full))
    return w, h, levels


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    for a in sys.argv[1:]:
        if a.startswith("--mpp="):
            if "--write" in sys.argv:
                sys.exit("--mpp is a what-if; it cannot be combined with --write")
            g.MPP = float(a.split("=", 1)[1])
    path = args[0] if args else os.path.join(os.path.dirname(__file__), "..", "..", "docs", "grid", "coverage.geojson")
    with open(path, encoding="utf-8") as fh:
        fc = json.load(fh)
    feats = sorted(fc["features"], key=lambda f: (f["properties"]["phase"], f["properties"]["issue"]))
    best = {}
    for idx, f in enumerate(feats):
        for cell, s in shares(rings_px(f["geometry"])).items():
            if cell not in best or s > best[cell][0]:
                best[cell] = (s, idx)
    counts = [0] * len(feats)
    for s, idx in best.values():
        counts[idx] += 1

    retry = g.P["estimate"]["retryRate"]
    core_mp = g.CELL_PX ** 2 / 1e6
    frame_mp = g.FRAME_PX ** 2 / 1e6
    cell_ground_km2 = (g.CELL_PX * g.MPP) ** 2 / math.sin(g.TILT) / 1e6
    print(f"Parameters: {g.MPP} m/px, cell core {g.CELL_PX} px, frame {g.FRAME_PX} px, "
          f"overlap {g.FRAME_PX - g.CELL_PX} px, retry rate {retry:.0%}")
    print(f"One cell = {g.CELL_PX * g.MPP:.0f} m across x {g.CELL_PX * g.MPP / math.sin(g.TILT):.0f} m "
          f"of ground along the view = {cell_ground_km2:.4f} km2 of flat ground")
    print()
    print("| Area | Phase | Issue | Cells | Ground km2 (cells) | Stitched Gpx | Calls incl. retries |")
    print("|---|---|---|---|---|---|---|")
    tot = 0
    for f, n in zip(feats, counts):
        p = f["properties"]
        tot += n
        print(f"| {p['name']} | {p['phase']} | #{p['issue']} | {n} | {n * cell_ground_km2:.1f} | "
              f"{n * core_mp / 1000:.3f} | {math.ceil(n * (1 + retry))} |")
    print(f"| **Total** | | | **{tot}** | **{tot * cell_ground_km2:.1f}** | **{tot * core_mp / 1000:.3f}** | "
          f"**{math.ceil(tot * (1 + retry))}** |")
    print()
    print(f"Generated pixels (frames incl. overlap and retries): "
          f"{math.ceil(tot * (1 + retry)) * frame_mp / 1000:.3f} Gpx")
    w, h, levels = pyramid(list(best))
    ii = [k[0] for k in best]
    jj = [k[1] for k in best]
    print(f"Cell range: i {min(ii)}..{max(ii)}, j {min(jj)}..{max(jj)}; pyramid origin (canvas px of the "
          f"top-left corner) = ({(min(ii) - 0.5) * g.CELL_PX:g}, {(min(jj) - 0.5) * g.CELL_PX:g})")
    print(f"Canvas bounding box: {w} x {h} px = {w * h / 1e9:.2f} Gpx "
          f"({w * g.MPP / 1000:.1f} km x {h * g.MPP / 1000:.1f} km image plane)")
    print()
    print("| Level z | Size px | m/px | Tiles with content | Tiles in full grid |")
    print("|---|---|---|---|---|")
    for z, lw, lh, mpp, occ, full in levels:
        print(f"| {z} | {lw} x {lh} | {mpp:g} | {occ} | {full} |")
    print(f"| **all** | | | **{sum(l[4] for l in levels)}** | {sum(l[5] for l in levels)} |")

    if "--write" in sys.argv:
        for f, n in zip(feats, counts):
            f["properties"]["tiles"] = n
        fc["features"] = feats
        with open(path, "w", encoding="utf-8") as fh:
            json.dump(fc, fh, ensure_ascii=False, separators=(",", ":"))
            fh.write("\n")


if __name__ == "__main__":
    main()
