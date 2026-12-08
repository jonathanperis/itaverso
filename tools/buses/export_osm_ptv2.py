#!/usr/bin/env python3
"""Export & validate PTv2 OSM bus relations for Itanhaém's 13 municipal lines (#100).

Reads `tools/buses/municipal_schedule.json` and the offline OSM road graph
(`crates/server/data/roads.bin`), routes every variant to ordered OSM `way` IDs
plus matched OSM `highway=bus_stop` nodes, runs PTv2 continuity/tag validation,
and writes a JOSM `.osm` XML file guarded with `upload="never"` by default so
nothing is uploaded before `#97` e-SIC ODbL reuse permission or ground survey.

Usage:
  python3 -I tools/buses/export_osm_ptv2.py --out /tmp/itanhaem_municipal_ptv2.osm
"""

from __future__ import annotations

import argparse
import json
import pathlib
import sys
import xml.etree.ElementTree as ET

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
sys.path.insert(0, str(HERE))
import build_municipal_gtfs as bmg  # noqa: E402
sys.path.insert(0, str(HERE.parent / "roads"))
import build_roads as br  # noqa: E402

NETWORK_NAME = "Transporte Coletivo Municipal de Itanhaém"
OPERATOR_NAME = "Expresso Fênix"
SOURCE_TAG = "Prefeitura de Itanhaém (Anexo II 01/12/2025) - aguarda autorização ODbL #97"


def _step_nodes(edges: list[dict], ei: int, fwd: bool) -> tuple[int, int]:
    e = edges[ei]
    return (e["from"], e["to"]) if fwd else (e["to"], e["from"])


def _ordered_way_ids_and_continuity(
    road_idx: bmg.RoadIndex,
    steps: list[tuple[int, bool]],
) -> tuple[list[int], int, int, int]:
    """Collapse consecutive edges on the same OSM way and count edge-to-edge gaps."""
    way_ids: list[int] = road_idx.g["way_ids"]
    edges = road_idx.edges
    ordered_ways: list[int] = []
    valid_links = 0
    total_links = 0
    gaps = 0
    prev_out: int | None = None

    for ei, fwd in steps:
        if ei == -1:
            if prev_out is not None:
                gaps += 1
                total_links += 1
                prev_out = None
            continue
        u, v = _step_nodes(edges, ei, fwd)
        if prev_out is not None:
            total_links += 1
            if prev_out == u:
                valid_links += 1
            else:
                gaps += 1
        prev_out = v
        wid = int(way_ids[edges[ei]["way_idx"]])
        if not ordered_ways or ordered_ways[-1] != wid:
            ordered_ways.append(wid)

    return ordered_ways, valid_links, total_links, gaps


def _endpoint_name(anchors: list[dict], terminals: dict, index: int) -> str:
    a = anchors[index]
    tkey = a.get("terminal")
    if tkey and tkey in terminals:
        return terminals[tkey]["name"]
    return a.get("street_hint") or f"Ponto ({a['px'][0]:.0f}, {a['px'][1]:.0f})"


def build_ptv2_model(
    spec_path: pathlib.Path = bmg.DEFAULT_SPEC,
    roads_path: pathlib.Path = bmg.DEFAULT_ROADS,
) -> tuple[list[dict], list[dict], list[dict]]:
    """Build PTv2 route & route_master relation models plus validation summaries."""
    spec = json.loads(spec_path.read_text(encoding="utf-8"))
    roads = br.decode_binary(roads_path.read_bytes())
    road_idx = bmg.RoadIndex(roads)
    alias_table: dict[str, list[str]] = spec["street_aliases"]
    terminals: dict = spec["terminals"]

    patterns_by_line = {
        line["short_name"]: line["patterns"]
        for line in spec["lines"]
        if "patterns" in line
    }

    stop_registry: dict[tuple, int] = {}
    stops_bin: list[dict] = []
    masters_by_ref: dict[str, dict] = {}
    routes: list[dict] = []
    next_id = -1

    for line in spec["lines"]:
        short = line["short_name"]
        base_ref = short.split("-")[0]
        pats = line.get("patterns") or patterns_by_line[line["copy_patterns_from"]]

        master = masters_by_ref.get(base_ref)
        if master is None:
            master = {
                "id": next_id,
                "ref": base_ref,
                "name": f"Linha {base_ref}: {line['long_name']}",
                "tags": {
                    "type": "route_master",
                    "route_master": "bus",
                    "ref": base_ref,
                    "name": f"Linha {base_ref}: {line['long_name']}",
                    "network": NETWORK_NAME,
                    "operator": OPERATOR_NAME,
                    "source": SOURCE_TAG,
                },
                "route_ids": [],
            }
            next_id -= 1
            masters_by_ref[base_ref] = master

        for pk, pdef in pats.items():
            steps, shape_pts, _, off_streets, cp_dist = bmg.route_pattern_steps(
                road_idx, pdef, terminals, alias_table
            )
            ordered_ways, valid_links, total_links, gaps = _ordered_way_ids_and_continuity(
                road_idx, steps
            )
            pat_stops, _ = bmg.place_pattern_stops(
                road_idx,
                shape_pts,
                pdef["anchors"],
                terminals,
                cp_dist,
                stop_registry,
                stops_bin,
            )
            osm_stop_ids: list[int] = []
            for s_idx, _ in pat_stops:
                oid = int(stops_bin[s_idx]["osm_id"])
                if oid > 0 and oid not in osm_stop_ids:
                    osm_stop_ids.append(oid)

            from_name = _endpoint_name(pdef["anchors"], terminals, 0)
            to_name = _endpoint_name(pdef["anchors"], terminals, -1)
            rel_id = next_id
            next_id -= 1
            rel_name = f"Ônibus {short}: {from_name} → {to_name} ({pk})"
            rel = {
                "id": rel_id,
                "master_id": master["id"],
                "line": short,
                "base_ref": base_ref,
                "pattern": pk,
                "routed_km": round(shape_pts[-1][2] / 1000.0, 2),
                "pdf_km": pdef["pdf_km"],
                "off_streets": off_streets,
                "tags": {
                    "type": "route",
                    "route": "bus",
                    "public_transport:version": "2",
                    "ref": short,
                    "name": rel_name,
                    "from": from_name,
                    "to": to_name,
                    "roundtrip": "yes" if from_name == to_name else "no",
                    "network": NETWORK_NAME,
                    "operator": OPERATOR_NAME,
                    "source": SOURCE_TAG,
                },
                "stop_node_ids": osm_stop_ids,
                "way_ids": ordered_ways,
                "valid_links": valid_links,
                "total_links": total_links,
                "gaps": gaps,
            }
            master["route_ids"].append(rel_id)
            routes.append(rel)

    masters = list(masters_by_ref.values())
    reports = validate_ptv2(routes, masters)
    return masters, routes, reports


def validate_ptv2(routes: list[dict], masters: list[dict]) -> list[dict]:
    """Validate PTv2 required tags, member invariants, and route_master membership."""
    master_members = {m["id"]: set(m["route_ids"]) for m in masters}
    reports: list[dict] = []

    for r in routes:
        errors: list[str] = []
        tags = r["tags"]
        for req_k, req_v in (
            ("type", "route"),
            ("route", "bus"),
            ("public_transport:version", "2"),
        ):
            if tags.get(req_k) != req_v:
                errors.append(f"tag {req_k!r} must be {req_v!r}")
        for req_nonempty in ("ref", "name", "from", "to", "source"):
            if not str(tags.get(req_nonempty) or "").strip():
                errors.append(f"tag {req_nonempty!r} must be non-empty")
        if not r["way_ids"]:
            errors.append("route has zero OSM way members")
        if r["id"] not in master_members.get(r["master_id"], set()):
            errors.append(f"route {r['id']} missing from master {r['master_id']}")

        total = r["total_links"]
        cont_pct = round(100.0 * r["valid_links"] / total, 1) if total > 0 else 100.0
        reports.append(
            {
                "line": r["line"],
                "base_ref": r["base_ref"],
                "pattern": r["pattern"],
                "ways": len(r["way_ids"]),
                "osm_stops": len(r["stop_node_ids"]),
                "valid_links": r["valid_links"],
                "total_links": total,
                "gaps": r["gaps"],
                "continuity_pct": cont_pct,
                "routed_km": r["routed_km"],
                "pdf_km": r["pdf_km"],
                "errors": errors,
            }
        )
    return reports


def to_osm_xml(
    masters: list[dict],
    routes: list[dict],
    *,
    allow_upload: bool = False,
) -> bytes:
    """Serialize PTv2 route and route_master relations as JOSM `.osm` XML."""
    root = ET.Element("osm", version="0.6", generator="itaverso-export-osm-ptv2")
    if not allow_upload:
        root.set("upload", "never")

    for r in routes:
        el = ET.SubElement(root, "relation", id=str(r["id"]), action="modify", visible="true")
        for nid in r["stop_node_ids"]:
            ET.SubElement(el, "member", type="node", ref=str(nid), role="platform")
        for wid in r["way_ids"]:
            ET.SubElement(el, "member", type="way", ref=str(wid), role="")
        for k, v in r["tags"].items():
            ET.SubElement(el, "tag", k=k, v=str(v))

    for m in masters:
        el = ET.SubElement(root, "relation", id=str(m["id"]), action="modify", visible="true")
        for rid in m["route_ids"]:
            ET.SubElement(el, "member", type="relation", ref=str(rid), role="")
        for k, v in m["tags"].items():
            ET.SubElement(el, "tag", k=k, v=str(v))

    ET.indent(root, space="  ")
    return b'<?xml version="1.0" encoding="UTF-8"?>\n' + ET.tostring(root, encoding="utf-8") + b"\n"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--spec", default=str(bmg.DEFAULT_SPEC))
    ap.add_argument("--roads", default=str(bmg.DEFAULT_ROADS))
    ap.add_argument("--out", default="/tmp/itanhaem_municipal_ptv2.osm")
    ap.add_argument("--report-json", default=None)
    ap.add_argument("--allow-upload", action="store_true", help="omit upload=never guard (use only after #97 ODbL permission)")
    args = ap.parse_args()

    masters, routes, reports = build_ptv2_model(pathlib.Path(args.spec), pathlib.Path(args.roads))
    bad = [rep for rep in reports if rep["errors"]]
    if bad:
        raise SystemExit(f"PTv2 validation failed: {bad}")

    xml_bytes = to_osm_xml(masters, routes, allow_upload=args.allow_upload)
    out_path = pathlib.Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_bytes(xml_bytes)

    if args.report_json:
        pathlib.Path(args.report_json).write_text(
            json.dumps(
                {"masters": len(masters), "routes": len(routes), "reports": reports},
                indent=2,
                ensure_ascii=False,
            ),
            encoding="utf-8",
        )

    all_stops = sorted({nid for r in routes for nid in r["stop_node_ids"]})
    total_gaps = sum(rep["gaps"] for rep in reports)
    print(
        f"PTv2 export: {len(masters)} route_master lines, {len(routes)} route variants, "
        f"{len(all_stops)} unique OSM stops matched, {total_gaps} component gaps -> {out_path}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
