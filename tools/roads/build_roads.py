#!/usr/bin/env python3
"""Build the routable OSM road graph for Itanhaém (#63).

Queries OpenStreetMap (Overpass, ODbL 1.0) once for all drivable ``highway=*`` ways in the
Itanhaém municipality (``admin_level=8``) plus nodes tagged ``highway=traffic_signals``,
``highway=stop``, ``highway=give_way``, ``highway=crossing``, and ``highway=bus_stop``.

Ways are split at intersections (and self-intersections), nodes are projected into canvas px
at ``h = 0`` using ``tools/grid/itaverso_grid.py`` (``docs/grid.md``), edge ground lengths
are summed in metres (WGS84 haversine), every signal/stop/crossing/bus_stop node is attached
to its exact or nearest edge, and the result is written as a compact little-endian binary
blob (``itaverso-roads 1``).

Requests are free and cached in ``./cache`` (git-ignored). A cached response younger than
``--max-age-days`` is reused; an older one is refetched, and kept if Overpass is down.
Python stdlib only.

Usage:
  python3 -I tools/roads/build_roads.py --out crates/server/data/roads.bin [--max-age-days 30] [--offline]
"""

from __future__ import annotations

import argparse
from collections import Counter, defaultdict
import hashlib
import json
import math
import pathlib
import re
import struct
import sys
import time
import urllib.parse
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "grid"))
import itaverso_grid as grid  # noqa: E402

CACHE = HERE / "cache"
UA = "itaverso-roads/1 (https://jonathanperis.dev/itaverso/; road graph build)"
OVERPASS = "https://overpass-api.de/api/interpreter"
OVERPASS_MIRRORS = (
    OVERPASS,
    "https://lz4.overpass-api.de/api/interpreter",
    "https://z.overpass-api.de/api/interpreter",
    "https://overpass.private.coffee/api/interpreter",
)

MAGIC = b"itaverso-roads 1\n"
U32_MAX = 0xFFFF_FFFF
U16_MAX = 0xFFFF

# Drivable highway classes (order defines enum index 0..=13 in the binary format).
DRIVABLE_CLASSES = (
    "motorway",
    "motorway_link",
    "trunk",
    "trunk_link",
    "primary",
    "primary_link",
    "secondary",
    "secondary_link",
    "tertiary",
    "tertiary_link",
    "unclassified",
    "residential",
    "living_street",
    "service",
)
CLASS_INDEX = {name: i for i, name in enumerate(DRIVABLE_CLASSES)}

# Default speeds in km/h when OSM `maxspeed` is missing or non-numeric (Brazilian CTB Art. 61).
DEFAULT_MAXSPEED_KMH = {
    "motorway": 100,
    "motorway_link": 60,
    "trunk": 80,
    "trunk_link": 40,
    "primary": 60,
    "primary_link": 40,
    "secondary": 60,
    "secondary_link": 40,
    "tertiary": 40,
    "tertiary_link": 30,
    "unclassified": 40,
    "residential": 30,
    "living_street": 20,
    "service": 20,
}

SIGNAL_KINDS = (
    "traffic_signals",
    "stop",
    "give_way",
    "crossing",
    "bus_stop",
)
SIGNAL_INDEX = {name: i for i, name in enumerate(SIGNAL_KINDS)}

FLAG_ONEWAY = 1 << 0
FLAG_ROUNDABOUT = 1 << 1

OVERPASS_QUERY = """[out:json][timeout:180];
area["boundary"="administrative"]["admin_level"="8"]["name"="Itanhaém"]->.a;
(
  way["highway"~"^({classes})$"](area.a);
  node(w);
  node["highway"~"^({signals})$"](area.a);
);
out body qt;
""".format(
    classes="|".join(DRIVABLE_CLASSES),
    signals="|".join(SIGNAL_KINDS),
)

# Spatial grid cell size in canvas px for snapping off-way signal/stop nodes to edges.
SNAP_CELL_PX = 256.0
MAX_SNAP_DIST_M = 200.0


# ---------------------------------------------------------------- fetching


class FetchError(RuntimeError):
    """Raised when Overpass data cannot be fetched or loaded from cache."""


def cache_path_for(url: str, data: str | None) -> pathlib.Path:
    key = hashlib.sha1((url + "\n" + (data or "")).encode()).hexdigest()[:12]
    return CACHE / f"overpass-{key}.json"


def fetch_overpass(max_age_days: float = 30.0, offline: bool = False) -> dict:
    """Fetch the municipality road + signal Overpass JSON, with monthly cache and mirrors."""
    CACHE.mkdir(parents=True, exist_ok=True)
    path = cache_path_for(OVERPASS, OVERPASS_QUERY)
    fresh = path.exists() and (time.time() - path.stat().st_mtime) < max_age_days * 86400
    if fresh or (offline and path.exists()):
        return json.loads(path.read_text(encoding="utf-8"))
    if offline:
        raise FetchError(f"--offline and no cached overpass response ({path.name})")

    body = urllib.parse.urlencode({"data": OVERPASS_QUERY}).encode()
    err: Exception | None = None
    for attempt in range(len(OVERPASS_MIRRORS) * 2):
        target = OVERPASS_MIRRORS[attempt % len(OVERPASS_MIRRORS)]
        req = urllib.request.Request(
            target,
            data=body,
            headers={"User-Agent": UA, "Accept": "application/json"},
        )
        try:
            with urllib.request.urlopen(req, timeout=240) as resp:
                raw = resp.read()
            parsed = json.loads(raw)
            if not isinstance(parsed, dict) or "elements" not in parsed:
                raise ValueError(f"unexpected Overpass payload from {target}")
            path.write_bytes(raw)
            return parsed
        except Exception as exc:  # noqa: BLE001 - retry mirrors, then fall back to stale cache
            err = exc
            time.sleep(min(20, 4 * (attempt + 1)))

    if path.exists():
        mtime = time.strftime("%Y-%m-%d", time.gmtime(path.stat().st_mtime))
        print(
            f"warning: overpass fetch failed ({err}); using stale cache from {mtime}",
            file=sys.stderr,
        )
        return json.loads(path.read_text(encoding="utf-8"))
    raise FetchError(f"overpass fetch failed: {err}")


def _get_binary(url: str) -> bytes:
    req = urllib.request.Request(url, headers={"User-Agent": UA})
    err: Exception | None = None
    for attempt in range(3):
        try:
            with urllib.request.urlopen(req, timeout=30) as resp:
                raw = resp.read()
            if not raw.startswith(MAGIC) or b"\n\0" not in raw[:512]:
                raise ValueError(f"invalid roads binary header from {url}")
            return raw
        except Exception as exc:  # noqa: BLE001
            err = exc
            if attempt < 2:
                time.sleep(2 * (attempt + 1))
    raise err  # type: ignore[misc]


def fetch_fallback_roads(fallback_url: str, out: pathlib.Path, reason: str) -> None:
    """Download a previously published ``roads.bin`` if Overpass cannot be reached."""
    raw = _get_binary(fallback_url)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(raw)
    print(
        f"warning: live roads build failed ({reason}); reused {fallback_url} ({len(raw)} B)",
        file=sys.stderr,
    )


# ---------------------------------------------------------------- tag parsing


def parse_oneway(tags: dict[str, str], highway: str) -> str:
    """Return 'forward', 'reverse', or 'both' from OSM oneway/junction/highway tags."""
    raw = (tags.get("oneway") or "").strip().lower()
    if raw in ("yes", "true", "1"):
        return "forward"
    if raw in ("-1", "reverse"):
        return "reverse"
    if raw in ("no", "false", "0", "reversible", "alternating"):
        return "both"
    if tags.get("junction") in ("roundabout", "circular") or highway == "motorway":
        return "forward"
    return "both"


def parse_maxspeed_kmh(tags: dict[str, str], highway: str) -> int:
    """Parse OSM maxspeed into km/h (5..=200), falling back to class defaults."""
    raw = (tags.get("maxspeed") or "").strip()
    if raw:
        first = raw.split(";", 1)[0].strip()
        m = re.match(r"^([0-9]+(?:\.[0-9]+)?)\s*(km/h|kmh|kph|mph)?$", first, re.IGNORECASE)
        if m:
            val = float(m.group(1))
            unit = (m.group(2) or "").lower()
            if unit == "mph":
                val *= 1.60934
            kmh = round(val)
            if 5 <= kmh <= 200:
                return kmh
    return DEFAULT_MAXSPEED_KMH.get(highway, 30)


def parse_lanes(tags: dict[str, str], highway: str, is_oneway: bool, is_roundabout: bool) -> int:
    """Parse OSM lanes (1..=255), falling back to sensible per-class defaults."""
    raw = (tags.get("lanes") or "").strip()
    if raw:
        first = raw.split(";", 1)[0].strip()
        m = re.match(r"^([0-9]+)$", first)
        if m:
            val = int(m.group(1))
            if 1 <= val <= 255:
                return val
    if highway in ("motorway", "trunk"):
        return 2
    if is_oneway and (highway.endswith("_link") or is_roundabout or highway == "service"):
        return 1
    return 1 if is_oneway else 2


def is_drivable_way(tags: dict[str, str]) -> bool:
    hw = tags.get("highway")
    if hw not in CLASS_INDEX:
        return False
    if tags.get("area") == "yes":
        return False
    if tags.get("access") == "no":
        return False
    if tags.get("motor_vehicle") == "no" or tags.get("vehicle") == "no":
        return False
    return True


# ---------------------------------------------------------------- geometry & graph


def haversine_m(lon1: float, lat1: float, lon2: float, lat2: float) -> float:
    r_earth = 6_371_000.0
    p1, l1 = math.radians(lat1), math.radians(lon1)
    p2, l2 = math.radians(lat2), math.radians(lon2)
    dp, dl = p2 - p1, l2 - l1
    a = math.sin(dp / 2.0) ** 2 + math.cos(p1) * math.cos(p2) * math.sin(dl / 2.0) ** 2
    return 2.0 * r_earth * math.asin(min(1.0, math.sqrt(a)))


def project_canvas_px(lon: float, lat: float) -> tuple[float, float]:
    return grid.lonlat_to_px(lon, lat, 0.0)


def largest_scc_stats(
    num_nodes: int, edges: list[dict]
) -> tuple[int, float, int]:
    """Return (scc_count, main_scc_length_share, main_scc_node_count)."""
    if num_nodes == 0 or not edges:
        return 0, 0.0, 0
    adj: list[list[int]] = [[] for _ in range(num_nodes)]
    for e in edges:
        u, v = e["from"], e["to"]
        adj[u].append(v)
        if not e["oneway"]:
            adj[v].append(u)

    index = [-1] * num_nodes
    lowlink = [0] * num_nodes
    on_stack = [False] * num_nodes
    stack: list[int] = []
    sccs: list[list[int]] = []
    cur_idx = 0

    for start in range(num_nodes):
        if index[start] != -1:
            continue
        call_stack: list[tuple[int, int]] = [(start, 0)]
        index[start] = lowlink[start] = cur_idx
        cur_idx += 1
        stack.append(start)
        on_stack[start] = True
        while call_stack:
            v, ni = call_stack[-1]
            nbrs = adj[v]
            if ni < len(nbrs):
                call_stack[-1] = (v, ni + 1)
                w = nbrs[ni]
                if index[w] == -1:
                    index[w] = lowlink[w] = cur_idx
                    cur_idx += 1
                    stack.append(w)
                    on_stack[w] = True
                    call_stack.append((w, 0))
                elif on_stack[w]:
                    lowlink[v] = min(lowlink[v], index[w])
            else:
                call_stack.pop()
                if call_stack:
                    parent = call_stack[-1][0]
                    lowlink[parent] = min(lowlink[parent], lowlink[v])
                if lowlink[v] == index[v]:
                    comp: list[int] = []
                    while True:
                        w = stack.pop()
                        on_stack[w] = False
                        comp.append(w)
                        if w == v:
                            break
                    sccs.append(comp)

    sccs.sort(key=len, reverse=True)
    main_nodes = set(sccs[0])
    total_len = sum(e["length_m"] for e in edges)
    main_len = sum(
        e["length_m"] for e in edges if e["from"] in main_nodes and e["to"] in main_nodes
    )
    share = (main_len / total_len) if total_len > 0 else 0.0
    return len(sccs), share, len(main_nodes)


def _dedup_consecutive(nids: list[int]) -> list[int]:
    out: list[int] = []
    for nid in nids:
        if not out or out[-1] != nid:
            out.append(nid)
    return out


def _edge_arc_fractions(pts: list[tuple[float, float]]) -> tuple[list[float], float]:
    cum = [0.0]
    for (ax, ay), (bx, by) in zip(pts, pts[1:]):
        cum.append(cum[-1] + math.hypot(bx - ax, by - ay))
    total = cum[-1]
    if total <= 0.0:
        return [0.0] * len(pts), 0.0
    return [d / total for d in cum], total


def _snap_to_polyline(
    px: float, py: float, pts: list[tuple[float, float]]
) -> tuple[float, float]:
    """Return (dist_px, fraction_along_polyline) for the closest point on `pts`."""
    cum, total = _edge_arc_fractions(pts)
    best_d2 = float("inf")
    best_t = 0.0
    for idx, ((ax, ay), (bx, by)) in enumerate(zip(pts, pts[1:])):
        dx, dy = bx - ax, by - ay
        l2 = dx * dx + dy * dy
        u = 0.0 if l2 <= 0.0 else max(0.0, min(1.0, ((px - ax) * dx + (py - ay) * dy) / l2))
        qx, qy = ax + u * dx, ay + u * dy
        d2 = (px - qx) ** 2 + (py - qy) ** 2
        if d2 < best_d2:
            best_d2 = d2
            if total > 0.0:
                seg_len = math.hypot(dx, dy)
                best_t = (cum[idx] * total + u * seg_len) / total
            else:
                best_t = 0.0
    return math.sqrt(best_d2), max(0.0, min(1.0, best_t))


def build_graph(osm: dict) -> dict:
    """Build the split road graph and attached signals from an Overpass JSON payload."""
    elements = osm.get("elements", [])
    raw_nodes: dict[int, dict] = {}
    for el in elements:
        if el.get("type") == "node" and "lon" in el and "lat" in el:
            raw_nodes[int(el["id"])] = el

    raw_ways: list[dict] = []
    for el in elements:
        if el.get("type") == "way":
            tags = el.get("tags") or {}
            if is_drivable_way(tags):
                nds = _dedup_consecutive(
                    [int(nid) for nid in el.get("nodes", []) if int(nid) in raw_nodes]
                )
                if len(nds) >= 2:
                    raw_ways.append({"id": int(el["id"]), "nodes": nds, "tags": tags})

    # Project all referenced / signal OSM nodes once.
    projected: dict[int, tuple[float, float]] = {}
    for w in raw_ways:
        for nid in w["nodes"]:
            if nid not in projected:
                n = raw_nodes[nid]
                projected[nid] = project_canvas_px(float(n["lon"]), float(n["lat"]))

    # Occurrence count across all drivable ways determines intersection split vertices.
    occ: Counter[int] = Counter()
    for w in raw_ways:
        for nid in w["nodes"]:
            occ[nid] += 1

    split_node_idx: dict[int, int] = {}
    nodes: list[dict] = []

    def ensure_split_node(nid: int) -> int:
        idx = split_node_idx.get(nid)
        if idx is None:
            idx = len(nodes)
            split_node_idx[nid] = idx
            x, y = projected[nid]
            nodes.append({"osm_id": nid, "x": x, "y": y})
        return idx

    name_idx_map: dict[str, int] = {}
    names: list[str] = []

    def intern_name(name: str) -> int:
        if not name:
            return U16_MAX
        idx = name_idx_map.get(name)
        if idx is None:
            if len(names) >= U16_MAX:
                raise ValueError("too many unique road names for u16 table")
            idx = len(names)
            name_idx_map[name] = idx
            names.append(name)
        return idx

    way_ids: list[int] = []
    edges: list[dict] = []
    # Map interior OSM node IDs -> list of (edge_idx, frac_along_edge)
    interior_node_edges: dict[int, list[tuple[int, float]]] = defaultdict(list)
    # Map split node idx -> incoming/outgoing edge indices for intersection signals
    incoming_edges: list[list[int]] = []
    outgoing_edges: list[list[int]] = []

    for w in raw_ways:
        nds = w["nodes"]
        tags = w["tags"]
        hw = tags["highway"]
        direction = parse_oneway(tags, hw)
        is_oneway = direction != "both"
        is_roundabout = tags.get("junction") == "roundabout"
        maxspeed = parse_maxspeed_kmh(tags, hw)
        lanes = parse_lanes(tags, hw, is_oneway, is_roundabout)
        name = (tags.get("name") or "").strip()
        name_idx = intern_name(name)
        way_idx = len(way_ids)
        way_ids.append(w["id"])

        splits = [0]
        for i in range(1, len(nds) - 1):
            if occ[nds[i]] > 1:
                splits.append(i)
        splits.append(len(nds) - 1)

        seg_pairs = list(zip(splits, splits[1:]))
        if direction == "reverse":
            seg_pairs.reverse()

        for a, b in seg_pairs:
            seg = nds[a : b + 1]
            if direction == "reverse":
                seg = list(reversed(seg))
            u_nid, v_nid = seg[0], seg[-1]
            length_m = sum(
                haversine_m(
                    float(raw_nodes[x]["lon"]),
                    float(raw_nodes[x]["lat"]),
                    float(raw_nodes[y]["lon"]),
                    float(raw_nodes[y]["lat"]),
                )
                for x, y in zip(seg, seg[1:])
            )
            if length_m < 0.05 and u_nid == v_nid:
                continue
            length_m = max(length_m, 0.1)

            u_idx = ensure_split_node(u_nid)
            v_idx = ensure_split_node(v_nid)
            while len(incoming_edges) < len(nodes):
                incoming_edges.append([])
                outgoing_edges.append([])

            pts = [projected[nid] for nid in seg]
            mid_pts = pts[1:-1]
            edge_idx = len(edges)
            edges.append(
                {
                    "from": u_idx,
                    "to": v_idx,
                    "way_idx": way_idx,
                    "length_m": length_m,
                    "name_idx": name_idx,
                    "class_idx": CLASS_INDEX[hw],
                    "oneway": is_oneway,
                    "roundabout": is_roundabout,
                    "maxspeed": maxspeed,
                    "lanes": lanes,
                    "mid_pts": mid_pts,
                    "full_pts": pts,
                }
            )
            outgoing_edges[u_idx].append(edge_idx)
            incoming_edges[v_idx].append(edge_idx)
            if not is_oneway:
                outgoing_edges[v_idx].append(edge_idx)
                incoming_edges[u_idx].append(edge_idx)

            if len(seg) > 2:
                fracs, _ = _edge_arc_fractions(pts)
                for pos_in_seg in range(1, len(seg) - 1):
                    interior_node_edges[seg[pos_in_seg]].append((edge_idx, fracs[pos_in_seg]))

    # Spatial bucket index over edge bounding boxes for snapping off-way signal/stop nodes.
    grid_buckets: dict[tuple[int, int], list[int]] = defaultdict(list)
    for e_idx, e in enumerate(edges):
        xs = [p[0] for p in e["full_pts"]]
        ys = [p[1] for p in e["full_pts"]]
        gx0 = math.floor((min(xs) - MAX_SNAP_DIST_M * 4.0) / SNAP_CELL_PX)
        gx1 = math.floor((max(xs) + MAX_SNAP_DIST_M * 4.0) / SNAP_CELL_PX)
        gy0 = math.floor((min(ys) - MAX_SNAP_DIST_M * 4.0) / SNAP_CELL_PX)
        gy1 = math.floor((max(ys) + MAX_SNAP_DIST_M * 4.0) / SNAP_CELL_PX)
        for gy in range(gy0, gy1 + 1):
            for gx in range(gx0, gx1 + 1):
                grid_buckets[(gx, gy)].append(e_idx)

    # Attach every signal, stop, give_way, crossing, and bus_stop node in the municipality.
    signals: list[dict] = []
    for nid, n in sorted(raw_nodes.items()):
        hw = (n.get("tags") or {}).get("highway")
        if hw not in SIGNAL_INDEX:
            continue
        sx, sy = projected.get(nid) or project_canvas_px(float(n["lon"]), float(n["lat"]))
        kind_idx = SIGNAL_INDEX[hw]

        node_ref = U32_MAX
        edge_ref = U32_MAX
        edge_t = 0.0

        if nid in split_node_idx:
            n_idx = split_node_idx[nid]
            node_ref = n_idx
            if incoming_edges[n_idx]:
                edge_ref = incoming_edges[n_idx][0]
                edge_t = 1.0 if edges[edge_ref]["to"] == n_idx else 0.0
            elif outgoing_edges[n_idx]:
                edge_ref = outgoing_edges[n_idx][0]
                edge_t = 0.0 if edges[edge_ref]["from"] == n_idx else 1.0
        elif nid in interior_node_edges:
            edge_ref, edge_t = interior_node_edges[nid][0]
        elif edges:
            gx = math.floor(sx / SNAP_CELL_PX)
            gy = math.floor(sy / SNAP_CELL_PX)
            candidates = grid_buckets.get((gx, gy))
            if not candidates:
                candidates = list(range(len(edges)))
            best_d = float("inf")
            for e_idx in candidates:
                d_px, t = _snap_to_polyline(sx, sy, edges[e_idx]["full_pts"])
                if d_px < best_d:
                    best_d = d_px
                    edge_ref = e_idx
                    edge_t = t

        if edge_ref == U32_MAX:
            continue

        signals.append(
            {
                "osm_id": nid,
                "x": sx,
                "y": sy,
                "edge_idx": edge_ref,
                "node_idx": node_ref,
                "edge_t": edge_t,
                "kind_idx": kind_idx,
            }
        )

    scc_count, scc_share, main_scc_nodes = largest_scc_stats(len(nodes), edges)
    return {
        "osm_timestamp": (osm.get("osm3s") or {}).get("timestamp_osm_base") or "unknown",
        "way_ids": way_ids,
        "nodes": nodes,
        "names": names,
        "edges": edges,
        "signals": signals,
        "scc_count": scc_count,
        "scc_share": scc_share,
        "main_scc_nodes": main_scc_nodes,
    }


def encode_binary(graph: dict) -> bytes:
    """Serialize the road graph into the compact little-endian ``itaverso-roads 1`` binary."""
    way_ids: list[int] = graph["way_ids"]
    nodes: list[dict] = graph["nodes"]
    names: list[str] = graph["names"]
    edges: list[dict] = graph["edges"]
    signals: list[dict] = graph["signals"]

    mid_points: list[tuple[float, float]] = []
    for e in edges:
        mid_points.extend(e["mid_pts"])

    header_text = (
        f"itaverso-roads 1\n"
        f"tools/roads/build_roads.py; osm_timestamp={graph['osm_timestamp']}; "
        f"(c) OpenStreetMap contributors, ODbL 1.0\n\0"
    ).encode("utf-8")

    chunks = [
        header_text,
        struct.pack(
            "<6I",
            len(way_ids),
            len(nodes),
            len(edges),
            len(mid_points),
            len(signals),
            len(names),
        ),
    ]
    for wid in way_ids:
        chunks.append(struct.pack("<Q", wid))
    for n in nodes:
        chunks.append(struct.pack("<Qff", n["osm_id"], n["x"], n["y"]))
    for name in names:
        raw = name.encode("utf-8")
        if len(raw) > U16_MAX:
            raise ValueError(f"road name too long: {len(raw)} bytes")
        chunks.append(struct.pack("<H", len(raw)))
        chunks.append(raw)
    for e in edges:
        flags = (FLAG_ONEWAY if e["oneway"] else 0) | (FLAG_ROUNDABOUT if e["roundabout"] else 0)
        chunks.append(
            struct.pack(
                "<IIIfHHBBBB",
                e["from"],
                e["to"],
                e["way_idx"],
                e["length_m"],
                e["name_idx"],
                len(e["mid_pts"]),
                e["class_idx"],
                flags,
                e["maxspeed"],
                e["lanes"],
            )
        )
    for x, y in mid_points:
        chunks.append(struct.pack("<ff", x, y))
    for s in signals:
        chunks.append(
            struct.pack(
                "<QffIIfB3x",
                s["osm_id"],
                s["x"],
                s["y"],
                s["edge_idx"],
                s["node_idx"],
                s["edge_t"],
                s["kind_idx"],
            )
        )
    return b"".join(chunks)


def decode_binary(data: bytes) -> dict:
    """Decode an ``itaverso-roads 1`` binary blob (for verification and tests)."""
    end = data.find(b"\n\0")
    if end < 0 or not data.startswith(MAGIC):
        raise ValueError("invalid itaverso-roads 1 header")
    header = data[:end].decode("utf-8")
    off = end + 2
    ways_count, nodes_count, edges_count, mid_count, signals_count, names_count = struct.unpack_from(
        "<6I", data, off
    )
    off += 24

    way_ids = list(struct.unpack_from(f"<{ways_count}Q", data, off))
    off += ways_count * 8

    nodes = []
    for _ in range(nodes_count):
        osm_id, x, y = struct.unpack_from("<Qff", data, off)
        off += 16
        nodes.append({"osm_id": osm_id, "x": x, "y": y})

    names = []
    for _ in range(names_count):
        (nlen,) = struct.unpack_from("<H", data, off)
        off += 2
        names.append(data[off : off + nlen].decode("utf-8"))
        off += nlen

    edges = []
    for _ in range(edges_count):
        u, v, way_idx, length_m, name_idx, mcnt, cls, flags, maxspeed, lanes = struct.unpack_from(
            "<IIIfHHBBBB", data, off
        )
        off += 24
        edges.append(
            {
                "from": u,
                "to": v,
                "way_idx": way_idx,
                "length_m": length_m,
                "name_idx": name_idx,
                "mid_count": mcnt,
                "class_idx": cls,
                "oneway": bool(flags & FLAG_ONEWAY),
                "roundabout": bool(flags & FLAG_ROUNDABOUT),
                "maxspeed": maxspeed,
                "lanes": lanes,
            }
        )

    mid_points = []
    for _ in range(mid_count):
        x, y = struct.unpack_from("<ff", data, off)
        off += 8
        mid_points.append((x, y))

    mid_cursor = 0
    for e in edges:
        mcnt = e.pop("mid_count")
        e["mid_pts"] = mid_points[mid_cursor : mid_cursor + mcnt]
        mid_cursor += mcnt

    signals = []
    for _ in range(signals_count):
        osm_id, x, y, edge_idx, node_idx, edge_t, kind_idx = struct.unpack_from("<QffIIfB3x", data, off)
        off += 32
        signals.append(
            {
                "osm_id": osm_id,
                "x": x,
                "y": y,
                "edge_idx": edge_idx,
                "node_idx": node_idx,
                "edge_t": edge_t,
                "kind_idx": kind_idx,
            }
        )

    if off != len(data):
        raise ValueError(f"trailing bytes in roads binary: {len(data) - off}")

    return {
        "header": header,
        "way_ids": way_ids,
        "nodes": nodes,
        "names": names,
        "edges": edges,
        "signals": signals,
    }


def build(args: argparse.Namespace) -> dict:
    osm = fetch_overpass(max_age_days=args.max_age_days, offline=args.offline)
    graph = build_graph(osm)
    blob = encode_binary(graph)
    out = pathlib.Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(blob)

    total_km = sum(e["length_m"] for e in graph["edges"]) / 1000.0
    print(
        f"roads: {len(graph['way_ids'])} ways, {len(graph['nodes'])} nodes, "
        f"{len(graph['edges'])} edges ({total_km:.2f} km), "
        f"main SCC {graph['scc_share'] * 100:.2f}% ({graph['main_scc_nodes']}/{len(graph['nodes'])} nodes, "
        f"{graph['scc_count']} SCCs), {len(graph['signals'])} signals, "
        f"{len(blob) / 1024:.1f} KiB -> {out} (OSM {graph['osm_timestamp']})"
    )
    return graph


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--out", required=True, help="output compact binary path (e.g. crates/server/data/roads.bin)")
    ap.add_argument("--max-age-days", type=float, default=30.0)
    ap.add_argument("--offline", action="store_true", help="only use cached Overpass responses")
    ap.add_argument(
        "--fallback-url",
        default=None,
        help="reuse published roads.bin from this URL if live build fails",
    )
    args = ap.parse_args()
    try:
        build(args)
    except FetchError as exc:
        if args.fallback_url:
            fetch_fallback_roads(args.fallback_url, pathlib.Path(args.out), reason=str(exc))
        else:
            sys.exit(str(exc))


if __name__ == "__main__":
    main()
