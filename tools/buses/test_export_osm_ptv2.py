#!/usr/bin/env python3
"""Unit tests for PTv2 OSM bus relation export and validation (#100)."""

from __future__ import annotations

import pathlib
import sys
import unittest
import xml.etree.ElementTree as ET

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import export_osm_ptv2 as ptv2  # noqa: E402


class ExportOsmPtv2Tests(unittest.TestCase):
    def test_real_spec_builds_13_masters_33_routes_and_passes_ptv2_validator(self) -> None:
        masters, routes, reports = ptv2.build_ptv2_model()
        self.assertEqual(len(masters), 13)
        self.assertEqual(len(routes), 33)
        self.assertEqual(len(reports), 33)

        matched_stops = {nid for r in routes for nid in r["stop_node_ids"]}
        self.assertEqual(len(matched_stops), 15)

        for rep in reports:
            self.assertEqual(rep["errors"], [], f"validation errors on {rep}")
            self.assertGreater(rep["ways"], 0)
            self.assertGreaterEqual(rep["continuity_pct"], 95.0)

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
