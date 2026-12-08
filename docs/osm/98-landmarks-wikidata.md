# Landmarks: Wikidata & OSM linking package (#98)

> **Status (2026-12-08):** Verified live Wikidata/OSM state and prepared ready-to-apply QuickStatements v1 + OSM changeset instructions. Creating the two missing Wikidata items requires a signed-in Wikimedia session (`hCaptcha` protected on `Special:NewItem`), and tagging the OSM objects requires signing into `openstreetmap.org`.

## 1. Live landmark status

| Landmark | OSM element | Current OSM state | Wikidata QID | Action needed |
|---|---|---|---|---|
| **Igreja Matriz de Sant'Ana** | [`way/444654386`](https://www.openstreetmap.org/way/444654386) (v3) | No `wikidata` tag | [`Q55788863`](https://www.wikidata.org/wiki/Q55788863) (exists) | Add `wikidata=Q55788863` on OSM |
| **Convento de N. Sra. da Conceição** | [`way/444654381`](https://www.openstreetmap.org/way/444654381) (v5) | No `wikidata` / `wikipedia` tag | [`Q55788609`](https://www.wikidata.org/wiki/Q55788609) (exists, `ptwiki`) | Add `wikidata=Q55788609` and `wikipedia=pt:Igreja e Convento de Nossa Senhora da Conceição` on OSM |
| **Casa de Câmara e Cadeia** | [`way/444654383`](https://www.openstreetmap.org/way/444654383) (v2) | `building=yes` only | [`Q67103156`](https://www.wikidata.org/wiki/Q67103156) (exists) | Add `wikidata=Q67103156` on OSM |
| **Cama de Anchieta** | [`node/4371192397`](https://www.openstreetmap.org/node/4371192397) (v1, `-24.1975685, -46.8024006`) | `tourism=attraction`, `name=Cama do Anchieta`, no `wikidata` | _Missing_ | Create Wikidata item → add `wikidata=<new QID>` to OSM `node/4371192397` & [`tools/places/landmarks.json`](../../tools/places/landmarks.json) |
| **Boca da Barra** | [`node/13369453669`](https://www.openstreetmap.org/node/13369453669) (v2, `-24.1884509, -46.7892525`, last node of Rio Itanhaém `way/147044660`) | Geometry node only (`Q22042738` is the river way) | _Missing for mouth in Itanhaém_ | Create Wikidata item → tag `natural=river_mouth`, `name=Boca da Barra`, `wikidata=<new QID>` on `node/13369453669` & [`landmarks.json`](../../tools/places/landmarks.json) |

## 2. QuickStatements v1 (Wikidata items to create)

Paste into [QuickStatements](https://quickstatements.toolforge.org/) while signed in with a Wikimedia account, then replace `<QID_CAMA>` / `<QID_BOCA>` below:

### Item 1 — Cama de Anchieta
```text
CREATE
LAST	Lpt	"Cama de Anchieta"
LAST	Len	"Cama de Anchieta"
LAST	Apt	"Cama do Anchieta"
LAST	Dpt	"formação rochosa e atração turística histórica em Itanhaém, São Paulo"
LAST	Den	"historic coastal rock formation and landmark in Itanhaém, Brazil"
LAST	P31	Q631305
LAST	P31	Q570116
LAST	P17	Q155	S854	"https://www2.itanhaem.sp.gov.br/turismo/"
LAST	P131	Q983491	S854	"https://www2.itanhaem.sp.gov.br/turismo/"
LAST	P625	@-24.1975685/-46.8024006	S248	Q936
LAST	P18	"ROGERIO CASSIMIRO-SP Itanhaem passarela e cama de anchieta (40845861022).jpg"
```

### Item 2 — Boca da Barra (Rio Itanhaém)
```text
CREATE
LAST	Lpt	"Boca da Barra"
LAST	Len	"Boca da Barra"
LAST	Dpt	"foz do Rio Itanhaém, em Itanhaém, São Paulo, Brasil"
LAST	Den	"mouth of the Rio Itanhaém in Itanhaém, Brazil"
LAST	P31	Q1233637
LAST	P17	Q155	S854	"https://www2.itanhaem.sp.gov.br/turismo/"
LAST	P131	Q983491	S854	"https://www2.itanhaem.sp.gov.br/turismo/"
LAST	P625	@-24.1884509/-46.7892525	S248	Q936
```

## 3. OpenStreetMap changeset instructions

Open the five features in JOSM or iD while logged into `openstreetmap.org` and upload in one single changeset:

- `way/444654386`: add `wikidata=Q55788863`
- `way/444654381`: add `wikidata=Q55788609`, `wikipedia=pt:Igreja e Convento de Nossa Senhora da Conceição`
- `way/444654383`: add `wikidata=Q67103156`
- `node/4371192397`: add `wikidata=<QID_CAMA>`
- `node/13369453669`: add `natural=river_mouth`, `name=Boca da Barra`, `wikidata=<QID_BOCA>`

Changeset tags:
- `comment=Add Wikidata links for Itanhaém landmarks`
- `source=survey;Wikidata`

After uploading, add `"n4371192397": "<QID_CAMA>"` and `"n13369453669": "<QID_BOCA>"` to [`tools/places/landmarks.json`](../../tools/places/landmarks.json) and close `#98` + Epic `#166`.
