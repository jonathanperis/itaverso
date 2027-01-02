#!/usr/bin/env python3
"""Write pipeline/sea.json: open-sea cells and the coastline they are drawn from.

A cell is "open sea" when its whole 896 px core lies seaward of the OSM mainland
coastline (natural=coastline, cached in tools/grid/cache, (c) OpenStreetMap
contributors, ODbL) and its 1024 px frame touches no island. Those cells are drawn
procedurally (pipeline/sea.mjs) instead of by the image model, which invents land or
returns the style reference on open sea (#46). The coastline is stored as canvas py
samples every 64 px of canvas x so the sea gradient is continuous across cells.
Two kinds of open-sea cells (#137): planned cells of cells.json (their own area), and
every other cell of the coverage's bounding rectangle (the pyramid's extent, i and j
from the min/max of cells.json), area "open-sea", which the stitcher draws without any
stored tile so the bottom edge of the map has no holes.
Python stdlib only, no network.

    python3 pipeline/build_sea.py
"""

import json
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "tools", "grid"))
import build_coverage as b  # noqa: E402
import itaverso_grid as g  # noqa: E402

STEP_PX = 64


def main():
    els = b.load()
    coast, islands = [], []
    for w in (e for e in els if e["type"] == "way"):
        if w.get("tags", {}).get("natural") != "coastline":
            continue
        pts = [b.img(p) for p in w["geometry"]]
        (islands if w["geometry"][0] == w["geometry"][-1] else coast).append(pts)
    cells = json.load(open(os.path.join(HERE, "cells.json"), encoding="utf-8"))
    M, C, F = g.MPP, g.CELL_PX * g.MPP, g.FRAME_PX * g.MPP
    half_c = C / 2
    half_f = F / 2
    coast_bins = {}
    for pts in coast:
        for (x1, y1), (x2, y2) in zip(pts, pts[1:]):
            if x1 == x2:
                continue
            xlo, xhi = (x1, x2) if x1 < x2 else (x2, x1)
            seg = (x1, y1, x2, y2)
            for bk in range(math.floor(xlo / C), math.floor(xhi / C) + 1):
                coast_bins.setdefault(bk, []).append(seg)

    _miss = object()
    min_coast_cache = {}

    def min_coast_y(x):
        cached = min_coast_cache.get(x, _miss)
        if cached is not _miss:
            return cached
        best = None
        for x1, y1, x2, y2 in coast_bins.get(math.floor(x / C), ()):
            if (x1 <= x < x2) or (x2 <= x < x1):
                y = y1 + (y2 - y1) * (x - x1) / (x2 - x1)
                if best is None or y < best:
                    best = y
        min_coast_cache[x] = best
        return best

    col_min_cache = {}

    def col_min_coast(i):
        cached = col_min_cache.get(i, _miss)
        if cached is not _miss:
            return cached
        xc_left = i * C - half_c
        best = None
        for k in range(33):
            y = min_coast_y(xc_left + k * C / 32)
            if y is None:
                col_min_cache[i] = None
                return None
            if best is None or y < best:
                best = y
        col_min_cache[i] = best
        return best

    island_cells = set()
    for poly in islands:
        for px, py in poly:
            i0 = math.floor((px - half_f) / C)
            i1 = math.ceil((px + half_f) / C)
            j0 = math.floor((-py - half_f) / C)
            j1 = math.ceil((-py + half_f) / C)
            for ii in range(i0, i1 + 1):
                xc = ii * C
                if xc - half_f <= px <= xc + half_f:
                    for jj in range(j0, j1 + 1):
                        yc = -jj * C
                        if yc - half_f <= py <= yc + half_f:
                            island_cells.add((ii, jj))

    def open_sea(i, j):
        """Clearance in m when cell (i, j) is open sea, else None."""
        if (i, j) in island_cells:
            return None
        y_coast = col_min_coast(i)
        if y_coast is None:
            return None
        cl = y_coast - (-j * C + half_c)
        return round(cl, 1) if cl > 0 else None

    sea, xs, ys_, planned = [], [], [], set()
    for a in cells["areas"]:
        for i, j in a["cells"]:
            xs.append(i)
            ys_.append(j)
            planned.add((i, j))
            cl = open_sea(i, j)
            if cl is not None:
                sea.append({"id": f"x{i}_y{j}", "area": a["key"], "clearance_m": cl})
    if not xs or not ys_:
        raise RuntimeError("cells.json has no cells")
    # the rest of the bounding rectangle (#137): unplanned open-sea cells
    min_x, max_x = min(xs), max(xs)
    min_y, max_y = min(ys_), max(ys_)
    rect = {"i": [min_x, max_x], "j": [min_y, max_y]}
    for j in range(min_y, max_y + 1):
        for i in range(min_x, max_x + 1):
            if (i, j) in planned:
                continue
            cl = open_sea(i, j)
            if cl is not None:
                sea.append({"id": f"x{i}_y{j}", "area": "open-sea", "clearance_m": cl})
    # coastline as canvas py (y down) sampled along canvas x
    x0 = (min_x - 1) * g.CELL_PX
    x1 = (max_x + 1) * g.CELL_PX
    samples = []
    for px in range(int(x0), int(x1) + 1, STEP_PX):
        y = min_coast_y(px * M)
        samples.append(round(-y / M, 1) if y is not None else None)
    # Fill any missing coastline samples from nearest valid neighbour so consumers never see None
    valid_idxs = [k for k, v in enumerate(samples) if v is not None]
    if valid_idxs and len(valid_idxs) < len(samples):
        for k, v in enumerate(samples):
            if v is None:
                lo = max((idx for idx in valid_idxs if idx < k), default=None)
                hi = min((idx for idx in valid_idxs if idx > k), default=None)
                if lo is None:
                    samples[k] = samples[hi]
                elif hi is None:
                    samples[k] = samples[lo]
                else:
                    samples[k] = round(samples[lo] + (samples[hi] - samples[lo]) * (k - lo) / (hi - lo), 1)
    out = {"source": "OSM natural=coastline (tools/grid/cache), (c) OpenStreetMap contributors, ODbL",
           "rule": "core fully seaward of the mainland coastline and no island in the frame",
           "rect": rect, "cells": sea, "coast": {"x0_px": x0, "step_px": STEP_PX, "py": samples}}
    with open(os.path.join(HERE, "sea.json"), "w", encoding="utf-8") as fh:
        json.dump(out, fh, separators=(",", ":"))
        fh.write("\n")
    for s in sea:
        print(s["area"], s["id"], s["clearance_m"])


if __name__ == "__main__":
    main()
