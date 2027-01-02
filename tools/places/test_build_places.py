#!/usr/bin/env python3
"""Unit tests for Overpass fallback behavior in build_places.py."""

import copy
import http.server
import json
import pathlib
import random
import sys
import tempfile
import threading
import unittest
from unittest import mock

HERE = pathlib.Path(__file__).resolve().parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

import build_places  # noqa: E402


class _MockBundleHandler(http.server.BaseHTTPRequestHandler):
    routes: dict[str, bytes] = {}

    def do_GET(self) -> None:  # noqa: N802
        payload = self.routes.get(self.path)
        if payload is None:
            self.send_response(404)
            self.end_headers()
            return
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(payload)

    def log_message(self, format: str, *args: object) -> None:
        return


def _start_server(routes: dict[str, bytes]) -> tuple[http.server.ThreadingHTTPServer, str]:
    handler = type("BundleHandler", (_MockBundleHandler,), {"routes": dict(routes)})
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    host, port = server.server_address
    return server, f"http://{host}:{port}"


class BuildPlacesFallbackTest(unittest.TestCase):
    def test_fetch_fallback_places_writes_bundle_and_prunes_stale(self) -> None:
        routes = {
            "/places/index.json": json.dumps(
                {"v": 1, "region": 2048, "osm": "2026-12-03T07:42:58Z", "regions": ["1_2"]}
            ).encode(),
            "/places/ids.json": json.dumps({"way/1": "1_2"}).encode(),
            "/places/search.json": json.dumps({"v": 1, "f": [], "list": []}).encode(),
            "/places/c/1_2.json": json.dumps({"f": [{"id": "way/1"}]}).encode(),
        }
        server, base = _start_server(routes)
        try:
            with tempfile.TemporaryDirectory() as tmp:
                out = pathlib.Path(tmp) / "out"
                stale_dir = out / "c"
                stale_dir.mkdir(parents=True)
                (stale_dir / "9_9.json").write_text("{}", encoding="utf-8")

                build_places.fetch_fallback_places(f"{base}/places/", out, reason="HTTP Error 502")

                self.assertEqual(json.loads((out / "ids.json").read_text(encoding="utf-8")), {"way/1": "1_2"})
                self.assertEqual(json.loads((out / "c" / "1_2.json").read_text(encoding="utf-8")), {"f": [{"id": "way/1"}]})
                self.assertTrue((out / "index.json").is_file())
                self.assertTrue((out / "search.json").is_file())
                self.assertFalse((stale_dir / "9_9.json").exists())
        finally:
            server.shutdown()
            server.server_close()

    def test_fetch_fallback_places_rejects_invalid_region_key(self) -> None:
        routes = {
            "/places/index.json": json.dumps({"v": 1, "regions": ["../evil"]}).encode(),
        }
        server, base = _start_server(routes)
        try:
            with tempfile.TemporaryDirectory() as tmp:
                out = pathlib.Path(tmp) / "out"
                with self.assertRaises(ValueError):
                    build_places.fetch_fallback_places(f"{base}/places", out)
                self.assertFalse(out.exists())
        finally:
            server.shutdown()
            server.server_close()

    def test_fetch_fallback_places_rejects_non_http_scheme(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out = pathlib.Path(tmp) / "out"
            with self.assertRaises(ValueError):
                build_places.fetch_fallback_places("file:///etc/passwd", out)
            self.assertFalse(out.exists())

    def test_main_uses_fallback_on_offline_system_exit(self) -> None:
        routes = {
            "/index.json": json.dumps({"v": 1, "region": 2048, "osm": "2026-12-03T07:42:58Z", "regions": ["1_2"]}).encode(),
            "/ids.json": json.dumps({"node/1": "1_2"}).encode(),
            "/search.json": json.dumps({"v": 1, "f": [], "list": []}).encode(),
            "/c/1_2.json": json.dumps({"f": [{"id": "node/1"}]}).encode(),
        }
        server, base = _start_server(routes)
        try:
            with tempfile.TemporaryDirectory() as tmp:
                tmp_path = pathlib.Path(tmp)
                out = tmp_path / "places"
                with mock.patch.object(build_places, "CACHE", tmp_path / "cache"), mock.patch.object(
                    sys, "argv", ["build_places.py", "--out", str(out), "--offline", "--fallback-url", base]
                ):
                    build_places.main()
                self.assertEqual(json.loads((out / "c" / "1_2.json").read_text(encoding="utf-8")), {"f": [{"id": "node/1"}]})
        finally:
            server.shutdown()
            server.server_close()

    def test_discover_art_and_resolve_only_when_present_on_disk(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            art_dir = pathlib.Path(tmp) / "art"
            lm_dir = art_dir / "landmarks" / "matriz-santana"
            cut_dir = art_dir / "cutouts"
            lm_dir.mkdir(parents=True)
            cut_dir.mkdir(parents=True)
            for name in ("L0.webp", "L1.webp", "L2.webp", "thumb.webp"):
                (lm_dir / name).write_bytes(b"RIFF")
            for name in ("plane-heli.webp", "plane-heli-thumb.webp"):
                (cut_dir / name).write_bytes(b"RIFF")

            featured = json.loads((HERE / "featured.json").read_text(encoding="utf-8"))
            by_key, cutouts = build_places.discover_art(art_dir, featured)
            self.assertIn("landmarks/matriz-santana", by_key)
            self.assertEqual(by_key["landmarks/matriz-santana"]["l"], ["L0", "L1", "L2"])
            self.assertEqual(cutouts, ["plane-heli"])

            resolved = build_places.resolve_art_for_entry("w444654386", ["Igreja Matriz"], featured, by_key)
            self.assertIsNotNone(resolved)
            self.assertEqual(resolved["s"], "matriz-santana")
            self.assertEqual(resolved["t"], "art/landmarks/matriz-santana/thumb.webp")

            missing = build_places.resolve_art_for_entry("w999", ["Lugar Inexistente"], featured, by_key)
            self.assertIsNone(missing)

            empty_art, empty_cuts = build_places.discover_art(pathlib.Path(tmp) / "absent", featured)
            self.assertEqual(empty_art, {})
            self.assertEqual(empty_cuts, [])


def _brute_force_attach(buildings, points):
    for f in buildings:
        f["_area"] = abs(sum(build_places.ring_area(r) for r in f["g"][:1]))
        xs = [x for r in f["g"] for x, _ in r]
        ys = [y for r in f["g"] for _, y in r]
        f["_bb"] = (min(xs), min(ys), max(xs), max(ys))
    kept = []
    for p in points:
        x, y = p["p"]
        host = None
        for f in buildings:
            bb = f["_bb"]
            if bb[0] <= x <= bb[2] and bb[1] <= y <= bb[3] and build_places.in_rings((x, y), f["g"]):
                if host is None or f["_area"] < host["_area"]:
                    host = f
        if host and "n" not in host and "t" not in host:
            for k in ("n", "t", "a", "s", "q"):
                if k in p and k not in host:
                    host[k] = p[k]
            host.setdefault("m", []).append(p["id"])
        else:
            kept.append(p)
    return kept


def _rect_ring(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


class AttachPoisToBuildingsTest(unittest.TestCase):
    def _assert_matches_brute_force(self, buildings, points):
        ref_buildings = copy.deepcopy(buildings)
        ref_points = copy.deepcopy(points)
        opt_buildings = copy.deepcopy(buildings)
        opt_points = copy.deepcopy(points)

        ref_kept = _brute_force_attach(ref_buildings, ref_points)
        opt_kept = build_places.attach_pois_to_buildings(opt_buildings, opt_points)

        self.assertEqual(opt_buildings, ref_buildings)
        self.assertEqual(opt_kept, ref_kept)

    def test_overlapping_nested_holes_boundaries_and_tie_breaking(self):
        outer_courtyard = {
            "id": "w1",
            "g": [_rect_ring(0, 0, 600, 600), _rect_ring(200, 200, 400, 400)],
        }
        inner_courtyard_hut = {
            "id": "w2",
            "g": [_rect_ring(250, 250, 310, 310)],
        }
        nested_named = {
            "id": "w3",
            "n": "Already Named",
            "g": [_rect_ring(50, 50, 120, 120)],
        }
        tie_a = {
            "id": "w4",
            "g": [_rect_ring(-300, -100, -200, 0)],
        }
        tie_b = {
            "id": "w5",
            "g": [_rect_ring(-280, -80, -180, 20)],
        }
        boundary_bldg = {
            "id": "w6",
            "g": [_rect_ring(256, 512, 512, 768)],
        }

        points = [
            {"id": "n1", "p": [280, 280], "n": "Hut POI", "t": "amenity=cafe"},
            {"id": "n2", "p": [220, 220], "n": "In Hole Only", "t": "shop=bakery"},
            {"id": "n3", "p": [80, 80], "n": "Inside Named", "t": "shop=books"},
            {"id": "n4", "p": [20, 20], "n": "Outer Card 1", "t": "amenity=school", "a": "Rua A, 1"},
            {"id": "n5", "p": [30, 30], "n": "Outer Card 2", "t": "amenity=clinic", "s": "Centro", "q": "Q123"},
            {"id": "n6", "p": [-256, -50], "n": "Tie Winner", "t": "shop=gift"},
            {"id": "n7", "p": [256, 512], "n": "Grid Corner"},
        ]

        self._assert_matches_brute_force(
            [outer_courtyard, inner_courtyard_hut, nested_named, tie_a, tie_b, boundary_bldg],
            points,
        )
        # Reverse order tests smallest-area and tie-breaking invariance against ordering
        self._assert_matches_brute_force(
            [boundary_bldg, tie_b, tie_a, nested_named, inner_courtyard_hut, outer_courtyard],
            points,
        )

    def test_randomized_overlapping_and_nested_matches_brute_force(self):
        rng = random.Random(42)
        buildings = []
        for idx in range(80):
            x0 = rng.randint(-300, 900)
            y0 = rng.randint(-300, 900)
            w = rng.choice((40, 40, 80, 140, 320))
            h = rng.choice((40, 40, 80, 140, 320))
            b = {"id": f"w{idx}", "g": [_rect_ring(x0, y0, x0 + w, y0 + h)]}
            if idx % 7 == 0:
                b["n"] = f"Preset {idx}"
            elif idx % 11 == 0:
                b["t"] = "amenity=bank"
            buildings.append(b)

        points = []
        for idx in range(300):
            points.append({
                "id": f"n{idx}",
                "p": [rng.randint(-350, 1250), rng.randint(-350, 1250)],
                "n": f"POI {idx}",
                "t": "shop=convenience",
                "a": f"Rua {idx}",
            })

        self._assert_matches_brute_force(buildings, points)


if __name__ == "__main__":
    unittest.main()
