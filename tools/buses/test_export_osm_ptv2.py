#!/usr/bin/env python3
"""Unit tests for PTv2 OSM bus relation export and validation (#100)."""

from __future__ import annotations

import pathlib
import sys
import unittest
import xml.etree.ElementTree as ET

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import build_municipal_gtfs as bmg  # noqa: E402
import export_osm_ptv2 as ptv2  # noqa: E402
sys.path.insert(0, str(HERE.parent / "roads"))
import build_roads as br  # noqa: E402


class ExportOsmPtv2Tests(unittest.TestCase):
    def test_real_spec_builds_13_masters_33_routes_and_passes_ptv2_validator(self) -> None:
        masters, routes, reports = ptv2.build_ptv2_model()
        self.assertEqual(len(masters), 13)
        self.assertEqual(len(routes), 33)
        self.assertEqual(len(reports), 33)

        matched_stops = {nid for r in routes for nid in r["stop_node_ids"]}
        self.assertEqual(len(matched_stops), 15)

        by_line_pat = {(rep["line"], rep["pattern"]): rep for rep in reports}
        for pat in ("ida", "volta"):
            self.assertEqual(by_line_pat[("14-1", pat)]["gaps"], 1)
            self.assertLess(by_line_pat[("14-1", pat)]["continuity_pct"], 100.0)

        for rep in reports:
            self.assertEqual(rep["errors"], [], f"validation errors on {rep}")
            self.assertGreater(rep["ways"], 0)
            self.assertGreaterEqual(rep["continuity_pct"], 95.0)

    def test_leading_component_jump_counts_as_gap(self) -> None:
        roads = br.decode_binary(bmg.DEFAULT_ROADS.read_bytes())
        road_idx = bmg.RoadIndex(roads)
        pair: list[tuple[int, bool]] | None = None
        for ei1 in range(len(road_idx.edges)):
            _, v1 = ptv2._step_nodes(road_idx.edges, ei1, True)
            for nb, ei2 in road_idx.adj[v1]:
                if ei2 == ei1:
                    continue
                fwd2 = nb == road_idx.edges[ei2]["to"]
                pair = [(-1, True), (ei1, True), (ei2, fwd2)]
                break
            if pair is not None:
                break
        self.assertIsNotNone(pair)
        assert pair is not None
        ways, valid_links, total_links, gaps = ptv2._ordered_way_ids_and_continuity(road_idx, pair)
        self.assertGreaterEqual(len(ways), 1)
        self.assertEqual(gaps, 1)
        self.assertEqual(valid_links, 1)
        self.assertEqual(total_links, 2)
        self.assertEqual(round(100.0 * valid_links / total_links, 1), 50.0)

    def test_osm_xml_sets_upload_never_guard_by_default(self) -> None:
        masters, routes, _ = ptv2.build_ptv2_model()
        guarded = ET.fromstring(ptv2.to_osm_xml(masters, routes))
        self.assertEqual(guarded.attrib.get("upload"), "never")
        rels = guarded.findall("relation")
        self.assertEqual(len(rels), 13 + 33)

        unlocked = ET.fromstring(ptv2.to_osm_xml(masters, routes, allow_upload=True))
        self.assertIsNone(unlocked.attrib.get("upload"))

    def test_validator_rejects_missing_ways_or_version_tag(self) -> None:
        masters, routes, _ = ptv2.build_ptv2_model()
        broken = {**routes[0], "way_ids": [], "tags": {**routes[0]["tags"], "public_transport:version": "1"}}
        reports = ptv2.validate_ptv2([broken, *routes[1:]], masters)
        self.assertTrue(reports[0]["errors"])
        self.assertIn("tag 'public_transport:version' must be '2'", reports[0]["errors"])
        self.assertIn("route has zero OSM way members", reports[0]["errors"])


if __name__ == "__main__":
    unittest.main()
