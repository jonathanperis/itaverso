"""Shared binary codec (`itaverso-buses 1`) and geometry/GTFS helpers for `tools/buses/`.

Stores filtered scheduled transit feeds in a compact little-endian binary embedded by
`crates/server/src/buses.rs` (`include_bytes!`) so the server parses shapes, stops,
calendars, trips, and stop_times directly without extra crate dependencies.
"""

from __future__ import annotations

import csv
import io
import math
import pathlib
import struct
import sys
import zipfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "grid"))
import itaverso_grid as grid  # noqa: E402

MAGIC = b"itaverso-buses 1\n"

KIND_INTERCITY = 0
KIND_MUNICIPAL = 1

STOP_GTFS = 0
STOP_VIRTUAL = 1
STOP_OSM = 2
STOP_TERMINAL = 3

SERVICE_WD = 0b0011111  # Mon..Fri (bit 0 = Mon .. bit 6 = Sun)
SERVICE_SAT = 0b0100000
SERVICE_SUN = 0b1000000


def haversine_m(lat1: float, lon1: float, lat2: float, lon2: float) -> float:
    """WGS84 spherical earth surface distance in metres (matching `tools/roads`)."""
    r = 6_371_000.0
    p1 = math.radians(lat1)
    p2 = math.radians(lat2)
    dp = math.radians(lat2 - lat1)
    dl = math.radians(lon2 - lon1)
    a = math.sin(dp / 2.0) ** 2 + math.cos(p1) * math.cos(p2) * math.sin(dl / 2.0) ** 2
    return 2.0 * r * math.atan2(math.sqrt(a), math.sqrt(max(0.0, 1.0 - a)))


def parse_hms_s(raw: str) -> int:
    """Parse GTFS `HH:MM:SS` or `HH:MM` (supports `>= 24:00:00`) to seconds."""
    parts = [int(p) for p in raw.strip().split(":")]
    if len(parts) == 2:
        h, m = parts
        s = 0
    elif len(parts) == 3:
        h, m, s = parts
    else:
        raise ValueError(f"invalid GTFS time {raw!r}")
    return h * 3600 + m * 60 + s


def fmt_hms(sec: int) -> str:
    """Format seconds since service midnight as GTFS `HH:MM:SS`."""
    h = sec // 3600
    m = (sec % 3600) // 60
    s = sec % 60
    return f"{h:02d}:{m:02d}:{s:02d}"


def latlon_polyline_to_px_m(latlons: list[tuple[float, float]]) -> tuple[list[tuple[float, float, float]], float]:
    """Project `(lat, lon)` sequence into `(x_px, y_px, cum_dist_m)`."""
    pts: list[tuple[float, float, float]] = []
    cum = 0.0
    prev_ll: tuple[float, float] | None = None
    for lat, lon in latlons:
        x, y = grid.lonlat_to_px(lon, lat)
        if prev_ll is not None:
            cum += haversine_m(prev_ll[0], prev_ll[1], lat, lon)
        pts.append((float(x), float(y), float(cum)))
        prev_ll = (lat, lon)
    return pts, cum


def project_point_onto_shape_monotone(
    px: float,
    py: float,
    shape_pts: list[tuple[float, float, float]],
    min_seg_idx: int = 0,
) -> tuple[float, int, float]:
    """Project `(px, py)` onto `shape_pts` starting at segment `min_seg_idx`.

    Returns `(dist_m, seg_idx, dist_px)`. If monotone search lands > 150 m (600 px) away
    from `shape_pts`, retries across the whole shape as fallback.
    """
    best = _closest_on_range(px, py, shape_pts, min_seg_idx, len(shape_pts) - 1)
    if best[2] > 600.0 and min_seg_idx > 0:
        global_best = _closest_on_range(px, py, shape_pts, 0, len(shape_pts) - 1)
        if global_best[2] * 2.0 < best[2]:
            return global_best
    return best


def _closest_on_range(
    px: float,
    py: float,
    shape_pts: list[tuple[float, float, float]],
    start_i: int,
    end_i: int,
) -> tuple[float, int, float]:
    best_d2 = float("inf")
    best_dist_m = shape_pts[min(start_i, len(shape_pts) - 1)][2]
    best_i = start_i
    for i in range(start_i, end_i):
        ax, ay, da = shape_pts[i]
        bx, by, db = shape_pts[i + 1]
        vx, vy = bx - ax, by - ay
        l2 = vx * vx + vy * vy
        u = 0.0 if l2 == 0.0 else max(0.0, min(1.0, ((px - ax) * vx + (py - ay) * vy) / l2))
        qx, qy = ax + u * vx, ay + u * vy
        d2 = (px - qx) ** 2 + (py - qy) ** 2
        if d2 < best_d2:
            best_d2 = d2
            best_dist_m = da + u * (db - da)
            best_i = i
    return best_dist_m, best_i, math.sqrt(best_d2)


class StringTable:
    def __init__(self) -> None:
        self.items: list[str] = []
        self._index: dict[str, int] = {}

    def intern(self, s: str) -> int:
        idx = self._index.get(s)
        if idx is None:
            idx = len(self.items)
            self.items.append(s)
            self._index[s] = idx
        return idx


def encode_binary(feed: dict) -> bytes:
    """Encode a transit feed dict into `itaverso-buses 1` little-endian bytes.

    Expected keys:
      - `header_comment`: str (single line, no NUL)
      - `kind`: int (`KIND_INTERCITY` or `KIND_MUNICIPAL`)
      - `routes`: list[{short_name, long_name, agency, style, allowed_streets: list[str]}]
      - `shapes`: list[list[(x, y, dist_m)]]
      - `stops`: list[{name, x, y, osm_id, stop_kind}]
      - `patterns`: list[{shape_idx, stops: list[(stop_idx, shape_dist_m)]}]
      - `trips`: list[{trip_id, headsign, route_idx, pattern_idx, service_mask, direction_id, stop_times: list[(arr_s, dep_s)]}]
    """
    comment = feed["header_comment"].replace("\n", " ").replace("\0", "")
    header = MAGIC + comment.encode("utf-8") + b"\n\0"

    st = StringTable()
    routes_raw = feed["routes"]
    shapes_raw = feed["shapes"]
    stops_raw = feed["stops"]
    patterns_raw = feed["patterns"]
    trips_raw = feed["trips"]

    route_records: list[bytes] = []
    allowed_street_records: list[int] = []
    for r in routes_raw:
        s_idx = st.intern(r["short_name"])
        l_idx = st.intern(r["long_name"])
        a_idx = st.intern(r["agency"])
        streets = r.get("allowed_streets", [])
        al_start = len(allowed_street_records)
        al_count = len(streets)
        for nm in streets:
            allowed_street_records.append(st.intern(nm))
        route_records.append(
            struct.pack(
                "<IIIB3xII",
                s_idx,
                l_idx,
                a_idx,
                int(r.get("style", 0)),
                al_start,
                al_count,
            )
        )

    shape_records: list[bytes] = []
    shape_pts_records: list[bytes] = []
    for pts in shapes_raw:
        if len(pts) < 2:
            raise ValueError("shape must have at least 2 points")
        pt_start = len(shape_pts_records)
        for x, y, dm in pts:
            shape_pts_records.append(struct.pack("<fff", float(x), float(y), float(dm)))
        total_dm = float(pts[-1][2])
        shape_records.append(struct.pack("<IIf", pt_start, len(pts), total_dm))

    stop_records: list[bytes] = []
    for s in stops_raw:
        n_idx = st.intern(s["name"])
        stop_records.append(
            struct.pack(
                "<IffQB3x",
                n_idx,
                float(s["x"]),
                float(s["y"]),
                int(s.get("osm_id", 0)),
                int(s.get("stop_kind", 0)),
            )
        )

    pattern_records: list[bytes] = []
    pattern_stop_records: list[bytes] = []
    for pat in patterns_raw:
        ps_start = len(pattern_stop_records)
        p_stops = pat["stops"]
        for stop_idx, shape_dist_m in p_stops:
            pattern_stop_records.append(struct.pack("<If", int(stop_idx), float(shape_dist_m)))
        pattern_records.append(struct.pack("<III", int(pat["shape_idx"]), ps_start, len(p_stops)))

    trip_records: list[bytes] = []
    stop_time_records: list[bytes] = []
    for tr in trips_raw:
        tid_idx = st.intern(tr["trip_id"])
        hs_idx = st.intern(tr.get("headsign", ""))
        pat_idx = int(tr["pattern_idx"])
        expected_n = len(patterns_raw[pat_idx]["stops"])
        sts = tr["stop_times"]
        if len(sts) != expected_n:
            raise ValueError(
                f"trip {tr['trip_id']} stop_times len {len(sts)} != pattern {pat_idx} stops {expected_n}"
            )
        st_start = len(stop_time_records)
        for arr_s, dep_s in sts:
            stop_time_records.append(struct.pack("<ii", int(arr_s), int(dep_s)))
        trip_records.append(
            struct.pack(
                "<IIHHBB2xI",
                tid_idx,
                hs_idx,
                int(tr["route_idx"]),
                pat_idx,
                int(tr["service_mask"]),
                int(tr.get("direction_id", 0)),
                st_start,
            )
        )

    strings_blob = bytearray()
    for s in st.items:
        b = s.encode("utf-8")
        if len(b) > 0xFFFF:
            raise ValueError(f"string too long ({len(b)} B)")
        strings_blob.extend(struct.pack("<H", len(b)))
        strings_blob.extend(b)

    out = bytearray(header)
    out.extend(struct.pack("<B3x", int(feed["kind"])))
    out.extend(
        struct.pack(
            "<10I",
            len(st.items),
            len(route_records),
            len(allowed_street_records),
            len(shape_records),
            len(shape_pts_records),
            len(stop_records),
            len(pattern_records),
            len(pattern_stop_records),
            len(trip_records),
            len(stop_time_records),
        )
    )
    out.extend(strings_blob)
    for rec in route_records:
        out.extend(rec)
    for sid in allowed_street_records:
        out.extend(struct.pack("<I", sid))
    for rec in shape_records:
        out.extend(rec)
    for rec in shape_pts_records:
        out.extend(rec)
    for rec in stop_records:
        out.extend(rec)
    for rec in pattern_records:
        out.extend(rec)
    for rec in pattern_stop_records:
        out.extend(rec)
    for rec in trip_records:
        out.extend(rec)
    for rec in stop_time_records:
        out.extend(rec)
    return bytes(out)


def decode_binary(data: bytes) -> dict:
    """Decode `itaverso-buses 1` bytes back into a structured dict (for verification/tests)."""
    if not data.startswith(MAGIC):
        raise ValueError("invalid buses binary magic")
    end = data.find(b"\n\0")
    if end < 0:
        raise ValueError("missing header terminator")
    comment = data[len(MAGIC) : end].decode("utf-8")
    off = end + 2
    (kind,) = struct.unpack_from("<B3x", data, off)
    off += 4
    counts = struct.unpack_from("<10I", data, off)
    off += 40
    (
        strings_n,
        routes_n,
        allowed_n,
        shapes_n,
        shape_pts_n,
        stops_n,
        patterns_n,
        pat_stops_n,
        trips_n,
        stop_times_n,
    ) = counts

    strings: list[str] = []
    for _ in range(strings_n):
        (slen,) = struct.unpack_from("<H", data, off)
        off += 2
        strings.append(data[off : off + slen].decode("utf-8"))
        off += slen

    routes_meta = []
    for _ in range(routes_n):
        s_idx, l_idx, a_idx, style, al_start, al_count = struct.unpack_from("<IIIB3xII", data, off)
        off += 24
        routes_meta.append((s_idx, l_idx, a_idx, style, al_start, al_count))

    allowed_ids = list(struct.unpack_from(f"<{allowed_n}I", data, off)) if allowed_n else []
    off += 4 * allowed_n

    routes = []
    for s_idx, l_idx, a_idx, style, al_start, al_count in routes_meta:
        routes.append(
            {
                "short_name": strings[s_idx],
                "long_name": strings[l_idx],
                "agency": strings[a_idx],
                "style": style,
                "allowed_streets": [strings[i] for i in allowed_ids[al_start : al_start + al_count]],
            }
        )

    shape_meta = []
    for _ in range(shapes_n):
        pt_start, pt_count, total_dm = struct.unpack_from("<IIf", data, off)
        off += 12
        shape_meta.append((pt_start, pt_count, total_dm))

    all_pts = []
    for _ in range(shape_pts_n):
        all_pts.append(struct.unpack_from("<fff", data, off))
        off += 12
    shapes = [all_pts[s : s + c] for s, c, _ in shape_meta]

    stops = []
    for _ in range(stops_n):
        n_idx, x, y, osm_id, sk = struct.unpack_from("<IffQB3x", data, off)
        off += 24
        stops.append(
            {
                "name": strings[n_idx],
                "x": x,
                "y": y,
                "osm_id": osm_id,
                "stop_kind": sk,
            }
        )

    pat_meta = []
    for _ in range(patterns_n):
        sh_i, ps_s, ps_c = struct.unpack_from("<III", data, off)
        off += 12
        pat_meta.append((sh_i, ps_s, ps_c))

    all_ps = []
    for _ in range(pat_stops_n):
        all_ps.append(struct.unpack_from("<If", data, off))
        off += 8
    patterns = [
        {"shape_idx": sh_i, "stops": all_ps[ps_s : ps_s + ps_c]}
        for sh_i, ps_s, ps_c in pat_meta
    ]

    trip_meta = []
    for _ in range(trips_n):
        tid_i, hs_i, r_i, p_i, smask, d_id, st_start = struct.unpack_from("<IIHHBB2xI", data, off)
        off += 20
        trip_meta.append((tid_i, hs_i, r_i, p_i, smask, d_id, st_start))

    all_st = []
    for _ in range(stop_times_n):
        all_st.append(struct.unpack_from("<ii", data, off))
        off += 8

    if off != len(data):
        raise ValueError(f"trailing bytes: {len(data) - off}")

    trips = []
    for tid_i, hs_i, r_i, p_i, smask, d_id, st_start in trip_meta:
        n_stops = len(patterns[p_i]["stops"])
        trips.append(
            {
                "trip_id": strings[tid_i],
                "headsign": strings[hs_i],
                "route_idx": r_i,
                "pattern_idx": p_i,
                "service_mask": smask,
                "direction_id": d_id,
                "stop_times": all_st[st_start : st_start + n_stops],
            }
        )

    return {
        "header_comment": comment,
        "kind": kind,
        "routes": routes,
        "shapes": shapes,
        "stops": stops,
        "patterns": patterns,
        "trips": trips,
    }


def write_gtfs_zip(
    path: pathlib.Path,
    agency: dict[str, str],
    calendars: list[dict[str, str]],
    feed_info: dict[str, str],
    routes: list[dict[str, str]],
    stops: list[dict[str, str]],
    trips: list[dict[str, str]],
    stop_times: list[dict[str, str]],
    shapes_rows: list[dict[str, str]],
) -> None:
    """Write a compliant static GTFS `.zip` archive."""
    path.parent.mkdir(parents=True, exist_ok=True)

    def _csv_bytes(fieldnames: list[str], rows: list[dict[str, str]]) -> bytes:
        buf = io.StringIO()
        w = csv.DictWriter(buf, fieldnames=fieldnames, lineterminator="\n", extrasaction="ignore")
        w.writeheader()
        w.writerows(rows)
        return buf.getvalue().encode("utf-8")

    with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as oz:
        oz.writestr(
            "agency.txt",
            _csv_bytes(
                ["agency_id", "agency_name", "agency_url", "agency_timezone", "agency_lang"],
                [agency],
            ),
        )
        oz.writestr(
            "calendar.txt",
            _csv_bytes(
                [
                    "service_id",
                    "monday",
                    "tuesday",
                    "wednesday",
                    "thursday",
                    "friday",
                    "saturday",
                    "sunday",
                    "start_date",
                    "end_date",
                ],
                calendars,
            ),
        )
        oz.writestr(
            "feed_info.txt",
            _csv_bytes(
                [
                    "feed_publisher_name",
                    "feed_publisher_url",
                    "feed_lang",
                    "feed_start_date",
                    "feed_end_date",
                    "feed_version",
                ],
                [feed_info],
            ),
        )
        oz.writestr(
            "routes.txt",
            _csv_bytes(
                ["route_id", "agency_id", "route_short_name", "route_long_name", "route_type"],
                routes,
            ),
        )
        oz.writestr(
            "stops.txt",
            _csv_bytes(["stop_id", "stop_name", "stop_lat", "stop_lon"], stops),
        )
        oz.writestr(
            "trips.txt",
            _csv_bytes(
                ["route_id", "service_id", "trip_id", "trip_headsign", "direction_id", "shape_id"],
                trips,
            ),
        )
        oz.writestr(
            "stop_times.txt",
            _csv_bytes(
                ["trip_id", "arrival_time", "departure_time", "stop_id", "stop_sequence"],
                stop_times,
            ),
        )
        oz.writestr(
            "shapes.txt",
            _csv_bytes(
                [
                    "shape_id",
                    "shape_pt_lat",
                    "shape_pt_lon",
                    "shape_pt_sequence",
                    "shape_dist_traveled",
                ],
                shapes_rows,
            ),
        )
