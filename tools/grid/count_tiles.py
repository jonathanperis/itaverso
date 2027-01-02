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

from bisect import bisect_left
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


def _subtract_intervals(base, sub):
    """Subtract sorted disjoint half-open intervals `sub` from `base`."""
    res = []
    j = 0
    m = len(sub)
    for a, b in base:
        while j < m and sub[j][1] <= a:
            j += 1
        while j < m and sub[j][0] < b:
            c, d = sub[j]
            if c > a:
                res.append((a, c))
            if d < b:
                a = d
                j += 1
            else:
                a = b
                break
        if a < b:
            res.append((a, b))
    return res


def shares(polys):
    """{(i, j): fraction of the cell's sample points inside the area}"""
    xs = [p[0] for poly in polys if poly for p in poly[0]]
    ys = [p[1] for poly in polys if poly for p in poly[0]]
    if not xs or not ys:
        return {}
    i0, j0 = g.px_to_cell(min(xs), min(ys))
    i1, j1 = g.px_to_cell(max(xs), max(ys))
    c = g.CELL_PX
    row_ys = [(j - 0.5 + (b + 0.5) / SAMPLES) * c for j in range(j0, j1 + 1) for b in range(SAMPLES)]
    col_xs = [(i - 0.5 + (a + 0.5) / SAMPLES) * c for i in range(i0, i1 + 1) for a in range(SAMPLES)]
    row_rings = [{} for _ in range(len(row_ys))]
    for pi, poly in enumerate(polys):
        for ri, ring in enumerate(poly):
            for k in range(len(ring)):
                x1, y1 = ring[k - 1]
                x2, y2 = ring[k]
                if y1 == y2:
                    continue
                ylo, yhi = (y1, y2) if y1 < y2 else (y2, y1)
                r0 = bisect_left(row_ys, ylo)
                r1 = bisect_left(row_ys, yhi)
                if r0 < r1:
                    dx = x2 - x1
                    dy = y2 - y1
                    for r in range(r0, r1):
                        row_rings[r].setdefault((pi, ri), []).append(dx * (row_ys[r] - y1) / dy + x1)

    out = {}
    n_cols = i1 - i0 + 1
    samples_sq = SAMPLES ** 2
    for j in range(j0, j1 + 1):
        base_r = (j - j0) * SAMPLES
        row_hits = [0] * n_cols
        for b in range(SAMPLES):
            rings_map = row_rings[base_r + b]
            if not rings_map:
                continue
            by_poly = {}
            for (pi, ri), xs_list in rings_map.items():
                by_poly.setdefault(pi, {})[ri] = xs_list
            all_ivs = []
            for rmap in by_poly.values():
                oxs = rmap.get(0)
                if not oxs:
                    continue
                oxs.sort()
                cur = [(oxs[k], oxs[k + 1]) for k in range(0, len(oxs) - 1, 2) if oxs[k] < oxs[k + 1]]
                if not cur:
                    continue
                for ri, hxs in rmap.items():
                    if ri == 0:
                        continue
                    hxs.sort()
                    sub = [(hxs[k], hxs[k + 1]) for k in range(0, len(hxs) - 1, 2) if hxs[k] < hxs[k + 1]]
                    if sub:
                        cur = _subtract_intervals(cur, sub)
                        if not cur:
                            break
                if cur:
                    all_ivs.extend(cur)
            if not all_ivs:
                continue
            if len(all_ivs) > 1:
                all_ivs.sort()
                merged = [all_ivs[0]]
                for a, bb in all_ivs[1:]:
                    if a <= merged[-1][1]:
                        if bb > merged[-1][1]:
                            merged[-1] = (merged[-1][0], bb)
                    else:
                        merged.append((a, bb))
            else:
                merged = all_ivs
            for a, bb in merged:
                s0 = bisect_left(col_xs, a)
                s1 = bisect_left(col_xs, bb)
                if s0 >= s1:
                    continue
                ir0 = s0 // SAMPLES
                ir1 = (s1 - 1) // SAMPLES
                if ir0 == ir1:
                    row_hits[ir0] += s1 - s0
                else:
                    row_hits[ir0] += (ir0 + 1) * SAMPLES - s0
                    for ir in range(ir0 + 1, ir1):
                        row_hits[ir] += SAMPLES
                    row_hits[ir1] += s1 - ir1 * SAMPLES
        for ir, hit in enumerate(row_hits):
            if hit:
                out[(i0 + ir, j)] = hit / samples_sq

    # vertices catch slivers thinner than the sample spacing
    for poly in polys:
        for x, y in poly[0]:
            out.setdefault(g.px_to_cell(x, y), 1 / samples_sq)
    return out


def pyramid(cells):
    if not cells:
        return 0, 0, []
    c = g.CELL_PX
    ii = [k[0] for k in cells]
    jj = [k[1] for k in cells]
    min_i, max_i = min(ii), max(ii)
    min_j, max_j = min(jj), max(jj)
    w = (max_i - min_i + 1) * c
    h = (max_j - min_j + 1) * c
    zmax = max(0, math.ceil(math.log2(max(w, h) / g.PYR_TILE_PX)))
    levels = []
    for z in range(zmax, -1, -1):
        s = 2 ** (z - zmax)
        lw, lh = math.ceil(w * s), math.ceil(h * s)
        # tiles that hold content (others are never written)
        occ = set()
        t = g.PYR_TILE_PX
        cs = c * s
        for i, j in cells:
            x0, y0 = (i - min_i) * cs, (j - min_j) * cs
            x1, y1 = x0 + cs, y0 + cs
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
