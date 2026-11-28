#!/usr/bin/env python3
"""List OSM bus route relations and bus stops touching Itanhaém, SP.

Polite Overpass use: one query per run, responses cached on disk
(./cache, git-ignored), descriptive User-Agent, no personal data.

Usage:  python3 -I overpass_bus_routes.py [--refresh]
Output: a Markdown table on stdout + cache/bus_routes.json
"""
import json
import pathlib
import sys
import time
import urllib.parse
import urllib.request

ENDPOINT = "https://overpass-api.de/api/interpreter"
UA = "itaverso-research (github.com/jonathanperis)"
HERE = pathlib.Path(__file__).resolve().parent
CACHE = HERE / "cache"

# Itanhaém municipality boundary (admin_level 8, IBGE code 3522109).
QUERY = """
[out:json][timeout:90];
area["boundary"="administrative"]["admin_level"="8"]["name"="Itanhaém"]->.a;
(
  node(area.a)["highway"="bus_stop"];
  node(area.a)["public_transport"="platform"]["bus"="yes"];
)->.stops;
(
  rel(bn.stops)["type"="route"]["route"="bus"];
  rel(area.a)["type"="route"]["route"="bus"];
)->.routes;
rel(br.routes)["type"="route_master"]->.masters;
.routes out tags;
.masters out tags;
.stops out tags center qt;
"""


def fetch(query: str, name: str, refresh: bool) -> dict:
    CACHE.mkdir(exist_ok=True)
    path = CACHE / f"{name}.json"
    if path.exists() and not refresh:
        return json.loads(path.read_text())
    data = urllib.parse.urlencode({"data": query}).encode()
    req = urllib.request.Request(ENDPOINT, data=data, headers={"User-Agent": UA})
    with urllib.request.urlopen(req, timeout=120) as r:
        body = r.read()
    path.write_bytes(body)
    time.sleep(2)
    return json.loads(body)


def main() -> None:
    res = fetch(QUERY, "bus_routes", "--refresh" in sys.argv)
    els = res["elements"]
    routes = [e for e in els if e["type"] == "relation" and e["tags"].get("type") == "route"]
    masters = [e for e in els if e["type"] == "relation" and e["tags"].get("type") == "route_master"]
    stops = [e for e in els if e["type"] == "node"]
    named = sum(1 for s in stops if "name" in s.get("tags", {}))
    print(f"osm_base: {res.get('osm3s', {}).get('timestamp_osm_base')}")
    print(f"bus route relations: {len(routes)}  route_masters: {len(masters)}")
    print(f"bus stops: {len(stops)} (named: {named})\n")
    print("| rel id | ref | name | operator | network | from -> to | PTv2 |")
    print("|---|---|---|---|---|---|---|")
    for r in sorted(routes, key=lambda e: (e["tags"].get("network", ""), e["tags"].get("ref", ""))):
        t = r["tags"]
        print(
            f"| {r['id']} | {t.get('ref','')} | {t.get('name','')} | {t.get('operator','')} | "
            f"{t.get('network','')} | {t.get('from','')} -> {t.get('to','')} | "
            f"{t.get('public_transport:version','')} |"
        )


if __name__ == "__main__":
    main()
