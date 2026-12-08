#!/usr/bin/env python3
"""Download and filter the ARTESP GTFS feed to lines serving Itanhaém (#66).

Queries the ARTESP public CKAN portal (CC BY) for the newest GTFS zip resource,
caches it under `./cache` (git-ignored), filters strictly to routes touching the
Itanhaém bounding box (verifying the expected intercity routes `905`, `910`,
`921`, `921VP1`, `955`), projects shapes and stops to canvas px, and writes the
compact `itaverso-buses 1` feed for `crates/server`.

Usage:
  python3 -I tools/buses/build_artesp_gtfs.py --out crates/server/data/buses_artesp.bin [--gtfs-zip path] [--offline]
"""

from __future__ import annotations

import argparse
from collections import Counter
import csv
import io
import json
import pathlib
import sys
import time
import urllib.request
import zipfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import gtfs_bin as gb  # noqa: E402
sys.path.insert(0, str(HERE.parent / "grid"))
import itaverso_grid as grid  # noqa: E402

CACHE = HERE / "cache"
CKAN_URL = "https://dadosabertos.artesp.sp.gov.br/api/3/action/package_show?id=gtfs"
UA = "itaverso-buses/1 (https://jonathanperis.dev/itaverso/; GTFS sync)"

# Bounding box around Itanhaém (lat_min, lat_max, lon_min, lon_max).
ITANHAEM_BOX = (-24.33, -24.05, -47.05, -46.62)
EXPECTED_LINES = {"905", "910", "921", "921VP1", "955"}


class FetchError(RuntimeError):
    """Raised when live CKAN/zip download fails and no cache exists."""


def _fetch_bytes(url: str, timeout: int = 120) -> bytes:
    last_exc: Exception | None = None
    for attempt in range(3):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": UA})
            with urllib.request.urlopen(req, timeout=timeout) as resp:
                return resp.read()
        except Exception as exc:  # noqa: BLE001
            last_exc = exc
            if attempt < 2:
                time.sleep(2 * (attempt + 1))
    raise FetchError(f"failed to fetch {url}: {last_exc}")


def latest_artesp_zip(
    *,
    cache_dir: pathlib.Path = CACHE,
    max_age_days: float = 28.0,
    offline: bool = False,
    refresh: bool = False,
) -> tuple[pathlib.Path, dict]:
    """Return path to cached ARTESP GTFS zip and metadata dict."""
    cache_dir.mkdir(parents=True, exist_ok=True)
    meta_path = cache_dir / "artesp_ckan.json"

    if not offline and (
        refresh
        or not meta_path.exists()
        or (time.time() - meta_path.stat().st_mtime) > max_age_days * 86400.0
    ):
        try:
            raw_meta = _fetch_bytes(CKAN_URL, timeout=30)
            meta_path.write_bytes(raw_meta)
        except FetchError:
            if not meta_path.exists():
                raise

    if not meta_path.exists():
        # Check if any previously downloaded artesp_gtfs_*.zip exists directly in cache
        zips = sorted(cache_dir.glob("artesp_gtfs_*.zip"), key=lambda p: p.stat().st_mtime, reverse=True)
        if offline and zips:
            return zips[0], {"feed_version": "cached"}
        raise FetchError("no cached ARTESP CKAN metadata available (run online first)")

    meta = json.loads(meta_path.read_text(encoding="utf-8"))["result"]
    zips = [r for r in meta.get("resources", []) if str(r.get("format", "")).lower() == "zip"]
    zips.sort(key=lambda r: r.get("created") or "", reverse=True)
    if not zips:
        raise FetchError("ARTESP CKAN metadata contains no zip resources")

    newest = zips[0]
    zip_path = cache_dir / f"artesp_gtfs_{newest['id']}.zip"
    if not offline and (refresh or not zip_path.exists()):
        try:
            zip_path.write_bytes(_fetch_bytes(newest["url"], timeout=180))
        except FetchError:
            if not zip_path.exists():
                raise
    if not zip_path.exists():
        raise FetchError(f"cached GTFS zip missing at {zip_path} under --offline")
    return zip_path, newest


def _read_csv_rows(z: zipfile.ZipFile, filename: str) -> list[dict[str, str]]:
    if filename not in z.namelist():
        return []
    with z.open(filename) as f:
        return list(csv.DictReader(io.TextIOWrapper(f, encoding="utf-8-sig")))


def _service_mask(cal_row: dict[str, str]) -> int:
    cols = ("monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday")
    mask = 0
    for i, c in enumerate(cols):
        if cal_row.get(c) == "1":
            mask |= 1 << i
    return mask


def _clean_route_name(long_name: str) -> str:
    return " ".join(long_name.split())


def build_from_zip(zip_path: pathlib.Path, *, gtfs_zip_out: pathlib.Path | None = None) -> tuple[dict, dict]:
    """Filter `zip_path` to routes serving Itanhaém and return `(binary_feed_dict, summary)`."""
    with zipfile.ZipFile(zip_path) as z:
        agencies = {a["agency_id"]: a for a in _read_csv_rows(z, "agency.txt")}
        calendars = {c["service_id"]: c for c in _read_csv_rows(z, "calendar.txt")}
        feed_info_rows = _read_csv_rows(z, "feed_info.txt")
        feed_version = feed_info_rows[0].get("feed_version", "unknown") if feed_info_rows else "unknown"

        stops_all = _read_csv_rows(z, "stops.txt")
        stops_by_id = {s["stop_id"]: s for s in stops_all}
        inside_stop_ids = {
            s["stop_id"]
            for s in stops_all
            if s.get("stop_lat")
            and s.get("stop_lon")
            and ITANHAEM_BOX[0] <= float(s["stop_lat"]) <= ITANHAEM_BOX[1]
            and ITANHAEM_BOX[2] <= float(s["stop_lon"]) <= ITANHAEM_BOX[3]
        }

        all_trips = _read_csv_rows(z, "trips.txt")
        trips_by_id = {t["trip_id"]: t for t in all_trips}

        hit_tids: set[str] = set()
        with z.open("stop_times.txt") as f:
            for row in csv.DictReader(io.TextIOWrapper(f, encoding="utf-8-sig")):
                if row["stop_id"] in inside_stop_ids:
                    hit_tids.add(row["trip_id"])

        routes_all = _read_csv_rows(z, "routes.txt")
        routes_by_id = {r["route_id"]: r for r in routes_all}
        hit_rids = {trips_by_id[tid]["route_id"] for tid in hit_tids}
        selected_routes = sorted(
            [routes_by_id[rid] for rid in hit_rids],
            key=lambda r: r.get("route_short_name", r["route_id"]),
        )
        found_short = {r.get("route_short_name", "") for r in selected_routes}
        missing = EXPECTED_LINES - found_short
        if missing:
            raise ValueError(f"ARTESP GTFS missing expected Itanhaém routes: {sorted(missing)}")

        selected_rids = {r["route_id"] for r in selected_routes}
        selected_trips = [t for t in all_trips if t["route_id"] in selected_rids]
        selected_tids = {t["trip_id"] for t in selected_trips}
        selected_sids = {t["shape_id"] for t in selected_trips if t.get("shape_id")}

        raw_shapes: dict[str, list[tuple[int, float, float]]] = {sid: [] for sid in selected_sids}
        with z.open("shapes.txt") as f:
            for row in csv.DictReader(io.TextIOWrapper(f, encoding="utf-8-sig")):
                sid = row["shape_id"]
                if sid in raw_shapes:
                    raw_shapes[sid].append(
                        (int(row["shape_pt_sequence"]), float(row["shape_pt_lat"]), float(row["shape_pt_lon"]))
                    )

        raw_stop_times: dict[str, list[tuple[int, str, str, str]]] = {tid: [] for tid in selected_tids}
        used_stop_ids: set[str] = set()
        with z.open("stop_times.txt") as f:
            for row in csv.DictReader(io.TextIOWrapper(f, encoding="utf-8-sig")):
                tid = row["trip_id"]
                if tid in raw_stop_times:
                    seq = int(row["stop_sequence"])
                    raw_stop_times[tid].append((seq, row["arrival_time"], row["departure_time"], row["stop_id"]))
                    used_stop_ids.add(row["stop_id"])

    # Project shapes into (x_px, y_px, cum_dist_m)
    shape_idx_by_id: dict[str, int] = {}
    shapes_bin: list[list[tuple[float, float, float]]] = []
    shapes_csv_rows: list[dict[str, str]] = []
    for sid in sorted(selected_sids):
        pts = sorted(raw_shapes[sid])
        if len(pts) < 2:
            raise ValueError(f"ARTESP shape {sid} has < 2 points")
        px_pts, _ = gb.latlon_polyline_to_px_m([(lat, lon) for _, lat, lon in pts])
        shape_idx_by_id[sid] = len(shapes_bin)
        shapes_bin.append(px_pts)
        for (_, lat, lon), (_, _, dist_m) in zip(pts, px_pts):
            shapes_csv_rows.append(
                {
                    "shape_id": sid,
                    "shape_pt_lat": f"{lat:.6f}",
                    "shape_pt_lon": f"{lon:.6f}",
                    "shape_pt_sequence": str(len(shapes_csv_rows) + 1),  # overwritten per shape if needed
                    "shape_dist_traveled": f"{dist_m:.1f}",
                }
            )

    # Fix per-shape sequence numbers cleanly for GTFS export
    if gtfs_zip_out is not None:
        shapes_csv_rows.clear()
        for sid in sorted(selected_sids):
            pts = sorted(raw_shapes[sid])
            px_pts = shapes_bin[shape_idx_by_id[sid]]
            for (seq, lat, lon), (_, _, dist_m) in zip(pts, px_pts):
                shapes_csv_rows.append(
                    {
                        "shape_id": sid,
                        "shape_pt_lat": f"{lat:.6f}",
                        "shape_pt_lon": f"{lon:.6f}",
                        "shape_pt_sequence": str(seq),
                        "shape_dist_traveled": f"{dist_m:.1f}",
                    }
                )

    # Project used stops
    stop_idx_by_id: dict[str, int] = {}
    stops_bin: list[dict] = []
    stops_csv_rows: list[dict[str, str]] = []
    for stop_id in sorted(used_stop_ids):
        s = stops_by_id[stop_id]
        lat, lon = float(s["stop_lat"]), float(s["stop_lon"])
        x, y = grid.lonlat_to_px(lon, lat)
        stop_idx_by_id[stop_id] = len(stops_bin)
        stops_bin.append(
            {
                "name": s["stop_name"].strip(),
                "x": x,
                "y": y,
                "osm_id": 0,
                "stop_kind": gb.STOP_GTFS,
            }
        )
        stops_csv_rows.append(s)

    # Deduplicate (shape_idx, stop_id_tuple) -> pattern_idx with monotonic arc distances along shape
    patterns_map: dict[tuple[int, tuple[str, ...]], int] = {}
    patterns_bin: list[dict] = []

    def get_pattern(shape_id: str, stop_seq_ids: tuple[str, ...]) -> int:
        sh_i = shape_idx_by_id[shape_id]
        key = (sh_i, stop_seq_ids)
        existing = patterns_map.get(key)
        if existing is not None:
            return existing
        shape_pts = shapes_bin[sh_i]
        pat_stops: list[tuple[int, float]] = []
        seg_cursor = 0
        prev_dist = 0.0
        for sid in stop_seq_ids:
            st_idx = stop_idx_by_id[sid]
            st_rec = stops_bin[st_idx]
            dist_m, seg_cursor, _ = gb.project_point_onto_shape_monotone(
                st_rec["x"], st_rec["y"], shape_pts, seg_cursor
            )
            if dist_m < prev_dist:
                dist_m = prev_dist
            prev_dist = dist_m
            pat_stops.append((st_idx, dist_m))
        p_idx = len(patterns_bin)
        patterns_bin.append({"shape_idx": sh_i, "stops": pat_stops})
        patterns_map[key] = p_idx
        return p_idx

    route_idx_by_id = {r["route_id"]: i for i, r in enumerate(selected_routes)}
    routes_bin = [
        {
            "short_name": r.get("route_short_name", r["route_id"]).strip(),
            "long_name": _clean_route_name(r.get("route_long_name", "")),
            "agency": agencies.get(r.get("agency_id", ""), {}).get("agency_name", "ARTESP"),
            "style": 0,
            "allowed_streets": [],
        }
        for r in selected_routes
    ]

    trips_bin: list[dict] = []
    stop_times_csv_rows: list[dict[str, str]] = []
    wd_by_route: Counter[str] = Counter()
    total_by_route: Counter[str] = Counter()

    for t in sorted(selected_trips, key=lambda x: (x["route_id"], x["service_id"], x["trip_id"])):
        tid = t["trip_id"]
        sts = sorted(raw_stop_times[tid], key=lambda item: item[0])
        if len(sts) < 2:
            continue
        stop_tuple = tuple(item[3] for item in sts)
        pat_idx = get_pattern(t["shape_id"], stop_tuple)
        st_pairs = [(gb.parse_hms_s(arr), gb.parse_hms_s(dep)) for _, arr, dep, _ in sts]
        cal = calendars.get(t["service_id"], {})
        smask = _service_mask(cal)
        trips_bin.append(
            {
                "trip_id": tid,
                "headsign": " ".join((t.get("trip_headsign") or "").split()),
                "route_idx": route_idx_by_id[t["route_id"]],
                "pattern_idx": pat_idx,
                "service_mask": smask,
                "direction_id": int(t.get("direction_id") or 0),
                "stop_times": st_pairs,
            }
        )
        short = routes_by_id[t["route_id"]].get("route_short_name", t["route_id"])
        total_by_route[short] += 1
        if t["service_id"] == "WD":
            wd_by_route[short] += 1
        if gtfs_zip_out is not None:
            for seq, arr, dep, sid in sts:
                stop_times_csv_rows.append(
                    {
                        "trip_id": tid,
                        "arrival_time": arr,
                        "departure_time": dep,
                        "stop_id": sid,
                        "stop_sequence": str(seq),
                    }
                )

    feed = {
        "header_comment": f"artesp; feed_version={feed_version}; ARTESP (CC BY)",
        "kind": gb.KIND_INTERCITY,
        "routes": routes_bin,
        "shapes": shapes_bin,
        "stops": stops_bin,
        "patterns": patterns_bin,
        "trips": trips_bin,
    }

    if gtfs_zip_out is not None:
        used_services = {t["service_id"] for t in selected_trips}
        agency_row = next(iter(agencies.values()))
        gb.write_gtfs_zip(
            gtfs_zip_out,
            agency=agency_row,
            calendars=[calendars[s] for s in sorted(used_services) if s in calendars],
            feed_info=feed_info_rows[0] if feed_info_rows else {
                "feed_publisher_name": "ARTESP",
                "feed_publisher_url": "http://www.artesp.sp.gov.br",
                "feed_lang": "pt",
                "feed_start_date": "20260101",
                "feed_end_date": "20261231",
                "feed_version": feed_version,
            },
            routes=selected_routes,
            stops=stops_csv_rows,
            trips=selected_trips,
            stop_times=stop_times_csv_rows,
            shapes_rows=shapes_csv_rows,
        )

    summary = {
        "feed_version": feed_version,
        "routes": sorted(found_short),
        "shapes": len(shapes_bin),
        "stops": len(stops_bin),
        "patterns": len(patterns_bin),
        "trips": len(trips_bin),
        "wd_trips": sum(wd_by_route.values()),
        "wd_by_route": dict(sorted(wd_by_route.items())),
        "total_by_route": dict(sorted(total_by_route.items())),
    }
    return feed, summary


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--out", required=True, help="output compact binary path (crates/server/data/buses_artesp.bin)")
    ap.add_argument("--gtfs-zip", default=None, help="optional output path for filtered GTFS .zip")
    ap.add_argument("--zip", default=None, help="use an explicit local ARTESP GTFS .zip instead of CKAN download")
    ap.add_argument("--max-age-days", type=float, default=28.0)
    ap.add_argument("--offline", action="store_true", help="only use cached CKAN/GTFS zip")
    ap.add_argument("--refresh", action="store_true", help="force re-download from ARTESP CKAN")
    args = ap.parse_args()

    try:
        if args.zip:
            zip_path = pathlib.Path(args.zip)
        else:
            zip_path, _ = latest_artesp_zip(
                max_age_days=args.max_age_days,
                offline=args.offline,
                refresh=args.refresh,
            )
    except FetchError as exc:
        sys.exit(str(exc))

    gtfs_out = pathlib.Path(args.gtfs_zip) if args.gtfs_zip else None
    feed, summary = build_from_zip(zip_path, gtfs_zip_out=gtfs_out)
    blob = gb.encode_binary(feed)
    out = pathlib.Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(blob)

    print(
        f"artesp buses: version={summary['feed_version']}, routes={','.join(summary['routes'])}, "
        f"{summary['shapes']} shapes, {summary['stops']} stops, {summary['trips']} trips "
        f"({summary['wd_trips']} WD: {summary['wd_by_route']}), "
        f"{len(blob) / 1024:.1f} KiB -> {out}"
    )


if __name__ == "__main__":
    main()
