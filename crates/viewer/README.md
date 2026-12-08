# Itaverso viewer (`crates/viewer`)

The production viewer (#40) starts from the Bevy POC of epic #6, moved here from
`poc/bevy-viewer` in #27. Since #36 it shows the real map: the WebP pyramid built by
`crates/tiler` from the stylized tiles (512 px, z 0 to 8, see `docs/grid.md`), starting at the
Igreja Matriz. The benchmark sprites are
off by default (`?n=1000` turns them on); they still drive on the POC's fake road grid, now
placed around the Matriz, and depth occlusion is off because the real map has no depth pyramid
yet. The public progress page (#37) is served at `progress/`.

Rust + Bevy 0.20.1 compiled to wasm32: a deep-zoom tile pyramid (#9) with N moving
sprites hidden behind buildings by a per-tile depth texture (#10), one build for WebGPU
and one for WebGL2 (#8), and a stats overlay for the benchmark protocol in
[`docs/research/viewer-poc-protocol.md`](../../docs/research/viewer-poc-protocol.md) (#7),
now behind `?debug=1`.

Live build: https://jonathanperis.dev/itaverso/ (the account's Pages custom domain)

## Interface (#129)

Map first. By default only three things sit on the map: the wordmark (top left), the search
button above the compass and zoom in / zoom out / back to Centro (bottom right) and the credit line with an ⓘ button
that opens the About sheet (bottom left; a bottom sheet on phones, a card on desktop). The
credit line collapses to the ⓘ after 5 s or at the first interaction. A splash with a thin progress
line covers the page until the first tiles are drawn, then fades to the map; if neither WebGPU
nor WebGL2 can start it says so instead. A cell counts as drawn when it has detail or the
low-zoom base layer under it (#137; the base cover comes from comment lines in `manifest.txt`,
below). Where a cell of the map rectangle is not drawn yet, the map shows paper with a faint
cell grid and an "em desenho" note (one per 2 x 2 cells, never cut by the screen edge), and the
drawing fades into the paper over ~16 px with a slightly deckled edge. Where detail meets base
there is no such edge: the tiler blends the detail into the base over 48 m. Over cells the base
covers, zoomed in past z 5, the viewer draws the deepest tile the pyramid has there (the base
z 5 tile, upscaled) instead of paper. At the outer edge of the map rectangle the drawing fades
over about a cell (48 to 200 CSS px on screen) onto a dark, warm "map table" with a faint cell
grid (`src/paper.rs`, `web/assets/shaders/paper.wesl`, `feather.wesl`, `frame.wesl`). The starting view is moved, or zoomed in a step, until the whole screen lies on drawn cells, on any aspect ratio.

Zoom and pan stay on the map (#135, #137): zooming out stops where the map rectangle still
fills the screen and at most `MAX_VIEW_CELLS` cells are in view, so the map never shrinks to
a thumbnail; the view stays over the rectangle, give or take 8 % of the screen so the frame
shows at its edge, with a small rubber band past that which eases back on release, flings that
decelerate into the edge, and wheel / pinch that slow down near the limits. A view left mostly
over paper drifts back towards the drawing. The limits follow the viewport (resize, rotation)
and the `# rect` line of `manifest.txt` (the whole pyramid without one). Under
`prefers-reduced-motion` the view snaps back instead of easing.

`manifest.txt` (from `crates/tiler`) is one `z x y hash` line per tile. With a base layer it
starts with comment lines that every tile reader skips: `# rect x0 y0 x1 y1`, the map rectangle,
and `# base x0 y0 x1 y1` for every base frame in the map (status `done`), in grid cells from the
pyramid origin, half-open.

## Controls, compass and share links (#41)

* **Touch:** drag to pan (with fling), pinch to zoom, double tap to zoom in x2 about the tap,
  single tap on a building for its info panel (#42, below).
* **Mouse / trackpad:** drag, wheel or trackpad zoom about the cursor, double click to zoom in
  x2 about the cursor. A double tap only counts as two presses under 0.3 s each, at most 10 px
  of movement and 0.35 s / 32 px apart, with one finger, so it never fires on a drag, a fling
  or a pinch (`camera.rs`, `Taps`). It is eased unless `prefers-reduced-motion`, and the point
  under the finger stays put while it eases.
* **Keys:** `+` / `-` zoom, `0` back to Centro, arrows pan, `/` search (#43).
* **Compass:** a small N above the zoom buttons. The map never rotates, so it is an image
  (`role="img"`, labelled with the angle), not a button. Its angle comes from the grid's camera
  (heading 330°, pitch −45°, `tools/grid/params.json`) through
  `itaverso_shared::grid::north_on_screen_deg`: north is 30° clockwise of the view direction on
  the ground, which the 45° tilt foreshortens to about 39° on screen.
* **URL state:** once the visitor moves the map, the address bar keeps the view as
  `?view=x,y,scale` (pyramid px of the centre, rounded to whole px, and world px per CSS px, at
  most 3 decimals), with `history.replaceState` 400 ms after the map stops: no history entries.
  Only `view` is edited in the raw query string, so `lang` and the other params stay, and the
  commas are not encoded. A load with `?view=` keeps its URL exactly until the map moves.
  `web/viewurl.js` does the formatting; `tests/smoke.mjs` tests it.
* **Share:** "Compartilhar esta vista" / "Share this view" in the About sheet. On phones it
  opens the system share sheet (`navigator.share`); elsewhere it copies the link (the view and
  `lang`, if set) and closes the sheet, and a toast says "Link copiado" / "Link copied"
  (`role="status"`, `aria-live`). There is no share button on the map itself.

## Day and night (#59)

The map is lit by the real sun over the Igreja Matriz: as drawn by day, warm at golden hour
(the sun below about 10° (full golden tint at 4°)), blue at dusk and a dark blue at night, blended smoothly. The sun's
elevation is the NOAA formula in `itaverso_shared::sun` (the server's `is_day`, #53, uses the
same code), and `itaverso_shared::daylight::tint` turns it into a linear-RGB multiplier
(unit-tested against NOAA's Solar Calculator). Everything is computed in the viewer, so it
works with no live server.

`src/light.rs` draws one mesh over the drawn cells, between the tiles and the paper, whose
pipeline blends `dst × tint` (`assets/shaders/light.wesl`): the tiles stay as drawn, only
tinted, and the undrawn paper with its "em desenho" note, the map table and the HTML chrome
are never tinted. The sun is recomputed every 20 s; a refresh only rewrites the one uniform
when the colour changed, and by day the mesh is hidden, so it costs nothing.

`?time=2026-12-24T19:30-03:00` freezes the light at that moment (`YYYY-MM-DDTHH:MM[:SS]`,
then `Z`, `±HH:MM` or nothing for Itanhaém time, UTC−3). With `?debug=1` the stats carry
`light` (the moment, elevation and tint) and `itaverso.lightDebug()` returns it.

## About sheet and support (#72)

The About sheet (the ⓘ) holds, top to bottom: the lede, "Compartilhar esta vista", the progress
card, how the map is made, the credits, **"Apoie o Itaverso" / "Support Itaverso"**, the
inspiration and the controls hint. The support section is one line ("Cada desenho do mapa custa
uma chamada de IA…"), a Buy Me a Coffee button (`#support-bmc`, a plain cup icon, not the brand
logo; new tab, `rel="noopener"`) and the owner's Pix random key in a monospace, select-all field
(`#pix-key`) with "Copiar chave Pix" / "Copy Pix key". The copy uses the share link's clipboard
helper and the same toast ("Chave Pix copiada" / "Pix key copied"); the sheet stays open, so while
it is open the toast moves into the dialog (the top layer, outside the inert page) and back to the
body when it closes. No Pix QR or BR Code (it needs a merchant name and city), no payment
processing, no third-party script and no tracking: donations are voluntary support. Nothing of it is on the map.

## Clickable buildings (#42)

A single tap or click on a building highlights it (a terracotta outline drawn just outside it
and a light wash, an SVG over the canvas that follows the camera) and opens the place panel:
the About sheet pattern, a bottom sheet on phones and a card under the wordmark on desktop,
non-modal so the map stays usable. It shows the name (the Wikidata label for landmarks, else the
OSM name, else the type: "Casa", "Comércio", ...), the type, address, neighbourhood and floors,
a link to the feature on OpenStreetMap, and for landmarks the Commons photo (hotlinked, with
author and licence), heritage badges (IPHAN, CONDEPHAAT, from P1435) and the Wikipedia extract
and link. Credits sit at the bottom of the panel: "© colaboradores do OpenStreetMap", plus
Wikidata, Wikimedia Commons and Wikipedia (CC BY-SA) where used. Esc, the × or a tap on empty
map closes it; if the panel would hide the building, the map pans it into view. Nothing new is
on screen until a tap.

* **Tap vs double tap.** `camera.rs` (`Taps`) keeps a lone tap until the double-tap window
  (0.35 s) has passed with no second press, then sends `itaverso.tap(x, y, scale)`, so a
  double tap only zooms. A press that stops a fling selects nothing.
* **Hit test** (`web/places.js`, in the shell; the wasm only reports the point). A building is
  its OSM footprint projected at h = 0 with the `docs/grid.md` maths, swept up the screen by
  its roof offset (`height`, else `building:levels` x 3 m, else one storey, x 2.83 px/m), which
  is how the drawing shows it: the point hits when the vertical segment from it down by the
  offset meets the footprint. POI points win within 14 CSS px, then the frontmost building
  (lowest on screen), then the smallest open area (praça, quadra). Taps on undrawn paper
  select nothing.
  Known limit: there is no terrain height, so a building on a hill (the Convento on the Morro do
  Itaguaçu, ~20 m) is drawn a little higher than its h = 0 footprint; a per-feature ground
  height from a DEM would fix it.
* **Data** (`assets/places/`, made by [`tools/places/build_places.py`](../../tools/places/build_places.py)
  in the Viewer workflow, not committed). `index.json` lists the 2048 px regions of the pyramid
  that have features; `c/<cx>_<cy>.json` holds the features whose footprint and roof touch that
  region, fetched the first time the view comes within a quarter screen of it; `ids.json` maps
  OSM ids to regions and is only read for a `?b=` link outside the view. On 2026-11-28: 1,430
  buildings, 222 open areas and 138 POI points (POI nodes inside a building are merged into it),
  4 Wikidata landmarks, 120 regions, 288 KiB in all (regions average 2.2 KiB, about 0.7 KiB
  gzipped). Feature keys: `id` (OSM `n|w|r` + id), `g` footprint rings or `p` point (pyramid px),
  `h` roof offset (px), `b` building tag, `t` POI tag (`amenity=cafe`), `n` name, `a` address,
  `s` neighbourhood, `l` floors, `m` merged POI node ids, `lm` landmark (`q` QID, `n` pt/en
  labels, `img` Commons thumbnail with `by`, `lic`, `licUrl`, `page`, `her` heritage, `wp` pt/en
  Wikipedia `url` and extract `x`).
* **Landmarks** come from the OSM `wikidata` tag, or from
  [`tools/places/landmarks.json`](../../tools/places/landmarks.json) where OSM lacks it (the
  Matriz, the Convento, the Casa de Câmara e Cadeia and the CineMar, until #98 adds the tags).
* **Share links.** While the panel is open the address bar carries `?b=<osm id>`
  (`?b=w444654386` is the Matriz), and "Compartilhar" in the panel shares the view with it. A
  link with `?b=` opens the panel on load and, without `?view=`, centres the map on it.

## Search and shared lists (#43)

The magnifier above the compass, or `/`, opens a search sheet: a bottom sheet on phones, a small
panel left of the controls on desktop (a modal `<dialog>`, so Esc closes it and focus goes back to
the button). Its empty state is the curated **"Lugares" / "Places"** list (the Matriz, the
Convento, the Casa de Câmara e Cadeia, the Cama do Anchieta, the Gruta, the Boca da Barra and
Praia do Sonho). Typing searches, with the arrow keys walking the results (the input is an ARIA
combobox, the results a listbox) and Enter picking one. Picking a place with a card opens its
place panel as a tap would (zoomed in to street level, `?b=` set). Picking a street, a bairro, a
beach or a river eases the map there and drops a pin until the next tap. Either way `?view=` follows.

* **Matching** (`web/search.js`) is local and runs per keystroke: accent and case are folded,
  and every word of the query must start a word of the entry's names (PT, EN and aliases) or of
  its type, address or bairro. "itanhaem" finds "Itanhaém", "matriz" the Igreja Matriz,
  "farmacia" the pharmacies. Landmarks first, then names that start with the query, then places
  with a card before streets, then shorter names.
* **Index** (`assets/places/search.json`, from `tools/places/build_places.py`, fetched on the
  first search): the 560 clickable features that have a name, an address or a type, plus named
  streets (one entry per name, at its middle way), bairros, beaches and rivers from a second
  cached Overpass query (`out center`), only inside the map rectangle. On 2026-11-28: 2,106
  entries, 159 KiB, 39 KiB gzipped. Keys: `i` OSM id, `n` name, `e` English name, `o` other
  names, `t` / `b` / `a` / `s` as in the region files, `r` region of its card, `p` point (pyramid
  px) for things without a card, `k` their `key=value` (`highway` for any street), `l` landmark.
  `list` is the "Lugares" list from [`tools/places/featured.json`](../../tools/places/featured.json),
  which also holds aliases ("Praia dos Sonhos") and hand-made entries for places OSM does not
  name (the Boca da Barra, at the mouth of the Rio Itanhaém).
* **Shared lists.** `?list=<id>,<id>,...` (OSM ids, as in `?b=`, at most 30) opens the sheet on
  load with a "Lista compartilhada" / "Shared list" above "Lugares". Ids not in the index are
  left out with a note. The list stays in the address bar, and in shared view links, until its ×
  drops it. The share button on either list shares or copies its `?list=` link. No accounts, no
  storage.
* **No geocoder.** Nominatim was left out: the local index already covers the streets, bairros
  and addresses OSM has for the map. Calling Nominatim from visitors' browsers would send their
  queries to a third party, and its usage policy asks for an identifying User-Agent (which a
  browser cannot set) and discourages autocomplete. House-number search beyond the OSM
  `addr:*` tags would be the reason to add it.

## Tile streaming (#135)

The map never shows blank paper where something is drawn, and tiles do not pop in:

* the tiles drawn for a view are the existing tiles at the chosen level plus, where the
  pyramid stops above that level over drawn cells (the base layer has tiles up to z 5 only),
  the deepest existing tile there, upscaled under its children; those are requested too;

* levels 0 to 3 (18 tiles) load first and stay, so every tile has an ancestor to draw,
  upscaled, until it arrives; loaded children are drawn too when zooming out;
* an arriving tile cross-fades over its fallback in 150 ms (instant under reduced motion);
* the wasm sends the tiles it still needs in priority order: on screen (centre first), the
  coarse levels, a one-tile ring, the view 0.6 s ahead of a pan or fling, and the next level
  out while zooming out. `web/tiles.js` keeps 6 requests in flight and aborts the ones that
  leave the list;
* the browser decodes the WebP (`createImageBitmap` in a module worker, `web/tile-worker.js`;
  on the main thread where workers can't), and the wasm turns at most 3 decoded tiles per
  frame into GPU textures. The wasm has no WebP decoder;
* an LRU cache caps GPU memory at 64 tiles (64 MiB) on phones and 96 on larger screens.

**Sharpness (#164).** Once the first view is complete, the level is biased to the finer one,
so a texel covers at most about one physical px (`tiles.rs`, `auto_lod_bias`: bias 0.45, a
texel of at most 1.035 px; screens at 3x and above, phones, are capped at 0.2, at most 1.23 px;
`?lodbias=` overrides it, from the start). Until then the level is rounded, so the first view
loads as fast as before, then sharpens with the usual cross-fade. The cameras render from the view centre
snapped to the physical pixel grid (`CamState::render_center`), so at a 1 : 1 texel ratio (the
home view on a 2x screen, zoom steps of 2 from it) texels land on pixels instead of being
blurred 50 / 50 by bilinear sampling. Tiles are sampled linearly with no mipmaps, which is
enough with texels of 0.5 to 1 px; a settled view draws no faded or upscaled fallback over the
chosen level. The tiler side (WebP quality 85, Lanczos3 downsampling, a light unsharp mask) is
in `docs/dev.md`. `tests/sharpness.mjs` measures it; results in
[`docs/perf/164-sharpness.md`](../../docs/perf/164-sharpness.md).

**Where tiles come from (#29).** On the deployed site the pyramid is served from Cloudflare R2
behind the CDN at `https://tiles.jonathanperis.dev`, content-addressed and immutable
(`t/z/x/y-<hash>.webp`, the hash being the tile's input hash from `manifest.txt`; cached for a
year). `publish-tiles.sh` uploads only new keys on each deploy, checks the host and its CORS, adds
`<meta name="itaverso-tiles">` to the page and drops the WebP tiles from the Pages artifact, which
keeps only `manifest.txt`. Local and pull-request builds have no meta tag and use
`./assets/tiles/`; `?tiles=local` forces that on the live site too.

`tests/stream-bench.mjs` measures it (blank-tile frames, frame times during scripted pans,
flings and zooms, time to the first full view, requests and bytes over a throttled
connection).

The chrome is HTML/CSS in `web/index.html`, not Bevy UI: it stays crisp, accessible and out of
the wasm. Design tokens (colours from the tiles, spacing, radii) are CSS custom properties at
the top of that file. The bridge to the wasm is small:

| Direction | Call | What |
|---|---|---|
| JS → wasm | `zoom_by(factor, animate)`, `pan_by(dx, dy, animate)`, `go_home(animate)`, `go_to(x, y, scale, animate)` | exported by `src/platform.rs`; queued and applied by `camera::handle_input`, eased unless `prefers-reduced-motion`; `go_to` (pyramid px, clamped to the limits) moves to a place panel or a search result |
| JS → wasm | `set_reduced_motion(on)` | `prefers-reduced-motion`, sent at the first frame and on change (no tile fade, no eased overscroll, no eased double-tap zoom) |
| JS → wasm | `north_deg()` | where north points, degrees clockwise from screen-up, for the compass |
| wasm → JS | `itaverso.tileWant(Uint32Array)` | tiles still needed, flat `[z, x, y, ...]`, most urgent first; the rest are cancelled |
| JS → wasm | `itaverso.tileTake()`, `itaverso.tilePixels()` | the next decoded tile: `[z, x, y, w, h]`, then its RGBA8 pixels |
| wasm → JS | `itaverso.view(x, y, scale, min, max)` | the view when it changes (zoom buttons dim at the limits; `?view=` in the address bar follows it, debounced; the place highlight follows it) |
| wasm → JS | `itaverso.tap(x, y, scale)` | a single tap or click, in pyramid px, once the double-tap window has passed (#42) |
| wasm → JS | `itaverso.event(name, json)`, `itaverso.stats(json)` | load marks (`first_frame`, `first_tile`, `viewport_complete`) and the debug stats |
| JS → wasm | `itaverso.manifest()`, `itaverso.labelSize()`, `itaverso.labelPixels()` | tile list; the "em desenho" note rendered with the system font |

Copy is PT-BR, with English through the PT | EN switch in the About sheet (`?lang=en`, saved
for the next visit). The About sheet reads the drawn percentage from
`progress/progress.json` (counts only).

## Layout

| Path | What |
|---|---|
| `src/` | the Bevy app (`tiles.rs` streaming + LRU and drawn cells, `paper.rs` undrawn paper + grid, feather and frame, `vehicles.rs` sprites + occlusion, `camera.rs` input and commands, `light.rs` day / night tint (#59), `sky.rs` rain, wind and cloud shadows (#60), `tide.rs` tide and foam (#61), `beach_life.rs` seasonal beach scatter and walkers (#67), `live.rs` live entity store, interpolation and `?debug=1` markers (#155), `stats.rs` overlay data) |
| `data/` | compact static OSM assets embedded at build time (`shore.bin` from `pipeline/build_shore.mjs`, `beach_areas.bin` from `pipeline/build_beaches.mjs`) |
| `web/` | `index.html` (chrome), `loader.js` (backend pick, splash, controls, About, share, URL state, debug overlay), `tier.js` (adaptive low-end mobile tier detection, #70), `viewurl.js` (`?view=` format), `places.js` (building hit test, highlight, place panel), `search.js` (search sheet, shared lists), `live.js` (live-server WebSocket, loaded only when `?live=` or `<meta name="itaverso-live">` names a server, #155), `report.js` (cookieless error and load-timing reporting to `POST /report`, #73), `tiles.js` + `tile-worker.js` (tile queue and decode), `assets/shaders/` |
| `../tiler/` (crate `itaverso-tiler`) | builds the map pyramid (`PYRAMID`) and the progress page (`PROGRESS`) that `build.sh` copies in; see `docs/dev.md` |
| `../gen-tiles/` (crate `itaverso-gen-tiles`) | the procedural benchmark, aircraft, vessel, bus, easter-egg, and beach-life sprite atlases (`sprites.png`, `planes.png`, `ships.png`, `buses.png`, `easter_eggs.png`, `beach.png`) |
| `build.sh` | builds everything into `dist/` and writes `dist/sizes.json` |
| `tests/smoke.mjs` | headless Chromium smoke test used by CI (also the `?view=` URL state, the place panel, search, and the live client and plane sprites against `itaverso-server --demo`) |
| `tests/sweep.mjs` | whole-map sweep, run by hand: a grid of views over the rectangle, paper share and failed tiles per view, and an overview image |
| `tests/stream-bench.mjs` | tile-streaming benchmark, run by hand (`docs/perf/`) |
| `tests/sharpness.mjs` | sharpness benchmark, run by hand: fixed views at phone and desktop size, variance of the Laplacian and edge acutance (`docs/perf/164-sharpness.md`) |

## Run locally

```sh
# toolchain + wasm32 target come from rust-toolchain.toml at the repo root
cargo install wasm-bindgen-cli --version =0.2.130 --locked   # must match Cargo.lock
cargo install wasm-opt --locked                               # or binaryen from your package manager
PYRAMID=... PROGRESS=... PLACES=... ./build.sh                # from crates/viewer; see docs/dev.md for the inputs
python3 -m http.server -d dist 8080                           # open http://localhost:8080/
```

To try it on a phone on the same Wi-Fi, open `http://<your-ip>:8080/`. WebGPU needs a secure
context, so plain-HTTP LAN addresses get the WebGL2 build; use the Pages URL to test WebGPU.

## URL parameters

`?debug=1` stats HUD and benchmark links · `?tier=low|standard` adaptive low-end mobile tier (auto on constrained phones: caps default DPR at 2, tile LRU cache at 48, uploads at 2) · `?n=1000` sprites (default 0) · `?backend=webgpu|webgl2` · `?bench=30` (scripted pan/zoom, seconds) · `?cache=0` (LRU cap in tiles, 0 = 48 low-end / 64 phone / 96 desktop) · `?uploads=3` (texture uploads per frame; default 2 on low-end) · `?dpr=2` · `?depthscale=0.5` · `?lodbias=0.45` (level bias; default 0 until the first full view, then 0.45, or 0.2 at 3x and above) · `?seed=7` · `?view=57792,15680,2` (start at pyramid px X,Y and zoom; that one is the Matriz; kept up to date while you move the map) · `?b=w444654386` (open that building's panel; kept while it is open) · `?list=w444654386,n4371192397` (open the search sheet on a shared list) · `?time=2026-07-26T16:00-03:00` (local Itanhaém clock override for daylight and seasonal easter eggs, #59, #79) · `?weather=rain,wind,fog,clouds` (test sky, #60; `clear` for none) · `?tide=-0.6` or `?tide=-0.6,1.4` (fixed sea level and wave height in m, #61) · `?lang=en`

## Live layers (#155)

The viewer connects to `itaverso-server` (`crates/server`) only when the page names one:
`?live=ws://127.0.0.1:8080/ws` for a local run, otherwise `<meta name="itaverso-live"
content="wss://…">`, which the deploy adds once the server is hosted (#30). With neither, `live.js`
is not loaded, no socket is opened and nothing changes on screen.

```sh
cargo run -p itaverso-server -- --demo        # fake ships, aircraft and weather
# then open the built site with ?live=ws://127.0.0.1:8080/ws&debug=1
```

`live.js` owns the socket: reconnects with backoff (1 s doubling to 60 s), pauses while the tab
is hidden, and queues binary frames. `src/live.rs` takes them each frame, decodes them with
`itaverso-proto`, keeps the entity store (Snapshot replaces, Delta upserts / removes, a `seq` gap
re-sends `Subscribe` for a fresh Snapshot, `Error { Closing }` closes and reconnects), subscribes
with the viewport in canvas px (debounced while the view moves), dead-reckons moving entities from
heading and speed between reports, and drops ones whose report is older than a per-kind limit
(ships 6 min, aircraft 60 s, weather 3 h). With `?debug=1` it draws a plain marker per ship
(yellow; aircraft have their real sprites, below) and adds a `live` line to the HUD; the
real ship sprites are #57.

## Weather: rain, wind and cloud shadows (#60)

When the live server sends its `Weather` entity (#53, Open-Meteo) with the satellite cloud mask
(#54, GOES-19 via NASA GIBS), the map shows the weather, subtly and never over the map's detail
(`src/sky.rs`, `assets/shaders/sky-ground.wesl`, `sky-air.wesl`). With no weather entity, or
clear, calm and dry weather, both layers are hidden and the map is exactly as before.

* **Cloud shadows and fog** (the ground layer: one mesh over the drawn cells, under the day /
  night layer, so the light tints it too). The mask is a 50 × 40 lon/lat grid (about 1.1 km a
  cell) uploaded as a tiny texture and placed on the map by an affine map from world px to its
  lon/lat box (the grid's camera is orthographic, so that is exact to tens of metres). Shadows
  are soft value-noise patches (300 m and 75 m octaves) covering about the share of ground the
  mask's cover gives, at most 20 % darker; an overcast sky gives a flat 10 % dimming instead of
  crisp patches. Where the mask marks low cloud, a pale veil (at most 36 %) lies over the map.
  Both drift with the wind: the mask is advected from its image time to now (capped at 1 h and
  8 km), the patches drift continuously at 1.3 × the surface wind.
* **Rain** (from 0.1 mm/h): screen-space streaks in two layers, denser with the rate, slanted by
  the wind on screen, plus a slight darkening of the map (at most 10 %, at 8 mm/h).
* **Wind** (from 1.5 m/s): small pale specks (foam, leaves) drifting with the wind, more of them
  and faster as it blows harder, swaying a little and fading in and out. The wind's screen
  direction is the ground vector it blows towards, projected with the grid's camera, the same
  projection as the compass (`itaverso_shared::grid::north_on_screen_deg`, checked in the tests).
* Streaks and specks are one screen-sized quad above the planes, so their colour is multiplied by
  the daylight tint (#59). Their patterns move with the map when it is panned.
* **Reduced motion:** under `prefers-reduced-motion` there are no streaks or specks, and the
  shadows and fog stay still (they move only when a new satellite image arrives).
* **About sheet:** credits "Tempo: Open-Meteo.com (CC BY 4.0)" and "Nuvens: NASA GIBS / NOAA
  GOES-19 (GeoColor: NOAA/NESDIS/STAR)", and under them, while a mask is drawn, "Imagem de
  satélite das HH:MM" / "Satellite image HH:MM" (Itanhaém time; the wasm reports the image time
  with `itaverso.sky(ms)`). Nothing about the weather is written on the map.
* **Testing:** `?weather=rain,wind,fog,clouds` (any subset; `clear` for none) replaces the live
  weather with a fixed test sky: 4 mm/h, 7 m/s from 120°, a patchy cloud field, fog everywhere.
  It works without a live server. With `?debug=1` the stats carry `sky` and
  `itaverso.skyDebug()` returns it.
* **Cost:** both layers are hidden when there is nothing to draw; the mask texture is re-uploaded
  only when its bytes change. On the #135 phone profile (390 × 844 at 3x, CPU slowed 4x, ANGLE
  Metal on an M1, `tests/stream-bench.mjs` with `BENCH_QUERY=...&weather=rain,wind,fog,clouds`)
  the scripted run holds 60 fps with no frame over 16.8 ms, the same as without weather.

## Tide and waves (#61)

On the beaches the water's edge follows the real sea level and a band of foam runs up and back
with the waves, from the live `Weather` entity's `sea_level_m` and `wave_height_m` (#53,
Open-Meteo's modelled sea level and wave height; `src/tide.rs`, `assets/shaders/tide.wesl`).
Without a sea level the layer is hidden and the map is exactly as before.

* **Shoreline** (`data/shore.bin`, about 20 KB, embedded in the wasm): OpenStreetMap only, built
  by `node pipeline/build_shore.mjs` from the mainland `natural=coastline` the water composite
  already uses (`osm-water-v4`), cut to the stretches with an OSM `natural=beach` behind them
  (Praia dos Sonhos and the long beaches west of it, the Centro beaches, and the beaches east of
  the Boca da Barra; rocky points, the river mouth and seawalls get nothing), resampled every
  25 m. Each point carries its landward normal in pyramid px per metre of ground and a **clamp**:
  the furthest the water may climb there, `min(40 m, 0.45 × sand, sand − 14 m)`, where `sand` is
  the distance along the normal to the first OSM road (centreline plus drawn half-width,
  `pipeline/roads.json`), building or pier (Overpass, `tools/grid/query5.overpassql`, cached in
  `tools/grid/cache/overpass5.json`, not committed). Median sand is 70 to 160 m, so most beaches
  get the full 40 m and the narrowest one 23 m; the edge never reaches the promenade. The clamp
  is then smoothed along the beach (a running minimum over ±75 m, then a Gaussian no wider than
  that, so it never rises above the raw value), so the edge never steps between points.
  On the stretches with one hand-set beach line (`pipeline/beach.mjs`, #217) the points follow that
  line, like the tiles.
* **Edge:** `sea_level_m × 40` metres of beach landward (seaward when negative), a 1:40 slope
  typical of Itanhaém's fine-sand dissipative beaches, tuned by eye so that ±0.8 m moves the edge
  32 m (about 90 CSS px on screen at scale 1, one pyramid px per CSS px), held within ±1.2 m and never past the
  clamp. Over sand the tide covers it draws shallow water at 80 % opacity, so the band reads the
  same over drawn sand and drawn sea (the drawing's own cells disagree on the waterline in places); over the drawn sea (and
  the drawing's own surf) a low tide uncovers it draws wet sand, fading into the drawing's dry
  sand; behind the edge a 7 m band of wet sand. A new report is eased in over 5 min (the server
  reports every 15 min), the first one is drawn at once.
* **Foam:** a broken white band at the edge, 1.2 + 1.6 × wave height m wide (at most 6 m), running
  up and back by 2.5 × wave height m (at most 8 m, never past the clamp) every 11 − 2 × wave
  height s (6 to 11 s), out of phase along the shore.
* The layer is one mesh and one material under the weather's ground layer and the day / night
  layer, so the light tints it like the rest of the map and cloud shadows fall on it. It fades
  out as the map zooms out (from 10 world px per CSS px; gone at 20).
* **Reduced motion:** under `prefers-reduced-motion` the foam stands still and a new level is
  drawn at once.
* **About sheet:** "Maré e ondas: Open-Meteo.com (CC BY 4.0) · gerado com informações do E.U.
  Copernicus Marine Service", the note "Maré: modelo Open-Meteo, não serve para navegação" /
  "Tide: Open-Meteo model, not for navigation", and, while a tide is drawn, "Enchendo · −0,11 m"
  / "Rising · −0.11 m" (or "Vazando" / "Falling"; "Agora" / "Now" until two different reports
  give a trend). The wasm reports it with `itaverso.tide(json)`.
* **Testing:** `?tide=-0.6` (sea level, m) or `?tide=-0.6,1.4` (and wave height; 1 m when left
  out) replaces the live values, with or without a live server. With `?debug=1` the stats carry
  `tide` and `itaverso.tideDebug()` returns it.
* **Cost:** one mesh (two vertices per shore point, about 1,700 in all) and one small uniform,
  rewritten only when a value changes; nothing at all while hidden. On the #135 phone profile
  (390 × 844 at 3x, CPU slowed 4x, ANGLE Metal on an M1) on the Centro beach at scale 1.5, 8 s
  idle with the foam running then 16 arrow-key pans along the shore: 60 fps, no frame over
  16.8 ms, with or without the layer (`?tide=-0.6,1.4` and `?tide=0.8,2.5`).

On the Centro beach the drawing itself has a cell seam (drawn sea left of it, drawn sand right of
it, seaward of the OSM line); at high tide the water covers it as one band.

## Live aircraft (#58)

Aircraft from the live server are drawn on the map itself (not only with `?debug=1`): the issue
draws each one above its ground point and asks for the adsb.fi credit once they ship, so they
are part of the map whenever the page has a live server (`src/planes.rs`,
`assets/shaders/planes.wesl`, logic in `itaverso_shared::aircraft`).

* **Sprite by type.** The ICAO type designator picks one of six groups: narrow-body jet (A20N,
  A320, B738, E195, business jets…), wide-body (B77W, A359…), turboprop (AT76, C208…), light
  aircraft (C152, P28A…), helicopter (AS50, R44…) and unknown (no or an unlisted designator).
  The table is unit-tested (`cargo test -p itaverso-shared aircraft`). The atlas `planes.png`
  (6 × 128 px cells, seen from above) is drawn procedurally by `crates/gen-tiles` in the map's
  palette, like the benchmark atlas: no image model, no download.
* **Display altitude.** The map's own projection would lift a plane `altitude_m / 0.25 × sin 45°`
  canvas px (2.83 px/m at the deepest level): about 8,600 canvas px for 10,000 ft, never in the
  same view as its shadow. Instead the shadow sits on the ground point and the plane is drawn
  straight up the screen from it by a fixed number of **CSS px**, whatever the zoom:
  `120 × ln(1 + alt / 300 m) / ln(1 + 12,000 m / 300 m)`, capped at 120 px. A helicopter at
  150 m sits about 13 px above its shadow, a trainer at 450 m about 30, a turboprop at 3,000 m
  about 78 and an airliner at 11,000 m about 117, so low traffic is visibly lower and plane and
  shadow always share the view.
* **Size and shadow.** Sprites are 44 CSS px for a narrow-body (×1.25 wide-body, ×0.85
  turboprop, ×0.75 light, ×0.8 helicopter), and ×1.35 below 3,000 ft (easing back by 6,000 ft).
  Both sprite and shadow lie on the ground plane, turned to the heading and foreshortened by the
  45° view. The shadow is the sprite's own silhouette, blurred in the shader: crisp, 70 %
  opaque and the plane's size on the ground; at cruise 12 % blur, 15 % larger and 45 % opaque.
* **Motion.** Between reports the live store dead-reckons from speed and heading and eases onto
  each new report (#155), so planes glide between 10–15 s polls.
* **Light.** Planes are drawn above the day / night layer, so their colours (and the shadow's)
  are multiplied by the same tint (#59).
* **Tap.** A tap on a plane opens the place panel with its callsign, its type (group and
  designator) and altitude in m and ft; no highlight, no share link and no external flight
  lookup. The panel and the About sheet credit "Aviões: adsb.fi" / "Aircraft: adsb.fi".
* **Cost.** Each aircraft is two one-quad entities (shadow, plane) built in CSS px. Their
  meshes are rebuilt only when the heading (1°), altitude (25 m), group or tint changes; each
  frame only their transforms move (translation: the ground point, scale: the zoom). On the
  #135 phone profile (390 × 844 at 3x, CPU slowed 4x, ANGLE Metal on an M1) the view holds
  60 fps (p5 54–56) with planes on screen, the same as without a live server. With `?debug=1`
  the stats carry `planes` (plane and shadow centres in CSS px, and every known aircraft's
  ground point in pyramid px) and `itaverso.planesDebug()` returns them.

`itaverso-server --demo` flies one aircraft of each group (A320, B77W, AT76, C152, AS50 and one
with no type) at altitudes from 150 m to 11,500 m.

## Scheduled buses (#66)

Scheduled intercity (`ARTESP`, CC BY) and municipal (`Prefeitura de Itanhaém`) buses run on real
routes directly from static GTFS timetables (`src/buses.rs`, `assets/shaders/buses.wesl`), with
no live bus telemetry:

* **Distinct sprites:** `buses.png` (2 × 128 px cells from `crates/gen-tiles --buses`) distinguishes
  ARTESP intercity coaches (cell 0) from Prefeitura de Itanhaém urban buses (cell 1), aligned to the
  road tangent on `ground_basis` and tinted with `Daylight`.
* **Always labelled scheduled:** single-tap opens `#place` with line code, route name, destination,
  **`"horário programado"` / `"scheduled"`**, and the matching source credit (`"Ônibus intermunicipais: ARTESP (CC BY)"` or `"Ônibus municipais: Prefeitura de Itanhaém"`).
* **Debug stats:** with `?debug=1`, `itaverso.busesDebug()` reports `intercity`, `municipal`, drawn
  screen coordinates (`list`), and active pyramid positions (`all`).

## Landmarks and seasonal easter eggs (#79)

Four local moments appear only at their place or local time (`America/Sao_Paulo`, UTC−3) and can
all be previewed with `?time=` (#59, `src/easter_eggs.rs`, `assets/easter_eggs.png`,
`assets/shaders/easter_eggs.wesl`):

* **Cama de Anchieta (Praia dos Sonhos headland):** a small rock-plaque landmark sits on the rock
  at `?view=49751,17593,2` (`n4371192397`, hidden past scale 8). Tapping it opens the `#42` place
  panel with the PT/EN legend of Padre José de Anchieta resting and writing there, credited to
  OpenStreetMap, Wikidata (`Q317126`), and Wikipedia (CC BY-SA 4.0) while `#98` completes the
  upstream tags.
* **Festa de Sant'Ana (26 July and its weekend, `#65` calendar):** colourful *bandeirinhas*
  garlands (with warm dusk/night paper lanterns) hang across Praça Narciso de Andrade around the
  Igreja Matriz, with a small crowd from 08:00 to 21:59 BRT. Preview:
  `?view=57720,15620,1.5&time=2026-07-26T16:00-03:00` (or dusk `2026-07-26T18:30-03:00`).
* **Fishing boats returning (05:00–07:59 BRT):** three simulated artisanal boats (`ships.png`
  fishing sprites with wakes, kept strictly on OSM water via `data/water.bin`) return from the sea
  through Boca da Barra into Rio Itanhaém. Tapping one opens the ship panel clearly labelled as a
  local simulation (never AIS). Preview: `?view=56100,16800,3&time=2026-12-24T06:15-03:00`.
* **Réveillon fireworks (31 Dec 23:57 – 1 Jan 00:10 BRT):** bursts rise over Praia do Centro,
  Praia dos Pescadores, and Praia dos Sonhos in the night sky (`prefers-reduced-motion` shows a
  static bloom with no animation). Preview: `?view=57500,16600,4&time=2027-01-01T00:02-03:00`.

## Beach life (#67)

People, umbrellas, beach kiosks, and shoreline walkers are simulated directly in the viewer
(`src/beach_life.rs`, `assets/shaders/beach.wesl`) with zero server bandwidth:

* **Areas** (`data/beach_areas.bin`, ~12 KB, embedded in the wasm): OSM `natural=beach` polygons
  clipped to the map rectangle and simplified to 0.5 m tolerance by
  `node pipeline/build_beaches.mjs` from `tools/grid/cache/overpass5.json`, plus `data/shore.bin`
  for waterline positions and dry-sand checks. Only drawn cells (`TileSet::cell_drawn`) receive
  sprites.
* **Daily deterministic scatter:** seeded from the local Itanhaém calendar date (BRT, UTC−3), so
  every viewer sees the same umbrellas, kiosks, and beachgoer spots on the same day. Total active
  sprites are capped at 1,000 across two `Mesh2d` draw calls under the sky-ground (`z -75`) and
  day/night (`z -70`) layers, so cloud shadows and sunlight/dusk tints apply automatically.
* **Time, season, weather & tide:** scaled by solar elevation and hour of day (empty at night,
  peak around midday), `itaverso_shared::season` (`crowd_factor` and `SeasonTier`), and weather
  from `SkyLayer` / `LiveStore` (clean sunny midday defaults when offline; rain, wind, and heavy
  clouds suppress umbrellas and reduce people). Kiosks open primarily in high season and on
  weekends; shoreline walkers stroll along the live `TideLayer` waterline when available.
* **Atlas:** `beach.png` (8 × 64 px cells: 3 umbrella palettes, kiosk, towel/sunbather,
  beachgoer, and 2 walker strides) generated procedurally in `crates/gen-tiles`.
* **Testing:** preview any date/weather with `?time=2027-01-16T12:00-03:00` vs
  `?time=2027-06-15T12:00-03:00&weather=rain,wind,clouds`. With `?debug=1` the stats carry `beach`
  and `itaverso.beachDebug()` returns the active counts.

## Depth occlusion (#68)

Ground-moving objects (simulated cars, vehicles, and beach life) pass cleanly behind buildings while
staying visible in front of them; aircraft (`src/planes.rs`) and vessels (`src/ships.rs`) are never
occluded:

* **Source (ADR-001 amended 2026-12-08) & hybrid building prisms:** Google Photorealistic 3D Tiles
  derived elevation rasters (`pipeline/depth.mjs`, manual workflow `render-depth.yml`, checked
  against the cumulative $325 Google Cloud budget via `pipeline/budget.mjs`, $0 xAI) provide the
  base terrain, hills, cliffs, embankments, and stripped terrain floor `h_ground`. Because Google's
  `~2 m` leaf mesh flattens urban buildings over Centro, `itaverso-tiler depth --places` also
  composites exact orthographic building prisms (roof + linear front/side wall ramps) from OSM
  `places` footprints/heights via `max(z_google, z_osm_bldg)` across levels `[3, 5, 6, 7, 8]`. Raw
  Google colour is never drawn, read, logged, or stored; only world-up elevation `z_up` frames
  (`1024 × 1024` lossless WebP) and stripped `256 × 256` pyramid tiles are saved.
* **Orthographic equivalence:** every camera cell in `docs/grid.md` / `pipeline/grid.mjs` shares one
  fixed orientation (`heading = 330°`, `pitch = -45°`) in the Matriz ENU frame (`RIGHT`, `UP`,
  `DIR`). Along a screen ray `(X, Y)`, `z_up = Y cos(t) - (P · D) sin(t)`, and since
  `sin(45°) > 0`, `depth(P_surface) < depth(P_sprite)` holds if and only if
  `z_surface(X, Y) > z_sprite(X, Y)`. For a ground-anchored sprite whose pixel sits `ΔY_m` metres
  up-screen from its foot on terrain elevation `h_ground`,
  `z_sprite = h_ground + max(0, ΔY_m) / cos(45°) + 1.0 m` (`OCCLUDE_SLACK_M`).
* **Depth pyramid (`crates/tiler` `depth`, `src/depth.rs`):** `256 × 256` lossless WebP (`RGBA8`,
  `A = 255`) at levels `z = 3, 5, 6, 7, 8` (`256 px` keeps added streamed depth bytes <= 25% of the
  colour pyramid; published under `d/z/x/y-<hash>.webp` in R2). `R, G` encode 12-bit quantized
  `z_surface` (`1..=4095` -> `-32.0..+991.5 m` in `0.25 m` steps, `0` invalid); `B` encodes
  stripped ground elevation `h_ground` extracted via `r = 8` morphological opening + `r = 3` box
  smoothing at `z 5` (`1..=255` -> `-32.0..+222.0 m` in `1.0 m` steps, `0` invalid).
* **Viewer & graceful degradation (`src/occlusion.rs`):** depth streaming (`web/tiles.js`,
  `web/tile-worker.js`) activates only when `manifest.txt` advertises `# depth depth/manifest.txt`
  (and `?occlusion != 0`); builds without depth make zero `depth/` requests and skip the off-screen
  pass. Active views render sparse depth tiles across `[3, 5, 6, 7, 8]` into an off-screen
  `DepthCam` (`Rgba8UnormSrgb`, `ImageSampler::nearest()`, `RenderLayers::layer(1)` at
  `?depthscale=`, default `0.5`). Shaders (`vehicles.wesl`, `cars.wesl`, `beach.wesl`) discard
  sprite fragments where `surface_m > ground_m + above_ground_m`. With `?debug=1`, `?probe=x,y`
  places a ground probe sprite and `itaverso.occlusionDebug()` exposes uploaded depth bytes, cache
  count, and visible depth level.
