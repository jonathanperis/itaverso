# Google Photorealistic 3D Tiles over Itanhaém (spike for #2)

**Bottom line: all five Itanhaém areas have real photogrammetry. None is extruded-only or missing.**
Every view reached the deepest level of detail in the tileset, with a minimum geometric error of 2.0 m. The São Paulo reference reached the same level.
Buildings have textured façades, and the footbridge over SP-55 sits above the road. The texture is sharp enough to make out cars, beach umbrellas and individual rocks.
Most of Itanhaém is one or two storeys, so at 45° with a 400 m frame the scene looks almost flat. The 3D only stands out on the few tall buildings. Compare it with the Paulista reference.

Renders come from [`tools/3d-tiles-coverage`](../../../tools/3d-tiles-coverage), run by [`.github/workflows/3d-tiles-coverage.yml`](../../../.github/workflows/3d-tiles-coverage.yml).
The setup is headless Chromium (Playwright 1.65.1) with SwiftShader WebGL and CesiumJS 1.147.0, using `createGooglePhotorealistic3DTileset`. The globe, sky box and atmosphere are switched off.
**No renders are stored in this repo.** Google's Map Tiles policies forbid storing Content, so the verdicts below are written up from a visual check of the renders, and the images themselves were deleted. Runs [46077542294](https://github.com/jonathanperis/smallita/actions/runs/46077542294) (five Itanhaém areas) and [46078714938](https://github.com/jonathanperis/smallita/actions/runs/46078714938) (Paulista reference) produced them. To look again, re-run the workflow by hand. Its artifacts expire after 1 day.
Per-render stats are in [`renders.json`](renders.json).

## Verdict per area

| # | Area | Verdict | Quality notes |
|---|------|---------|---------------|
| 1 | Centro / Igreja Matriz de Sant'Ana | **Photogrammetry** | Sharp roof textures, solar panels and cars. Low buildings have short façades with windows; the curved apartment block south of the praça shows them clearly. Praça trees are soft green blobs with baked shadows. Geometry is not visibly melted. |
| 2 | Praia dos Sonhos + Cama de Anchieta | **Photogrammetry** | Best 3D of the five. Beach-front towers, including the round tower, have full textured façades. The Cama de Anchieta rocks are detailed boulder by boulder. Beach umbrellas and palms are flattened or "melted" into the sand. Surf is frozen into the water texture. |
| 3 | Boca da Barra | **Photogrammetry** | The river mouth, the sand spit and the rocky point (Ilha/Pedra) all read clearly. The water is a very dark, flat surface with frozen surf. Waterfront houses look like area 1. |
| 4 | Cibratel | **Photogrammetry** | Dense low-rise houses: crisp roofs and pools, short façades. The orla kiosks and dune vegetation are flat. The beach is wide and smooth with baked wet-sand banding. |
| 5 | Jardim Suarão | **Photogrammetry** | The Suarão point is inland, so this view shows no beach. It covers the SP-55 (Rod. Padre Manoel da Nóbrega) and housing blocks. The pedestrian footbridge is clearly elevated. Trees along the canal are blobby. |
| ref | Av. Paulista / MASP, São Paulo | **Photogrammetry** (reference) | Dense high-rise. Strongly 3D, with crisp façades and a detailed MASP. Trees are lumpy 3D canopy. This is what "well covered" looks like. Itanhaém uses the same LOD, but the city is low-rise. |

What this means for the illustration step (#1):
- **Shadows are baked into the imagery.** They are hard and dark, falling mostly toward the camera side. A stylisation pass will inherit them unless it relights the scene.
- **The sea has no 3D geometry.** It is a textured surface with frozen surf, which suits an illustrated look, but waves never line up across tiles.
- **Small objects are melted into the ground.** Umbrellas, palms and kiosks are part of the ground mesh, not separate objects. Expect them to be "painted on".

## Coordinates (verified against OSM on 2026-11-27)

The task's estimates were checked with Nominatim and Overpass. The estimate for Centro (≈ -24.183, -46.789) was right.

| id | lat, lon | Source |
|----|----------|--------|
| 01-centro-matriz | -24.18321, -46.78859 | OSM way 444654386, "Comunidade Nossa Senhora de Sant'Anna" on Praça Narciso de Andrade |
| 02-praia-dos-sonhos | -24.19610, -46.80120 | Midpoint of OSM node 4371192397, "Cama do Anchieta" (-24.19757, -46.80240), and the OSM beach "Praia do Sonho" (-24.19458, -46.79998) |
| 03-boca-da-barra | -24.18845, -46.78925 | Seaward end of OSM way 147044660 (Rio Itanhaém), where it meets coastline way 10900419. This is only about 600 m south of the Matriz. |
| 04-cibratel | -24.20494, -46.82454 | OSM node 4371192395, "Guarda-Vidas Posto Cibratel 2". ⚠ OSM has no Cibratel neighbourhood polygon. "Praia Cibratel" in OSM is a beach polygon centred far west (-24.2203, -46.8484), so the posto is a best guess for Cibratel I/II. |
| 05-suarao | -24.16198, -46.75329 | OSM node 5735530030 (place=suburb, "Suarão"). OSM's "Jardim Suarão" node is about 500 m NNW (-24.15782, -46.75523). Both are inland of SP-55, so the Suarão beach is not in frame. |
| 99-reference-paulista | -23.56150, -46.65596, h=815 m | OSM, MASP (Av. Paulista 1578) |

## Camera parameters

All values are in [`tools/3d-tiles-coverage/areas.json`](../../../tools/3d-tiles-coverage/areas.json). The camera pose was read back from Cesium after each render.

- **Frustum:** `Cesium.OrthographicFrustum`, width 400 m, aspect 1:1, near 1 m, far 12 km.
- **Coverage per shot:** 400 m across. Up the screen it covers about 566 m of ground, because 400 / sin 45° ≈ 566.
- **Heading 330°:** the camera looks north-north-west, roughly perpendicular to the SW–NE coastline, so the sea is at the bottom of the frame (see #4).
- **Pitch −45°.**
- **Range:** 3,000 m from the target point. The target height is 0–3 m ellipsoidal for Itanhaém and 815 m for Paulista.
- **Output:** 2048×2048 px at about 0.2 m/px across.
- **Tileset:** `maximumScreenSpaceError` 16 (Cesium default) and `showCreditsOnScreen: true`.
- **Shutter rule:** the screenshot is taken once `tileset.tilesLoaded` is true, no tile has loaded or changed load progress for 3 s, and that has held for 5 consecutive frames. The render loop is then paused so the screenshot sees a still page.
- **Attribution:** Cesium's credit bar stays visible at the bottom left with the Google Maps logo. The data attribution reported for every Itanhaém tile was just "Google".
  - ⚠ The logo renders light grey on our light credit bar. Before anything public, check it against Google's logo size and contrast rules.

## API usage in this spike

| Render | tile.googleapis.com requests |
|--------|------------------------------|
| Centro | 776 |
| Praia dos Sonhos | 698 |
| Boca da Barra | 584 |
| Cibratel | 664 |
| Suarão | 664 |
| Paulista (successful re-run) | 2,088 |
| **Total, both runs** | **7,500** (5,411 + 2,089) |

- The 7,500 total includes about 2,040 requests from a first Paulista attempt that failed at screenshot time.
- Each run made one root `root.json` request.
- Paulista needs about 3× the tiles of a low-rise Itanhaém view.
- The script has a hard request budget (`REQUEST_BUDGET`) as a safety net.

## Map Tiles API: quotas, pricing, ToS

Read on 2026-11-27. ⚠ marks things that are uncertain or that we could not verify.

**Billing and quotas**
- **SKU and tier:** the SKU is "Map Tiles API: Photorealistic 3D Tiles" (C6E1-98B2-DBD0), in the **Enterprise** tier.
- **Billable event:** the SKU list describes it as *"Request that returns a 3D tile."* — [SKU details](https://developers.google.com/maps/billing-and-pricing/sku-details)
- **Price per 1,000 events (monthly volume tiers):** — [pricing](https://developers.google.com/maps/billing-and-pricing/pricing)
  - first 1,000: free
  - up to 100k: $6.00
  - 100k–500k: $5.10
  - 500k–1M: $4.20
  - 1M–5M: $3.30
  - over 5M: $2.40
- **Quotas:** — [usage & billing](https://developers.google.com/maps/documentation/tile/usage-and-billing)
  - at most **10,000 root tileset requests per day** per project
  - one root request gives a session token good for about **3 hours** of renderer tile requests
  - renderer tile requests are unlimited per day but rate-limited to **12,000 QPM**
- ⚠ **Billing contradiction:** the usage page says renderer tile requests "don't impact your daily quota", but the SKU text bills per *tile* request. We did not confirm which applies.
  - If every tile is billable, this spike's ~7.5k requests cost about $39 of free-trial credit.
  - Rendering the whole city at this LOD would likely mean hundreds of thousands of tile requests.
  - Check the Cloud console billing report, read-only, before scaling up.
- ⚠ The marketing pricing page (mapsplatform.google.com/pricing) did not list a 3D Tiles price. The figures above come from the developers.google.com pricing page.

**Session and attribution** — [3D Tiles overview](https://developers.google.com/maps/documentation/tile/3d-tiles), [policies](https://developers.google.com/maps/documentation/tile/policies)
- **Approved renderer:** you must use a renderer that shows the attributions, for example CesiumJS ≥ 1.91 with `showCreditsOnScreen: true`.
- **Data attribution:** collect the `asset.copyright` strings from the visible tiles, sort them, and show them in one line, usually along the bottom.
- **Google Maps logo:** show it whenever possible, at 16–19 dp high and unmodified. Nothing may overlap or obscure the logo or the attribution.
- **Overlays:** your own 3D objects are allowed only if they are *not* "extracted, traced, or otherwise derived by hand or machine from Photorealistic 3D Tiles".

**Caching / storage** — [policies](https://developers.google.com/maps/documentation/tile/policies)
- **No storage:** "You must not pre-fetch, index, store, or cache any Content except under the limited conditions stated in the terms". No bulk downloading of tiles, and no storing or redistributing content outside the Services.
- **HTTP caching:** clients must honour `max-age`, `stale-while-revalidate`, `must-revalidate` and `private`.
- **Use limits:** the API is for "map visualizations" only. Image analysis, machine interpretation, object detection, geodata extraction and offline use are excluded.
- ⚠ The policies do not say whether a rendered screenshot counts as "Content" for these rules. We treat it as Content: renders are not committed, workflow artifacts are kept for 1 day, and the original artifacts were deleted.

**Derivative / stylized imagery**
- **Maps Platform Terms §3.2.3(c)**, as quoted on the [policies page](https://developers.google.com/maps/documentation/tile/policies): "Don't create content based on Google Maps Content. For example, don't trace or digitize features from satellite imagery, build 3D or terrain models…".
- **[Geo guidelines](https://about.google/brand-resource-center/products-and-services/geo-guidelines/)**, written for Google Maps/Earth screenshots rather than Map Tiles:
  - You may add labels or graphics to a screenshot, but "must not significantly alter how Google Maps … would look". Keep the attribution with the image and do not crop it.
  - For commercial web or app integration, they point you to Google Maps Platform instead.
- ⚠ **Not verified:** the [Maps Platform Terms](https://cloud.google.com/maps-platform/terms) and [Service Specific Terms](https://cloud.google.com/maps-platform/terms/maps-service-terms) pages did not load in our fetch, so we have no verbatim text from them.
- **Our reading, which is not legal advice:** an AI-stylised illustrated map traced or derived from these renders is in direct tension with §3.2.3(c) ("create content based on") and the geo guideline against significantly altering the imagery.
  - Small SF's approach (Google tiles → stylised tiles) looks like exactly the derivative use the terms discourage.
  - **This is a project-level risk for #1**, separate from coverage, and needs a decision. Options:
    - ask Google,
    - restrict use to live, attributed rendering,
    - or use the fallback base imagery (#3: satellite + extruded footprints). The decision belongs in ADR-001 (#5).
  - **Decided (2026-11-27):** smallita will not derive any tiles, models or style references from Google content. The base comes from open data (#3). Google 3D Tiles may only be shown live, with attribution, or used for internal spot checks like this one. See ADR-001 (#5).
