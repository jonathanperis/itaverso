#!/usr/bin/env python3
"""Unit tests for Microsoft ML Building Footprints conflation & JOSM batch export (#99)."""

from __future__ import annotations

import pathlib
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import prepare_ms_buildings_import as ms  # noqa: E402


class MsBuildingsImportTests(unittest.TestCase):
    def setUp(self) -> None:
        self.bbox = (-24.20, -46.82, -24.16, -46.77)
        self.regions = [
            {
                "name": "Centro",
                "polys": [
                    {
                        "outer": [(-46.82, -24.20), (-46.77, -24.20), (-46.77, -24.16), (-46.82, -24.16)],
                        "holes": [],
                        "bbox": (-46.82, -24.20, -46.77, -24.16),
                    }
                ],
            }
        ]

    @staticmethod
    def _rect(lon: float, lat: float, dlon: float = 0.00012, dlat: float = 0.00010) -> list[list[float]]:
        return [
            [lon, lat],
            [lon + dlon, lat],
            [lon + dlon, lat + dlat],
            [lon, lat + dlat],
            [lon, lat],
        ]

    def test_quadkeys_for_itanhaem_coverage(self) -> None:
        regions, bbox = ms.load_coverage_regions()
        self.assertGreaterEqual(len(regions), 5)
        self.assertEqual(ms.quadkeys_for_bbox(*bbox), ["210311123"])

    def test_conflation_excludes_osm_overlap_small_and_road_crossings(self) -> None:
        ms_features = [
            # 1. Clean candidate
            {"type": "Feature", "geometry": {"type": "Polygon", "coordinates": [self._rect(-46.7900, -24.1830)]}},
            # 2. Overlaps existing OSM building
            {"type": "Feature", "geometry": {"type": "Polygon", "coordinates": [self._rect(-46.7950, -24.1850)]}},
            # 3. Tiny shed < 8 m^2
            {"type": "Feature", "geometry": {"type": "Polygon", "coordinates": [self._rect(-46.7910, -24.1840, 0.00001, 0.00001)]}},
            # 4. Crosses a road centerline
            {"type": "Feature", "geometry": {"type": "Polygon", "coordinates": [self._rect(-46.8000, -24.1900)]}},
        ]
        osm_rings = [[(p[0], p[1]) for p in self._rect(-46.7950, -24.1850)]]
        road_segs = [((-46.8002, -24.18995), (-46.7995, -24.18995))]

        res = ms.run_conflation(ms_features, osm_rings, self.regions, self.bbox, road_segs=road_segs)
        m = res["metrics"]
        self.assertEqual(m["ms_in_coverage"], 4)
        self.assertEqual(m["excluded_overlap_osm"], 1)
        self.assertEqual(m["excluded_small_under_8m2"], 1)
        self.assertEqual(m["excluded_road_overlap"], 1)
        self.assertEqual(m["import_candidates"], 1)
        self.assertEqual(len(res["qa_sample"]), 1)

    def test_write_osm_batches_splits_and_guards_upload(self) -> None:
        candidates = [
            {"ring": [(round(-46.79 + i * 0.0002, 7), -24.183), (round(-46.7899 + i * 0.0002, 7), -24.183), (round(-46.7899 + i * 0.0002, 7), -24.1829), (round(-46.79 + i * 0.0002, 7), -24.1829)], "centroid": [-24.18295, -46.78995], "area_m2": 100.0, "region": "Centro"}
            for i in range(5)
        ]
        with tempfile.TemporaryDirectory() as tmp:
            files = ms.write_osm_batches(candidates, pathlib.Path(tmp), batch_limit=2)
            self.assertEqual(len(files), 3)
            root0 = ET.fromstring(files[0].read_bytes())
            self.assertEqual(root0.attrib.get("upload"), "never")
            ways = root0.findall("way")
            self.assertEqual(len(ways), 2)
            self.assertEqual(ways[0].find("tag").attrib, {"k": "building", "v": "yes"})

    def test_multipolygon_outer_ways_stitched_and_excluded_in_conflation(self) -> None:
        p00 = {"lon": -46.7950, "lat": -24.1850}
        p10 = {"lon": -46.7948, "lat": -24.1850}
        p11 = {"lon": -46.7948, "lat": -24.1848}
        p01 = {"lon": -46.7950, "lat": -24.1848}
        rel = {
            "type": "relation",
            "id": 999001,
            "members": [
                # Intentionally out-of-order and two segments reversed
                {"role": "outer", "geometry": [p00, p10]},
                {"role": "outer", "geometry": [p11, p01]},
                {"role": "outer", "geometry": [p01, p00]},
                {"role": "outer", "geometry": [p11, p10]},
                {"role": "inner", "geometry": [{"lon": -46.79495, "lat": -24.18495}, {"lon": -46.79485, "lat": -24.18495}, {"lon": -46.79485, "lat": -24.18485}, {"lon": -46.79495, "lat": -24.18495}]},
            ],
        }
        osm_rings = ms.parse_osm_building_rings({"elements": [rel]})
        self.assertEqual(len(osm_rings), 1)
        self.assertEqual(len(osm_rings[0]), 4)

        ms_features = [
            {"type": "Feature", "geometry": {"type": "Polygon", "coordinates": [self._rect(-46.79495, -24.18495, 0.00010, 0.00010)]}},
        ]
        res = ms.run_conflation(ms_features, osm_rings, self.regions, self.bbox, road_segs=[])
        self.assertEqual(res["metrics"]["excluded_overlap_osm"], 1)
        self.assertEqual(res["metrics"]["import_candidates"], 0)

    def test_parse_osm_road_segments_splits_way_geometries(self) -> None:
        raw = {
            "elements": [
                {
                    "type": "way",
                    "id": 123,
                    "geometry": [
                        {"lon": -46.8002, "lat": -24.1900},
                        {"lon": -46.7998, "lat": -24.1900},
                        {"lon": -46.7995, "lat": -24.1898},
                    ],
                },
                {"type": "node", "id": 1, "lon": -46.8, "lat": -24.19},
            ]
        }
        segs = ms.parse_osm_road_segments(raw)
        self.assertEqual(
            segs,
            [
                ((-46.8002, -24.19), (-46.7998, -24.19)),
                ((-46.7998, -24.19), (-46.7995, -24.1898)),
            ],
        )

    def test_buckets_for_bbox_caps_huge_span_and_rejects_non_https_quadkey_url(self) -> None:
        self.assertEqual(ms._buckets_for_bbox((-180.0, -90.0, 180.0, 90.0)), [])
        self.assertEqual(ms._buckets_for_bbox((float("nan"), 0.0, 1.0, 1.0)), [])
        with tempfile.TemporaryDirectory() as tmp:
            cache = pathlib.Path(tmp)
            (cache / "dataset-links.csv").write_text(
                "Location,QuadKey,Url\nBrazil,210311123,http://insecure.example/ms.geojsonl.gz\n",
                encoding="utf-8",
            )
            with self.assertRaises(ValueError):
                ms.fetch_ms_quadkeys(["210311123"], cache, offline=False)


if __name__ == "__main__":
    unittest.main()
