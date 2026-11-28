# What can a building or place click show? (spike for #25)

**Bottom line:**
- **OSM is thin in Itanhaém.** It has 1,433 buildings, against 76,081 Microsoft ML footprints, so it covers about 2% of the buildings. Only 56 of those have a name and 31 a house number. It has 559 POIs, of which 225 are named.
- **IBGE CNEFE 2022 is the richest free source for "what is here".**
  - It has 104,825 geocoded address points.
  - 7,672 of them carry an establishment name: shops and services, schools, health units and churches.
  - 93% have a coordinate measured on the address itself.
- **Wikidata covers the landmarks.** It has the Igreja Matriz de Sant'Ana, the Convento de N. Sra. da Conceição and the Casa de Câmara e Cadeia, all with images and heritage status. The Cama de Anchieta and Boca da Barra are **not** in Wikidata. OSM has the Cama de Anchieta only as an unlinked `tourism=attraction` node.
- **The prefeitura publishes no open cadastre.** IPTU data is per-owner lookup only and personal (LGPD), so it is not usable.
- Google Places is out of scope: it is paid and its storage is restricted.

The recommendation is a layered info panel:
- **Shape:** the footprint from ADR-001 / Microsoft.
- **Kind and name:** from OSM where present, then CNEFE, then a generic description.
- **Landmark card:** from Wikidata, with a Commons photo and a Wikipedia summary.

Every field keeps its own attribution. Details are in the [data model](#recommended-info-panel-data-model).

Measured 2026-11-27/28. Scripts are in [`tools/live-survey/places`](../../tools/live-survey/places).

## OSM completeness in Itanhaém

Area: municipality relation [298298](https://www.openstreetmap.org/relation/298298) (IBGE 3522109, pop. 112,476 per OSM tag). OSM base 2026-11-28T00:51Z.

| Buildings (ways + relations) | Count | Share |
|---|---:|---:|
| All `building=*` | **1,433** | 100% |
| with `name` | 56 | 3.9% |
| with `building:levels` | 475 | 33.1% |
| with `height` | 788 | 55.0% |
| with `addr:street` | 39 | 2.7% |
| with `addr:housenumber` | 31 | 2.2% |
| specific type (not `building=yes`) | 1,134 | 79.1% |
| also tagged amenity/shop/tourism/office | 186 | 13.0% |
| with `wikidata` | 0 | 0% |

The 1,433 buildings come mostly from two mapping waves:
- 714 were edited in 2013 by one mapper.
- 381 were edited in 2018.

The rest is small, recent edits. The common types are `house` (664), `yes` (299), `apartments` (227), `residential` (89) and `retail` (69). The high `height` share comes from those mapping waves (values 3–8 m), not from survey. The buildings are clustered in the centre and along the orla, so most of the city has no OSM footprints at all.

| POIs (nwr with amenity / shop / tourism / leisure / historic / office / craft / healthcare) | Count | Share |
|---|---:|---:|
| All | **559** | 100% |
| with `name` | 225 | 40.3% |
| with `addr:street` | 72 | 12.9% |
| with `phone` | 34 | 6.1% |
| with `opening_hours` | 17 | 3.0% |
| with `website` | 12 | 2.1% |
| with `wheelchair` | 4 | 0.7% |
| with `wikidata` | 1 | 0.2% (the Prefeitura) |

| POI by key | Count | | Top types | Count |
|---|---:|---|---|---:|
| amenity | 273 | | amenity=fast_food | 139 (124 unnamed ways, almost certainly the beach kiosks) |
| leisure | 190 | | leisure=swimming_pool | 76 |
| shop | 63 | | leisure=pitch | 60 |
| tourism | 18 | | leisure=park | 37 |
| office | 12 | | amenity=place_of_worship | 26 |
| craft | 3 | | amenity=restaurant / school | 17 / 16 |
| historic | **0** | | tourism=hotel / attraction | 7 / 6 |

Landmarks in OSM:

| Landmark | OSM | Wikidata link in OSM |
|---|---|---|
| Igreja Matriz de Sant'Ana | not found by name (not verified, it may be mapped under another name) | – |
| Convento de N. Sra. da Conceição | [way 444654381](https://www.openstreetmap.org/way/444654381) "Paróquia Nossa Senhora da Conceição" (church, Praça Carlos Botelho; it holds the Wikidata coordinate). Not [way 439368223](https://www.openstreetmap.org/way/439368223) "Convento Nossa Senhora da Conceição", a newer church on Av. Ruy Barbosa about 1.3 km east (corrected in #42) | no |
| Cama de Anchieta | [node 4371192397](https://www.openstreetmap.org/node/4371192397) "Cama do Anchieta", `tourism=attraction` | no |
| Boca da Barra | not found as a named feature | – |
| Casa de Câmara e Cadeia | not found by name | – |

Roads, for comparison (#63): 4,020 `highway=*` ways, of which 3,664 are drivable classes. **Streets are much better mapped than buildings.**

## Sources compared

| Source | What a click could show | Coverage in Itanhaém | License / attribution | Update | Verdict |
|---|---|---|---|---|---|
| **OSM** ([Overpass](https://overpass-api.de)) | name, type (`building`, `amenity`, `shop`…), `building:levels`, `addr:*`, opening hours, phone, website, `wikidata` | 1,433 buildings, 559 POIs (see above) | [ODbL 1.0](https://www.openstreetmap.org/copyright), "© OpenStreetMap contributors". Share-alike applies to a derived database, not to rendered images. | continuous | **Use** for names and types where present, and as the street-address base. We can improve it ourselves. |
| **Microsoft Global ML Building Footprints** ([repo](https://github.com/microsoft/GlobalMLBuildingFootprints)) | footprint only, plus `confidence` and `height` (−1 = unknown) | **76,081** footprints inside the municipality (tile 210311123, release uploaded 2026-02-23). Height is **unknown for 100%** of them. | [ODbL 1.0](https://github.com/microsoft/GlobalMLBuildingFootprints/blob/main/LICENSE), credit "Microsoft". The imagery date is not given per building (not verified). | yearly-ish releases | **Use** for hit-testing and area where ADR-001 has no footprint. No attributes beyond the shape. |
| **Google Open Buildings v3** ([site](https://sites.research.google/open-buildings/)) | footprint, `area_in_meters`, `confidence` (0.65–1), `full_plus_code`. The separate [2.5D Temporal](https://sites.research.google/gr/open-buildings/temporal) raster has building height (2016–2023, ~4 m resolution, MAE ~1.5 m). | Not measured here. Brazil is covered per the dataset site (not verified for Itanhaém). | Dual [CC BY 4.0 or ODbL 1.0](https://sites.research.google/open-buildings/#faq), credit "Google". | v3 2023, temporal 2016–2023 | **Optional**: the only free per-building height estimate. No names or uses. Lower priority than MS because of the overlap. |
| **IBGE CNEFE 2022** ([page](https://www.ibge.gov.br/estatisticas/sociais/populacao/38734-cadastro-nacional-de-enderecos-para-fins-estatisticos.html), [FTP file for Itanhaém](https://ftp.ibge.gov.br/Cadastro_Nacional_de_Enderecos_para_Fins_Estatisticos/Censo_Demografico_2022/Arquivos_CNEFE/CSV/Municipio/35_SP/3522109_ITANHAEM.zip)) | street + number + CEP + neighbourhood, address **species** (household, school, health, religious, other purpose…), **establishment name**, census tract, lat/lon with a quality level | **104,825** points, 296 census tracts, 1,884 street names. Species and names are in the table below. | IBGE data is generally free to reuse with source citation, "Fonte: IBGE, Censo Demográfico 2022". No single formal license text was found (not verified). | Census snapshot (2022). Names may be stale. | **Use** as the main "what is here" layer: attach to a footprint by point-in-polygon. Show names as "registered in the 2022 census". |
| **IBGE setores censitários 2022** ([agregados por setor](https://www.ibge.gov.br/estatisticas/sociais/populacao/22827-censo-demografico-2022.html)) | per-tract population, households, age… | 296 tracts (from the CNEFE codes) | Same IBGE terms | Census | **Use** for a "this neighbourhood" line, e.g. "~1,200 residents in this tract". Variables not checked (not verified). |
| **Wikidata** ([SPARQL](https://query.wikidata.org)) | label, type, heritage status (P1435), image (P18), Wikipedia sitelinks, inception… | **11** items with coordinates in Itanhaém. 6 have an image, 5 a pt-wiki article, 3 heritage-listed. | [CC0](https://www.wikidata.org/wiki/Wikidata:Licensing): no attribution required, but we credit it anyway | continuous | **Use** for landmarks. We can add the missing items (Cama de Anchieta, Boca da Barra) and link OSM ↔ Wikidata. |
| **Wikipedia** (pt/en) | a summary paragraph | e.g. [Itanhaém](https://pt.wikipedia.org/wiki/Itanha%C3%A9m), the convent and the islands | [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/): attribution plus a link, and share-alike on the text | continuous | **Use** an extract with a link, fetched at build time. |
| **Wikimedia Commons** | photos | [Category:Itanhaém](https://commons.wikimedia.org/wiki/Category:Itanha%C3%A9m) (81 members incl. subcategories such as "Cultural heritage monuments in Itanhaém") | **per file**, mostly CC BY-SA / CC BY / PD. The author and license must be shown for each image. | continuous | **Use**, but store the author and license per photo. |
| **Prefeitura / IPTU cadastre** | lot, built area, use, value | No open GIS or cadastre portal was found. [IPTU Digital](https://servicosonline.gcaspp.com/LinkDireto.aspx?pmitanhaem,IptuDigital) is a lookup by property registration (personal data). A [2009 SIG project](https://www.itanhaem.sp.gov.br/banco_dados/julho09/01.07.09_sistema_informacao_geografica.doc) and an [Atlas Ambiental (PDF)](https://www.itanhaem.sp.gov.br/atlasambiental/conteudo/1-Atlas-Ambiental-Capa-Apresentacao.pdf) exist. | n/a (LGPD) | n/a | **Do not use.** We could ask via e-SIC for a non-personal lot layer (needs an owner decision). |
| **Google Places** | – | – | paid, storage restricted | – | **Out of scope.** |

### CNEFE 2022 in Itanhaém

| Species (COD_ESPECIE) | Points | With establishment name |
|---|---:|---:|
| 1 private household | 92,944 | 0 |
| 2 collective household | 93 | 82 |
| 3 agricultural | 20 | 12 |
| 4 education | 116 | 116 |
| 5 health | 112 | 112 |
| 6 other purposes (shops, services, offices…) | 7,008 | 7,008 |
| 7 under construction | 4,190 | 0 |
| 8 religious | 342 | 342 |

| Coordinate quality (NV_GEO_COORD) | Points | Share |
|---|---:|---:|
| 1 original, on the address | 97,467 | 93.0% |
| 2 modified | 6,333 | 6.0% |
| 3–6 estimated (block face / block / locality) | 1,025 | 1.0% |

CNEFE names businesses, but not households. There is no privacy issue with the household points, since they carry an address and no names. We still should not present them as "who lives here".

### Wikidata items located in Itanhaém (P131*, with coordinates)

| QID | Label | Heritage | Image | Wikipedia |
|---|---|---|---|---|
| [Q55788863](https://www.wikidata.org/wiki/Q55788863) | Igreja Matriz de Santana | CONDEPHAAT, IPHAN | yes | – |
| [Q55788609](https://www.wikidata.org/wiki/Q55788609) | Igreja e Convento de Nossa Senhora da Conceição | CONDEPHAAT, IPHAN | yes | pt |
| [Q67103156](https://www.wikidata.org/wiki/Q67103156) | Casa de Câmara e Cadeia de Itanhaém | CONDEPHAAT | yes | – |
| [Q181544](https://www.wikidata.org/wiki/Q181544) | Ilha Queimada Grande | – | yes | pt, en |
| [Q7853550](https://www.wikidata.org/wiki/Q7853550) | Estação Ecológica dos Tupiniquins | – | yes | pt, en |
| [Q7455254](https://www.wikidata.org/wiki/Q7455254) | Parque Estadual Serra do Mar | – | yes | pt, en |
| [Q140371110](https://www.wikidata.org/wiki/Q140371110) | Cinemar Itanhaém | – | – | – |
| [Q31203643](https://www.wikidata.org/wiki/Q31203643) | Aeródromo Fazenda Caiçara | – | – | – |
| [Q104847769](https://www.wikidata.org/wiki/Q104847769) | Prefeitura (no label) | – | – | – |

The other two items are the municipality/locality and the microregion. A label search found no item for "Cama de Anchieta" or "Cama do Anchieta". "Boca da Barra" ([Q10352858](https://www.wikidata.org/wiki/Q10352858)) is a different place, in another municipality.

## Recommended info-panel data model

One record per clickable feature, built offline into a static JSON (or FlatBuffers) per tile, keyed by footprint ID. Every field carries a source key, so the panel can show the credits.

```jsonc
{
  "id": "ms:210311123:48211",          // footprint id (ADR-001 data or MS/OSM)
  "kind": "church",                     // normalised category
  "name": "Igreja Matriz de Sant'Ana",
  "address": "Praça Narciso de Andrade, s/n, Centro",
  "levels": 2,                          // or null
  "height_m": null,                     // only if measured/estimated, with source
  "tract_pop": 1180,                    // residents in census tract
  "landmark": {                         // only for Wikidata-linked features
    "qid": "Q55788863",
    "heritage": ["IPHAN", "CONDEPHAAT"],
    "summary": "…",                     // Wikipedia extract, ≤ 300 chars
    "wiki_url": "https://pt.wikipedia.org/wiki/…",
    "photo": { "url": "…", "author": "…", "license": "CC BY-SA 4.0" }
  },
  "src": { "name": "osm", "kind": "osm", "address": "cnefe", "levels": "osm",
           "tract_pop": "ibge", "landmark": "wikidata" }
}
```

The example values are illustrative. The address and population shown are not real data.

| Field | Source, in priority order | License | Attribution shown |
|---|---|---|---|
| footprint / hit-test | ADR-001 footprints → MS footprints → OSM | per ADR-001; ODbL | "Microsoft, © OpenStreetMap contributors" |
| `kind` | OSM `amenity`/`shop`/`building` → CNEFE species → "house" / "building" | ODbL / IBGE | "© OpenStreetMap contributors" / "IBGE CNEFE 2022" |
| `name` | OSM `name` → CNEFE `DSC_ESTABELECIMENTO` (title-cased) → none | ODbL / IBGE | same |
| `address` | OSM `addr:*` → nearest CNEFE point (street, number, neighbourhood) | ODbL / IBGE | same |
| `levels` / `height_m` | OSM `building:levels` → Google Open Buildings 2.5D (optional) → omit | ODbL / CC BY 4.0 | "© OSM" / "Google Open Buildings" |
| `tract_pop` | IBGE 2022 agregados por setor | IBGE | "IBGE Censo 2022" |
| `landmark.*` | Wikidata (QID via OSM `wikidata` tag or a manual list) | CC0 | "Wikidata" |
| `landmark.summary` | Wikipedia pt (fallback en) | CC BY-SA 4.0 | "Wikipedia", with a link |
| `landmark.photo` | Wikimedia Commons P18 | per file | author + license per photo |
| opening hours / phone / website | OSM only | ODbL | "© OSM" |

**Notes:**
- OSM + CNEFE + MS make the combined dataset a derivative database under ODbL. Keep the joined data separate per tile, publish the source and credits, and keep share-alike in mind if we ever publish the JSON.
- Matching CNEFE points to footprints: use point-in-polygon, and for points falling on the street, fall back to the nearest footprint within 15 m.
- The panel should show "Source: IBGE CNEFE 2022" on CNEFE names, because businesses move.

**Cheap ways to improve the data:**
- Add OSM `wikidata=*` tags to the convent and the Cama de Anchieta.
- Create Wikidata items for the Cama de Anchieta and Boca da Barra.
- Import the MS footprints into OSM through the [community import process](https://wiki.openstreetmap.org/wiki/Import/Guidelines) (slow, needs community approval).

These are public edits, so each needs an owner decision.

## Scripts

| Script | What it does | Requests |
|---|---|---|
| [`osm_completeness.py`](../../tools/live-survey/places/osm_completeness.py) | Building tag shares and POI counts by type | 2 Overpass queries, cached |
| [`ms_footprints_count.py`](../../tools/live-survey/places/ms_footprints_count.py) | Counts MS footprints inside the boundary | 1 CSV + 1 tile (21 MB) + 1 boundary polygon |
| [`cnefe_summary.py`](../../tools/live-survey/places/cnefe_summary.py) | CNEFE 2022 species, names and coordinate quality | 1 zip (2.3 MB) |
| [`wikidata_landmarks.py`](../../tools/live-survey/places/wikidata_landmarks.py) | Wikidata items in Itanhaém with heritage, images and sitelinks | 1 SPARQL query |

The cache goes in `tools/live-survey/*/cache/` and is git-ignored. Run with `python3 -I <script>` and add `--refresh` to refetch. The User-Agent is `itaverso-research (github.com/jonathanperis)`. No paid APIs were used.
