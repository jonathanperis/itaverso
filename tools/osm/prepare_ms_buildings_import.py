#!/usr/bin/env python3
"""Download, conflate, QA, and batch Microsoft ML Building Footprints for OSM import (#99).

Fetches the free ODbL 1.0 Microsoft Global ML Building Footprints dataset link for quadkey(s)
overlapping `docs/grid/coverage.geojson`, clips footprints to the Itanhaém urban strip, fetches live
OSM `building=*` ways/relations inside the same bounding box, removes overlapping/degenerate/road-
crossing candidates, picks a deterministic 50-building stratified QA sample, and exports
`upload="never"` JOSM review batches (`<= 500` buildings each).

Usage:
  python3 -I tools/osm/prepare_ms_buildings_import.py --out /tmp/ms-import-out
"""

from __future__ import annotations

import argparse
import csv
import gzip
import json
import math
import pathlib
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ET

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
DEFAULT_COVERAGE = ROOT / "docs" / "grid" / "coverage.geojson"
DEFAULT_CACHE = HERE / "cache"

DATASET_LINKS_CSV = "https://minedbuildings.z5.web.core.windows.net/global-buildings/dataset-links.csv"
OVERPASS_MIRRORS = (
    "https://overpass-api.de/api/interpreter",
    "https://lz4.overpass-api.de/api/interpreter",
    "https://overpass.private.coffee/api/interpreter",
    "https://overpass.kumi.systems/api/interpreter",
)
UA = {"User-Agent": "itaverso-research/1.0 (https://github.com/jonathanperis/itaverso)"}

LAT0_DEG = -24.1832
M_PER_DEG_LAT = 111_132.92
M_PER_DEG_LON = 111_412.84 * math.cos(math.radians(LAT0_DEG))
GRID_STEP_DEG = 0.0005  # ~55 m spatial hash bucket
MIN_AREA_M2 = 8.0
MAX_AREA_M2 = 25_000.0
BATCH_LIMIT = 500
QA_SAMPLE_TARGET = 50


def lonlat_to_m(lon: float, lat: float) -> tuple[float, float]:
    return (lon * M_PER_DEG_LON, lat * M_PER_DEG_LAT)


def ring_area_m2(ring: list[list[float]] | list[tuple[float, float]]) -> float:
    if len(ring) < 3:
        return 0.0
    pts = [lonlat_to_m(float(p[0]), float(p[1])) for p in ring]
    s = 0.0
    for i in range(len(pts)):
        x1, y1 = pts[i]
        x2, y2 = pts[(i + 1) % len(pts)]
        s += x1 * y2 - x2 * y1
    return abs(s) * 0.5


def point_in_ring(lon: float, lat: float, ring: list[list[float]] | list[tuple[float, float]]) -> bool:
    inside = False
    n = len(ring)
    for i in range(n):
        x1, y1 = ring[i][0], ring[i][1]
        x2, y2 = ring[(i + 1) % n][0], ring[(i + 1) % n][1]
        if ((y1 > lat) != (y2 > lat)) and (lon < (x2 - x1) * (lat - y1) / ((y2 - y1) or 1e-18) + x1):
            inside = not inside
    return inside


def _bbox_of_ring(ring: list[list[float]] | list[tuple[float, float]]) -> tuple[float, float, float, float]:
    xs = [float(p[0]) for p in ring]
    ys = [float(p[1]) for p in ring]
    return min(xs), min(ys), max(xs), max(ys)


def _orient(ax: float, ay: float, bx: float, by: float, cx: float, cy: float) -> float:
    return (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)


def segments_intersect(
    a1: tuple[float, float],
    a2: tuple[float, float],
    b1: tuple[float, float],
    b2: tuple[float, float],
) -> bool:
    if (
        max(a1[0], a2[0]) < min(b1[0], b2[0])
        or min(a1[0], a2[0]) > max(b1[0], b2[0])
        or max(a1[1], a2[1]) < min(b1[1], b2[1])
        or min(a1[1], a2[1]) > max(b1[1], b2[1])
    ):
        return False
    o1 = _orient(a1[0], a1[1], a2[0], a2[1], b1[0], b1[1])
    o2 = _orient(a1[0], a1[1], a2[0], a2[1], b2[0], b2[1])
    o3 = _orient(b1[0], b1[1], b2[0], b2[1], a1[0], a1[1])
    o4 = _orient(b1[0], b1[1], b2[0], b2[1], a2[0], a2[1])
    return (o1 * o2 <= 0.0) and (o3 * o4 <= 0.0)


def polygons_overlap(
    ring_a: list[tuple[float, float]],
    bbox_a: tuple[float, float, float, float],
    ring_b: list[tuple[float, float]],
    bbox_b: tuple[float, float, float, float],
) -> bool:
    if bbox_a[2] < bbox_b[0] or bbox_a[0] > bbox_b[2] or bbox_a[3] < bbox_b[1] or bbox_a[1] > bbox_b[3]:
        return False
    for pt in ring_a:
        if point_in_ring(pt[0], pt[1], ring_b):
            return True
    for pt in ring_b:
        if point_in_ring(pt[0], pt[1], ring_a):
            return True
    na, nb = len(ring_a), len(ring_b)
    for i in range(na):
        a1, a2 = ring_a[i], ring_a[(i + 1) % na]
        for j in range(nb):
            if segments_intersect(a1, a2, ring_b[j], ring_b[(j + 1) % nb]):
                return True
    return False


def segment_intersects_ring(
    p1: tuple[float, float],
    p2: tuple[float, float],
    ring: list[tuple[float, float]],
) -> bool:
    if point_in_ring(p1[0], p1[1], ring) or point_in_ring(p2[0], p2[1], ring):
        return True
    n = len(ring)
    for i in range(n):
        if segments_intersect(p1, p2, ring[i], ring[(i + 1) % n]):
            return True
    return False


def quadkeys_for_bbox(south: float, west: float, north: float, east: float, zoom: int = 9) -> list[str]:
    def latlon_to_tile(lat: float, lon: float) -> tuple[int, int]:
        n_t = 1 << zoom
        tx = int((lon + 180.0) / 360.0 * n_t)
        lat_r = math.radians(lat)
        ty = int((1.0 - math.asinh(math.tan(lat_r)) / math.pi) / 2.0 * n_t)
        return max(0, min(n_t - 1, tx)), max(0, min(n_t - 1, ty))

    def tile_to_qk(tx: int, ty: int) -> str:
        out = []
        for i in range(zoom, 0, -1):
            d = 0
            mask = 1 << (i - 1)
            if tx & mask:
                d += 1
            if ty & mask:
                d += 2
            out.append(str(d))
        return "".join(out)

    x0, y0 = latlon_to_tile(north, west)
    x1, y1 = latlon_to_tile(south, east)
    return sorted({tile_to_qk(x, y) for x in range(x0, x1 + 1) for y in range(y0, y1 + 1)})


def load_coverage_regions(coverage_path: pathlib.Path = DEFAULT_COVERAGE) -> tuple[list[dict], tuple[float, float, float, float]]:
    cov = json.loads(coverage_path.read_text(encoding="utf-8"))
    regions: list[dict] = []
    min_lon = min_lat = float("inf")
    max_lon = max_lat = float("-inf")
    for feat in cov["features"]:
        props = feat.get("properties") or {}
        geom = feat["geometry"]
        polys = geom["coordinates"] if geom["type"] == "MultiPolygon" else [geom["coordinates"]]
        reg_polys = []
        for poly in polys:
            outer = [(float(p[0]), float(p[1])) for p in poly[0]]
            holes = [[(float(p[0]), float(p[1])) for p in h] for h in poly[1:]]
            bb = _bbox_of_ring(outer)
            min_lon = min(min_lon, bb[0])
            min_lat = min(min_lat, bb[1])
            max_lon = max(max_lon, bb[2])
            max_lat = max(max_lat, bb[3])
            reg_polys.append({"outer": outer, "holes": holes, "bbox": bb})
        regions.append({"name": props.get("name", "coverage"), "polys": reg_polys})
    return regions, (min_lat, min_lon, max_lat, max_lon)


def region_for_point(lon: float, lat: float, regions: list[dict]) -> str | None:
    for reg in regions:
        for p in reg["polys"]:
            bb = p["bbox"]
            if bb[0] <= lon <= bb[2] and bb[1] <= lat <= bb[3]:
                if point_in_ring(lon, lat, p["outer"]) and not any(
                    point_in_ring(lon, lat, h) for h in p["holes"]
                ):
                    return reg["name"]
    return None


def _fetch_bytes(url: str, *, post_data: bytes | None = None, timeout: int = 60) -> bytes:
    req = urllib.request.Request(url, data=post_data, headers=UA)
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return r.read()


def _download_cached(url: str, dest: pathlib.Path, *, post_data: bytes | None = None, timeout: int = 60) -> pathlib.Path:
    if dest.exists() and dest.stat().st_size > 0:
        return dest
    dest.parent.mkdir(parents=True, exist_ok=True)
    data = _fetch_bytes(url, post_data=post_data, timeout=timeout)
    tmp = dest.with_suffix(dest.suffix + ".tmp")
    tmp.write_bytes(data)
    tmp.replace(dest)
    return dest


def fetch_ms_quadkeys(quadkeys: list[str], cache_dir: pathlib.Path, *, offline: bool = False) -> list[pathlib.Path]:
    links_path = cache_dir / "dataset-links.csv"
    if not links_path.exists():
        if offline:
            raise FileNotFoundError(f"Missing cached {links_path} in --offline mode")
        _download_cached(DATASET_LINKS_CSV, links_path, timeout=60)

    urls: dict[str, str] = {}
    with links_path.open("r", encoding="utf-8") as fh:
        for row in csv.DictReader(fh):
            qk = row.get("QuadKey", "")
            if qk in quadkeys and "Brazil" in (row.get("Location") or ""):
                urls[qk] = row["Url"]

    paths: list[pathlib.Path] = []
    for qk in quadkeys:
        out_gz = cache_dir / f"ms_{qk}.geojsonl.gz"
        if not out_gz.exists():
            if offline or qk not in urls:
                raise RuntimeError(f"Missing MS footprints download URL or cache for quadkey {qk}")
            url = urls[qk]
            parsed = urllib.parse.urlsplit(url)
            if parsed.scheme != "https" or not parsed.netloc:
                raise ValueError(f"Refusing non-HTTPS download URL for quadkey {qk}: {url!r}")
            _download_cached(url, out_gz, timeout=180)
        paths.append(out_gz)
    return paths


def stitch_outer_ways(
    segments: list[list[tuple[float, float]]],
) -> list[list[tuple[float, float]]]:
    """Assemble closed outer polygon rings from relation member way geometries via endpoint index."""
    rings: list[list[tuple[float, float]]] = []
    open_segs: list[list[tuple[float, float]]] = []
    for raw_seg in segments:
        if len(raw_seg) < 2:
            continue
        if raw_seg[0] == raw_seg[-1]:
            ring = raw_seg[:-1]
            if len(ring) >= 3:
                rings.append(ring)
        else:
            open_segs.append(list(raw_seg))

    active = [True] * len(open_segs)
    by_end: dict[tuple[float, float], list[int]] = {}
    for idx, seg in enumerate(open_segs):
        by_end.setdefault(seg[0], []).append(idx)
        if seg[-1] != seg[0]:
            by_end.setdefault(seg[-1], []).append(idx)

    def _take(pt: tuple[float, float]) -> int | None:
        cand = by_end.get(pt)
        if not cand:
            return None
        for idx in cand:
            if active[idx]:
                active[idx] = False
                return idx
        cand.clear()
        return None

    for seed in range(len(open_segs)):
        if not active[seed]:
            continue
        active[seed] = False
        chain = list(open_segs[seed])
        while chain[0] != chain[-1]:
            m = _take(chain[-1])
            if m is not None:
                seg = open_segs[m]
                chain.extend(seg[1:] if chain[-1] == seg[0] else reversed(seg[:-1]))
                continue
            m = _take(chain[0])
            if m is not None:
                seg = open_segs[m]
                chain = (seg[:-1] + chain) if chain[0] == seg[-1] else (list(reversed(seg[1:])) + chain)
                continue
            break
        ring = chain[:-1] if chain[0] == chain[-1] else chain
        if len(ring) >= 3:
            rings.append(ring)
    return rings


def parse_osm_building_rings(raw: dict) -> list[list[tuple[float, float]]]:
    """Extract outer building polygon rings from Overpass `way` and `relation` JSON elements."""
    rings: list[list[tuple[float, float]]] = []
    for el in raw.get("elements", []):
        if el.get("type") == "way" and el.get("geometry"):
            ring = [(float(pt["lon"]), float(pt["lat"])) for pt in el["geometry"]]
            if len(ring) >= 2 and ring[0] == ring[-1]:
                ring = ring[:-1]
            if len(ring) >= 3:
                rings.append(ring)
        elif el.get("type") == "relation":
            outer_segs = [
                [(float(pt["lon"]), float(pt["lat"])) for pt in m["geometry"]]
                for m in el.get("members", [])
                if m.get("role") == "outer" and m.get("geometry")
            ]
            rings.extend(stitch_outer_ways(outer_segs))
    return rings


def _fetch_overpass_cached(
    cache_file: pathlib.Path,
    query: str,
    *,
    offline: bool = False,
) -> dict | None:
    if cache_file.exists():
        try:
            cand = json.loads(cache_file.read_text(encoding="utf-8"))
            if isinstance(cand, dict) and "elements" in cand:
                return cand
        except json.JSONDecodeError:
            cache_file.unlink(missing_ok=True)
    if offline:
        return None
    payload = ("data=" + urllib.parse.quote(query)).encode("utf-8")
    last_err = None
    for ep in OVERPASS_MIRRORS:
        try:
            body = _fetch_bytes(ep, post_data=payload, timeout=90)
            cand = json.loads(body.decode("utf-8"))
            if not isinstance(cand, dict) or "elements" not in cand:
                raise ValueError(f"Unexpected Overpass payload from {ep}")
            cache_file.parent.mkdir(parents=True, exist_ok=True)
            tmp = cache_file.with_suffix(".json.tmp")
            tmp.write_bytes(body)
            tmp.replace(cache_file)
            return cand
        except Exception as exc:  # noqa: BLE001
            last_err = f"{ep}: {exc}"
    raise RuntimeError(f"All Overpass mirrors failed: {last_err}")


def fetch_osm_buildings(
    bbox: tuple[float, float, float, float],
    cache_dir: pathlib.Path,
    *,
    offline: bool = False,
) -> list[list[tuple[float, float]]]:
    s, w, n, e = bbox
    cache_file = cache_dir / "overpass_buildings.json"
    query = f'[out:json][timeout:60];(way["building"]({s:.6f},{w:.6f},{n:.6f},{e:.6f});relation["building"]({s:.6f},{w:.6f},{n:.6f},{e:.6f}););out geom;'
    raw = _fetch_overpass_cached(cache_file, query, offline=offline)
    if raw is None:
        raise FileNotFoundError(f"Missing valid cached {cache_file} in --offline mode")
    return parse_osm_building_rings(raw)


def parse_osm_road_segments(raw: dict) -> list[tuple[tuple[float, float], tuple[float, float]]]:
    """Extract adjacent lon/lat road segments from Overpass `way["highway"]` JSON elements."""
    segs: list[tuple[tuple[float, float], tuple[float, float]]] = []
    for el in raw.get("elements", []):
        if el.get("type") != "way" or not el.get("geometry"):
            continue
        pts = [(float(pt["lon"]), float(pt["lat"])) for pt in el["geometry"]]
        for i in range(len(pts) - 1):
            segs.append((pts[i], pts[i + 1]))
    return segs


def fetch_osm_road_segments(
    bbox: tuple[float, float, float, float],
    cache_dir: pathlib.Path,
    *,
    offline: bool = False,
) -> list[tuple[tuple[float, float], tuple[float, float]]]:
    s, w, n, e = bbox
    cache_file = cache_dir / "overpass_roads.json"
    query = (
        f'[out:json][timeout:60];'
        f'way["highway"~"^(motorway|trunk|primary|secondary|tertiary|residential|unclassified|living_street|service)$"]'
        f'({s:.6f},{w:.6f},{n:.6f},{e:.6f});out geom;'
    )
    raw = _fetch_overpass_cached(cache_file, query, offline=offline)
    if raw is None:
        return []
    return parse_osm_road_segments(raw)


MAX_BUCKET_SPAN = 256
MAX_BUCKETS_PER_BBOX = 4_096


def _buckets_for_bbox(bb: tuple[float, float, float, float]) -> list[tuple[int, int]]:
    if not all(math.isfinite(v) for v in bb):
        return []
    x0 = math.floor(bb[0] / GRID_STEP_DEG)
    y0 = math.floor(bb[1] / GRID_STEP_DEG)
    x1 = math.floor(bb[2] / GRID_STEP_DEG)
    y1 = math.floor(bb[3] / GRID_STEP_DEG)
    if x1 < x0 or y1 < y0:
        return []
    if (x1 - x0 + 1) > MAX_BUCKET_SPAN or (y1 - y0 + 1) > MAX_BUCKET_SPAN:
        x1 = min(x1, x0 + MAX_BUCKET_SPAN - 1)
        y1 = min(y1, y0 + MAX_BUCKET_SPAN - 1)
    if (x1 - x0 + 1) * (y1 - y0 + 1) > MAX_BUCKETS_PER_BBOX:
        return []
    return [(x, y) for x in range(x0, x1 + 1) for y in range(y0, y1 + 1)]


def _normalize_ring(coords: list[list[float]] | list[tuple[float, float]]) -> list[tuple[float, float]]:
    pts = [(round(float(p[0]), 7), round(float(p[1]), 7)) for p in coords]
    if len(pts) >= 2 and pts[0] == pts[-1]:
        pts = pts[:-1]
    return pts


def run_conflation(
    ms_features: list[dict],
    osm_rings: list[list[tuple[float, float]]],
    regions: list[dict],
    bbox: tuple[float, float, float, float],
    road_segs: list[tuple[tuple[float, float], tuple[float, float]]] | None = None,
) -> dict:
    """Filter MS footprints to `regions`, exclude OSM overlaps/degenerate/road crossings, build QA sample."""
    osm_index: dict[tuple[int, int], list[int]] = {}
    osm_polys: list[tuple[list[tuple[float, float]], tuple[float, float, float, float]]] = []
    osm_in_cov = 0
    for ring in osm_rings:
        norm = _normalize_ring(ring)
        if len(norm) < 3:
            continue
        bb = _bbox_of_ring(norm)
        cx = (bb[0] + bb[2]) * 0.5
        cy = (bb[1] + bb[3]) * 0.5
        if region_for_point(cx, cy, regions):
            osm_in_cov += 1
        idx = len(osm_polys)
        osm_polys.append((norm, bb))
        for b in _buckets_for_bbox(bb):
            osm_index.setdefault(b, []).append(idx)

    road_index: dict[tuple[int, int], list[int]] = {}
    road_segs = road_segs or []
    for ri, (p1, p2) in enumerate(road_segs):
        bb = (min(p1[0], p2[0]), min(p1[1], p2[1]), max(p1[0], p2[0]), max(p1[1], p2[1]))
        for b in _buckets_for_bbox(bb):
            road_index.setdefault(b, []).append(ri)

    ms_in_bbox = 0
    ms_in_cov = 0
    excluded_overlap_osm = 0
    excluded_small = 0
    excluded_large = 0
    excluded_road_overlap = 0
    candidates: list[dict] = []
    by_region: dict[str, dict[str, int]] = {r["name"]: {"ms_in_coverage": 0, "candidates": 0, "overlap_osm": 0} for r in regions}

    s, w, n, e = bbox
    for feat in ms_features:
        geom = feat.get("geometry") or {}
        if geom.get("type") != "Polygon":
            continue
        ring_raw = (geom.get("coordinates") or [[]])[0]
        ring = _normalize_ring(ring_raw)
        if len(ring) < 3:
            continue
        bb = _bbox_of_ring(ring)
        if bb[2] < w or bb[0] > e or bb[3] < s or bb[1] > n:
            continue
        ms_in_bbox += 1
        cx = (bb[0] + bb[2]) * 0.5
        cy = (bb[1] + bb[3]) * 0.5
        reg_name = region_for_point(cx, cy, regions)
        if reg_name is None:
            continue
        ms_in_cov += 1
        by_region[reg_name]["ms_in_coverage"] += 1

        area = ring_area_m2(ring)
        if area < MIN_AREA_M2:
            excluded_small += 1
            continue
        if area > MAX_AREA_M2:
            excluded_large += 1
            continue

        seen_osm: set[int] = set()
        overlaps_osm = False
        for b in _buckets_for_bbox(bb):
            for oi in osm_index.get(b, ()):
                if oi in seen_osm:
                    continue
                seen_osm.add(oi)
                oring, obb = osm_polys[oi]
                if polygons_overlap(ring, bb, oring, obb):
                    overlaps_osm = True
                    break
            if overlaps_osm:
                break
        if overlaps_osm:
            excluded_overlap_osm += 1
            by_region[reg_name]["overlap_osm"] += 1
            continue

        seen_roads: set[int] = set()
        hits_road = False
        for b in _buckets_for_bbox(bb):
            for ri in road_index.get(b, ()):
                if ri in seen_roads:
                    continue
                seen_roads.add(ri)
                p1, p2 = road_segs[ri]
                if segment_intersects_ring(p1, p2, ring):
                    hits_road = True
                    break
            if hits_road:
                break
        if hits_road:
            excluded_road_overlap += 1
            continue

        by_region[reg_name]["candidates"] += 1
        candidates.append(
            {
                "ring": ring,
                "centroid": [round(cy, 6), round(cx, 6)],
                "area_m2": round(area, 1),
                "region": reg_name,
            }
        )

    # Sort deterministically west-to-east, south-to-north
    candidates.sort(key=lambda c: (c["centroid"][1], c["centroid"][0]))
    areas = sorted(c["area_m2"] for c in candidates)

    def pct_area(q: float) -> float:
        return areas[min(len(areas) - 1, round((len(areas) - 1) * q))] if areas else 0.0

    qa_sample: list[dict] = []
    if candidates:
        if len(candidates) <= QA_SAMPLE_TARGET:
            qa_sample = [
                {
                    "idx": i + 1,
                    "lat": c["centroid"][0],
                    "lon": c["centroid"][1],
                    "area_m2": c["area_m2"],
                    "region": c["region"],
                    "osm_url": f"https://www.openstreetmap.org/#map=19/{c['centroid'][0]}/{c['centroid'][1]}",
                }
                for i, c in enumerate(candidates)
            ]
        else:
            by_reg_list: dict[str, list[dict]] = {}
            for c in candidates:
                by_reg_list.setdefault(c["region"], []).append(c)
            picked: list[dict] = []
            for r in regions:
                lst = by_reg_list.get(r["name"], [])
                if not lst:
                    continue
                want = max(1, round(QA_SAMPLE_TARGET * len(lst) / len(candidates)))
                step = max(1, len(lst) // want)
                picked.extend(lst[::step][:want])
            picked = picked[:QA_SAMPLE_TARGET]
            if len(picked) < QA_SAMPLE_TARGET:
                picked_ids = {id(x) for x in picked}
                for c in candidates:
                    if id(c) not in picked_ids:
                        picked.append(c)
                        if len(picked) == QA_SAMPLE_TARGET:
                            break
            qa_sample = [
                {
                    "idx": i + 1,
                    "lat": c["centroid"][0],
                    "lon": c["centroid"][1],
                    "area_m2": c["area_m2"],
                    "region": c["region"],
                    "osm_url": f"https://www.openstreetmap.org/#map=19/{c['centroid'][0]}/{c['centroid'][1]}",
                }
                for i, c in enumerate(picked)
            ]

    return {
        "metrics": {
            "ms_total_scanned": len(ms_features),
            "ms_in_coverage_bbox": ms_in_bbox,
            "ms_in_coverage": ms_in_cov,
            "osm_buildings_in_bbox": len(osm_polys),
            "osm_buildings_in_coverage": osm_in_cov,
            "excluded_overlap_osm": excluded_overlap_osm,
            "excluded_small_under_8m2": excluded_small,
            "excluded_large_over_25000m2": excluded_large,
            "excluded_road_overlap": excluded_road_overlap,
            "import_candidates": len(candidates),
            "batch_count_max500": math.ceil(len(candidates) / BATCH_LIMIT) if candidates else 0,
            "area_p10_m2": round(pct_area(0.10), 1),
            "area_p50_m2": round(pct_area(0.50), 1),
            "area_p90_m2": round(pct_area(0.90), 1),
            "area_max_m2": round(areas[-1], 1) if areas else 0.0,
            "by_region": by_region,
        },
        "qa_sample": qa_sample,
        "candidates": candidates,
    }


def write_osm_batches(
    candidates: list[dict],
    out_dir: pathlib.Path,
    *,
    batch_limit: int = BATCH_LIMIT,
) -> list[pathlib.Path]:
    """Write `<= batch_limit` buildings per `.osm` XML batch with `upload="never"` safety guard."""
    batches_dir = out_dir / "batches"
    batches_dir.mkdir(parents=True, exist_ok=True)
    written: list[pathlib.Path] = []
    for start in range(0, len(candidates), batch_limit):
        chunk = candidates[start : start + batch_limit]
        root = ET.Element(
            "osm",
            version="0.6",
            generator="itaverso-prepare-ms-buildings",
            upload="never",
        )
        node_ids: dict[tuple[float, float], int] = {}
        next_id = -1
        batch_ways: list[list[int]] = []
        for cand in chunk:
            w_nodes: list[int] = []
            for lon, lat in cand["ring"]:
                key = (lon, lat)
                nid = node_ids.get(key)
                if nid is None:
                    nid = next_id
                    next_id -= 1
                    node_ids[key] = nid
                    ET.SubElement(root, "node", id=str(nid), action="modify", visible="true", lat=str(lat), lon=str(lon))
                w_nodes.append(nid)
            w_nodes.append(w_nodes[0])
            batch_ways.append(w_nodes)
        for w_nodes in batch_ways:
            wid = next_id
            next_id -= 1
            way_el = ET.SubElement(root, "way", id=str(wid), action="modify", visible="true")
            for nid in w_nodes:
                ET.SubElement(way_el, "nd", ref=str(nid))
            ET.SubElement(way_el, "tag", k="building", v="yes")

        ET.indent(root, space="  ")
        b_path = batches_dir / f"batch_{len(written) + 1:03d}.osm"
        b_path.write_bytes(b'<?xml version="1.0" encoding="UTF-8"?>\n' + ET.tostring(root, encoding="utf-8") + b"\n")
        written.append(b_path)
    return written


def iter_ms_features_from_gz(paths: list[pathlib.Path], bbox: tuple[float, float, float, float]) -> tuple[int, list[dict]]:
    s, w, n, e = bbox
    scanned = 0
    in_bbox: list[dict] = []
    for gz in paths:
        with gzip.open(gz, "rt", encoding="utf-8") as fh:
            for line in fh:
                line = line.strip()
                if not line:
                    continue
                scanned += 1
                feat = json.loads(line)
                geom = feat.get("geometry") or {}
                if geom.get("type") != "Polygon":
                    continue
                ring = (geom.get("coordinates") or [[]])[0]
                if not ring:
                    continue
                lon0, lat0 = ring[0][0], ring[0][1]
                # Fast pre-filter (with ~0.01 deg margin before exact ring bbox test)
                if not ((w - 0.01) <= lon0 <= (e + 0.01) and (s - 0.01) <= lat0 <= (n + 0.01)):
                    continue
                in_bbox.append(feat)
    return scanned, in_bbox


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--coverage", default=str(DEFAULT_COVERAGE))
    ap.add_argument("--cache", default=str(DEFAULT_CACHE))
    ap.add_argument("--out", default="/tmp/ms-import-out")
    ap.add_argument("--offline", action="store_true")
    args = ap.parse_args()

    regions, bbox = load_coverage_regions(pathlib.Path(args.coverage))
    qks = quadkeys_for_bbox(*bbox)
    cache_dir = pathlib.Path(args.cache)
    gz_paths = fetch_ms_quadkeys(qks, cache_dir, offline=args.offline)
    osm_rings = fetch_osm_buildings(bbox, cache_dir, offline=args.offline)
    road_segs = fetch_osm_road_segments(bbox, cache_dir, offline=args.offline)
    scanned, ms_feats = iter_ms_features_from_gz(gz_paths, bbox)

    result = run_conflation(ms_feats, osm_rings, regions, bbox, road_segs=road_segs)
    result["metrics"]["ms_total_scanned"] = scanned
    result["metrics"]["quadkeys"] = qks

    out_dir = pathlib.Path(args.out)
    out_dir.mkdir(parents=True, exist_ok=True)
    batches = write_osm_batches(result["candidates"], out_dir)
    (out_dir / "summary.json").write_text(
        json.dumps({"metrics": result["metrics"], "qa_sample": result["qa_sample"]}, indent=2, ensure_ascii=False),
        encoding="utf-8",
    )
    print(json.dumps(result["metrics"], indent=2, ensure_ascii=False))
    print(f"Wrote {len(batches)} guarded (.osm upload='never') review batches -> {out_dir}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
