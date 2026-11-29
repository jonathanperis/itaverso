#!/usr/bin/env python3
"""One-off NASA GIBS probe over the Itanhaém map box.

1. Lists the available times of each GOES-East layer for the last 24 h (WMTS
   DescribeDomains) and reports gaps between consecutive images.
2. Fetches the latest WMTS tile (EPSG:3857) of each layer and a native-resolution
   WMS crop (EPSG:4326) of the map box, saving them to --outdir, and reports the
   image time, size and request duration.
Stdlib only.

Usage: python3 tools/live-survey/clouds/probe.py --outdir recordings/gibs-tiles
"""
import argparse, os, re, time, urllib.request
from datetime import datetime, timedelta, timezone

UA = "itaverso-research (github.com/jonathanperis)"
G = "https://gibs.earthdata.nasa.gov"
BOX = (-24.35, -47.10, -23.95, -46.55)  # lat_min, lon_min, lat_max, lon_max
LAYERS = {  # layer: (3857 tile matrix set, z, row, col, native km)
    "GOES-East_ABI_GeoColor": ("GoogleMapsCompatible_Level7", 7, 72, 47, 1),
    "GOES-East_ABI_Band2_Red_Visible_1km": ("GoogleMapsCompatible_Level7", 7, 72, 47, 1),
    "GOES-East_ABI_Band13_Clean_Infrared": ("GoogleMapsCompatible_Level6", 6, 36, 23, 2),
    "GOES-East_ABI_Air_Mass": ("GoogleMapsCompatible_Level6", 6, 36, 23, 2),
}


def get(url):
    req = urllib.request.Request(url, headers={"User-Agent": UA})
    t0 = time.time()
    with urllib.request.urlopen(req, timeout=60) as r:
        return r.read(), dict(r.headers), time.time() - t0


def expand(domain):
    """'a/b/PT10M,c/d/PT10M' -> list of datetimes."""
    out = []
    for part in domain.split(","):
        bits = part.split("/")
        p = lambda s: datetime.fromisoformat(s.replace("Z", "+00:00")) if "T" in s else datetime.fromisoformat(s).replace(tzinfo=timezone.utc)
        if len(bits) == 3:
            a, b, step = p(bits[0]), p(bits[1]), int(re.match(r"PT(\d+)M", bits[2]).group(1))
            while a <= b:
                out.append(a); a += timedelta(minutes=step)
        else:
            out.append(p(bits[0]))
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--outdir", default="recordings/gibs-tiles")
    a = ap.parse_args()
    os.makedirs(a.outdir, exist_ok=True)
    now = datetime.now(timezone.utc)
    start = (now - timedelta(hours=24)).strftime("%Y-%m-%dT%H:%M:%SZ")
    end = now.strftime("%Y-%m-%dT%H:%M:%SZ")
    print(f"probe at {end}\n")
    print("| Layer | Images in last 24 h (expected 144) | Largest gap (min) | Latest image | Lag now (min) | WMTS tile bytes | Tile fetch (s) | WMS crop px | Crop bytes |")
    print("|---|---|---|---|---|---|---|---|---|")
    for layer, (tms, z, row, col, km) in LAYERS.items():
        body, _, _ = get(f"{G}/wmts/epsg3857/best/wmts.cgi?SERVICE=WMTS&REQUEST=DescribeDomains&VERSION=1.0.0"
                         f"&LAYER={layer}&TILEMATRIXSET={tms}&TIME={start}/{end}")
        dom = re.search(r"<Domain>(.*?)</Domain>", body.decode())
        times = [t for t in expand(dom.group(1)) if t >= now - timedelta(hours=24)] if dom else []
        gaps = [(b - a).total_seconds() / 60 for a, b in zip(times, times[1:])]
        tile, hdr, dt = get(f"{G}/wmts/epsg3857/best/{layer}/default/default/{tms}/{z}/{row}/{col}.png")
        it = hdr.get("layer-time-actual") or hdr.get("Layer-Time-Actual")
        lag = (time.time() - datetime.strptime(it, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=timezone.utc).timestamp()) / 60 if it else None
        open(os.path.join(a.outdir, f"{layer}_z{z}_{it}.png".replace(":", "")), "wb").write(tile)
        # native-resolution crop of the map box (deg per px ~ km/111)
        w = round((BOX[3] - BOX[1]) * 111 * 0.913 / km)  # cos(24°) ~ 0.913
        h = round((BOX[2] - BOX[0]) * 111 / km)
        crop, _, _ = get(f"{G}/wms/epsg4326/best/wms.cgi?SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS={layer}"
                         f"&CRS=EPSG:4326&BBOX={BOX[0]},{BOX[1]},{BOX[2]},{BOX[3]}&WIDTH={w}&HEIGHT={h}&FORMAT=image/png")  # TIME omitted: see doc (exact latest time can be empty in WMS)
        open(os.path.join(a.outdir, f"{layer}_crop_{it}.png".replace(":", "")), "wb").write(crop)
        num = lambda v: f"{v:.0f}" if v is not None else "–"  # no gaps / no layer-time-actual header
        print(f"| {layer} | {len(times)} | {num(max(gaps) if gaps else None)} | {it or '–'} | {num(lag)} | {len(tile)} | {dt:.2f} | {w}×{h} | {len(crop)} |")
        time.sleep(1)


if __name__ == "__main__":
    main()
