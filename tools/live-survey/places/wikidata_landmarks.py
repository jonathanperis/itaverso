#!/usr/bin/env python3
"""List Wikidata items located in Itanhaém (P131* Q983491) with coordinates.

Reports, per item: label, instance of, heritage designation (P1435),
image on Commons (P18), pt/en Wikipedia articles, and OSM link-back.
Response cached in ./cache (git-ignored). Wikidata data is CC0.

Usage:  python3 -I wikidata_landmarks.py [--refresh]
"""
import json
import pathlib
import sys
import urllib.parse
import urllib.request

UA = "itaverso-research (github.com/jonathanperis)"
HERE = pathlib.Path(__file__).resolve().parent
CACHE = HERE / "cache"
SPARQL = """
SELECT ?item ?itemLabel
  (GROUP_CONCAT(DISTINCT ?typeLabel; separator=", ") AS ?types)
  (GROUP_CONCAT(DISTINCT ?herLabel; separator=", ") AS ?heritage)
  (SAMPLE(?img) AS ?image) (SAMPLE(?ptwiki) AS ?pt) (SAMPLE(?enwiki) AS ?en)
  (SAMPLE(?osm) AS ?osmway) (SAMPLE(?coord) AS ?c)
WHERE {
  ?item wdt:P131+ wd:Q983491 ; wdt:P625 ?coord .
  OPTIONAL { ?item wdt:P31 ?type . ?type rdfs:label ?typeLabel FILTER(LANG(?typeLabel)="en") }
  OPTIONAL { ?item wdt:P1435 ?her . ?her rdfs:label ?herLabel FILTER(LANG(?herLabel)="pt") }
  OPTIONAL { ?item wdt:P18 ?img }
  OPTIONAL { ?ptwiki schema:about ?item ; schema:isPartOf <https://pt.wikipedia.org/> }
  OPTIONAL { ?enwiki schema:about ?item ; schema:isPartOf <https://en.wikipedia.org/> }
  OPTIONAL { ?item wdt:P10689|wdt:P402 ?osm }
  SERVICE wikibase:label { bd:serviceParam wikibase:language "pt,en". }
}
GROUP BY ?item ?itemLabel
ORDER BY ?itemLabel
"""


def main() -> None:
    CACHE.mkdir(exist_ok=True)
    path = CACHE / "wikidata.json"
    if "--refresh" in sys.argv or not path.exists():
        url = "https://query.wikidata.org/sparql?" + urllib.parse.urlencode({"query": SPARQL, "format": "json"})
        req = urllib.request.Request(url, headers={"User-Agent": UA, "Accept": "application/sparql-results+json"})
        with urllib.request.urlopen(req, timeout=120) as r:
            path.write_bytes(r.read())
    rows = json.loads(path.read_text())["results"]["bindings"]
    v = lambda r, k: r.get(k, {}).get("value", "")
    print(f"Wikidata items in Itanhaém with coordinates: {len(rows)}")
    print(f"  with image (P18): {sum(bool(v(r,'image')) for r in rows)}")
    print(f"  with pt.wikipedia: {sum(bool(v(r,'pt')) for r in rows)}  en.wikipedia: {sum(bool(v(r,'en')) for r in rows)}")
    print(f"  with heritage designation: {sum(bool(v(r,'heritage')) for r in rows)}\n")
    print("| QID | label | instance of | heritage | image | pt wiki | en wiki |\n|---|---|---|---|---|---|---|")
    for r in rows:
        q = v(r, "item").rsplit("/", 1)[-1]
        print(f"| {q} | {v(r,'itemLabel')} | {v(r,'types')} | {v(r,'heritage')} | {'yes' if v(r,'image') else ''} | "
              f"{'yes' if v(r,'pt') else ''} | {'yes' if v(r,'en') else ''} |")


if __name__ == "__main__":
    main()
