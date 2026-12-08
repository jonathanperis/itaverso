#!/usr/bin/env python3
"""Unit tests for tools/roads/build_roads.py."""

import http.server
import json
import pathlib
import sys
import tempfile
import threading
import unittest
from unittest import mock

HERE = pathlib.Path(__file__).resolve().parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

import build_roads  # noqa: E402


class _MockHandler(http.server.BaseHTTPRequestHandler):
    routes: dict[str, bytes] = {}

    def do_GET(self) -> None:  # noqa: N802
        payload = self.routes.get(self.path)
        if payload is None:
            self.send_response(404)
            self.end_headers()
            return
        self.send_response(200)
        self.send_header("Content-Type", "application/octet-stream")
        self.end_headers()
        self.wfile.write(payload)

    def log_message(self, format: str, *args: object) -> None:
        return


def _start_server(routes: dict[str, bytes]) -> tuple[http.server.ThreadingHTTPServer, str]:
    handler = type("RoadsHandler", (_MockHandler,), {"routes": dict(routes)})
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    host, port = server.server_address
    return server, f"http://{host}:{port}"


def _sample_osm() -> dict:
    # A small intersection graph near Igreja Matriz (-46.78859, -24.18321):
    # - Way 10: two-way residential street (nodes 1 -> 2 -> 3), stop sign at node 2 (interior)
    # - Way 11: one-way tertiary street (nodes 3 -> 4 -> 5), traffic signal at node 3 (intersection)
    # - Way 12: reverse one-way=-1 residential (nodes 1 -> 5 -> 6), roundabout link
    # - Way 13: roundabout closed ring (nodes 4 -> 7 -> 8 -> 4)
    # - Off-way bus stop node 900 near way 11, non-drivable footway way 99
    return {
        "osm3s": {"timestamp_osm_base": "2026-12-08T00:00:00Z"},
        "elements": [
            {"type": "node", "id": 1, "lon": -46.78859, "lat": -24.18321},
            {
                "type": "node",
                "id": 2,
                "lon": -46.78800,
                "lat": -24.18321,
                "tags": {"highway": "stop"},
            },
            {
                "type": "node",
                "id": 3,
                "lon": -46.78750,
                "lat": -24.18321,
                "tags": {"highway": "traffic_signals"},
            },
            {"type": "node", "id": 4, "lon": -46.78750, "lat": -24.18380},
            {"type": "node", "id": 5, "lon": -46.78859, "lat": -24.18380},
            {"type": "node", "id": 6, "lon": -46.78900, "lat": -24.18380},
            {"type": "node", "id": 7, "lon": -46.78730, "lat": -24.18390},
            {"type": "node", "id": 8, "lon": -46.78740, "lat": -24.18410},
            {
                "type": "node",
                "id": 900,
                "lon": -46.78800,
                "lat": -24.18384,
                "tags": {"highway": "bus_stop"},
            },
            {
                "type": "node",
                "id": 901,
                "lon": -46.78780,
                "lat": -24.18321,
                "tags": {"highway": "crossing"},
            },
            {
                "type": "way",
                "id": 10,
                "nodes": [1, 2, 3],
                "tags": {"highway": "residential", "name": "Rua Cunha Moreira"},
            },
            {
                "type": "way",
                "id": 11,
                "nodes": [3, 4, 5],
                "tags": {
                    "highway": "tertiary",
                    "oneway": "yes",
                    "maxspeed": "40",
                    "lanes": "2",
                    "name": "Rua João Mariano",
                },
            },
            {
                "type": "way",
                "id": 12,
                "nodes": [1, 5, 6],
                "tags": {
                    "highway": "residential",
                    "oneway": "-1",
                    "maxspeed": "30 km/h",
                    "name": "Avenida Condessa de Vimieiros",
                },
            },
            {
                "type": "way",
                "id": 13,
                "nodes": [4, 7, 8, 4],
                "tags": {"highway": "tertiary", "junction": "roundabout"},
            },
            {
                "type": "way",
                "id": 99,
                "nodes": [1, 6],
                "tags": {"highway": "footway", "name": "Calçadão"},
            },
        ],
    }


class BuildRoadsTest(unittest.TestCase):
    def test_tag_parsers_and_defaults(self) -> None:
        self.assertEqual(build_roads.parse_oneway({}, "residential"), "both")
        self.assertEqual(build_roads.parse_oneway({}, "motorway"), "forward")
        self.assertEqual(build_roads.parse_oneway({"junction": "roundabout"}, "tertiary"), "forward")
        self.assertEqual(build_roads.parse_oneway({"oneway": "no", "junction": "roundabout"}, "tertiary"), "both")
        self.assertEqual(build_roads.parse_oneway({"oneway": "-1"}, "residential"), "reverse")

        self.assertEqual(build_roads.parse_maxspeed_kmh({"maxspeed": "60"}, "residential"), 60)
        self.assertEqual(build_roads.parse_maxspeed_kmh({"maxspeed": "40 km/h"}, "residential"), 40)
        self.assertEqual(build_roads.parse_maxspeed_kmh({"maxspeed": "30 mph"}, "residential"), 48)
        self.assertEqual(build_roads.parse_maxspeed_kmh({"maxspeed": "BR:urban"}, "trunk"), 80)
        self.assertEqual(build_roads.parse_maxspeed_kmh({}, "residential"), 30)

        self.assertEqual(build_roads.parse_lanes({"lanes": "3"}, "primary", True, False), 3)
        self.assertEqual(build_roads.parse_lanes({}, "trunk_link", True, False), 1)
        self.assertEqual(build_roads.parse_lanes({}, "residential", False, False), 2)

        self.assertTrue(build_roads.is_drivable_way({"highway": "residential"}))
        self.assertFalse(build_roads.is_drivable_way({"highway": "footway"}))
        self.assertFalse(build_roads.is_drivable_way({"highway": "service", "area": "yes"}))
        self.assertFalse(build_roads.is_drivable_way({"highway": "residential", "access": "no"}))
        self.assertFalse(build_roads.is_drivable_way({"highway": "residential", "motor_vehicle": "no"}))

    def test_build_graph_splits_intersections_projects_and_roundtrips_binary(self) -> None:
        graph = build_roads.build_graph(_sample_osm())
        # Footway 99 must be excluded -> 4 drivable ways
        self.assertEqual(graph["way_ids"], [10, 11, 12, 13])

        # Way 12 splits at node 5 (shared with way 11) and is reversed (oneway=-1):
        # original [1, 5, 6] -> reversed segments [6 -> 5] and [5 -> 1].
        node_by_osm = {n["osm_id"]: idx for idx, n in enumerate(graph["nodes"])}
        self.assertIn(1, node_by_osm)
        self.assertIn(3, node_by_osm)
        self.assertIn(4, node_by_osm)
        self.assertIn(5, node_by_osm)
        self.assertIn(6, node_by_osm)
        # Interior shape node 2 (only in way 10) is NOT a split node
        self.assertNotIn(2, node_by_osm)

        # Matriz node 1 projects to canvas px (0, 0)
        n1 = graph["nodes"][node_by_osm[1]]
        self.assertAlmostEqual(n1["x"], 0.0, places=2)
        self.assertAlmostEqual(n1["y"], 0.0, places=2)

        # Check way 12 split edges are reversed (6 -> 5, 5 -> 1) and oneway=True
        w12_edges = [e for e in graph["edges"] if graph["way_ids"][e["way_idx"]] == 12]
        self.assertEqual(
            [(graph["nodes"][e["from"]]["osm_id"], graph["nodes"][e["to"]]["osm_id"]) for e in w12_edges],
            [(6, 5), (5, 1)],
        )
        self.assertTrue(all(e["oneway"] for e in w12_edges))
        self.assertEqual(w12_edges[0]["maxspeed"], 30)

        # Check way 13 roundabout flag & implicit oneway
        w13_edges = [e for e in graph["edges"] if graph["way_ids"][e["way_idx"]] == 13]
        self.assertEqual(len(w13_edges), 1)
        self.assertTrue(w13_edges[0]["roundabout"])
        self.assertTrue(w13_edges[0]["oneway"])
        self.assertEqual(len(w13_edges[0]["mid_pts"]), 2)

        # All 4 signal/stop/bus_stop/crossing nodes attached to valid edges
        sigs = {s["osm_id"]: s for s in graph["signals"]}
        self.assertEqual(set(sigs.keys()), {2, 3, 900, 901})
        self.assertEqual(sigs[2]["kind_idx"], build_roads.SIGNAL_INDEX["stop"])
        self.assertEqual(sigs[3]["kind_idx"], build_roads.SIGNAL_INDEX["traffic_signals"])
        self.assertEqual(sigs[900]["kind_idx"], build_roads.SIGNAL_INDEX["bus_stop"])
        self.assertEqual(sigs[901]["kind_idx"], build_roads.SIGNAL_INDEX["crossing"])
        # Bus stop 900 snapped onto way 11 (node 4 -> 5)
        self.assertEqual(graph["way_ids"][graph["edges"][sigs[900]["edge_idx"]]["way_idx"]], 11)
        # Crossing 901 snapped onto way 10
        self.assertEqual(graph["way_ids"][graph["edges"][sigs[901]["edge_idx"]]["way_idx"]], 10)
        # Traffic signal 3 sits at split node 3
        self.assertEqual(sigs[3]["node_idx"], node_by_osm[3])

        # Round-trip binary encode -> decode
        blob = build_roads.encode_binary(graph)
        decoded = build_roads.decode_binary(blob)
        self.assertEqual(decoded["way_ids"], graph["way_ids"])
        self.assertEqual(decoded["names"], graph["names"])
        self.assertEqual(len(decoded["nodes"]), len(graph["nodes"]))
        self.assertEqual(len(decoded["edges"]), len(graph["edges"]))
        self.assertEqual(len(decoded["signals"]), len(graph["signals"]))
        for a, b in zip(graph["edges"], decoded["edges"]):
            self.assertEqual(a["from"], b["from"])
            self.assertEqual(a["to"], b["to"])
            self.assertEqual(a["way_idx"], b["way_idx"])
            self.assertEqual(a["name_idx"], b["name_idx"])
            self.assertEqual(a["class_idx"], b["class_idx"])
            self.assertEqual(a["oneway"], b["oneway"])
            self.assertEqual(a["roundabout"], b["roundabout"])
            self.assertEqual(a["maxspeed"], b["maxspeed"])
            self.assertEqual(a["lanes"], b["lanes"])
            self.assertEqual(len(a["mid_pts"]), len(b["mid_pts"]))

    def test_main_uses_offline_cache_and_fallback_url(self) -> None:
        sample_blob = build_roads.encode_binary(build_roads.build_graph(_sample_osm()))
        server, base = _start_server({"/roads.bin": sample_blob})
        try:
            with tempfile.TemporaryDirectory() as tmp:
                tmp_path = pathlib.Path(tmp)
                out = tmp_path / "roads.bin"
                with mock.patch.object(build_roads, "CACHE", tmp_path / "cache"), mock.patch.object(
                    sys, "argv", ["build_roads.py", "--out", str(out), "--offline", "--fallback-url", f"{base}/roads.bin"]
                ):
                    build_roads.main()
                self.assertEqual(out.read_bytes(), sample_blob)

                # Now seed cache and build in offline mode without network
                cache_dir = tmp_path / "cache2"
                cache_dir.mkdir(parents=True)
                with mock.patch.object(build_roads, "CACHE", cache_dir):
                    cpath = build_roads.cache_path_for(build_roads.OVERPASS, build_roads.OVERPASS_QUERY)
                cpath.write_text(json.dumps(_sample_osm()), encoding="utf-8")
                out2 = tmp_path / "roads2.bin"
                with mock.patch.object(build_roads, "CACHE", cache_dir), mock.patch.object(
                    sys, "argv", ["build_roads.py", "--out", str(out2), "--offline"]
                ):
                    build_roads.main()
                decoded = build_roads.decode_binary(out2.read_bytes())
                self.assertEqual(len(decoded["way_ids"]), 4)
        finally:
            server.shutdown()
            server.server_close()


if __name__ == "__main__":
    unittest.main()
