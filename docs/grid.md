# Projection, tile grid and coverage area

- **Issue:** #4 (epic #1)
- **Used by:** base render #33, stitch #35, pyramid #36, coverage tracker #37, viewer #40, cost model #17
- **Files:** [`grid/coverage.geojson`](grid/coverage.geojson) (phase areas), [`tools/grid/`](../tools/grid) (parameters, maths, scripts)
- **Map data:** © OpenStreetMap contributors, ODbL 1.0 (details in [Data and licences](#data-and-licences))

## Summary

| What | Value |
|---|---|
| Camera | Orthographic, pitch −45°, heading 330° (looking NNW, sea at the bottom) |
| Grid | Square cells in the camera's image plane, cell (0, 0) centred on the Igreja Matriz de Sant'Ana |
| Resolution (deepest level) | 0.25 m per px across the screen, 0.354 m of ground per px up the screen |
| Generation frame | 1024 × 1024 px (256 m × 256 m of image plane) |
| Cell core (grid step) | 896 × 896 px (224 m across, 317 m of ground up the screen) |
| Overlap between frames | 128 px (32 m); the seam is cut inside it and feathered 14 px each side (#35) |
| Pyramid tiles | 512 × 512 px, 9 levels (z 0–8), z 8 = 0.25 m/px |
| Seed cell | (0, 0), Igreja Matriz de Sant'Ana |
| Coverage | Urban coastal strip of Itanhaém + river / forest edge: 969 cells, about 69 km² of ground |
| Size | 0.78 Gpx stitched; 1,309 generation calls including an assumed 35 % retry rate |

All numbers come from [`tools/grid/params.json`](../tools/grid/params.json) and the scripts below. Change the parameters there, not here, then re-run the scripts and update the quoted output.

## 1. Camera and projection

### Choice

- **Orthographic, not perspective.** Every cell is drawn with the same camera direction and the same scale, so neighbouring cells line up and a building looks the same wherever it sits on the map. This is what the coverage spike (#2) used.
- **Pitch −45°.** The camera looks down at 45°. Itanhaém is mostly one or two storeys (#2), so a steeper view (top-down) would hide almost all façades, and a flatter one (the 30° of classic isometric pixel art) would hide streets behind buildings and stretch each cell further up the screen. 45° also keeps the maths simple: ground up the screen is foreshortened by exactly sin 45° ≈ 0.707.
- **Heading 330°.** The camera looks north-north-west. The Itanhaém coast runs WSW–ENE, so this looks straight inland with the sea at the bottom of the screen and the Serra do Mar at the top. Measured on the OSM coastline in the grid's own frame, the coast tilts only about 2° from horizontal over its 22 km, so the whole city becomes one long horizontal strip. That keeps the canvas narrow (about 24 × 5 km) instead of a diagonal band with lots of empty corners.
- **Downside of 330°, accepted:** Itanhaém is in the southern hemisphere, so the sun is mostly to the north. Looking north means we see the shaded side of buildings, and the shadows baked into the 3D Tiles fall toward the camera (#2). The style pass has to handle this. Turning around (heading 150°) would show sunlit façades but put the sea at the top, which reads badly for a coastal town.

### The grid lives in the image plane

The grid is **not** a lon/lat or Web Mercator grid. It is a grid of squares on the camera's picture plane. On the ground, each cell is a rotated rectangle, 224 m wide (along the coast, toward 60°) and 317 m deep (toward 330°). Anything taller than the ground shifts up the screen: 1 m of height moves a point up by 0.707 m, which is 2.83 px. A 30 m tower in one cell can therefore poke into the cell above it; that is normal for this kind of map, and each frame simply renders whatever projects into it.

### Exact maths

Every implementation (#33 in JavaScript/Cesium, #36 and #40 in Rust) must use these formulas with the constants below. The reference implementation is [`tools/grid/itaverso_grid.py`](../tools/grid/itaverso_grid.py) (Python stdlib, about 150 lines). Run it to get the test vectors further down.

**Constants**

| Name | Value |
|---|---|
| Origin O | lon −46.78859°, lat −24.18321°, h 0 m (WGS84 ellipsoidal). The Matriz, OSM way 444654386, as in #2 |
| Heading h | 330° |
| Tilt t | 45° (pitch −45°) |
| m | 0.25 m per px |
| C | 896 px (cell core) |
| F | 1024 px (frame) |

**Step 1: lon, lat, height → ECEF** (WGS84, a = 6378137, f = 1/298.257223563, e² = f(2 − f))

```
N = a / sqrt(1 − e² sin²φ)
x = (N + h) cos φ cos λ
y = (N + h) cos φ sin λ
z = (N(1 − e²) + h) sin φ
```

**Step 2: ECEF → ENU at the origin O** (one fixed frame for the whole city, never a per-tile frame)

```
d = P_ecef − O_ecef
e = −sin λ0 · dx + cos λ0 · dy
n = −sin φ0 cos λ0 · dx − sin φ0 sin λ0 · dy + cos φ0 · dz
u =  cos φ0 cos λ0 · dx + cos φ0 sin λ0 · dy + sin φ0 · dz
```

**Step 3: ENU → image plane.** The camera axes in ENU are:

```
right R = ( cos h,        −sin h,        0     )   = (0.866, 0.5, 0)      toward 60°
up    U = ( sin h · sin t,  cos h · sin t,  cos t )   = (−0.354, 0.612, 0.707)
dir   D = ( sin h · cos t,  cos h · cos t, −sin t )   = (−0.354, 0.612, −0.707)  looking NNW and down

X = (e, n, u) · R      metres to the right of the origin
Y = (e, n, u) · U      metres up the screen
depth = (e, n, u) · D  metres away from the camera (for depth maps, #33)
```

**Step 4: image plane → pixels → cell**

```
px = X / m            (deepest-level canvas pixels, x to the right)
py = −Y / m           (y down, like an image)
i  = floor(px / C + 0.5)
j  = floor(py / C + 0.5)
```

Cell (i, j) has its core from `((i − ½)C, (j − ½)C)` to `((i + ½)C, (j + ½)C)` and its frame from `(iC − F/2, jC − F/2)` to `(iC + F/2, jC + F/2)` in canvas px. Cell (0, 0) is centred on the Matriz. `j` grows toward the sea (down the screen) and `i` grows toward Mongaguá.

**Inverse (viewer → map position).** Given canvas px and a height (for example 0 m for the ground), solve Step 3 for e and n with u ≈ h, convert ENU → ECEF → geodetic, correct u by the height difference and repeat 3–4 times. `px_to_lonlat()` in the reference implementation does this and round-trips to under 1 mm.

**Earth curvature.** Because the frame is a single tangent plane at the Matriz, sea level 12 km away sits about 11 m "below" the plane (u ≈ −11 m), which moves it down the screen by about 8 m (32 px) compared with a flat-earth formula. This is harmless as long as nobody uses a flat lon/lat shortcut. Use the ECEF formulas above.

### Camera for the base render (#33)

Do **not** call Cesium's `lookAt(target, HeadingPitchRange)` per cell. That builds the heading in the *cell's* local frame, which turns by about 0.1° per 10 km and would make the grid drift. Instead use one fixed orientation (from the origin's ENU frame) and only move the camera:

```
position  = O_ecef + M · (X_c·R + Y_c·U − 3000·D)     with X_c = i·C·m, Y_c = −j·C·m
direction = M · D
up        = M · U
OrthographicFrustum width = F · m = 256 m, aspect 1:1, render 1024 × 1024 px
```

where M turns ENU vectors into ECEF (columns east, north, up at the origin). `cell_camera(i, j)` returns these values. In Cesium: `camera.setView({destination, orientation: {direction, up}})`.

At the seed cell this is the same camera the #2 spike used at the Matriz (heading 330°, pitch −45°, 3,000 m back), only with a 256 m frustum instead of 400 m.

### Test vectors

Output of `python3 tools/grid/itaverso_grid.py`. Other implementations should reproduce these to within 0.01 px.

| Point | lon, lat, h | X, Y (m) | px, py | cell (i, j) |
|---|---|---|---|---|
| Igreja Matriz de Sant'Ana | -46.78859, -24.18321, 0 | 0.00, 0.00 | 0.0, -0.0 | 0, 0 |
| same point, 10 m higher | -46.78859, -24.18321, 10 | -0.00, 7.07 | -0.0, -28.3 | 0, 0 |
| Boca da Barra (river mouth) | -46.78925, -24.18845, 0 | -348.27, -331.72 | -1393.1, 1326.9 | -2, 1 |
| Cama de Anchieta | -46.8024, -24.19757, 0 | -2010.37, -478.24 | -8041.5, 1913.0 | -9, 2 |
| Posto Cibratel 2 | -46.82454, -24.20494, 0 | -4366.52, -184.00 | -17466.1, 736.0 | -19, 1 |
| Suarão (place node) | -46.75329, -24.16198, 0 | 4282.22, 170.35 | 17128.9, -681.4 | 19, -1 |

```
Seed cell (0, 0) camera, ECEF metres:
  position   3987631.046, -4243152.402, -2599352.996
  direction  -0.527580, 0.045223, 0.848301
  up         0.355744, -0.895046, 0.268960
  orthographic frustum width 256 m, aspect 1:1
```

## 2. Tile parameters

### Resolution: 0.25 m per px

| Check | At 0.25 m/px |
|---|---|
| 3D Tiles detail (#2: deepest level has a geometric error of about 2 m) | 2 m = 8 px. The mesh is no sharper than that, so a finer grid would only add pixels of the same blobs. The textures are sharper than the mesh (cars and umbrellas were readable at 0.2 m/px in #2), so we keep most of what is really there. |
| Cesium level of detail | With the default `maximumScreenSpaceError` 16, the deepest level loads while its parent is more than 16 px of error. #2 reached the 2 m level at 0.195 m/px. At 0.25 m/px this is close to the limit, so **#33 should set `maximumScreenSpaceError` to 8** to be sure it reaches the deepest level. Not verified: the parent level's geometric error (we assume about 4 m). |
| Image model input | One frame is 1024 × 1024 px, about 1 megapixel. That is the native square size of the models in the #16 bake-off (the xAI smoke test tile in `docs/research/xai-smoke` is 1248 × 832, also about 1 MP). Bigger inputs get downscaled by the model and lose detail. |
| Objects people look for | A car (4.5 m) is about 18 px long, a one-storey house (8 m wide) is about 32 px, a 15 m church front is 60 px. Enough to draw windows, boats and kiosks. |
| Cost | Cell count goes with 1 / resolution². See [what-if](#what-if-other-resolutions) for 0.35 and 0.5 m/px. |

At 0.25 m/px one frame covers 256 m × 256 m of image plane, which is 256 m across and 362 m of ground up the screen. The #2 spike frame (400 m at 2048 px, 0.195 m/px) had a little more detail per pixel and covered about 2.4 times the area.

### Overlap, seams and the cell step

- Each generation call draws a **1024 px frame**, but only its **896 px core** belongs to that cell. Neighbouring frames overlap by **128 px** (32 m), 64 px on each side of every cell edge.
- The seam finder (#35) cuts a minimum-cost path through the 128 px overlap and feathers 14 px on each side of the path. With 14 px kept clear at both ends, the path can wander over a 100 px wide corridor to dodge roofs and cars.
- The overlap also gives the model context: when the job runner (#34) grows out from the seed, every new frame already contains a 64 px strip of each drawn neighbour.
- Overhead: each cell costs one full 1024² frame for 896² new pixels, so we generate about 1.31× the pixels we keep.

### Deep-zoom pyramid (#36, #40)

- Tile size **512 × 512 px**, the same as the viewer POC (`TILE = 512` in `crates/viewer`; `itaverso_shared::pyramid::TILE_PX`).
- The pyramid is cut from the stitched canvas, not from the generation frames, so the 896 px cells and the 512 px pyramid tiles do not need to line up.
- Pyramid origin: the top-left corner of the cell bounding box of the **whole** coverage (all phases), at canvas px **(−57792, −15680)**. It is fixed now, so later phases fill in tiles instead of re-indexing the pyramid. Pyramid pixel = canvas px − origin.
- Levels z 0 to 8. z 8 is the full 0.25 m/px canvas, each level up halves it, and z 0 fits in a single tile.

| Level z | Size px | m/px | Tiles with content | Tiles in full grid |
|---|---|---|---|---|
| 8 | 94976 x 19712 | 0.25 | 3097 | 7254 |
| 7 | 47488 x 9856 | 0.5 | 861 | 1860 |
| 6 | 23744 x 4928 | 1 | 240 | 470 |
| 5 | 11872 x 2464 | 2 | 76 | 120 |
| 4 | 5936 x 1232 | 4 | 27 | 36 |
| 3 | 2968 x 616 | 8 | 12 | 12 |
| 2 | 1484 x 308 | 16 | 3 | 3 |
| 1 | 742 x 154 | 32 | 2 | 2 |
| 0 | 371 x 77 | 64 | 1 | 1 |
| **all** | | | **4319** | 9758 |

"Tiles with content" are the tiles touched by a covered cell. The rest of the bounding box is sea or hinterland and is never written. The viewer can fill it with a plain colour or a cheap procedural texture.

## 3. Coverage area

[`grid/coverage.geojson`](grid/coverage.geojson) holds one feature per phase area, each with `name`, `phase`, `issue`, `tiles` (cell count), `areaKm2Ground` and a `note`. GitHub shows it as a map.

### Scope: the urban coastal strip

**In scope (Phases 2–6):** the band from the sea to just inland of the SP-55 (Rodovia Padre Manoel da Nóbrega), inside the Itanhaém municipal boundary, from the Peruíbe border to the Mongaguá border. That is about 22.6 km of coast (image X from about −13.4 km to +9.2 km from the Matriz). Phase 6 adds a strip of Atlantic Forest edge above it and the Rio Itanhaém corridor upstream.

**Out of scope:** the hinterland. Itanhaém is a large municipality that reaches far into the Serra do Mar, and most of it is forest, river plain and rural land. OSM place nodes we leave out on purpose: Jardim Aguapeu, Aldeia Tangará and Rio Branco (all more than 2 km inland of SP-55). They could be added later as their own phase.

### How the polygon is built

[`tools/grid/build_coverage.py`](../tools/grid/build_coverage.py) works in the image plane on a 25 m raster:

1. **Seaward edge:** the OSM mainland coastline minus a 150 m sea margin, so surf and the waterline are drawn. Ilha Giruva, an island at the river mouth that belongs to the municipality in OSM, is included.
2. **Inland edge:** SP-55 plus 250 m. Around OSM bairro nodes that sit up to 2 km north of SP-55 (Jardim Oásis, Umuarama, Guapiranga, Anchieta, Cidade de Anchieta, Jardim Ivoty, Magalhães, Savoy, Jardim Suarão, Vila N. S. de Sion), the edge is pushed out to 400 m past the node.
3. **Sides:** the Itanhaém municipal boundary (OSM relation 298298).
4. **River split:** the Rio Itanhaém (OSM way 147044660) splits the strip near Centro. The west bank (Praia dos Sonhos side) is told apart from the east bank (Centro side) by a flood fill from Cama de Anchieta.
5. **Cuts across the coast** (constant image X, so perpendicular to the coast on screen) at −9.5 km, −2.3 km and +1.0 km from the Matriz split the rest.
6. **Phase 6 river / forest edge:** a 300 m band inland of the whole strip, plus a 350 m-wide-each-side corridor along the first 8 km of the river from its mouth.

OSM has no bairro boundary polygons here, only place nodes, so the phase boundaries are our cut lines, not official limits. The inland edge is an estimate, accurate to a few hundred metres. OSM residential landuse is too sparse in Itanhaém to use.

### Phase areas

| Phase | Issue | Area | What it contains |
|---|---|---|---|
| 2 | #46 | Centro | East bank of the river, from the sea to SP-55 + 250 m, up to 1 km east of the Matriz: Igreja Matriz de Sant'Ana, Convento de N. S. da Conceição, Praça Narciso de Andrade |
| 2 | #47 | Praia dos Sonhos + Cama de Anchieta + Boca da Barra | West bank of the river mouth (the Boca da Barra sand spit and Ilha Giruva) to 2.3 km west of the Matriz, just past Cama de Anchieta, from the sea to SP-55 + 250 m |
| 6 | #76 | Cibratel, Jardim Suarão, Belas Artes | West: Belas Artes, Cibratel, Grandesp and Santa Júlia, to 9.5 km west of the Matriz. East: Jardim Ivoty, Suarão and on to the Mongaguá border. Also the bairros just north of SP-55 around Centro (Oásis, Umuarama, Guapiranga) |
| 6 | #77 | Gaivota, Loty, Jardim Coronel and the south strip | From 9.5 km west of the Matriz to the Peruíbe border (Balneário Gaivota, Santa Cruz) |
| 6 | #78 | River and Atlantic Forest edge | 300 m forest band above the whole strip, plus the Rio Itanhaém corridor upstream |

Notes:
- The Boca da Barra cell (−2, 1) is on the river line. It goes to Centro (#46) because 80 % of it lies on the east bank, but #47 needs it drawn first as context. #46 runs first anyway.
- **Not verified:** Loty and Jardim Coronel are not mapped in OSM (no place node, and Nominatim found nothing). We assume they are part of the south strip, as the title of #77 suggests.
- **Open question:** no issue names the stretch from Suarão to the Mongaguá border (about +5 to +9 km). We put it in #76 with Jardim Suarão. It could move to its own issue.
- #76 is much bigger than the others (half of all cells). It may be worth splitting into a west and an east issue.

### Seed tile: Igreja Matriz de Sant'Ana

The seed is cell (0, 0), centred on the Matriz. Boca da Barra is cell (−2, 1), two cells away and 600 m south, so it is drawn in the first or second batch either way. We chose the Matriz because:

- **It sets the style.** The seed is the reference every other tile copies. The Matriz cell is all land: roofs, a praça with trees, the church, the Convento and streets. These are the things the city is mostly made of. A seed that is half water and rocks (Boca da Barra) teaches the model little about houses.
- **It is the landmark.** It is the historic centre and the first thing people will look for, and #46 (the first Phase 2 issue) lists it first.
- **The #2 spike already rendered it** at the same heading and pitch, with sharp roofs and façades, so the base is known to be good.
- **It spreads well.** Growing outward from the Matriz reaches the river mouth, the beach and Praia dos Sonhos within a couple of rings, so water and sand get styled next to finished land rather than on their own.

## 4. Counts

Output of `python3 tools/grid/count_tiles.py` (cells are counted when their core overlaps an area; a cell on a boundary goes to the area that holds most of it, so nothing is counted twice):

```
Parameters: 0.25 m/px, cell core 896 px, frame 1024 px, overlap 128 px, retry rate 35%
One cell = 224 m across x 317 m of ground along the view = 0.0710 km2 of flat ground
```

| Area | Phase | Issue | Cells | Ground km2 (cells) | Stitched Gpx | Calls incl. retries |
|---|---|---|---|---|---|---|
| Centro | 2 | #46 | 37 | 2.6 | 0.030 | 50 |
| Praia dos Sonhos + Cama de Anchieta + Boca da Barra | 2 | #47 | 57 | 4.0 | 0.046 | 77 |
| Cibratel, Jardim Suarão, Belas Artes | 6 | #76 | 484 | 34.3 | 0.389 | 654 |
| Gaivota, Loty, Jardim Coronel and the south strip | 6 | #77 | 154 | 10.9 | 0.124 | 208 |
| River and Atlantic Forest edge | 6 | #78 | 237 | 16.8 | 0.190 | 320 |
| **Total** | | | **969** | **68.8** | **0.778** | **1309** |

```
Generated pixels (frames incl. overlap and retries): 1.373 Gpx
Cell range: i -64..41, j -17..4; pyramid origin (canvas px of the top-left corner) = (-57792, -15680)
Canvas bounding box: 94976 x 19712 px = 1.87 Gpx (23.7 km x 4.9 km image plane)
```

For the cost model (#17):

| | Phase 2 | Phase 6 | Total |
|---|---|---|---|
| Cells (one base render + one model call each) | 94 | 875 | 969 |
| Model calls with 35 % retries | 127 | 1,182 | 1,309 |
| Base renders (#33) with the same retries | 127 | 1,182 | 1,309 |

- **The 35 % retry rate is an assumption**, not a measurement. The #16 bake-off and the #38 QA tooling should replace it with a measured number. Calls scale linearly: at 50 %, the total is 1,454.
- Base renders only need repeating when the render itself fails, not when the style fails. Counting them with the same retry rate is the cautious bound.
- One frame of 3D Tiles costs a few hundred tile requests. #2 measured 584–776 per 400 m frame, and a 256 m frame should need fewer. Not verified for this frame size. The per-request billing question from #2 is still open.

### What-if: other resolutions

The same script with `--mpp` (cell size in px unchanged):

| m/px | Cells | Calls incl. retries | Stitched Gpx |
|---|---|---|---|
| 0.25 (chosen) | 969 | 1,309 | 0.778 |
| 0.35 | 510 | 689 | 0.409 |
| 0.5 | 278 | 376 | 0.223 |

0.5 m/px would cut cost by 3.5× but drop below the detail the 3D Tiles carry (a car becomes 9 px). We suggest deciding after the #16 bake-off shows how much detail the model actually keeps.

## Reproduce

Python 3 stdlib only, no API keys.

```sh
python3 tools/grid/itaverso_grid.py          # test vectors
python3 tools/grid/build_coverage.py         # rebuild docs/grid/coverage.geojson from the cached OSM data
python3 tools/grid/count_tiles.py --write    # count cells and store them in the GeoJSON "tiles" property
python3 tools/grid/count_tiles.py --mpp=0.5  # what-if, does not write
```

`build_coverage.py --fetch` downloads the OSM data again (two Overpass requests, see below). Without `--fetch`, it uses the cached answers in `tools/grid/cache/` and makes no network calls.

## Data and licences

| Source | Used for | Licence / terms |
|---|---|---|
| [OpenStreetMap](https://www.openstreetmap.org/copyright) via the [Overpass API](https://wiki.openstreetmap.org/wiki/Overpass_API) | Municipal boundary (relation 298298), coastline, SP-55, Rio Itanhaém, bairro place nodes | © OpenStreetMap contributors, [ODbL 1.0](https://opendatacommons.org/licenses/odbl/). `coverage.geojson` is a derived database and is ODbL too; credit "© OpenStreetMap contributors" wherever it is shown. OSM base timestamp of the cached data: 2026-07-28T02:16:18Z |
| [Nominatim](https://nominatim.org/) ([usage policy](https://operations.osmfoundation.org/policies/nominatim/)) | Three one-off lookups (Loty, Jardim Coronel, Cibratel) to check names; not used by the scripts | Same OSM data, ODbL |
| Google Photorealistic 3D Tiles | Only the existing #2 results (geometric error, camera) are quoted. No Google request was made for this issue. | See ADR-001 |

Overpass usage: the queries are [`tools/grid/query1.overpassql`](../tools/grid/query1.overpassql) and [`query2.overpassql`](../tools/grid/query2.overpassql), sent with the User-Agent `itaverso-research (github.com/jonathanperis)`. The public instances were overloaded on 2026-11-27: overpass-api.de answered 502/504 to several attempts, which we spaced out with growing back-off. The cached answers came from the [overpass.private.coffee](https://overpass.private.coffee/) public instance. The responses are kept in `tools/grid/cache/` so nobody has to query again.
