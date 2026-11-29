#!/usr/bin/env python3
"""Write pipeline/cells.json: the generation cells of every phase area.

Uses the same cell assignment as tools/grid/count_tiles.py (#4): a cell whose
core overlaps several areas goes to the area holding most of it, so no cell is
listed twice. Python stdlib only, no network.

    python3 pipeline/build_cells.py
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "tools", "grid"))
import count_tiles as ct  # noqa: E402

KEYS = {a["issue"]: a["key"] for a in ct.g.P["coverage"]["areas"]}

# Edge cells inside the map rectangle that no area polygon reaches and that are not open sea
# (build_sea.py). Without them the viewer shows the base layer there, or paper where the base
# frame is a flagged coastal one (#165; owner screenshots 2026-11-29).
ADDED = [
    {"area": "inner-ring", "issue": 165, "cells": [[41, -1]],
     "why": "east-edge land corner; its base frame b13_2 is a flagged coastal frame, so it showed as paper"},
    {"area": "south-strip", "issue": 165,
     "cells": [[-64, -1], [-64, 0], [-63, 0], [-64, 1], [-63, 1], [-64, 2], [-63, 2], [-62, 2],
               [-64, 3], [-63, 3], [-62, 3], [-64, 4], [-63, 4], [-62, 4], [-61, 4]],
     "why": "west-edge coastal corner; base frame b0_2 showed its own darker sea and a blurry beach next to the procedural sea"},
]


def main():
    path = os.path.join(HERE, "..", "docs", "grid", "coverage.geojson")
    with open(path, encoding="utf-8") as fh:
        fc = json.load(fh)
    feats = sorted(fc["features"], key=lambda f: (f["properties"]["phase"], f["properties"]["issue"]))
    best = {}
    for idx, f in enumerate(feats):
        for cell, s in ct.shares(ct.rings_px(f["geometry"])).items():
            if cell not in best or s > best[cell][0]:
                best[cell] = (s, idx)
    areas = []
    for idx, f in enumerate(feats):
        p = f["properties"]
        cells = sorted(c for c, (_, k) in best.items() if k == idx)
        areas.append({"key": KEYS[p["issue"]], "name": p["name"], "phase": p["phase"], "issue": p["issue"],
                      "cells": [list(c) for c in cells]})
        print(f"{KEYS[p['issue']]:<14} #{p['issue']}  {len(cells)} cells")
    taken = {tuple(c) for a in areas for c in a["cells"]}
    for add in ADDED:
        area = next(a for a in areas if a["key"] == add["area"])
        for c in add["cells"]:
            assert tuple(c) not in taken, f"added cell {c} is already planned"
            area["cells"].append(list(c))
            taken.add(tuple(c))
        area["cells"].sort()
        print(f"{add['area']:<14} +{len(add['cells'])} edge cells (#{add['issue']})")
    # every other cell of the rectangle (#176, owner 2026-11-29: "draw all in detail"): the
    # cells only the low-res base layer covered. Fully seaward ones become open sea in
    # build_sea.py (procedural, no model call), like every planned cell.
    xs = [c[0] for c in taken]
    ys = [c[1] for c in taken]
    outer = [[i, j] for i in range(min(xs), max(xs) + 1) for j in range(min(ys), max(ys) + 1) if (i, j) not in taken]
    areas.append({"key": "outer", "name": "Rest of the map rectangle", "phase": 6, "issue": 176, "cells": sorted(outer)})
    print(f"outer          #176  {len(outer)} cells (the rest of the rectangle)")
    out = {"source": "docs/grid/coverage.geojson via tools/grid/count_tiles.py (#4), plus ADDED edge cells (build_cells.py, #165)",
           "seed": [0, 0], "areas": areas, "added": ADDED}
    with open(os.path.join(HERE, "cells.json"), "w", encoding="utf-8") as fh:
        json.dump(out, fh, ensure_ascii=False, separators=(",", ":"))
        fh.write("\n")


if __name__ == "__main__":
    main()
