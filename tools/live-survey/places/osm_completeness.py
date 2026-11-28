#!/usr/bin/env python3
"""Measure OSM building and POI completeness inside Itanhaém, SP.

Two Overpass queries (counts only, then POI tags), cached in ./cache
(git-ignored), descriptive User-Agent, small sleep between requests.

Usage:  python3 -I osm_completeness.py [--refresh]
"""
import json
import pathlib
import sys
import time
import urllib.parse
import urllib.request
from collections import Counter

ENDPOINT = "https://overpass-api.de/api/interpreter"
UA = "itaverso-research (github.com/jonathanperis)"
HERE = pathlib.Path(__file__).resolve().parent
CACHE = HERE / "cache"
AREA = 'area["boundary"="administrative"]["admin_level"="8"]["name"="Itanhaém"]->.a;'

# Each entry: label -> Overpass filter on building ways/relations.
BUILDING_FILTERS = {
    "all buildings": "",
    "with name": '["name"]',
    "with building:levels": '["building:levels"]',
    "with height": '["height"]',
    "with addr:street": '["addr:street"]',
    "with addr:housenumber": '["addr:housenumber"]',
    "with specific type (not building=yes)": '["building"!="yes"]',
    "with amenity/shop/tourism/office": '[~"^(amenity|shop|tourism|office)$"~"."]',
    "with wikidata": '["wikidata"]',
    "with start_date": '["start_date"]',
}
POI_KEYS = ["amenity", "shop", "tourism", "leisure", "historic", "office", "craft", "healthcare", "place_of_worship"]


def overpass(query: str, name: str, refresh: bool) -> dict:
    CACHE.mkdir(exist_ok=True)
    path = CACHE / f"{name}.json"
    if path.exists() and not refresh:
        return json.loads(path.read_text())
    data = urllib.parse.urlencode({"data": query}).encode()
    req = urllib.request.Request(ENDPOINT, data=data, headers={"User-Agent": UA})
    with urllib.request.urlopen(req, timeout=300) as r:
        body = r.read()
    path.write_bytes(body)
    time.sleep(5)
    return json.loads(body)


def building_counts(refresh: bool) -> dict:
    parts = [f"[out:json][timeout:180];{AREA}"]
    for flt in BUILDING_FILTERS.values():
        parts.append(f'(way(area.a)["building"]{flt};rel(area.a)["building"]{flt};);out count;')
    res = overpass("".join(parts), "building_counts", refresh)
    counts = [int(e["tags"]["total"]) for e in res["elements"] if e["type"] == "count"]
    return dict(zip(BUILDING_FILTERS, counts)), res["osm3s"]["timestamp_osm_base"]


def pois(refresh: bool) -> list:
    sel = "".join(f'nwr(area.a)["{k}"];' for k in POI_KEYS[:-2]) + 'nwr(area.a)["healthcare"];'
    q = f"[out:json][timeout:180];{AREA}({sel});out tags center;"
    return overpass(q, "pois", refresh)["elements"]


def pct(n: int, d: int) -> str:
    return f"{100 * n / d:.1f}%" if d else "-"


def main() -> None:
    refresh = "--refresh" in sys.argv
    counts, ts = building_counts(refresh)
    total = counts["all buildings"]
    print(f"OSM data as of {ts}\n")
    print("| buildings | count | share |\n|---|---:|---:|")
    for k, v in counts.items():
        print(f"| {k} | {v} | {pct(v, total)} |")

    els = pois(refresh)
    print(f"\nPOI-like features (nodes/ways/relations with {', '.join(POI_KEYS[:-2])}, healthcare): {len(els)}")
    named = sum("name" in e.get("tags", {}) for e in els)
    fields = ["name", "addr:street", "opening_hours", "phone", "website", "wikidata", "wheelchair"]
    print("\n| POI field | count | share |\n|---|---:|---:|")
    for f in fields:
        n = sum(f in e.get("tags", {}) for e in els)
        print(f"| {f} | {n} | {pct(n, len(els))} |")
    by = Counter()
    for e in els:
        t = e.get("tags", {})
        for k in POI_KEYS[:-2] + ["healthcare"]:
            if k in t:
                by[f"{k}={t[k]}"] += 1
                break
    print("\n| top POI types | count |\n|---|---:|")
    for k, v in by.most_common(30):
        print(f"| {k} | {v} |")
    cats = Counter(k.split("=")[0] for k in by.elements())
    print("\n| POI key | count |\n|---|---:|")
    for k, v in cats.most_common():
        print(f"| {k} | {v} |")
    wd = [e for e in els if "wikidata" in e.get("tags", {})]
    print(f"\nPOIs with wikidata: {len(wd)}")
    for e in wd:
        t = e["tags"]
        print(f"- {e['type']}/{e['id']} {t.get('name','?')} -> {t['wikidata']}")
    print(f"\n(named POIs: {named})")


if __name__ == "__main__":
    main()
