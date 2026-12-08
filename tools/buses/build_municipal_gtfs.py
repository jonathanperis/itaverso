#!/usr/bin/env python3
"""Build the municipal bus GTFS/binary feed for Itanhaém (#66).

Reads the hand-checked Prefeitura de Itanhaém timetable & street lists
(`municipal_schedule.json`), routes every line and direction cleanly through the
#63 OSM road graph (`crates/server/data/roads.bin`), places virtual stops every
~300 m plus the 15 OSM `highway=bus_stop` nodes and key terminals (Rodoviária,
UPA, Praça Benedito Calixto), builds WD / SAT / SUN schedules at ~20 km/h
urban cruise speed (bounded by PDF turnaround/checkpoint times), and writes the
compact `itaverso-buses 1` feed (`crates/server/data/buses_municipal.bin`) plus
optional standard GTFS `.zip`.

Usage:
  python3 -I tools/buses/build_municipal_gtfs.py --out crates/server/data/buses_municipal.bin
"""

from __future__ import annotations

import argparse
from collections import Counter, deque
import heapq
import json
import math
import pathlib
import sys
import unicodedata

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
sys.path.insert(0, str(HERE))
import gtfs_bin as gb  # noqa: E402
sys.path.insert(0, str(HERE.parent / "grid"))
import itaverso_grid as grid  # noqa: E402
sys.path.insert(0, str(HERE.parent / "roads"))
import build_roads as br  # noqa: E402

DEFAULT_SPEC = HERE / "municipal_schedule.json"
DEFAULT_ROADS = ROOT / "crates" / "server" / "data" / "roads.bin"

CRUISE_KMH = 20.0
MIN_RECOVERY_S = 180
VIRTUAL_STOP_SPACING_M = 300.0
OSM_STOP_MATCH_MAX_PX = 160.0  # 40 m at 0.25 m/px


def norm_street(name: str) -> str:
    s = unicodedata.normalize("NFKD", name)
    s = "".join(ch for ch in s if not unicodedata.combining(ch))
    return " ".join(s.lower().split())


class RoadIndex:
    """In-memory index over `crates/server/data/roads.bin` for street-constrained routing."""

    def __init__(self, graph: dict) -> None:
        self.g = graph
        self.nodes = graph["nodes"]
        self.edges = graph["edges"]
        self.names = graph["names"]
        self.adj: list[list[tuple[int, int]]] = [[] for _ in range(len(self.nodes))]
        self.undir_adj: list[list[tuple[int, int]]] = [[] for _ in range(len(self.nodes))]
        self.edge_norm_names: list[str] = []
        self.nodes_by_norm_street: dict[str, set[int]] = {}
        self.comp_id = self._build_components(graph)
        self.osm_bus_stops = [
            s for s in graph["signals"] if br.SIGNAL_KINDS[s["kind_idx"]] == "bus_stop"
        ]

    def _build_components(self, graph: dict) -> list[int]:
        for ei, e in enumerate(self.edges):
            u, v = e["from"], e["to"]
            self.adj[u].append((v, ei))
            self.undir_adj[u].append((v, ei))
            self.undir_adj[v].append((u, ei))
            if not e["oneway"]:
                self.adj[v].append((u, ei))
            ni = e["name_idx"]
            nm = norm_street(self.names[ni]) if ni != br.U16_MAX else ""
            self.edge_norm_names.append(nm)
            if nm:
                s = self.nodes_by_norm_street.setdefault(nm, set())
                s.add(u)
                s.add(v)

        comp = [-1] * len(self.nodes)
        cid = 0
        for start in range(len(self.nodes)):
            if comp[start] != -1:
                continue
            comp[start] = cid
            q = deque([start])
            while q:
                u = q.popleft()
                for v, _ in self.undir_adj[u]:
                    if comp[v] == -1:
                        comp[v] = cid
                        q.append(v)
            cid += 1
        return comp

    def edge_polyline_px(self, ei: int, forward: bool) -> list[tuple[float, float]]:
        e = self.edges[ei]
        pts = [(self.nodes[e["from"]]["x"], self.nodes[e["from"]]["y"])]
        pts.extend(e["mid_pts"])
        pts.append((self.nodes[e["to"]]["x"], self.nodes[e["to"]]["y"]))
        if not forward:
            pts.reverse()
        return pts

    def nearest_node(
        self,
        px: float,
        py: float,
        candidate_streets_norm: set[str] | None = None,
    ) -> int:
        pool: set[int] = set()
        if candidate_streets_norm:
            for nm in candidate_streets_norm:
                pool.update(self.nodes_by_norm_street.get(nm, ()))
        if not pool:
            pool = set(range(len(self.nodes)))
        best_n = -1
        best_d2 = float("inf")
        for n in pool:
            nd = self.nodes[n]
            d2 = (nd["x"] - px) ** 2 + (nd["y"] - py) ** 2
            if d2 < best_d2:
                best_d2 = d2
                best_n = n
        return best_n

    def route_hop(
        self,
        start_node: int,
        end_node: int,
        allowed_norm: set[str],
        preferred_norm: set[str],
    ) -> tuple[list[tuple[int, bool]], list[str]]:
        """Shortest path on directed `roads.bin`, falling back gracefully across oneway/component gaps."""
        if start_node == end_node:
            return [], []

        if self.comp_id[start_node] != self.comp_id[end_node]:
            # Cross rural component bridge directly from `end_node` (e.g. Fazenda Mambú)
            # to the nearest node in `start_node`'s component (or vice versa) without
            # looping around disconnected perimeter roads.
            if len([c for c in self.comp_id if c == self.comp_id[end_node]]) < 100:
                bridge_u = self._closest_node_in_comp(start_node, self.comp_id[start_node], end_node)
                p1, u1 = self.route_hop(start_node, bridge_u, allowed_norm, preferred_norm)
                return p1 + [(-1, True)], u1
            bridge_v = self._closest_node_in_comp(end_node, self.comp_id[end_node], start_node)
            p2, u2 = self.route_hop(bridge_v, end_node, allowed_norm, preferred_norm)
            return [(-1, True)] + p2, u2

        res = self._dijkstra(start_node, end_node, allowed_norm, preferred_norm, directed=True)
        if res is None:
            res = self._dijkstra(start_node, end_node, allowed_norm, preferred_norm, directed=False)
        if res is None:
            raise RuntimeError(f"disconnected nodes in roads.bin: {start_node} -> {end_node}")
        return res

    def _closest_node_in_comp(self, ref_node: int, target_comp: int, toward_node: int) -> int:
        tx, ty = self.nodes[toward_node]["x"], self.nodes[toward_node]["y"]
        best_n = ref_node
        best_d2 = float("inf")
        for idx, c in enumerate(self.comp_id):
            if c != target_comp:
                continue
            d2 = (self.nodes[idx]["x"] - tx) ** 2 + (self.nodes[idx]["y"] - ty) ** 2
            if d2 < best_d2:
                best_d2 = d2
                best_n = idx
        return best_n

    def _dijkstra(
        self,
        start_node: int,
        end_node: int,
        allowed_norm: set[str],
        preferred_norm: set[str],
        *,
        directed: bool,
    ) -> tuple[list[tuple[int, bool]], list[str]] | None:
        graph_adj = self.adj if directed else self.undir_adj
        dist: dict[int, float] = {start_node: 0.0}
        prev: dict[int, tuple[int, int, bool]] = {}
        pq: list[tuple[float, int]] = [(0.0, start_node)]

        while pq:
            d, u = heapq.heappop(pq)
            if d > dist.get(u, float("inf")):
                continue
            if u == end_node:
                steps: list[tuple[int, bool]] = []
                off_streets: list[str] = []
                cur = end_node
                while cur != start_node:
                    pu, ei, fwd = prev[cur]
                    steps.append((ei, fwd))
                    nm = self.edge_norm_names[ei]
                    if nm and nm not in allowed_norm:
                        raw_nm = self.names[self.edges[ei]["name_idx"]]
                        if raw_nm not in off_streets:
                            off_streets.append(raw_nm)
                    cur = pu
                steps.reverse()
                off_streets.reverse()
                return steps, off_streets

            for v, ei in graph_adj[u]:
                nm = self.edge_norm_names[ei]
                lm = max(1.0, float(self.edges[ei]["length_m"]))
                if nm in preferred_norm:
                    mult = 1.0
                elif nm in allowed_norm:
                    mult = 1.4
                elif not nm:
                    mult = 4.0
                else:
                    mult = 200.0
                nd = d + lm * mult
                if nd < dist.get(v, float("inf")):
                    dist[v] = nd
                    fwd = v == self.edges[ei]["to"]
                    prev[v] = (u, ei, fwd)
                    heapq.heappush(pq, (nd, v))
        return None


def expand_street_aliases(street_names: list[str], alias_table: dict[str, list[str]]) -> list[str]:
    out: list[str] = []
    seen: set[str] = set()
    for st in street_names:
        candidates = alias_table.get(st, [st])
        for cand in candidates:
            if cand not in seen:
                seen.add(cand)
                out.append(cand)
    return out


def route_pattern_steps(
    road_idx: RoadIndex,
    pattern: dict,
    terminals: dict,
    alias_table: dict[str, list[str]],
) -> tuple[list[tuple[int, bool]], list[tuple[float, float, float]], list[str], list[str], dict[str, float]]:
    """Route a pattern's ordered anchor waypoints and return `(steps, shape_pts, allowed_names, off_streets, checkpoint_dist)`."""
    allowed_names = expand_street_aliases(pattern["streets"], alias_table)
    allowed_norm = {norm_street(s) for s in allowed_names}

    anchors = pattern["anchors"]
    anchor_nodes: list[tuple[int, str | None]] = []
    for a in anchors:
        if "terminal" in a:
            px, py = terminals[a["terminal"]]["px"]
            tname = a["terminal"]
        else:
            px, py = a["px"]
            tname = None
        hint = a.get("street_hint")
        hint_set = {norm_street(s) for s in alias_table.get(hint, [hint])} if hint else set()
        node = road_idx.nearest_node(px, py, hint_set or allowed_norm)
        anchor_nodes.append((node, tname))

    all_steps: list[tuple[int, bool]] = []
    full_pts_px: list[tuple[float, float]] = []
    off_streets: list[str] = []
    hop_cum_px_idx: dict[str, int] = {}

    if anchor_nodes[0][1]:
        hop_cum_px_idx[anchor_nodes[0][1]] = 0

    for i in range(len(anchor_nodes) - 1):
        u, _ = anchor_nodes[i]
        v, end_term = anchor_nodes[i + 1]
        h1 = anchors[i].get("street_hint")
        h2 = anchors[i + 1].get("street_hint")
        pref: set[str] = set()
        for h in (h1, h2):
            if h:
                pref.update(norm_street(s) for s in alias_table.get(h, [h]))
        steps, hop_off = road_idx.route_hop(u, v, allowed_norm, pref)
        for nm in hop_off:
            if nm not in off_streets:
                off_streets.append(nm)
        for ei, fwd in steps:
            all_steps.append((ei, fwd))
            if ei == -1:
                # Rural disconnected jump edge between component boundaries
                continue
            seg = road_idx.edge_polyline_px(ei, fwd)
            if full_pts_px and full_pts_px[-1] == seg[0]:
                full_pts_px.extend(seg[1:])
            else:
                full_pts_px.extend(seg)
        if not full_pts_px:
            nu = road_idx.nodes[u]
            nv = road_idx.nodes[v]
            full_pts_px.extend([(nu["x"], nu["y"]), (nv["x"], nv["y"])])
        if end_term:
            # Record end of pattern separately if circular starts and ends at same terminal
            key = end_term if end_term not in hop_cum_px_idx else f"{end_term}_end"
            hop_cum_px_idx[key] = len(full_pts_px) - 1

    # Convert canvas px polyline -> (lat, lon) -> (x_px, y_px, haversine_cum_m)
    cum_m = 0.0
    shape_pts: list[tuple[float, float, float]] = []
    prev_ll: tuple[float, float] | None = None
    for x, y in full_pts_px:
        lon, lat = grid.px_to_lonlat(x, y)
        if prev_ll is not None:
            cum_m += gb.haversine_m(prev_ll[0], prev_ll[1], lat, lon)
        shape_pts.append((float(x), float(y), float(cum_m)))
        prev_ll = (lat, lon)

    checkpoint_dist: dict[str, float] = {}
    for k, pt_i in hop_cum_px_idx.items():
        checkpoint_dist[k] = shape_pts[min(pt_i, len(shape_pts) - 1)][2]

    return all_steps, shape_pts, allowed_names, off_streets, checkpoint_dist


def route_pattern_shape(
    road_idx: RoadIndex,
    pattern: dict,
    terminals: dict,
    alias_table: dict[str, list[str]],
) -> tuple[list[tuple[float, float, float]], list[str], list[str], dict[str, float]]:
    """Route a pattern's ordered anchor waypoints along its street list in `roads.bin`."""
    _, shape_pts, allowed_names, off_streets, checkpoint_dist = route_pattern_steps(
        road_idx, pattern, terminals, alias_table
    )
    return shape_pts, allowed_names, off_streets, checkpoint_dist


def place_pattern_stops(
    road_idx: RoadIndex,
    shape_pts: list[tuple[float, float, float]],
    anchors: list[dict],
    terminals: dict,
    checkpoint_dist: dict[str, float],
    stop_registry: dict[tuple, int],
    stops_list: list[dict],
) -> tuple[list[tuple[int, float]], dict[str, float]]:
    """Place terminals, matching OSM bus_stops, and ~300 m virtual stops along `shape_pts`."""
    total_m = shape_pts[-1][2]

    def register_stop(name: str, x: float, y: float, osm_id: int, stop_kind: int) -> int:
        key = (stop_kind, osm_id, round(x, 1), round(y, 1), name) if osm_id == 0 else (stop_kind, osm_id)
        existing = stop_registry.get(key)
        if existing is not None:
            return existing
        idx = len(stops_list)
        stops_list.append(
            {
                "name": name,
                "x": float(x),
                "y": float(y),
                "osm_id": int(osm_id),
                "stop_kind": int(stop_kind),
            }
        )
        stop_registry[key] = idx
        return idx

    def sample_at_m(dist_m: float) -> tuple[float, float]:
        if dist_m <= 0.0:
            return shape_pts[0][0], shape_pts[0][1]
        if dist_m >= total_m:
            return shape_pts[-1][0], shape_pts[-1][1]
        for i in range(len(shape_pts) - 1):
            ax, ay, da = shape_pts[i]
            bx, by, db = shape_pts[i + 1]
            if da <= dist_m <= db:
                t = 0.0 if db <= da else (dist_m - da) / (db - da)
                return ax + t * (bx - ax), ay + t * (by - ay)
        return shape_pts[-1][0], shape_pts[-1][1]

    fixed_stops: list[tuple[float, int]] = []
    terminal_stop_dists: dict[str, float] = {}

    # 1. Start terminal, intermediate named terminals (Rodoviária, UPA, Praça Benedito Calixto...), end terminal
    for idx_a, a in enumerate(anchors):
        tkey = a.get("terminal")
        if not tkey:
            continue
        tinfo = terminals[tkey]
        if idx_a == 0:
            d_m = 0.0
        elif idx_a == len(anchors) - 1:
            d_m = total_m
        else:
            d_m = checkpoint_dist.get(tkey, total_m * 0.5)
        sx, sy = sample_at_m(d_m)
        s_idx = register_stop(tinfo["name"], sx, sy, 0, gb.STOP_TERMINAL)
        fixed_stops.append((d_m, s_idx))
        if tkey not in terminal_stop_dists:
            terminal_stop_dists[tkey] = d_m

    # 2. Match any of the 15 OSM `highway=bus_stop` signals near the routed polyline
    for sig in road_idx.osm_bus_stops:
        d_m, _, err_px = gb.project_point_onto_shape_monotone(sig["x"], sig["y"], shape_pts, 0)
        if err_px <= OSM_STOP_MATCH_MAX_PX:
            s_idx = register_stop(
                f"Ponto OSM #{sig['osm_id']}",
                sig["x"],
                sig["y"],
                sig["osm_id"],
                gb.STOP_OSM,
            )
            fixed_stops.append((d_m, s_idx))

    fixed_stops.sort(key=lambda item: item[0])

    # Deduplicate co-located fixed stops within 25 m while keeping terminal kinds first
    # and preserving any co-located OSM bus_stop id.
    merged_fixed: list[tuple[float, int]] = []
    for d_m, s_idx in fixed_stops:
        if merged_fixed and abs(d_m - merged_fixed[-1][0]) < 25.0:
            prev_idx = merged_fixed[-1][1]
            prev_stop = stops_list[prev_idx]
            cur_stop = stops_list[s_idx]
            if cur_stop["stop_kind"] == gb.STOP_TERMINAL and prev_stop["stop_kind"] != gb.STOP_TERMINAL:
                if prev_stop["osm_id"] and not cur_stop["osm_id"]:
                    cur_stop["osm_id"] = prev_stop["osm_id"]
                merged_fixed[-1] = (d_m, s_idx)
            elif cur_stop["osm_id"] and not prev_stop["osm_id"]:
                prev_stop["osm_id"] = cur_stop["osm_id"]
            continue
        merged_fixed.append((d_m, s_idx))

    # 3. Fill intervals between fixed stops with virtual stops spaced ~300 m apart
    final_stops: list[tuple[int, float]] = []
    for i, (d_cur, s_cur) in enumerate(merged_fixed):
        final_stops.append((s_cur, d_cur))
        if i + 1 < len(merged_fixed):
            d_next = merged_fixed[i + 1][0]
            span = d_next - d_cur
            if span > VIRTUAL_STOP_SPACING_M * 1.35:
                n_segments = max(2, round(span / VIRTUAL_STOP_SPACING_M))
                step = span / n_segments
                for k in range(1, n_segments):
                    vd = d_cur + k * step
                    vx, vy = sample_at_m(vd)
                    v_idx = register_stop("Parada municipal", vx, vy, 0, gb.STOP_VIRTUAL)
                    final_stops.append((v_idx, vd))

    # Guarantee strictly non-decreasing distances
    out: list[tuple[int, float]] = []
    prev_d = -1.0
    for s_idx, dm in final_stops:
        dm_clamped = max(prev_d, min(total_m, dm))
        out.append((s_idx, dm_clamped))
        prev_d = dm_clamped
    return out, terminal_stop_dists


def build_municipal(
    spec_path: pathlib.Path = DEFAULT_SPEC,
    roads_path: pathlib.Path = DEFAULT_ROADS,
    *,
    gtfs_zip_out: pathlib.Path | None = None,
) -> tuple[dict, dict]:
    spec = json.loads(spec_path.read_text(encoding="utf-8"))
    roads = br.decode_binary(roads_path.read_bytes())
    road_idx = RoadIndex(roads)
    alias_table: dict[str, list[str]] = spec["street_aliases"]
    terminals: dict = spec["terminals"]

    routes_bin: list[dict] = []
    shapes_bin: list[list[tuple[float, float, float]]] = []
    stops_bin: list[dict] = []
    stop_registry: dict[tuple, int] = {}
    patterns_bin: list[dict] = []
    trips_bin: list[dict] = []

    line_pattern_meta: dict[tuple[str, str], dict] = {}
    osm_matched_ids: set[int] = set()
    route_reports: list[dict] = []

    # First pass: resolve geometries (allowing copy_patterns_from like Line 29 copying Line 06)
    patterns_by_line = {}
    for line in spec["lines"]:
        if "patterns" in line:
            patterns_by_line[line["short_name"]] = line["patterns"]

    for r_idx, line in enumerate(spec["lines"]):
        short = line["short_name"]
        pats = line.get("patterns") or patterns_by_line[line["copy_patterns_from"]]
        all_line_streets: list[str] = []
        seen_st: set[str] = set()
        for pk, pdef in pats.items():
            shape_pts, allowed_names, off_streets, cp_dist = route_pattern_shape(
                road_idx, pdef, terminals, alias_table
            )
            for s in allowed_names:
                if s not in seen_st:
                    seen_st.add(s)
                    all_line_streets.append(s)
            pat_stops, term_dists = place_pattern_stops(
                road_idx,
                shape_pts,
                pdef["anchors"],
                terminals,
                cp_dist,
                stop_registry,
                stops_bin,
            )
            for s_idx, _ in pat_stops:
                oid = stops_bin[s_idx]["osm_id"]
                if oid:
                    osm_matched_ids.add(oid)
            sh_idx = len(shapes_bin)
            shapes_bin.append(shape_pts)
            p_idx = len(patterns_bin)
            patterns_bin.append({"shape_idx": sh_idx, "stops": pat_stops})
            line_pattern_meta[(short, pk)] = {
                "route_idx": r_idx,
                "pattern_idx": p_idx,
                "total_m": shape_pts[-1][2],
                "pdf_km": pdef["pdf_km"],
                "direction_id": pdef["direction_id"],
                "headsign": pdef["headsign"],
                "checkpoint_terminal": pdef.get("checkpoint_terminal"),
                "checkpoint_dist_m": term_dists.get(pdef.get("checkpoint_terminal") or ""),
                "pat_stops": pat_stops,
            }
            route_reports.append(
                {
                    "line": short,
                    "pattern": pk,
                    "routed_km": round(shape_pts[-1][2] / 1000.0, 2),
                    "pdf_km": pdef["pdf_km"],
                    "stops": len(pat_stops),
                    "off_streets": off_streets,
                }
            )

        routes_bin.append(
            {
                "short_name": short,
                "long_name": line["long_name"],
                "agency": spec["agency"]["agency_name"],
                "style": int(line.get("style", 1)),
                "allowed_streets": all_line_streets,
            }
        )

    # Second pass: compute trip schedules respecting fleet cycle times and PDF checkpoints
    service_defs = [
        ("wd", gb.SERVICE_WD, "WD"),
        ("sat", gb.SERVICE_SAT, "SAT"),
        ("sun", gb.SERVICE_SUN, "SUN"),
    ]
    fleet_map = {l["short_name"]: int(l.get("fleet", 0)) for l in spec["lines"]}

    # Pre-collect sorted departure times per fleet pool & service day so 1/2-vehicle lines
    # cap trip duration cleanly to avoid phantom overlapping vehicles exceeding operational fleet.
    for cal_key, smask, cal_id in service_defs:
        pool_deps: dict[str, list[int]] = {}
        for line in spec["lines"]:
            pool = line.get("shared_fleet_with") or line["short_name"]
            for pk, entries in line["schedules"].get(cal_key, {}).items():
                for item in entries:
                    hhmm = item[0] if isinstance(item, list) else item
                    pool_deps.setdefault(pool, []).append(gb.parse_hms_s(hhmm))
        for pool in pool_deps:
            pool_deps[pool].sort()

        for line in spec["lines"]:
            short = line["short_name"]
            pool = line.get("shared_fleet_with") or short
            fleet = max(1, fleet_map.get(pool, 1))
            sched = line["schedules"].get(cal_key, {})

            # Pair departures inside the fleet pool to estimate maximum non-overlapping cycle
            deps_all = pool_deps.get(pool, [])

            for pk, entries in sched.items():
                meta = line_pattern_meta[(short, pk)]
                total_m = max(100.0, meta["total_m"])
                pat_stops = meta["pat_stops"]
                cp_m = meta["checkpoint_dist_m"]

                for seq_n, entry in enumerate(entries):
                    if isinstance(entry, list):
                        dep_str, cp_str = entry[0], entry[1]
                    else:
                        dep_str, cp_str = entry, None
                    dep_s = gb.parse_hms_s(dep_str)

                    # Find when the same vehicle slot departs next (`idx + fleet`)
                    max_dur_s = round(total_m / (CRUISE_KMH / 3.6))
                    # Look up same-pool `fleet`-th subsequent departure for turnaround bound
                    try:
                        pos_i = deps_all.index(dep_s)
                    except ValueError:
                        pos_i = -1
                    if 0 <= pos_i and pos_i + fleet < len(deps_all):
                        gap_s = deps_all[pos_i + fleet] - dep_s
                        if gap_s > MIN_RECOVERY_S + 300:
                            # If PDF gives >=35 min before next vehicle turnaround on a short-distance
                            # suburban route (e.g. Line 13 Cabucu 07:00 -> 07:40), use a ~16 km/h floor
                            # unless 20 km/h already exceeds the turnaround gap.
                            rural_slow_s = round(total_m / (15.5 / 3.6))
                            if rural_slow_s <= gap_s - MIN_RECOVERY_S:
                                max_dur_s = rural_slow_s
                            else:
                                max_dur_s = min(max_dur_s, gap_s - MIN_RECOVERY_S)

                    stop_times: list[tuple[int, int]] = []
                    if cp_str and cp_m and 0.0 < cp_m < total_m:
                        cp_s = gb.parse_hms_s(cp_str)
                        if cp_s > dep_s:
                            outbound_s = cp_s - dep_s
                            # Return leg finishes within `max_dur_s` (or proportional speed, >= 12m)
                            rem_m = total_m - cp_m
                            ret_default = round(rem_m / (CRUISE_KMH / 3.6))
                            inbound_s = max(600, min(ret_default, max(600, max_dur_s - outbound_s)))
                            for _, sd_m in pat_stops:
                                if sd_m <= cp_m:
                                    t_s = dep_s + round(outbound_s * (sd_m / cp_m))
                                else:
                                    t_s = cp_s + round(inbound_s * ((sd_m - cp_m) / rem_m))
                                stop_times.append((t_s, t_s))
                        else:
                            cp_str = None

                    if not stop_times:
                        dur_s = max(480, max_dur_s)
                        for _, sd_m in pat_stops:
                            t_s = dep_s + round(dur_s * (sd_m / total_m))
                            stop_times.append((t_s, t_s))

                    trips_bin.append(
                        {
                            "trip_id": f"mun_{short}_{cal_id}_{pk}_{seq_n}",
                            "headsign": meta["headsign"],
                            "route_idx": meta["route_idx"],
                            "pattern_idx": meta["pattern_idx"],
                            "service_mask": smask,
                            "direction_id": meta["direction_id"],
                            "stop_times": stop_times,
                        }
                    )

    feed = {
        "header_comment": (
            f"municipal; effective={spec['effective_date']}; {spec['agency']['agency_name']}"
        ),
        "kind": gb.KIND_MUNICIPAL,
        "routes": routes_bin,
        "shapes": shapes_bin,
        "stops": stops_bin,
        "patterns": patterns_bin,
        "trips": trips_bin,
    }

    if gtfs_zip_out is not None:
        _export_gtfs_zip(gtfs_zip_out, spec, feed)

    active_0730_wd: Counter[str] = Counter()
    probe_s = 7 * 3600 + 30 * 60
    for tr in trips_bin:
        if not (tr["service_mask"] & gb.SERVICE_WD):
            continue
        t0 = tr["stop_times"][0][1]
        t1 = tr["stop_times"][-1][0]
        if t0 <= probe_s <= t1:
            active_0730_wd[routes_bin[tr["route_idx"]]["short_name"]] += 1

    summary = {
        "effective_date": spec["effective_date"],
        "lines": len(routes_bin),
        "shapes": len(shapes_bin),
        "stops": len(stops_bin),
        "osm_stops_matched": len(osm_matched_ids),
        "osm_stops_total": len(road_idx.osm_bus_stops),
        "trips": len(trips_bin),
        "active_0730_wd": dict(sorted(active_0730_wd.items())),
        "active_0730_wd_total": sum(active_0730_wd.values()),
        "route_reports": route_reports,
    }
    return feed, summary


def _export_gtfs_zip(path: pathlib.Path, spec: dict, feed: dict) -> None:
    cals = [
        {
            "service_id": "WD", "monday": "1", "tuesday": "1", "wednesday": "1",
            "thursday": "1", "friday": "1", "saturday": "0", "sunday": "0",
            "start_date": "20251201", "end_date": "20261231",
        },
        {
            "service_id": "SAT", "monday": "0", "tuesday": "0", "wednesday": "0",
            "thursday": "0", "friday": "0", "saturday": "1", "sunday": "0",
            "start_date": "20251201", "end_date": "20261231",
        },
        {
            "service_id": "SUN", "monday": "0", "tuesday": "0", "wednesday": "0",
            "thursday": "0", "friday": "0", "saturday": "0", "sunday": "1",
            "start_date": "20251201", "end_date": "20261231",
        },
    ]
    routes_rows = [
        {
            "route_id": r["short_name"],
            "agency_id": spec["agency"]["agency_id"],
            "route_short_name": r["short_name"],
            "route_long_name": r["long_name"],
            "route_type": "3",
        }
        for r in feed["routes"]
    ]
    stops_rows = []
    for i, s in enumerate(feed["stops"]):
        lon, lat = grid.px_to_lonlat(s["x"], s["y"])
        stops_rows.append(
            {
                "stop_id": f"mstop_{i}",
                "stop_name": s["name"],
                "stop_lat": f"{lat:.6f}",
                "stop_lon": f"{lon:.6f}",
            }
        )
    shapes_rows = []
    for sh_i, pts in enumerate(feed["shapes"]):
        for seq, (x, y, dist_m) in enumerate(pts, start=1):
            lon, lat = grid.px_to_lonlat(x, y)
            shapes_rows.append(
                {
                    "shape_id": f"mshape_{sh_i}",
                    "shape_pt_lat": f"{lat:.6f}",
                    "shape_pt_lon": f"{lon:.6f}",
                    "shape_pt_sequence": str(seq),
                    "shape_dist_traveled": f"{dist_m:.1f}",
                }
            )
    trips_rows = []
    stop_times_rows = []
    for tr in feed["trips"]:
        svc = "WD" if tr["service_mask"] == gb.SERVICE_WD else ("SAT" if tr["service_mask"] == gb.SERVICE_SAT else "SUN")
        pat = feed["patterns"][tr["pattern_idx"]]
        trips_rows.append(
            {
                "route_id": feed["routes"][tr["route_idx"]]["short_name"],
                "service_id": svc,
                "trip_id": tr["trip_id"],
                "trip_headsign": tr["headsign"],
                "direction_id": str(tr["direction_id"]),
                "shape_id": f"mshape_{pat['shape_idx']}",
            }
        )
        for seq, ((s_idx, _), (arr_s, dep_s)) in enumerate(zip(pat["stops"], tr["stop_times"]), start=1):
            stop_times_rows.append(
                {
                    "trip_id": tr["trip_id"],
                    "arrival_time": gb.fmt_hms(arr_s),
                    "departure_time": gb.fmt_hms(dep_s),
                    "stop_id": f"mstop_{s_idx}",
                    "stop_sequence": str(seq),
                }
            )
    gb.write_gtfs_zip(
        path,
        agency=spec["agency"],
        calendars=cals,
        feed_info={
            "feed_publisher_name": spec["agency"]["agency_name"],
            "feed_publisher_url": spec["agency"]["agency_url"],
            "feed_lang": "pt",
            "feed_start_date": "20251201",
            "feed_end_date": "20261231",
            "feed_version": spec["effective_date"],
        },
        routes=routes_rows,
        stops=stops_rows,
        trips=trips_rows,
        stop_times=stop_times_rows,
        shapes_rows=shapes_rows,
    )


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--spec", default=str(DEFAULT_SPEC))
    ap.add_argument("--roads", default=str(DEFAULT_ROADS))
    ap.add_argument("--out", required=True, help="output compact binary path (crates/server/data/buses_municipal.bin)")
    ap.add_argument("--gtfs-zip", default=None, help="optional output path for municipal GTFS .zip")
    ap.add_argument("--strict-streets", action="store_true", help="fail if any named street outside a line's street list is used")
    args = ap.parse_args()

    gtfs_out = pathlib.Path(args.gtfs_zip) if args.gtfs_zip else None
    feed, summary = build_municipal(
        spec_path=pathlib.Path(args.spec),
        roads_path=pathlib.Path(args.roads),
        gtfs_zip_out=gtfs_out,
    )
    blob = gb.encode_binary(feed)
    out = pathlib.Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(blob)

    for rep in summary["route_reports"]:
        off = f" OFF_STREETS={rep['off_streets']}" if rep["off_streets"] else ""
        print(
            f"  {rep['line']:5s} {rep['pattern']:10s}: routed={rep['routed_km']:5.2f}km (pdf={rep['pdf_km']:5.2f}km) stops={rep['stops']:3d}{off}"
        )

    print(
        f"municipal buses: {summary['lines']} lines, {summary['shapes']} patterns, "
        f"{summary['stops']} stops (OSM {summary['osm_stops_matched']}/{summary['osm_stops_total']}), "
        f"{summary['trips']} trips, 07:30 WD active={summary['active_0730_wd_total']} ({summary['active_0730_wd']}), "
        f"{len(blob) / 1024:.1f} KiB -> {out}"
    )

    if args.strict_streets:
        bad = [r for r in summary["route_reports"] if r["off_streets"]]
        if bad:
            sys.exit(f"off-list streets detected in strict mode: {bad}")


if __name__ == "__main__":
    main()
