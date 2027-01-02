#!/usr/bin/env python3
"""Build the clickable places data for the viewer (#42).

OSM buildings and POIs in Itanhaém (Overpass, ODbL) are projected into the map's pyramid
pixels with the exact maths of docs/grid.md (tools/grid/itaverso_grid.py), joined with
Wikidata landmark data (CC0), a Commons photo per landmark (author and licence per file) and
a short Wikipedia extract (CC BY-SA), and written as small JSON files, one per 2048 px region
of the pyramid, so the viewer only loads what is in view.

Requests, all free and cached in ./cache (git-ignored): two Overpass queries, one Wikidata
SPARQL query, one Commons imageinfo query and one Wikipedia extracts query per language.
A cached response younger than --max-age-days is reused; an older one is refetched, and kept
if the source is down. Python stdlib only.

Usage:  python3 -I tools/places/build_places.py --out <dir> [--max-age-days 30] [--offline]

Output (see crates/viewer/README.md, "Places"):
  <out>/index.json        format version, region size, regions with data, sources, credits
  <out>/c/<cx>_<cy>.json  features whose footprint (with its roof) touches region (cx, cy)
  <out>/ids.json          OSM id -> region, only read for ?b= links outside the view
  <out>/search.json       the search index (#43): every named, addressed or typed feature, plus
                          named streets, bairros, beaches and other named places, and the
                          curated "Lugares" list (featured.json); loaded on the first search
"""
import argparse
from collections import Counter
import concurrent.futures
import hashlib
import html
import json
import math
import pathlib
import re
import sys
import time
import unicodedata
import urllib.parse
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
DEFAULT_ART_DIR = HERE.parent.parent / "crates" / "viewer" / "web" / "assets" / "places" / "art"
sys.path.insert(0, str(HERE.parent / "grid"))
import itaverso_grid as grid  # noqa: E402

CACHE = HERE / "cache"
USED = set()  # cache files this run read or wrote; the rest are pruned at the end
UA = "itaverso-places/1 (https://jonathanperis.dev/itaverso/; map data build)"
OVERPASS = "https://overpass-api.de/api/interpreter"
OVERPASS_MIRRORS = (
    OVERPASS,
    "https://lz4.overpass-api.de/api/interpreter",
    "https://z.overpass-api.de/api/interpreter",
)
SPARQL = "https://query.wikidata.org/sparql"
COMMONS = "https://commons.wikimedia.org/w/api.php"
WIKIPEDIA = "https://{lang}.wikipedia.org/w/api.php"

# Pyramid frame (crates/shared/src/pyramid.rs, docs/grid.md "Deep-zoom pyramid"):
# pyramid px = canvas px - ORIGIN, canvas CANVAS px at z 8.
ORIGIN_PX = (-57792, -15680)
CANVAS_PX = (94976, 19712)
REGION_PX = 2048
FORMAT = 1

# One storey, and the screen shift per metre of height: up the screen by cos(tilt) m per m,
# i.e. 0.707 / 0.25 = 2.83 px (docs/grid.md, "The grid lives in the image plane").
STOREY_M = 3.0
PX_PER_M_UP = grid.UP[2] / grid.MPP
# Untagged heights: one storey, except buildings that are usually taller than that.
TALL = {"church": 10.0, "cathedral": 14.0, "chapel": 6.0, "apartments": 4 * STOREY_M, "hotel": 3 * STOREY_M}

POI_KEYS = ("amenity", "shop", "tourism", "historic", "office", "healthcare", "craft", "leisure")
# Map furniture that is not worth a card when it has no name.
SKIP_UNNAMED = {
    ("amenity", "bench"), ("amenity", "waste_basket"), ("amenity", "taxi"), ("amenity", "atm"),
    ("amenity", "parking_space"), ("amenity", "bicycle_parking"), ("amenity", "vending_machine"),
    ("amenity", "drinking_water"), ("amenity", "shower"), ("amenity", "toilets"),
    ("amenity", "recycling"), ("amenity", "waste_disposal"), ("leisure", "picnic_table"),
    ("amenity", "telephone"), ("amenity", "post_box"), ("amenity", "bbq"),
}
# P1435 values shown as badges; other designations (e.g. database listings) are left out.
HERITAGE = {"Q45823285": "IPHAN", "Q45824471": "CONDEPHAAT"}

OVERPASS_QUERY = """[out:json][timeout:180];
area["boundary"="administrative"]["admin_level"="8"]["name"="Itanhaém"]->.a;
(
  way["building"](area.a);
  rel["building"](area.a);
{pois}
);
out tags geom qt;
""".format(pois="\n".join(f'  nwr["{k}"](area.a);' for k in POI_KEYS))

# Named things that are not clickable features but worth finding (#43): streets, bairros,
# beaches, rivers. Only a centre point each.
EXTRA_QUERY = """[out:json][timeout:180];
area["boundary"="administrative"]["admin_level"="8"]["name"="Itanhaém"]->.a;
(
  way["highway"]["name"](area.a);
  nwr["place"]["name"](area.a);
  nwr["natural"]["name"](area.a);
  nwr["waterway"]["name"](area.a);
);
out tags center qt;
"""
EXTRA_KEYS = ("place", "natural", "waterway", "highway")
EXTRA_SKIP = {("place", "city"), ("place", "municipality"), ("natural", "coastline"), ("natural", "tree_row"),
              ("highway", "proposed"), ("highway", "construction"), ("highway", "bus_stop")}
SEARCH_FORMAT = 1


# ---------------------------------------------------------------- fetching

def fetch(name, url, data=None, max_age_days=30.0, offline=False):
    """GET (or POST `data`) with a cache keyed by the request. Returns parsed JSON."""
    CACHE.mkdir(exist_ok=True)
    key = hashlib.sha1((url + "\n" + (data or "")).encode()).hexdigest()[:12]
    path = CACHE / f"{name}-{key}.json"
    USED.add(path.name)
    fresh = path.exists() and (time.time() - path.stat().st_mtime) < max_age_days * 86400
    if fresh or (offline and path.exists()):
        return json.loads(path.read_text(encoding="utf-8"))
    if offline:
        sys.exit(f"--offline and no cached {name} response ({path.name})")
    body = urllib.parse.urlencode({"data": data}).encode() if data is not None else None
    urls = OVERPASS_MIRRORS if url == OVERPASS else (url,)
    err = None
    for attempt in range(3):
        target = urls[attempt % len(urls)]
        req = urllib.request.Request(target, data=body, headers={"User-Agent": UA, "Accept": "application/json"})
        try:
            with urllib.request.urlopen(req, timeout=300) as r:
                raw = r.read()
            parsed = json.loads(raw)
            path.write_bytes(raw)
            time.sleep(1)  # be gentle between requests
            return parsed
        except Exception as e:  # noqa: BLE001 - any network / parse error: retry, then stale cache
            err = e
            time.sleep(10 * (attempt + 1))
    if path.exists():
        print(f"warning: {name}: {err}; using the cached response from "
              f"{time.strftime('%Y-%m-%d', time.gmtime(path.stat().st_mtime))}", file=sys.stderr)
        return json.loads(path.read_text(encoding="utf-8"))
    sys.exit(f"{name}: {err}")


def get(name, base, params, **kw):
    return fetch(name, base + "?" + urllib.parse.urlencode(params), **kw)


# ---------------------------------------------------------------- geometry

def to_pyr(lon, lat):
    px, py = grid.lonlat_to_px(lon, lat, 0.0)
    return px - ORIGIN_PX[0], py - ORIGIN_PX[1]


def ring_area(r):
    a = 0.0
    for i in range(len(r)):
        x0, y0 = r[i - 1]
        x1, y1 = r[i]
        a += x0 * y1 - x1 * y0
    return a / 2


def in_rings(p, rings):
    """Even-odd point in polygon over all rings (outer and holes)."""
    x, y = p
    inside = False
    for r in rings:
        j = len(r) - 1
        for i in range(len(r)):
            (xi, yi), (xj, yj) = r[i], r[j]
            if (yi > y) != (yj > y) and x < (xj - xi) * (y - yi) / (yj - yi) + xi:
                inside = not inside
            j = i
    return inside


def join_ways(ways):
    """Join open ways (lists of points) end to end into closed rings."""
    ways = [list(w) for w in ways if len(w) >= 2]
    rings = []
    while ways:
        cur = ways.pop(0)
        changed = True
        while cur[0] != cur[-1] and changed:
            changed = False
            for k, w in enumerate(ways):
                if w[0] == cur[-1]:
                    cur += w[1:]
                elif w[-1] == cur[-1]:
                    cur += w[-2::-1]
                elif w[-1] == cur[0]:
                    cur = w[:-1] + cur
                elif w[0] == cur[0]:
                    cur = w[:0:-1] + cur
                else:
                    continue
                ways.pop(k)
                changed = True
                break
        if cur[0] == cur[-1] and len(cur) >= 4:
            rings.append(cur)
    return rings


def element_rings(e):
    """Projected rings (pyramid px, first point not repeated) of a way or multipolygon."""
    if e["type"] == "way":
        g = [(p["lon"], p["lat"]) for p in e.get("geometry", [])]
        raw = [g] if len(g) >= 4 and g[0] == g[-1] else []
    elif e["type"] == "relation":
        outer = [[(p["lon"], p["lat"]) for p in m.get("geometry", [])]
                 for m in e.get("members", []) if m.get("type") == "way" and m.get("role") in ("outer", "")]
        inner = [[(p["lon"], p["lat"]) for p in m.get("geometry", [])]
                 for m in e.get("members", []) if m.get("type") == "way" and m.get("role") == "inner"]
        raw = join_ways(outer) + join_ways(inner)
    else:
        raw = []
    rings = []
    for r in raw:
        pts = []
        for lon, lat in r[:-1]:
            q = to_pyr(lon, lat)
            q = (round(q[0]), round(q[1]))
            if not pts or pts[-1] != q:
                pts.append(q)
        if len(pts) > 1 and pts[0] == pts[-1]:
            pts.pop()
        if len(pts) >= 3:
            rings.append(pts)
    return rings


# ---------------------------------------------------------------- tags

def num(v):
    m = re.match(r"\s*([0-9]+(?:[.,][0-9]+)?)", v or "")
    return float(m.group(1).replace(",", ".")) if m else None


def primary(tags):
    for k in POI_KEYS:
        v = tags.get(k)
        if v and v != "no":
            return k, v
    return None


def address(tags):
    street, no = tags.get("addr:street"), tags.get("addr:housenumber")
    if street and no:
        return f"{street}, {no}"
    return street or tags.get("addr:place") or None


def osm_id(e):
    return e["type"][0] + str(e["id"])


# ---------------------------------------------------------------- landmarks

def wikidata(qids, kw):
    if not qids:
        return {}
    values = " ".join(f"wd:{q}" for q in sorted(qids))
    q = f"""SELECT ?item ?pt ?en ?img ?her ?ptwiki ?enwiki WHERE {{
  VALUES ?item {{ {values} }}
  OPTIONAL {{ ?item rdfs:label ?pt FILTER(LANG(?pt)="pt") }}
  OPTIONAL {{ ?item rdfs:label ?en FILTER(LANG(?en)="en") }}
  OPTIONAL {{ ?item wdt:P18 ?img }}
  OPTIONAL {{ ?item wdt:P1435 ?her }}
  OPTIONAL {{ ?ptwiki schema:about ?item ; schema:isPartOf <https://pt.wikipedia.org/> }}
  OPTIONAL {{ ?enwiki schema:about ?item ; schema:isPartOf <https://en.wikipedia.org/> }}
}}"""
    rows = get("wikidata", SPARQL, {"query": q, "format": "json"}, **kw)["results"]["bindings"]
    out = {}
    for r in rows:
        v = {k: r[k]["value"] for k in r}
        qid = v["item"].rsplit("/", 1)[-1]
        d = out.setdefault(qid, {"q": qid, "her": []})
        for lang in ("pt", "en"):
            if v.get(lang):
                d.setdefault("n", {})[lang] = re.sub(r"\s*\(Itanhaém\)$", "", v[lang])
            if v.get(f"{lang}wiki"):
                d.setdefault("wp", {})[lang] = {"url": v[f"{lang}wiki"]}
        if v.get("img"):
            d["file"] = urllib.parse.unquote(v["img"].rsplit("/", 1)[-1])
        her = HERITAGE.get(v.get("her", "").rsplit("/", 1)[-1])
        if her and her not in d["her"]:
            d["her"].append(her)
    for d in out.values():
        d["her"].sort(key=lambda h: ("IPHAN", "CONDEPHAAT").index(h))
    return out


def strip_html(s):
    return re.sub(r"\s+", " ", html.unescape(re.sub(r"<[^>]+>", "", s or ""))).strip()


def commons(landmarks, kw):
    files = sorted({d["file"] for d in landmarks.values() if d.get("file")})
    if not files:
        return
    norm = {}
    info = {}
    for start in range(0, len(files), 50):
        batch = files[start : start + 50]
        res = get("commons", COMMONS, {
            "action": "query", "format": "json", "formatversion": "2", "prop": "imageinfo",
            "iiprop": "url|extmetadata", "iiurlwidth": "640",
            "iiextmetadatafilter": "Artist|LicenseShortName|LicenseUrl|Credit",
            "titles": "|".join(f"File:{f}" for f in batch),
        }, **kw)
        q = res.get("query", {})
        for n in q.get("normalized", []):
            norm[n["from"]] = n["to"]
        for p in q.get("pages", []):
            if p.get("imageinfo"):
                info[p["title"]] = p["imageinfo"][0]
    for d in landmarks.values():
        if not d.get("file"):
            continue
        t = f"File:{d.pop('file')}"
        ii = info.get(norm.get(t, t))
        if not ii:
            continue
        md = ii.get("extmetadata", {})
        d["img"] = {
            "src": (ii.get("thumburl") or ii["url"]).split("?", 1)[0],
            "w": ii.get("thumbwidth"), "h": ii.get("thumbheight"),
            "page": ii.get("descriptionurl"),
            "by": strip_html(md.get("Artist", {}).get("value")) or None,
            "lic": strip_html(md.get("LicenseShortName", {}).get("value")) or None,
            "licUrl": md.get("LicenseUrl", {}).get("value") or None,
        }


def extracts(landmarks, kw):
    for lang in ("pt", "en"):
        titles = {}
        for d in landmarks.values():
            wp = d.get("wp", {}).get(lang)
            if wp:
                titles[urllib.parse.unquote(wp["url"].rsplit("/wiki/", 1)[-1]).replace("_", " ")] = wp
        if not titles:
            continue
        sorted_titles = sorted(titles)
        rename = {}
        by_title = {}
        for start in range(0, len(sorted_titles), 50):
            batch = sorted_titles[start : start + 50]
            res = get(f"wikipedia-{lang}", WIKIPEDIA.format(lang=lang), {
                "action": "query", "format": "json", "formatversion": "2", "prop": "extracts",
                "exintro": "1", "explaintext": "1", "exsentences": "3", "redirects": "1",
                "titles": "|".join(batch),
            }, **kw)
            q = res.get("query", {})
            for n in q.get("normalized", []) + q.get("redirects", []):
                rename[n["from"]] = n["to"]
            for p in q.get("pages", []):
                by_title[p["title"]] = p.get("extract", "")
        for t, wp in titles.items():
            x = by_title.get(rename.get(t, t), "").strip()
            if len(x) > 320:
                cut = x[:320]
                x = cut[: cut.rfind(". ") + 1] if ". " in cut else cut.rsplit(" ", 1)[0] + "…"
            if x:
                wp["x"] = x


# ---------------------------------------------------------------- search (#43)

def in_canvas(x, y):
    return 0 <= x < CANVAS_PX[0] and 0 <= y < CANVAS_PX[1]


def _fold_name(s):
    """Lowercase ASCII-folded search string matching search.js fold()."""
    if not s:
        return ""
    decomposed = unicodedata.normalize("NFD", str(s))
    no_marks = "".join(c for c in decomposed if unicodedata.category(c) != "Mn")
    cleaned = re.sub(r"['’`´]", "", no_marks.lower())
    return re.sub(r"[^a-z0-9]+", " ", cleaned).strip()


def discover_art(art_dir, featured):
    """Discover illustrated landmarks and cutouts actually present under `art_dir`.

    Only assets whose `.webp` files exist on disk are returned so builds never emit 404 URLs.
    Returns `(by_key, cutouts)` where `by_key` maps `"landmarks/<slug>"` or `"cutouts/<slug>"`
    to metadata dicts, and `cutouts` is a sorted list of available cutout slugs.
    """
    art_dir = pathlib.Path(art_dir) if art_dir else None
    if not art_dir or not art_dir.is_dir():
        return {}, []
    by_key = {}
    lm_root = art_dir / "landmarks"
    if lm_root.is_dir():
        for d in sorted(lm_root.iterdir()):
            if not d.is_dir():
                continue
            layers = [l for l in ("L0", "L1", "L2") if (d / f"{l}.webp").is_file()]
            if not layers:
                continue
            entry = {"k": "landmark", "s": d.name, "l": layers}
            if (d / "thumb.webp").is_file():
                entry["t"] = f"art/landmarks/{d.name}/thumb.webp"
            by_key[f"landmarks/{d.name}"] = entry
    cutouts = []
    cut_root = art_dir / "cutouts"
    if cut_root.is_dir():
        for p in sorted(cut_root.glob("*.webp")):
            stem = p.stem
            if stem.endswith("-thumb"):
                continue
            cutouts.append(stem)
            entry = {"k": "cutout", "s": stem}
            if (cut_root / f"{stem}-thumb.webp").is_file():
                entry["t"] = f"art/cutouts/{stem}-thumb.webp"
            by_key[f"cutouts/{stem}"] = entry
    return by_key, cutouts


def resolve_art_for_entry(entry_id, names, featured, available_art):
    """Find matching verified art metadata for an OSM id or folded display name."""
    if not available_art:
        return None
    art_by_id = featured.get("art") or {}
    key = art_by_id.get(entry_id)
    if key and key in available_art:
        return available_art[key]
    by_name = featured.get("artByName") or {}
    for raw in names:
        key = by_name.get(_fold_name(raw))
        if key and key in available_art:
            return available_art[key]
    return None


def search_index(feats, ids, kw, art_dir=None):
    """The search index: one small entry per findable thing, and the curated list.

    Entry keys: i id (OSM, like ?b=), n name (PT), e English name when it differs, o other
    names (aliases, the OSM name under a landmark label), t POI tag, b building tag, a address,
    s bairro, r region of its card (clickable features only), p [x, y] pyramid px to move the
    camera to (things without a card), k "key=value" of a non-clickable thing ("highway" for
    any street), l landmark, img relative 40x40 thumbnail path when on disk.
    """
    cur = json.loads((HERE / "featured.json").read_text(encoding="utf-8"))
    extra_names = {k: v for k, v in cur.get("places", {}).items() if not k.startswith("_")}
    available_art, available_cutouts = discover_art(art_dir, cur)
    art_map = {}
    entries = []
    have = set()
    for f in feats:
        if f["id"] not in ids:
            continue  # outside the map
        lm = (f.get("lm") or {}).get("n") or {}
        name = lm.get("pt") or lm.get("en") or f.get("n")
        if not (name or f.get("a") or f.get("t")):
            continue  # an unnamed house: nothing to search for
        e = {"i": f["id"], "r": ids[f["id"]]}
        if name:
            e["n"] = name
        if lm.get("en") and lm.get("en") != name:
            e["e"] = lm["en"]
        other = [f["n"]] if f.get("n") and f["n"] != name else []
        other += extra_names.get(f["id"], {}).get("alias", [])
        if other:
            e["o"] = other
        for k in ("t", "b", "a", "s"):
            if f.get(k):
                e[k] = f[k]
        if f.get("lm"):
            e["l"] = 1
        matched = resolve_art_for_entry(
            f["id"], [name, f.get("n"), lm.get("en"), *other], cur, available_art
        )
        if matched:
            art_map[f["id"]] = {k: v for k, v in matched.items() if k != "t"}
            if "t" in matched:
                e["img"] = matched["t"]
        entries.append(e)
        have.add(f["id"])

    # streets (one entry per name, at the middle way), bairros, beaches, rivers
    osm = fetch("overpass-extra", OVERPASS, EXTRA_QUERY, **kw)
    groups = {}
    for el in osm["elements"]:
        tags = el.get("tags", {})
        k = next((k for k in EXTRA_KEYS if tags.get(k)), None)
        if not k or (k, tags[k]) in EXTRA_SKIP or not tags.get("name"):
            continue
        c = el.get("center") or ({"lat": el["lat"], "lon": el["lon"]} if "lat" in el else None)
        if not c:
            continue
        x, y = to_pyr(c["lon"], c["lat"])
        if not in_canvas(x, y):
            continue
        # streets group by name; anything else keeps one entry per name (the river and its water
        # area are one result), preferring a bairro to a beach to a river
        kind = "highway" if k == "highway" else "other"
        kv = "highway" if k == "highway" else f"{k}={tags[k]}"
        # "Avenida Praia Mar" and "Avenida Praia mar" are one street: group by the folded name
        # and show the most common spelling
        g = groups.setdefault((kind, tags["name"].casefold()), [])
        g.append((osm_id(el), round(x), round(y), kv, tags["name"]))
    named = {e.get("n") for e in entries} | {o for e in entries for o in e.get("o", [])}
    for (kind, _), els in sorted(groups.items()):
        counts = Counter(q[4] for q in els)
        name = max(sorted(counts), key=counts.__getitem__)
        els = [q[:4] for q in els]
        if name in named:
            continue  # the clickable feature of the same name is the better result
        mx = sorted(x for _, x, _, _ in els)[len(els) // 2]
        my = sorted(y for _, _, y, _ in els)[len(els) // 2]
        if kind == "highway":
            i, x, y, kv = min(els, key=lambda q: (q[1] - mx) ** 2 + (q[2] - my) ** 2)
        else:
            i, x, y, kv = min(els, key=lambda q: (EXTRA_KEYS.index(q[3].split("=")[0]), q[0]))
        e = {"i": i, "n": name, "p": [x, y], "k": kv}
        aliases = extra_names.get(i, {}).get("alias", [])
        if aliases:
            e["o"] = aliases
        matched = resolve_art_for_entry(i, [name, *aliases], cur, available_art)
        if matched and "t" in matched:
            e["img"] = matched["t"]
        entries.append(e)
        have.add(i)

    # hand-made entries for places OSM does not name (featured.json "places" with "at")
    for i, v in extra_names.items():
        if i in have or "at" not in v:
            continue
        x, y = to_pyr(v["at"][1], v["at"][0])
        e = {"i": i, "n": v["pt"], "p": [round(x), round(y)], "k": v.get("k", "place=locality")}
        if v.get("en") and v["en"] != v["pt"]:
            e["e"] = v["en"]
        aliases = v.get("alias", [])
        if aliases:
            e["o"] = aliases
        matched = resolve_art_for_entry(i, [v["pt"], v.get("en"), *aliases], cur, available_art)
        if matched:
            art_map[i] = {k: v for k, v in matched.items() if k != "t"}
            if "t" in matched:
                e["img"] = matched["t"]
        entries.append(e)
        have.add(i)

    # Attach direct ID entries present on disk (e.g. landmark easter eggs) even if not in Overpass.
    for oid, key in (cur.get("art") or {}).items():
        if oid not in art_map and key in available_art:
            art_map[oid] = {k: v for k, v in available_art[key].items() if k != "t"}

    lst = []
    for i in cur["list"]:
        if i in have:
            lst.append(i)
        else:
            print(f"warning: featured.json: {i} is not in the search index; left out of the list", file=sys.stderr)
    entries.sort(key=lambda e: e["i"])
    return {"v": SEARCH_FORMAT, "f": entries, "list": lst}, art_map, available_cutouts


# ---------------------------------------------------------------- build

POI_GRID_PX = 256


def attach_pois_to_buildings(buildings, points, cell_px=POI_GRID_PX):
    """Merge each POI node into the smallest-area containing building that has no card yet."""
    buckets = {}
    for f in buildings:
        f["_area"] = abs(sum(ring_area(r) for r in f["g"][:1]))
        xs = [x for r in f["g"] for x, _ in r]
        ys = [y for r in f["g"] for _, y in r]
        bb = (min(xs), min(ys), max(xs), max(ys))
        f["_bb"] = bb
        x0, y0, x1, y1 = bb
        for gx in range(int(x0 // cell_px), int(x1 // cell_px) + 1):
            for gy in range(int(y0 // cell_px), int(y1 // cell_px) + 1):
                buckets.setdefault((gx, gy), []).append(f)

    kept = []
    for p in points:
        x, y = p["p"]
        host = None
        for f in buckets.get((int(x // cell_px), int(y // cell_px)), ()):
            if host is not None and f["_area"] >= host["_area"]:
                continue
            bb = f["_bb"]
            if bb[0] <= x <= bb[2] and bb[1] <= y <= bb[3] and in_rings((x, y), f["g"]):
                host = f
        if host and "n" not in host and "t" not in host:
            for k in ("n", "t", "a", "s", "q"):
                if k in p and k not in host:
                    host[k] = p[k]
            host.setdefault("m", []).append(p["id"])
        else:
            kept.append(p)
    return kept


def build(args):
    kw = {"max_age_days": args.max_age_days, "offline": args.offline}
    osm = fetch("overpass", OVERPASS, OVERPASS_QUERY, **kw)
    manual = {k: v for k, v in json.loads((HERE / "landmarks.json").read_text(encoding="utf-8")).items()
              if not k.startswith("_")}

    buildings, areas, points = [], [], []
    for e in osm["elements"]:
        tags = e.get("tags", {})
        kind = primary(tags)
        is_bldg = tags.get("building", "no") != "no" and e["type"] != "node"
        if not is_bldg and not kind:
            continue
        if not tags.get("name") and kind in SKIP_UNNAMED and not is_bldg:
            continue
        f = {"id": osm_id(e)}
        if tags.get("name"):
            f["n"] = tags["name"]
        if kind:
            f["t"] = f"{kind[0]}={kind[1]}"
        if is_bldg:
            f["b"] = tags["building"]
        a = address(tags)
        if a:
            f["a"] = a
        if tags.get("addr:suburb"):
            f["s"] = tags["addr:suburb"]
        lv = num(tags.get("building:levels"))
        if lv is not None and is_bldg:
            f["l"] = int(lv) if lv == int(lv) else lv
        q = tags.get("wikidata") or manual.get(f["id"])
        if q and re.fullmatch(r"Q\d+", q):
            f["q"] = q
        if e["type"] == "node":
            x, y = to_pyr(e["lon"], e["lat"])
            f["p"] = [round(x), round(y)]
            points.append(f)
            continue
        rings = element_rings(e)
        if not rings:
            continue
        f["g"] = rings
        if is_bldg:
            hm = num(tags.get("height"))
            if hm is None:
                hm = lv * STOREY_M if lv else TALL.get(tags["building"], STOREY_M)
            f["h"] = round(hm * PX_PER_M_UP)
            buildings.append(f)
        else:
            areas.append(f)

    # Filter out-of-canvas buildings before POI spatial bucketing and polygon tests
    buildings = [
        f for f in buildings
        if not (
            max(x for r in f["g"] for x, _ in r) < 0
            or max(y for r in f["g"] for _, y in r) < 0
            or min(x for r in f["g"] for x, _ in r) > CANVAS_PX[0]
            or (min(y for r in f["g"] for _, y in r) - f.get("h", 0)) > CANVAS_PX[1]
        )
    ]

    # POI nodes inside a building become that building's card when it has none of its own
    points = attach_pois_to_buildings(buildings, points)

    # landmarks
    feats = buildings + areas + points
    landmarks = wikidata({f["q"] for f in feats if "q" in f}, kw)
    commons(landmarks, kw)
    extracts(landmarks, kw)
    for f in feats:
        lm = landmarks.get(f.get("q"))
        if lm and (lm.get("n") or lm.get("img") or lm.get("her") or lm.get("wp")):
            f["lm"] = lm
        f.pop("q", None)

    # regions
    regions = {}
    ids = {}
    for f in feats:
        if "g" in f:
            xs = [x for r in f["g"] for x, _ in r]
            ys = [y for r in f["g"] for _, y in r]
            bb = (min(xs), min(ys) - f.get("h", 0), max(xs), max(ys))
        else:
            bb = (*f["p"], *f["p"])
        if bb[2] < 0 or bb[3] < 0 or bb[0] > CANVAS_PX[0] or bb[1] > CANVAS_PX[1]:
            continue  # outside the map
        f.pop("_area", None)
        f.pop("_bb", None)
        keys = [f"{cx}_{cy}"
                for cy in range(max(0, bb[1] // REGION_PX), min(CANVAS_PX[1] - 1, bb[3]) // REGION_PX + 1)
                for cx in range(max(0, bb[0] // REGION_PX), min(CANVAS_PX[0] - 1, bb[2]) // REGION_PX + 1)]
        for k in keys:
            regions.setdefault(k, []).append(f)
        for i in [f["id"], *f.get("m", [])]:
            ids[i] = keys[0]

    search, art_map, cutouts = search_index(feats, ids, kw, getattr(args, "art_dir", DEFAULT_ART_DIR))

    out = pathlib.Path(args.out)
    (out / "c").mkdir(parents=True, exist_ok=True)
    for old in (out / "c").glob("*.json"):
        old.unlink()
    dump = lambda o: json.dumps(o, ensure_ascii=False, separators=(",", ":"), sort_keys=True)
    for k, fs in regions.items():
        fs.sort(key=lambda f: f["id"])
        (out / "c" / f"{k}.json").write_text(dump({"f": fs}) + "\n", encoding="utf-8")
    (out / "ids.json").write_text(dump(ids) + "\n", encoding="utf-8")
    index = {
        "v": FORMAT,
        "region": REGION_PX,
        "regions": sorted(regions, key=lambda k: tuple(map(int, k.split("_")))[::-1]),
        "osm": osm.get("osm3s", {}).get("timestamp_osm_base"),
        "license": "ODbL 1.0 (OpenStreetMap); Wikidata CC0; photos per file (Wikimedia Commons); extracts CC BY-SA 4.0 (Wikipedia)",
    }
    if art_map:
        index["art"] = art_map
    if cutouts:
        index["cutouts"] = cutouts
    (out / "index.json").write_text(dump(index) + "\n", encoding="utf-8")
    (out / "search.json").write_text(dump(search) + "\n", encoding="utf-8")

    for old in CACHE.glob("*.json"):
        if old.name not in USED:
            old.unlink()  # responses to queries this version no longer makes

    size = sum(p.stat().st_size for p in out.rglob("*.json"))
    print(f"places: {len(buildings)} buildings, {len(areas)} areas, {len(points)} points "
          f"({sum(1 for f in feats if 'lm' in f)} landmarks), {len(regions)} regions, "
          f"{size / 1024:.0f} KiB in {out}  (OSM {index['osm']})")
    sz = (out / "search.json").stat().st_size
    print(f"search: {len(search['f'])} entries ({sum(1 for e in search['f'] if 'r' in e)} with a panel), "
          f"{len(search['list'])} in the Lugares list, {sz / 1024:.0f} KiB")


def _get_json_bytes(url):
    """GET a JSON document with bounded retries, validating it parses as JSON."""
    req = urllib.request.Request(url, headers={"User-Agent": UA, "Accept": "application/json"})
    err = None
    for attempt in range(3):
        try:
            with urllib.request.urlopen(req, timeout=30) as r:
                raw = r.read()
            return raw, json.loads(raw)
        except Exception as e:  # noqa: BLE001
            err = e
            if attempt < 2:
                time.sleep(2 * (attempt + 1))
    raise err


def fetch_fallback_places(base_url, out, reason="live fetch failed"):
    """Copy a previously published places bundle so deploys survive upstream API outages."""
    parsed = urllib.parse.urlsplit(base_url)
    if parsed.scheme not in ("http", "https") or not parsed.netloc:
        raise ValueError(f"invalid fallback URL scheme: {base_url!r}")
    base = base_url.rstrip("/")
    index_raw, index = _get_json_bytes(f"{base}/index.json")
    if not isinstance(index, dict) or not isinstance(index.get("regions"), list):
        raise ValueError("invalid fallback index.json structure")
    regions = index["regions"]
    for k in regions:
        if not isinstance(k, str) or not re.fullmatch(r"\d+_\d+", k):
            raise ValueError(f"invalid fallback region key: {k!r}")

    ids_raw, _ = _get_json_bytes(f"{base}/ids.json")
    search_raw, _ = _get_json_bytes(f"{base}/search.json")
    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
        region_raws = list(pool.map(lambda k: _get_json_bytes(f"{base}/c/{k}.json")[0], regions))

    out = pathlib.Path(out)
    reg_dir = out / "c"
    reg_dir.mkdir(parents=True, exist_ok=True)
    for old in reg_dir.glob("*.json"):
        old.unlink()
    for k, raw in zip(regions, region_raws):
        (reg_dir / f"{k}.json").write_bytes(raw)
    (out / "ids.json").write_bytes(ids_raw)
    (out / "index.json").write_bytes(index_raw)
    (out / "search.json").write_bytes(search_raw)
    print(
        f"warning: live places build failed ({reason}); reused published places from {base} "
        f"(OSM {index.get('osm')}, {len(regions)} regions)",
        file=sys.stderr,
    )


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--out", required=True)
    ap.add_argument("--max-age-days", type=float, default=30.0)
    ap.add_argument("--offline", action="store_true", help="only use cached responses")
    ap.add_argument("--art-dir", default=str(DEFAULT_ART_DIR), help="directory with landmarks/ and cutouts/ art")
    ap.add_argument("--fallback-url", default=None, help="reuse published places bundle from this base URL if live build fails")
    args = ap.parse_args()
    try:
        build(args)
    except SystemExit as e:
        if args.fallback_url and e.code not in (None, 0):
            fetch_fallback_places(args.fallback_url, pathlib.Path(args.out), reason=str(e.code))
        else:
            raise


if __name__ == "__main__":
    main()
