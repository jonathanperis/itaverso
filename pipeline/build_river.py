#!/usr/bin/env python3
"""Write pipeline/river.json: the river and estuary water of Itanhaem and the cells it touches.

Owner decision (2026-11-28): river and estuary water is drawn as a darker, greener teal
(fresh water), not sea turquoise. This file is the mask for it:

- polygons: OSM natural=water + water=river|canal|... and waterway=riverbank, as rings
  in canvas px (x right, y down; docs/grid.md), from tools/grid/cache/overpass3.json
  (query3.overpassql), (c) OpenStreetMap contributors, ODbL. The sea is not in it:
  the river polygons end at the coastline.
- lines_px: OSM waterway=river|stream|canal centrelines (narrow rivers and streams that
  have no water polygon), with a drawing half-width in px.
  (natural=coastline, tools/grid/cache/overpass1.json): the river-sea boundary, where the
  recolour is feathered out instead of stopping at a hard edge.
- cells: every covered cell whose 1024 px frame overlaps that water. generate.mjs uses
  the river prompt for them; stitch.mjs recolours their water when the tile was drawn
  with a prompt that did not ask for it.
Python stdlib only, no network.

    python3 pipeline/build_river.py
"""

from bisect import bisect_left
import json
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "tools", "grid"))
import itaverso_grid as g  # noqa: E402

CACHE = os.path.join(HERE, "..", "tools", "grid", "cache", "overpass3.json")
TOL_PX = 2.0  # simplification tolerance (0.5 m)


def px(p):
    x, y = g.lonlat_to_px(p["lon"], p["lat"], 0.0)
    return (x, y)


def join_rings(ways):
    """Join open way segments into closed rings by matching endpoints via an endpoint index."""
    segs = [list(w) for w in ways if len(w) >= 2]
    active = [True] * len(segs)
    by_end = {}

    def _add(idx):
        s = segs[idx]
        by_end.setdefault(s[0], []).append(idx)
        if s[-1] != s[0]:
            by_end.setdefault(s[-1], []).append(idx)

    def _peek_active(pt):
        cand = by_end.get(pt)
        if not cand:
            return None
        for idx in cand:
            if active[idx]:
                return idx
        cand.clear()
        return None

    for idx in range(len(segs)):
        _add(idx)

    rings = []
    for seed in range(len(segs) - 1, -1, -1):
        if not active[seed]:
            continue
        active[seed] = False
        ring = list(segs[seed])
        while ring[0] != ring[-1]:
            m_end = _peek_active(ring[-1])
            m_start = _peek_active(ring[0])
            if m_end is None and m_start is None:
                break
            if m_start is None or (m_end is not None and m_end <= m_start):
                active[m_end] = False
                s = segs[m_end]
                ring += s[1:] if s[0] == ring[-1] else s[::-1][1:]
            else:
                active[m_start] = False
                s = segs[m_start]
                ring = (s + ring[1:]) if s[-1] == ring[0] else (s[::-1] + ring[1:])
        if len(ring) >= 4:
            rings.append(ring)
    return rings


def _rdp_iter(pts, a, b, tol, check_deg=False):
    """Iterative Douglas-Peucker returning kept points in [a, b) in exact DFS order."""
    stack = [(a, b)]
    kept = []
    while stack:
        lo, hi = stack.pop()
        (x1, y1), (x2, y2) = pts[lo], pts[hi]
        dx, dy = x2 - x1, y2 - y1
        n = (dx * dx + dy * dy) ** 0.5 or 1e-9
        best, idx = 0.0, None
        use_pt_dist = check_deg and n <= 1e-6
        for k in range(lo + 1, hi):
            x0, y0 = pts[k]
            if use_pt_dist:
                d = ((x0 - x1) ** 2 + (y0 - y1) ** 2) ** 0.5
            else:
                d = abs(dy * x0 - dx * y0 + x2 * y1 - y2 * x1) / n
            if d > best:
                best, idx = d, k
        if idx is None or best <= tol:
            kept.append(pts[lo])
        else:
            stack.append((idx, hi))
            stack.append((lo, idx))
    return kept


def simplify(pts, tol):
    """Douglas-Peucker on a closed ring."""
    if len(pts) < 4:
        return pts
    # a closed ring: split at the vertex farthest from the first one
    x0, y0 = pts[0]
    mid = max(range(len(pts)), key=lambda k: (pts[k][0] - x0) ** 2 + (pts[k][1] - y0) ** 2)
    return _rdp_iter(pts, 0, mid, tol) + _rdp_iter(pts, mid, len(pts) - 1, tol) + [pts[-1]]


def simplify_open(pts, tol):
    """Douglas-Peucker on an open polyline."""
    if len(pts) < 3:
        return pts
    return _rdp_iter(pts, 0, len(pts) - 1, tol, check_deg=True) + [pts[-1]]


def seg_hits(pts, x0, y0, x1, y1, pad=16):
    """True when a segment of the polyline has its bounding box inside the padded frame."""
    for (ax, ay), (bx, by) in zip(pts, pts[1:]):
        if max(ax, bx) >= x0 - pad and min(ax, bx) <= x1 + pad and max(ay, by) >= y0 - pad and min(ay, by) <= y1 + pad:
            return True
    return False


def frame(c):
    i, j = (int(v) for v in c["id"][1:].split("_y"))
    fx0, fy0 = i * g.CELL_PX - g.FRAME_PX / 2, j * g.CELL_PX - g.FRAME_PX / 2
    return fx0, fy0, fx0 + g.FRAME_PX, fy0 + g.FRAME_PX


def point_in(rings, x, y):
    inside = False
    for r in rings:
        for (x1, y1), (x2, y2) in zip(r, r[1:]):
            if (y1 > y) != (y2 > y) and x < x1 + (y - y1) * (x2 - x1) / (y2 - y1):
                inside = not inside
    return inside


def main():
    data = json.load(open(CACHE, encoding="utf-8"))
    rings, lines = [], []
    for e in data["elements"]:
        ww = e.get("tags", {}).get("waterway")
        if e["type"] == "way" and ww in ("river", "stream", "canal") and e.get("geometry"):
            pts = simplify_open([px(p) for p in e["geometry"]], TOL_PX)
            lines.append({"kind": ww, "half_width_px": 14 if ww == "river" else 6, "pts": [(round(x, 1), round(y, 1)) for x, y in pts]})
            continue
        if e["type"] == "way" and e.get("geometry"):
            pts = [(p["lon"], p["lat"]) for p in e["geometry"]]
            if pts[0] == pts[-1]:
                rings.append(pts)
        elif e["type"] == "relation":
            ways = [[(p["lon"], p["lat"]) for p in m["geometry"]] for m in e["members"] if m["type"] == "way" and m.get("geometry")]
            rings += join_rings(ways)
    rings_px = []
    for r in rings:
        pr = simplify([px({"lon": lo, "lat": la}) for lo, la in r], TOL_PX)
        if len(pr) >= 4:
            rings_px.append([(round(x, 1), round(y, 1)) for x, y in pr])
    cells = json.load(open(os.path.join(HERE, "cells.json"), encoding="utf-8"))
    boxes = [(min(p[0] for p in r), min(p[1] for p in r), max(p[0] for p in r), max(p[1] for p in r)) for r in rings_px]
    area_cells = [(a["key"], i, j) for a in cells["areas"] for i, j in a["cells"]]
    out_cells = []
    used = []
    used_lines = []
    if area_cells:
        min_i = min(i for _, i, _ in area_cells)
        max_i = max(i for _, i, _ in area_cells)
        min_j = min(j for _, _, j in area_cells)
        max_j = max(j for _, _, j in area_cells)
        half_f = g.FRAME_PX / 2

        cell_rings = {}
        for r_idx, (bx0, by0, bx1, by1) in enumerate(boxes):
            ci0 = max(min_i, math.floor((bx0 - half_f) / g.CELL_PX))
            ci1 = min(max_i, math.ceil((bx1 + half_f) / g.CELL_PX))
            cj0 = max(min_j, math.floor((by0 - half_f) / g.CELL_PX))
            cj1 = min(max_j, math.ceil((by1 + half_f) / g.CELL_PX))
            for ii in range(ci0, ci1 + 1):
                fx0 = ii * g.CELL_PX - half_f
                if bx1 >= fx0 and bx0 <= fx0 + g.FRAME_PX:
                    for jj in range(cj0, cj1 + 1):
                        fy0 = jj * g.CELL_PX - half_f
                        if by1 >= fy0 and by0 <= fy0 + g.FRAME_PX:
                            cell_rings.setdefault((ii, jj), []).append(r_idx)

        active_js = {j for _, i, j in area_cells if (i, j) in cell_rings}
        unique_ys = sorted({j * g.CELL_PX - half_f + 16 + 32 * v for j in active_js for v in range(32)})
        y_to_row = {y: idx for idx, y in enumerate(unique_ys)}

        active_ring_ids = {r_idx for _, i, j in area_cells for r_idx in cell_rings.get((i, j), ())}
        ring_rows = {}
        for r_idx in active_ring_ids:
            r = rings_px[r_idx]
            rr = {}
            for (x1, y1), (x2, y2) in zip(r, r[1:]):
                if y1 == y2:
                    continue
                ylo, yhi = (y1, y2) if y1 < y2 else (y2, y1)
                row0 = bisect_left(unique_ys, ylo)
                row1 = bisect_left(unique_ys, yhi)
                if row0 < row1:
                    dx = x2 - x1
                    dy = y2 - y1
                    for row in range(row0, row1):
                        rr.setdefault(row, []).append(x1 + (unique_ys[row] - y1) * dx / dy)
            ring_rows[r_idx] = rr

        pad = 16
        pad_half = half_f + pad
        cell_lines = {}
        for ln_idx, ln in enumerate(lines):
            pts = ln["pts"]
            touched = set()
            for (ax, ay), (bx, by) in zip(pts, pts[1:]):
                sx0, sx1 = (ax, bx) if ax < bx else (bx, ax)
                sy0, sy1 = (ay, by) if ay < by else (by, ay)
                ci0 = max(min_i, math.floor((sx0 - pad_half) / g.CELL_PX))
                ci1 = min(max_i, math.ceil((sx1 + pad_half) / g.CELL_PX))
                cj0 = max(min_j, math.floor((sy0 - pad_half) / g.CELL_PX))
                cj1 = min(max_j, math.ceil((sy1 + pad_half) / g.CELL_PX))
                for ii in range(ci0, ci1 + 1):
                    fx0 = ii * g.CELL_PX - half_f
                    if sx1 >= fx0 - pad and sx0 <= fx0 + g.FRAME_PX + pad:
                        for jj in range(cj0, cj1 + 1):
                            fy0 = jj * g.CELL_PX - half_f
                            if sy1 >= fy0 - pad and sy0 <= fy0 + g.FRAME_PX + pad:
                                touched.add((ii, jj))
            for c in touched:
                cell_lines.setdefault(c, []).append(ln_idx)

        used_ring_ids = set()
        used_line_ids = set()
        col_xs_u = {}
        for area_key, i, j in area_cells:
            near_ids = cell_rings.get((i, j))
            hits = 0
            if near_ids:
                fx0 = i * g.CELL_PX - half_f
                fy0 = j * g.CELL_PX - half_f
                xs_u = col_xs_u.get(i)
                if xs_u is None:
                    xs_u = [fx0 + 16 + 32 * u for u in range(32)]
                    col_xs_u[i] = xs_u
                for v in range(32):
                    row = y_to_row[fy0 + 16 + 32 * v]
                    xs = []
                    for r_idx in near_ids:
                        rxs = ring_rows[r_idx].get(row)
                        if rxs:
                            xs.extend(rxs)
                    if not xs:
                        continue
                    xs.sort()
                    m = len(xs)
                    k = 0
                    if m & 1:
                        hits += bisect_left(xs_u, xs[0])
                        k = 1
                    while k < m:
                        a_x, b_x = xs[k], xs[k + 1]
                        if a_x < b_x:
                            u0 = bisect_left(xs_u, a_x)
                            u1 = bisect_left(xs_u, b_x)
                            if u1 > u0:
                                hits += u1 - u0
                        k += 2
            line_ids = cell_lines.get((i, j))
            if hits or line_ids:
                waterways = sorted({lines[idx]["kind"] for idx in line_ids}) if line_ids else []
                out_cells.append({"id": f"x{i}_y{j}", "area": area_key, "water_share": round(hits / 1024, 3),
                                  "waterways": waterways})
                if near_ids:
                    used_ring_ids.update(near_ids)
                if line_ids:
                    used_line_ids.update(line_ids)
        used = [r for idx, r in enumerate(rings_px) if idx in used_ring_ids]
        used_lines = [ln for idx, ln in enumerate(lines) if idx in used_line_ids]
    out = {
        "source": "OSM natural=water (water=river|estuary|stream|canal|oxbow|lagoon) and waterway=riverbank (tools/grid/cache/overpass3.json, query3.overpassql), (c) OpenStreetMap contributors, ODbL",
        "osm_timestamp": data["osm3s"]["timestamp_osm_base"],
        "decision": "owner 2026-11-28: river and estuary water is a darker, greener teal (fresh water), not sea turquoise",
        "rule": "cells whose 1024 px frame overlaps the river water (sampled every 32 px)",
        "cells": sorted(out_cells, key=lambda c: c["id"]),
        "rings_px": used,
        "lines_px": used_lines,
    }
    with open(os.path.join(HERE, "river.json"), "w", encoding="utf-8") as fh:
        json.dump(out, fh, separators=(",", ":"))
        fh.write("\n")
    print(len(out_cells), "river cells,", len(used), "rings,", len(out["lines_px"]), "lines")


if __name__ == "__main__":
    main()
