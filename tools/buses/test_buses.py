"""Unit and acceptance tests for `tools/buses/` (#66)."""

from __future__ import annotations

import csv
import io
import json
import pathlib
import sys
import tempfile
import unittest
import zipfile

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
sys.path.insert(0, str(HERE))

import build_artesp_gtfs as artesp  # noqa: E402
import build_municipal_gtfs as municipal  # noqa: E402
import check_prefeitura_pdf as check_pdf  # noqa: E402
import gtfs_bin as gb  # noqa: E402


class BusToolsTests(unittest.TestCase):
    def test_gtfs_bin_roundtrip(self) -> None:
        feed = {
            "header_comment": "test; v1",
            "kind": gb.KIND_INTERCITY,
            "routes": [
                {
                    "short_name": "910",
                    "long_name": "Peruíbe / Santos",
                    "agency": "ARTESP",
                    "style": 0,
                    "allowed_streets": ["Av. Rui Barbosa"],
                }
            ],
            "shapes": [[(0.0, 0.0, 0.0), (400.0, 0.0, 100.0)]],
            "stops": [
                {"name": "Rodoviária", "x": 0.0, "y": 0.0, "osm_id": 0, "stop_kind": gb.STOP_TERMINAL},
                {"name": "OSM Stop", "x": 400.0, "y": 0.0, "osm_id": 12345, "stop_kind": gb.STOP_OSM},
            ],
            "patterns": [{"shape_idx": 0, "stops": [(0, 0.0), (1, 100.0)]}],
            "trips": [
                {
                    "trip_id": "t1",
                    "headsign": "Santos",
                    "route_idx": 0,
                    "pattern_idx": 0,
                    "service_mask": gb.SERVICE_WD,
                    "direction_id": 0,
                    "stop_times": [(27000, 27000), (27300, 27300)],
                }
            ],
        }
        blob = gb.encode_binary(feed)
        decoded = gb.decode_binary(blob)
        self.assertEqual(decoded["kind"], gb.KIND_INTERCITY)
        self.assertEqual(decoded["routes"], feed["routes"])
        self.assertEqual(decoded["stops"], feed["stops"])
        self.assertEqual(decoded["trips"], feed["trips"])

    def test_artesp_filtering_synthetic_zip(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            zpath = pathlib.Path(td) / "mock_artesp.zip"
            buf = io.BytesIO()
            routes = [
                {"route_id": sn, "agency_id": "1", "route_short_name": sn, "route_long_name": f"Line {sn}", "route_type": "3"}
                for sn in ("905", "910", "921", "921VP1", "955", "999_OTHER")
            ]
            # Stops: s_it inside Itanhaem bbox, s_out outside
            stops = [
                {"stop_id": "s_it", "stop_name": "Rodoviária Itanhaém", "stop_lat": "-24.1845", "stop_lon": "-46.8181"},
                {"stop_id": "s_out", "stop_name": "Campinas", "stop_lat": "-22.9056", "stop_lon": "-47.0608"},
            ]
            trips = [
                {"route_id": sn, "service_id": "WD", "trip_id": f"t_{sn}", "trip_headsign": "Itanhaém", "direction_id": "0", "shape_id": f"sh_{sn}"}
                for sn in ("905", "910", "921", "921VP1", "955", "999_OTHER")
            ]
            stop_times = []
            shapes = []
            for sn in ("905", "910", "921", "921VP1", "955"):
                stop_times.append({"trip_id": f"t_{sn}", "arrival_time": "07:00:00", "departure_time": "07:00:00", "stop_id": "s_it", "stop_sequence": "1"})
                stop_times.append({"trip_id": f"t_{sn}", "arrival_time": "08:00:00", "departure_time": "08:00:00", "stop_id": "s_out", "stop_sequence": "2"})
                shapes.append({"shape_id": f"sh_{sn}", "shape_pt_lat": "-24.1845", "shape_pt_lon": "-46.8181", "shape_pt_sequence": "1"})
                shapes.append({"shape_id": f"sh_{sn}", "shape_pt_lat": "-24.1800", "shape_pt_lon": "-46.7880", "shape_pt_sequence": "2"})
            stop_times.append({"trip_id": "t_999_OTHER", "arrival_time": "07:00:00", "departure_time": "07:00:00", "stop_id": "s_out", "stop_sequence": "1"})
            stop_times.append({"trip_id": "t_999_OTHER", "arrival_time": "08:00:00", "departure_time": "08:00:00", "stop_id": "s_out", "stop_sequence": "2"})
            shapes.append({"shape_id": "sh_999_OTHER", "shape_pt_lat": "-22.9056", "shape_pt_lon": "-47.0608", "shape_pt_sequence": "1"})
            shapes.append({"shape_id": "sh_999_OTHER", "shape_pt_lat": "-22.9000", "shape_pt_lon": "-47.0500", "shape_pt_sequence": "2"})

            gb.write_gtfs_zip(
                zpath,
                agency={"agency_id": "1", "agency_name": "ARTESP", "agency_url": "http://www.artesp.sp.gov.br", "agency_timezone": "America/Sao_Paulo", "agency_lang": "pt"},
                calendars=[{"service_id": "WD", "monday": "1", "tuesday": "1", "wednesday": "1", "thursday": "1", "friday": "1", "saturday": "0", "sunday": "0", "start_date": "20260101", "end_date": "20261231"}],
                feed_info={"feed_publisher_name": "ARTESP", "feed_publisher_url": "http://www.artesp.sp.gov.br", "feed_lang": "pt", "feed_start_date": "20260101", "feed_end_date": "20261231", "feed_version": "test"},
                routes=routes,
                stops=stops,
                trips=trips,
                stop_times=stop_times,
                shapes_rows=[{**s, "shape_dist_traveled": "0"} for s in shapes],
            )
            feed, summary = artesp.build_from_zip(zpath)
            self.assertEqual(summary["routes"], ["905", "910", "921", "921VP1", "955"])
            self.assertEqual(summary["trips"], 5)
            self.assertNotIn("999_OTHER", [r["short_name"] for r in feed["routes"]])

    def test_committed_artesp_binary(self) -> None:
        bin_path = ROOT / "crates" / "server" / "data" / "buses_artesp.bin"
        self.assertTrue(bin_path.exists(), f"missing {bin_path}")
        d = gb.decode_binary(bin_path.read_bytes())
        self.assertEqual(d["kind"], gb.KIND_INTERCITY)
        shorts = sorted(r["short_name"] for r in d["routes"])
        self.assertEqual(shorts, ["905", "910", "921", "921VP1", "955"])
        wd_count = sum(1 for t in d["trips"] if t["service_mask"] & gb.SERVICE_WD)
        self.assertEqual(wd_count, 199)

    def test_committed_municipal_binary_and_routing(self) -> None:
        bin_path = ROOT / "crates" / "server" / "data" / "buses_municipal.bin"
        self.assertTrue(bin_path.exists(), f"missing {bin_path}")
        d = gb.decode_binary(bin_path.read_bytes())
        self.assertEqual(d["kind"], gb.KIND_MUNICIPAL)
        self.assertEqual(len(d["routes"]), 16)
        # All 15 OSM bus stops matched + terminals + virtual ~300 m stops
        osm_ids = {s["osm_id"] for s in d["stops"] if s["osm_id"]}
        self.assertEqual(len(osm_ids), 15)
        stop_names = {s["name"] for s in d["stops"]}
        self.assertTrue(any("Rodoviário" in n for n in stop_names))
        self.assertTrue(any("UPA" in n for n in stop_names))
        self.assertTrue(any("Benedito Calixto" in n for n in stop_names))
        # Verify 07:30 weekday active vehicles == 21 operational vehicles across 13 municipal lines
        probe_s = 7 * 3600 + 30 * 60
        active = [t for t in d["trips"] if (t["service_mask"] & gb.SERVICE_WD) and t["stop_times"][0][1] <= probe_s <= t["stop_times"][-1][0]]
        self.assertEqual(len(active), 21)

    def test_prefeitura_pdf_change_detection(self) -> None:
        spec = json.loads((HERE / "municipal_schedule.json").read_text(encoding="utf-8"))
        exp = spec["source_url"]
        html_same = f'<iframe src="{exp}"></iframe>'
        res_same = check_pdf.check_page(expected_url=exp, html_text=html_same)
        self.assertFalse(res_same["changed"])

        html_new = '<a href="/wp-content/uploads/2027/01/Anexo-II-Projeto-Basico-Linhas-2027.pdf">New</a>'
        res_new = check_pdf.check_page(expected_url=exp, html_text=html_new)
        self.assertTrue(res_new["changed"])
        self.assertEqual(res_new["current_filename"], "Anexo-II-Projeto-Basico-Linhas-2027.pdf")


if __name__ == "__main__":
    unittest.main()
