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
    def open_sea(i, j):
        """Clearance in m when cell (i, j) is open sea, else None."""
        Xc, Yc = i * C, -j * C
        core_top = Yc + C / 2
        clear = []
        for k in range(33):
            ys = b.crossings(coast, Xc - C / 2 + k * C / 32)
            clear.append(min(ys) - core_top if ys else None)
        island = any(Xc - F / 2 <= px <= Xc + F / 2 and Yc - F / 2 <= py <= Yc + F / 2
                     for poly in islands for px, py in poly)
        return round(min(clear), 1) if all(c is not None and c > 0 for c in clear) and not island else None

    sea, xs, ys_, planned = [], [], [], set()
    for a in cells["areas"]:
        for i, j in a["cells"]:
            xs.append(i)
            ys_.append(j)
            planned.add((i, j))
            cl = open_sea(i, j)
            if cl is not None:
                sea.append({"id": f"x{i}_y{j}", "area": a["key"], "clearance_m": cl})
    # the rest of the bounding rectangle (#137): unplanned open-sea cells
    rect = {"i": [min(xs), max(xs)], "j": [min(ys_), max(ys_)]}
    for j in range(min(ys_), max(ys_) + 1):
        for i in range(min(xs), max(xs) + 1):
            if (i, j) in planned:
                continue
            cl = open_sea(i, j)
            if cl is not None:
                sea.append({"id": f"x{i}_y{j}", "area": "open-sea", "clearance_m": cl})
    # coastline as canvas py (y down) sampled along canvas x
    x0 = (min(xs) - 1) * g.CELL_PX
    x1 = (max(xs) + 1) * g.CELL_PX
    samples = []
    for px in range(int(x0), int(x1) + 1, STEP_PX):
        ys = b.crossings(coast, px * M)
        samples.append(round(-min(ys) / M, 1) if ys else None)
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
