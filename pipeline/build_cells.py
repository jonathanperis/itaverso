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
    out = {"source": "docs/grid/coverage.geojson via tools/grid/count_tiles.py (#4)",
           "seed": [0, 0], "areas": areas}
    with open(os.path.join(HERE, "cells.json"), "w", encoding="utf-8") as fh:
        json.dump(out, fh, ensure_ascii=False, separators=(",", ":"))
        fh.write("\n")


if __name__ == "__main__":
    main()
