#!/usr/bin/env python3
"""Unit tests for Overpass fallback behavior in build_places.py."""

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


if __name__ == "__main__":
    unittest.main()


if __name__ == "__main__":
    unittest.main()
