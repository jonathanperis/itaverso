#!/usr/bin/env python3
"""Sample how fresh the NASA GIBS GOES-East tiles over Itanhaém are.

Every --interval seconds, sends a HEAD request for the "default" (latest) tile
of each layer and records the `layer-time-actual` header GIBS returns.
lag = request time - image time. Stdlib only; stops after --hours.

Usage:
  nohup python3 tools/live-survey/clouds/freshness.py --out recordings/gibs.jsonl &
"""
import argparse, json, time, urllib.request
from datetime import datetime, timezone

UA = "itaverso-research (github.com/jonathanperis)"
BASE = "https://gibs.earthdata.nasa.gov/wmts/epsg3857/best"
# Web-Mercator tile containing Itanhaém (-24.18, -46.79) at each layer's max zoom.
LAYERS = {
    "GOES-East_ABI_GeoColor": ("GoogleMapsCompatible_Level7", 7, 72, 47),
    "GOES-East_ABI_Band2_Red_Visible_1km": ("GoogleMapsCompatible_Level7", 7, 72, 47),
    "GOES-East_ABI_Band13_Clean_Infrared": ("GoogleMapsCompatible_Level6", 6, 36, 23),
    "GOES-East_ABI_Air_Mass": ("GoogleMapsCompatible_Level6", 6, 36, 23),
}


def tile_url(layer, time_="default"):
    tms, z, y, x = LAYERS[layer]
    return f"{BASE}/{layer}/default/{time_}/{tms}/{z}/{y}/{x}.png"


def head(layer):
    req = urllib.request.Request(tile_url(layer), method="HEAD", headers={"User-Agent": UA})
    with urllib.request.urlopen(req, timeout=30) as r:
        return r.headers.get("layer-time-actual"), r.headers.get("content-length")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--interval", type=float, default=300)
    ap.add_argument("--hours", type=float, default=24)
    a = ap.parse_args()
    end = time.time() + a.hours * 3600
    while time.time() < end:
        t0 = time.time()
        for layer in LAYERS:
            rec = {"t": round(time.time(), 1), "layer": layer}
            try:
                it, size = head(layer)
                rec["image_time"] = it
                rec["bytes"] = int(size) if size else None
                if it:
                    img = datetime.strptime(it, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=timezone.utc)
                    rec["lag_min"] = round((rec["t"] - img.timestamp()) / 60, 1)
            except Exception as e:
                rec["err"] = repr(e)[:200]
            with open(a.out, "a") as f:
                f.write(json.dumps(rec) + "\n")
            time.sleep(1)
        time.sleep(max(1, a.interval - (time.time() - t0)))


if __name__ == "__main__":
    main()
