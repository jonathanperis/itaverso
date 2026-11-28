# Buses in Itanhaém: what data exists (spike for #24)

**Bottom line:**
- **Intercity (ex-EMTU) lines have an official, free, current static GTFS.** It comes from ARTESP, is licensed CC BY, and is updated roughly monthly. It includes route shapes and stop-level times for all 5 lines that serve Itanhaém.
- **Municipal lines have no feed.** They do have an official timetable and itinerary PDF from the prefeitura, valid from 1 Dec 2025: 13 lines, about 21 vehicles, with departure times and the list of streets each line uses.
- **No public real-time feed (GTFS-RT or an API) was found for either system.**
- **OpenStreetMap has no bus route relations in Itanhaém.** It has only 15 unnamed bus stops.

So the plan is to use the ARTESP GTFS as-is for intercity buses. For municipal buses we build a small GTFS of our own from the PDF and draw the routes on the OSM road graph. Both are then simulated from the timetable; nothing is truly live. Details are in [Plan](#plan-for-66-and-63).

Data checked on 2026-11-27/28. Scripts are in [`tools/live-survey/buses`](../../tools/live-survey/buses).

## What exists

| Source | What it has | License / terms | Updated | Quality |
|---|---|---|---|---|
| [ARTESP open data: GTFS](https://dadosabertos.artesp.sp.gov.br/dataset/gtfs) (`artesp_gtfs.zip`, 47 MB) | Static GTFS for **all** SP state metropolitan bus lines (ex-EMTU): 822 routes, 25,105 stops. Files: agency, calendar, fare_attributes, fare_rules, feed_info, routes, shapes, stop_times, stops, trips. | "Creative Commons Atribuição" (CC BY) on the CKAN dataset. The exact version is not stated (not verified). Attribute "ARTESP". | Versions on the portal: 2026-06-10, 2026-09-08, 2026-10-07, 2026-11-09 (`feed_version` 20261109). That is roughly monthly. | Good for our use. Every trip has a `shape_id`. Stop times have second precision, which looks interpolated between timepoints (e.g. 04:10:00 then 04:11:26). `agency.txt` lists only "ARTESP", not the operator (BR Mobilidade). The calendar is a single all-year Weekday/Saturday/Sunday pattern (20260101–20261231) with no holiday exceptions. |
| [Mobility Database](https://mobilitydatabase.org) catalog ([feeds_v2.csv](https://files.mobilitydatabase.org/feeds_v2.csv)) | **No feed** covers Itanhaém or the Baixada Santista. The only nearby entry is the Rivi Bike GBFS (Riviera de São Lourenço, Bertioga). The ARTESP feed is not listed. | n/a | Catalog fetched 2026-11-27 | n/a |
| [Transitland](https://www.transit.land/feeds/f-6g-artesp) `f-6g-artesp` | Search results show an ARTESP static GTFS listed as CC-BY-4.0. | CC-BY-4.0 per Transitland (not verified: the page returns 403 to automated fetches). | not verified | Probably the same ARTESP file. |
| EMTU open data (`emtu.sp.gov.br/emtu/dados-abertos`) | **Gone.** It now redirects to the ARTESP home page. EMTU was wound down in 2025 ([decree 69.375/2025](https://www.al.sp.gov.br/repositorio/legislacao/decreto/2025/decreto-69375-21.02.2025.html); [ARTESP took over in March 2025](https://diariodotransporte.com.br/2025/03/22/artesp-absorve-servicos-e-fiscalizacao-da-emtu-veja-como-fica-o-transporte-metropolitano/)). The old [World Bank copy of the EMTU GTFS](https://datacatalog.worldbank.org/search/dataset/0043633/sao-paulo-brazil-general-transit-feed-specification-gtfs) is from 2017. | n/a | n/a | Do not use. |
| [Prefeitura: "Horário do Ônibus"](https://www.itanhaem.sp.gov.br/horario-do-onibus/) → [Anexo II, Projeto Básico, Linhas a partir de 01 Dez 25 (PDF, 14 pages)](https://www.itanhaem.sp.gov.br/wp-content/uploads/2025/12/Anexo-II-Projeto-Basico-Linhas-apartir-de-01-Dezembro-25.pdf) | All municipal lines. For each: the outbound and return itinerary as a list of street names, departure times from both ends for Weekday, Saturday and Sunday, trip distance, and fleet size. The previous version ([from 15 Aug 2024](https://www.itanhaem.sp.gov.br/wp-content/uploads/2025/07/Anexo-II-Projeto-Basico-Linhas-apartir-de-15-de-Agosto-2024-1.pdf)) is also online. | An official public act (annex to a public-service contract). Under [Lei 9.610/98 art. 8, IV](https://www.planalto.gov.br/ccivil_03/leis/l9610.htm), official acts are not protected by copyright. Treating it as free to reuse is our reading, not legal advice (not verified). Credit "Prefeitura de Itanhaém". | Irregular: two versions in about 16 months. | Good enough to simulate. The PDF has a text layer, so `pdftotext -layout` works, but the tables need hand cleanup (a few stray characters). It has no stop locations and no coordinates. |
| Real-time: BR Mobilidade app "Quanto Tempo Falta" | Live arrival predictions for the intercity lines inside a closed app ([Diário do Transporte, Jul 2026](https://diariodotransporte.com.br/2026/07/16/br-mobilidade-reformula-bilhetagem-na-baixada-santista-com-foco-na-experiencia-do-usuario/)). | No public API or GTFS-RT found (not verified that none exists). Scraping the app is not acceptable. | n/a | Not usable. |
| Real-time: municipal | Nothing found. | n/a | n/a | n/a |
| OSM `type=route` + `route=bus` | **0** relations touch Itanhaém (query by area and by stop membership). The wider box from Peruíbe to Santos has 29 bus route relations, all for Santos, São Vicente, Praia Grande or Cubatão lines (EMTU 927, 931, 934, 942, 943 and municipal Santos lines). **None** is for 905, 910, 921 or 955. | ODbL | OSM base 2026-11-28T00:45Z | Inside Itanhaém there are 15 `highway=bus_stop` nodes, none named. |

### Intercity lines that serve Itanhaém (ARTESP GTFS, version 20261109)

These are routes with at least one stop inside a bounding box around the municipality. Counts are trips per service day, both directions together.

| Line | Route (as in GTFS) | Weekday | Sat | Sun | First–last departure (from the origin) | Shapes |
|---|---|---:|---:|---:|---|---|
| 905 | Peruíbe (Terminal Rodoviário) – São Vicente (Terminal Barreiros) | 37 | 32 | 32 | 00:00, then 04:31–23:59 (a few night trips) | yes |
| 910 | Peruíbe (Terminal Rodoviário) – Santos (Terminal Rodoviário) | 53 | 46 | 46 | 00:30–23:59 (a few night trips) | yes |
| 921 | Itanhaém (Terminal Rodoviário) – Santos (Terminal Rodoviário) | 47 | 16 | 0 | 04:10–22:22 | yes |
| 921VP1 | Praia Grande (Litoral Plaza Shopping) – Itanhaém (Terminal Rodoviário) | 1 | 1 | 0 | 05:00 / 17:00 | yes |
| 955 | Peruíbe (Terminal Rodoviário) – Praia Grande (Terminal Tático) | 61 | 40 | 32 | 04:10–22:40 | yes |

That is **199 intercity trips on a weekday** through Itanhaém. A single 921 trip has 99 stops and takes 2 h 20 min (04:10 → 06:30). The flat fare in `fare_attributes` is R$ 5.40 (the real fare may differ, not verified). The operator is BR Mobilidade, under [concession STM 02/2015 (RMBS)](https://dadosabertos.artesp.sp.gov.br/dataset/contratos-de-concessao-onibus-emtu).

No line runs Itanhaém – Mongaguá only. Mongaguá lies on the way north for 905, 910, 921 and 955 (inferred from the route ends; not checked stop by stop).

### Municipal lines (prefeitura PDF, valid from 1 Dec 2025)

| Line | Name | Type | Fleet | Round trip | Headway (weekday, as published) |
|---|---|---|---:|---:|---|
| 01 | 4ª Agência / CESP | diametral | 2 | 38.7 km | hourly, 06:00–23:00 from both ends |
| 03 | CESP / Loty | diametral | 2 | 30.6 km | hourly, 06:30–23:30 |
| 05 | Gaivota via Pista / Centro | circular | 2 | 35.3 km | ~30–40 min, 05:50 → evening |
| 06 | Gaivota via Cibratel / Oásis | diametral | 2 | 43.3 km | see PDF |
| 10-1 / 10-2 | Equitação / Centro (via CDHU / via Iemanjá) | radial | 1 + 1 | 31.0 / 30.3 km | see PDF |
| 12-1 / 12-2 | Raminho / Centro, Loty / Centro | radial | 1 (shared) | 29.7 / 22.0 km | see PDF |
| 13 | Cabuçu / Centro via Pista | radial | 1 | 14.7 km | see PDF |
| 14-1 / 14-2 | Mambú / Centro, Aguapeú / Centro | radial | 1 (shared) | 39.4 / 24.4 km | see PDF |
| 15 | Rio Preto / Centro | radial | 1 | see PDF | see PDF |
| 19 | UPA-Rodoviária / Campos Elíseos via Suarão | diametral | 2 (minibus) | see PDF | see PDF |
| 29 | Gaivota via Cibratel / Oásis | diametral | 2 | 43.3 km | see PDF |
| 31 | CESP via CDHU / Centro | circular | 1 (minibus) | see PDF | see PDF |
| 33 | Guapurá / UPA-Rodoviária | circular | 2 | 22.3 km | every 30 min |

That makes about 21 vehicles on 13 numbered lines, with 4 lines split into variants. The current operator is probably Rápido Expresso Fênix. It ran the service under an emergency contract from Dec 2020 and was later reported as the tender winner ([Diário do Litoral](https://www.diariodolitoral.com.br/cotidiano/expresso-fenix-e-escolhida-para-o-servico-de-transporte-em-itanhaem/)). Not verified for 2026.

## Plan for #66 and #63

1. **Road graph (#63).** Use OSM roads clipped to the municipality: 4,020 `highway=*` ways, of which 3,664 are drivable classes (motorway…service). This is also the routing graph for buses.
2. **Intercity buses.** Ingest the ARTESP GTFS (filter to the 5 routes above and their shapes), and refresh it monthly in a short scheduled job (CKAN `package_show?id=gtfs`, newest zip resource).
   - Interpolate the bus position along `shapes.txt` from `stop_times`. Snap the shapes to the OSM graph only for drawing.
   - Credit "ARTESP (CC BY)".
3. **Municipal buses.** Turn the PDF into a small hand-checked GTFS (`agency`, `routes`, `trips`, `stop_times` with first/last departures only, `calendar` WD/SAT/SUN, and `shapes`).
   - **Shapes:** route each line's street list through the OSM graph, as an ordered list of named ways in OSRM/Valhalla-style "via street" order. Fix it by hand where streets repeat.
   - **Stops:** the PDF has none. Place virtual stops every ~300 m along the shape, plus the 15 OSM stops and the terminals (Rodoviária, UPA, Praça Benedito Calixto).
   - **Times:** spread each trip linearly over its length. Use 20 km/h average speed, or the round-trip distance divided by the headway × fleet check in the PDF.
   - Credit "Prefeitura de Itanhaém".
   - Re-check the prefeitura page monthly. If the PDF filename changes, a human redoes the transcription.
4. **Simulation, not live.** Both systems run "on schedule" with small random delays, and the UI labels them as scheduled positions. If ARTESP or BR Mobilidade ever publishes GTFS-RT, swap it in for the intercity lines.
5. **Optional, needs an owner decision:** add the 13 municipal routes to OSM as PTv2 relations. That gives the data back to the community. It is a mapping task, needs local survey for stops, and becomes public OSM data.

### Open questions
- Is the ARTESP CC BY version 4.0? The portal only says "Creative Commons Atribuição" (not verified).
- Who is the 2026 municipal operator, and does it have any AVL/GPS feed it could share? We could ask the prefeitura via e-SIC ([transparencia.itanhaem.sp.gov.br](https://transparencia.itanhaem.sp.gov.br/servico-de-informacao-ao-cidadao/)). That needs an owner decision, because the request is sent under the owner's name.

## Scripts

| Script | What it does | Requests |
|---|---|---|
| [`overpass_bus_routes.py`](../../tools/live-survey/buses/overpass_bus_routes.py) | OSM bus route relations and stops in Itanhaém | 1 Overpass query, cached |
| [`artesp_gtfs_itanhaem.py`](../../tools/live-survey/buses/artesp_gtfs_itanhaem.py) | Finds the newest ARTESP GTFS via CKAN and summarises the routes through Itanhaém | 1 CKAN call + 1 zip download (47 MB), cached |

The cache goes in `tools/live-survey/*/cache/` and is git-ignored. Run with `python3 -I <script>` and add `--refresh` to refetch. The User-Agent is `itaverso-research (github.com/jonathanperis)`. No paid APIs were used.
