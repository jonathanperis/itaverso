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
- mouth_px: the parts of the river polygon outlines that run along the OSM coastline,
  oriented so the river is on the side of positive cross product
  (natural=coastline, tools/grid/cache/overpass1.json): the river-sea boundary, where the
  recolour is feathered out instead of stopping at a hard edge.
- cells: every covered cell whose 1024 px frame overlaps that water. generate.mjs uses
  the river prompt for them; stitch.mjs recolours their water when the tile was drawn
  with a prompt that did not ask for it.
Python stdlib only, no network.

    python3 pipeline/build_river.py
"""

import json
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
    """Join open way segments into closed rings by matching endpoints."""
    segs = [list(w) for w in ways if len(w) >= 2]
    rings = []
    while segs:
        ring = segs.pop()
        changed = True
        while ring[0] != ring[-1] and changed:
            changed = False
            for k, s in enumerate(segs):
                if s[0] == ring[-1]:
                    ring += s[1:]
                elif s[-1] == ring[-1]:
                    ring += s[::-1][1:]
                elif s[-1] == ring[0]:
                    ring = s + ring[1:]
                elif s[0] == ring[0]:
                    ring = s[::-1] + ring[1:]
                else:
                    continue
                segs.pop(k)
                changed = True
                break
        if len(ring) >= 4:
            rings.append(ring)
    return rings


def simplify(pts, tol):
    """Douglas-Peucker on a closed ring."""
    if len(pts) < 4:
        return pts

    def rdp(a, b):
        (x1, y1), (x2, y2) = pts[a], pts[b]
        dx, dy = x2 - x1, y2 - y1
        n = (dx * dx + dy * dy) ** 0.5 or 1e-9
        best, idx = 0.0, None
        for k in range(a + 1, b):
            x0, y0 = pts[k]
            d = abs(dy * x0 - dx * y0 + x2 * y1 - y2 * x1) / n
            if d > best:
                best, idx = d, k
        if idx is None or best <= tol:
            return [pts[a]]
        return rdp(a, idx) + rdp(idx, b)

    # a closed ring: split at the vertex farthest from the first one
    x0, y0 = pts[0]
    mid = max(range(len(pts)), key=lambda k: (pts[k][0] - x0) ** 2 + (pts[k][1] - y0) ** 2)
    return rdp(0, mid) + rdp(mid, len(pts) - 1) + [pts[-1]]


def simplify_open(pts, tol):
    """Douglas-Peucker on an open polyline."""
    if len(pts) < 3:
        return pts
    (x1, y1), (x2, y2) = pts[0], pts[-1]
    dx, dy = x2 - x1, y2 - y1
    n = (dx * dx + dy * dy) ** 0.5 or 1e-9
    best, idx = 0.0, None
    for k in range(1, len(pts) - 1):
        x0, y0 = pts[k]
        d = abs(dy * x0 - dx * y0 + x2 * y1 - y2 * x1) / n if n > 1e-6 else ((x0 - x1) ** 2 + (y0 - y1) ** 2) ** 0.5
        if d > best:
            best, idx = d, k
    if idx is None or best <= tol:
        return [pts[0], pts[-1]]
    return simplify_open(pts[: idx + 1], tol)[:-1] + simplify_open(pts[idx:], tol)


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


def mouth_segments(rings, tol=6.0):
    """Polygon edges whose midpoint lies within `tol` px of the OSM coastline."""
    p1 = os.path.join(HERE, "..", "tools", "grid", "cache", "overpass1.json")
    coast = []
    for e in json.load(open(p1, encoding="utf-8"))["elements"]:
        if e["type"] == "way" and e.get("tags", {}).get("natural") == "coastline":
            coast.append([px(p) for p in e["geometry"]])
    segs = [(a, b) for line in coast for a, b in zip(line, line[1:])]

    def near_coast(x, y):
        for (ax, ay), (bx, by) in segs:
            if max(ax, bx) < x - tol or min(ax, bx) > x + tol or max(ay, by) < y - tol or min(ay, by) > y + tol:
                continue
            dx, dy = bx - ax, by - ay
            L2 = dx * dx + dy * dy or 1e-9
            t = max(0.0, min(1.0, ((x - ax) * dx + (y - ay) * dy) / L2))
            if (ax + t * dx - x) ** 2 + (ay + t * dy - y) ** 2 <= tol * tol:
                return True
        return False

    out = []
    for r in rings:
        for (ax, ay), (bx, by) in zip(r, r[1:]):
            mx, my = (ax + bx) / 2, (ay + by) / 2
            if not near_coast(mx, my):
                continue
            # orient the segment so that its left side (positive cross product, y down) is
            # the river: river.mjs decides inland / seaward from that sign
            dx, dy = bx - ax, by - ay
            n = (dx * dx + dy * dy) ** 0.5 or 1e-9
            lx, ly = mx + 3 * dy / n, my - 3 * dx / n  # 3 px to the left of the segment
            if not point_in([r], lx, ly):
                ax, ay, bx, by = bx, by, ax, ay
            out.append([ax, ay, bx, by])
    return out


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
    out_cells = []
    for a in cells["areas"]:
        for i, j in a["cells"]:
            fx0, fy0 = i * g.CELL_PX - g.FRAME_PX / 2, j * g.CELL_PX - g.FRAME_PX / 2
            fx1, fy1 = fx0 + g.FRAME_PX, fy0 + g.FRAME_PX
            near = [r for r, b in zip(rings_px, boxes) if b[2] >= fx0 and b[0] <= fx1 and b[3] >= fy0 and b[1] <= fy1]
            hits = sum(point_in(near, fx0 + 16 + 32 * u, fy0 + 16 + 32 * v) for u in range(32) for v in range(32)) if near else 0
            crossing = [ln["kind"] for ln in lines if seg_hits(ln["pts"], fx0, fy0, fx1, fy1)]
            if hits or crossing:
                out_cells.append({"id": f"x{i}_y{j}", "area": a["key"], "water_share": round(hits / 1024, 3),
                                  "waterways": sorted(set(crossing))})
    # keep only rings near covered cells
    used = []
    for r, b in zip(rings_px, boxes):
        for c in out_cells:
            i, j = (int(v) for v in c["id"][1:].split("_y"))
            fx0, fy0 = i * g.CELL_PX - g.FRAME_PX / 2, j * g.CELL_PX - g.FRAME_PX / 2
            if b[2] >= fx0 and b[0] <= fx0 + g.FRAME_PX and b[3] >= fy0 and b[1] <= fy0 + g.FRAME_PX:
                used.append(r)
                break
    out = {
        "source": "OSM natural=water (water=river|estuary|stream|canal|oxbow|lagoon) and waterway=riverbank (tools/grid/cache/overpass3.json, query3.overpassql), (c) OpenStreetMap contributors, ODbL",
        "osm_timestamp": data["osm3s"]["timestamp_osm_base"],
        "decision": "owner 2026-11-28: river and estuary water is a darker, greener teal (fresh water), not sea turquoise",
        "rule": "cells whose 1024 px frame overlaps the river water (sampled every 32 px)",
        "cells": sorted(out_cells, key=lambda c: c["id"]),
        "rings_px": used,
        "lines_px": [ln for ln in lines if any(seg_hits(ln["pts"], *frame(c)) for c in out_cells)],
        "mouth_px": mouth_segments(used),
    }
    with open(os.path.join(HERE, "river.json"), "w", encoding="utf-8") as fh:
        json.dump(out, fh, separators=(",", ":"))
        fh.write("\n")
    print(len(out_cells), "river cells,", len(used), "rings,", len(out["lines_px"]), "lines,", len(out["mouth_px"]), "mouth segments")


if __name__ == "__main__":
    main()
