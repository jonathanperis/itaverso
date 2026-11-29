#!/usr/bin/env python3
"""Write pipeline/roads.json: OSM roads of Itanhaem in canvas px, for the photo audit (#149).

- lines_px: OSM highway ways (tools/grid/query4.overpassql, cached answer in
  tools/grid/cache/overpass4.json), as centrelines in canvas px (x right, y down at h = 0;
  docs/grid.md) with a drawing half-width per road class, simplified to 0.5 m.
- bridges.json: the bridge=* subset, projected at the deck height, for the water
  composite (water.mjs keeps the drawing there; #165).
- photo-audit.mjs rasterizes them into each cell's core to check that the drawing has a
  road where OpenStreetMap has one.
Data (c) OpenStreetMap contributors, ODbL 1.0. Python stdlib only.

    python3 pipeline/build_roads.py           # from the cache
    python3 pipeline/build_roads.py --fetch   # download the cache again (Overpass, free)

The raw cache is not committed (about 5 MB); roads.json is.
"""

import json
import os
import sys
import urllib.parse
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "tools", "grid"))
import itaverso_grid as g  # noqa: E402
from build_river import simplify_open  # noqa: E402

QUERY = os.path.join(HERE, "..", "tools", "grid", "query4.overpassql")
CACHE = os.path.join(HERE, "..", "tools", "grid", "cache", "overpass4.json")
ENDPOINT = "https://overpass-api.de/api/interpreter"
TOL_PX = 2.0
BRIDGE_DECK_M = 5.0
# drawing half-width in metres per class (carriageway, roughly)
HALF_M = {
    "motorway": 8, "trunk": 7, "primary": 6, "secondary": 5, "tertiary": 4.5,
    "unclassified": 3.5, "residential": 3.5, "living_street": 3, "pedestrian": 3, "service": 2.5,
    "motorway_link": 4, "trunk_link": 4, "primary_link": 4, "secondary_link": 3.5, "tertiary_link": 3.5,
}


def main():
    if "--fetch" in sys.argv or not os.path.exists(CACHE):
        with open(QUERY, encoding="utf-8") as fh:
            body = urllib.parse.urlencode({"data": fh.read()}).encode()
        req = urllib.request.Request(ENDPOINT, data=body, headers={"User-Agent": "itaverso-pipeline"})
        with urllib.request.urlopen(req, timeout=300) as r, open(CACHE, "wb") as out:
            out.write(r.read())
    with open(CACHE, encoding="utf-8") as fh:
        data = json.load(fh)
    lines, bridges = [], []
    for e in data["elements"]:
        hw = e.get("type") == "way" and HALF_M.get((e.get("tags") or {}).get("highway"))
        if not hw or not e.get("geometry"):
            continue
        pts = simplify_open([g.lonlat_to_px(p["lon"], p["lat"], 0.0) for p in e["geometry"]], TOL_PX)
        lines.append({"k": e["tags"]["highway"], "half_width_px": round(hw / g.P["tile"]["metresPerPx"], 1),
                      "pts": [[round(x, 1), round(y, 1)] for x, y in pts]})
        if e["tags"].get("bridge", "no") != "no":
            # bridges.json (#165): the water composite keeps the drawing over OSM bridges.
            # Decks are projected at BRIDGE_DECK_M above the water (Google's mesh has them there).
            bp = [g.lonlat_to_px(p["lon"], p["lat"], BRIDGE_DECK_M) for p in e["geometry"]]
            bridges.append({"k": e["tags"]["highway"], "name": e["tags"].get("name", ""),
                            "half_width_px": round(hw / g.P["tile"]["metresPerPx"], 1),
                            "pts": [[round(x, 1), round(y, 1)] for x, y in simplify_open(bp, TOL_PX)]})
    lines.sort(key=lambda ln: (ln["pts"][0][0], ln["pts"][0][1]))
    out = {
        "source": "OpenStreetMap highway ways, tools/grid/query4.overpassql; (c) OpenStreetMap contributors, ODbL 1.0",
        "osm_timestamp": data.get("osm3s", {}).get("timestamp_osm_base"),
        "half_width_m": HALF_M,
        "lines_px": lines,
    }
    with open(os.path.join(HERE, "roads.json"), "w", encoding="utf-8") as fh:
        json.dump(out, fh, separators=(",", ":"))
        fh.write("\n")
    print(f"roads.json: {len(lines)} ways")
    bridges.sort(key=lambda ln: (ln["pts"][0][0], ln["pts"][0][1]))
    with open(os.path.join(HERE, "bridges.json"), "w", encoding="utf-8") as fh:
        json.dump({"source": "OpenStreetMap highway ways with bridge=*, tools/grid/query4.overpassql; (c) OpenStreetMap contributors, ODbL 1.0",
                   "osm_timestamp": data.get("osm3s", {}).get("timestamp_osm_base"),
                   "deck_m": BRIDGE_DECK_M, "lines_px": bridges}, fh, ensure_ascii=False, separators=(",", ":"))
        fh.write("\n")
    print(f"bridges.json: {len(bridges)} bridges")


if __name__ == "__main__":
    main()
