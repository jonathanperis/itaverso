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

Map first. By default only three things sit on the map: the wordmark (top left), zoom in / zoom
out / back to Centro (bottom right) and the credit line with an ⓘ button that opens the About
sheet (bottom left; a bottom sheet on phones, a card on desktop). A splash with a thin progress
line covers the page until the first tiles are drawn, then fades to the map; if neither WebGPU
nor WebGL2 can start it says so instead. Where nothing is drawn yet, the map shows paper with a
faint cell grid and an "em desenho" note (one per 2 x 2 cells, never cut by the screen
edge), and the drawing fades into the paper over ~16 px with a slightly deckled edge
(`src/paper.rs`, `web/assets/shaders/paper.wesl`, `feather.wesl`). The starting view is
moved, or zoomed in a step, until the whole screen lies on drawn cells, on any aspect ratio.
Screenshots: [`docs/ui/`](../../docs/ui/).

The chrome is HTML/CSS in `web/index.html`, not Bevy UI: it stays crisp, accessible and out of
the wasm. Design tokens (colours from the tiles, spacing, radii) are CSS custom properties at
the top of that file. The bridge to the wasm is small:

| Direction | Call | What |
|---|---|---|
| JS → wasm | `zoom_by(factor, animate)`, `pan_by(dx, dy, animate)`, `go_home(animate)` | exported by `src/platform.rs`; queued and applied by `camera::handle_input`, eased unless `prefers-reduced-motion` |
| wasm → JS | `itaverso.view(x, y, scale, min, max)` | the view when it changes (zoom buttons dim at the limits) |
| wasm → JS | `itaverso.event(name, json)`, `itaverso.stats(json)` | load marks (`first_frame`, `first_tile`, `viewport_complete`) and the debug stats |
| JS → wasm | `itaverso.manifest()`, `itaverso.labelSize()`, `itaverso.labelPixels()` | tile list; the "em desenho" note rendered with the system font |

Keys: `+` / `-` zoom, `0` back to Centro, arrows pan. Copy is PT-BR, or English when
`navigator.language` is not Portuguese. The About sheet reads the drawn percentage from
`progress/progress.json` (counts only).

## Layout

| Path | What |
|---|---|
| `src/` | the Bevy app (`tiles.rs` streaming + LRU, `paper.rs` undrawn paper + grid, `vehicles.rs` sprites + occlusion, `camera.rs` input and commands, `stats.rs` overlay data) |
| `web/` | `index.html` (chrome), `loader.js` (backend pick, splash, controls, About, debug overlay), `assets/shaders/` |
| `../tiler/` (crate `itaverso-tiler`) | builds the map pyramid (`PYRAMID`) and the progress page (`PROGRESS`) that `build.sh` copies in; see `docs/dev.md` |
| `../gen-tiles/` (crate `itaverso-gen-tiles`) | the benchmark sprite atlas (it also still makes the POC's placeholder pyramids, which the viewer no longer uses) |
| `build.sh` | builds everything into `dist/` and writes `dist/sizes.json` |
| `tests/smoke.mjs` | headless Chromium smoke test used by CI |

## Run locally

```sh
# toolchain + wasm32 target come from rust-toolchain.toml at the repo root
cargo install wasm-bindgen-cli --version =0.2.130 --locked   # must match Cargo.lock
cargo install wasm-opt --locked                               # or binaryen from your package manager
PYRAMID=... PROGRESS=... ./build.sh                           # from crates/viewer; see docs/dev.md for the inputs
python3 -m http.server -d dist 8080                           # open http://localhost:8080/
```

To try it on a phone on the same Wi-Fi, open `http://<your-ip>:8080/`. WebGPU needs a secure
context, so plain-HTTP LAN addresses get the WebGL2 build; use the Pages URL to test WebGPU.

## URL parameters

`?debug=1` stats HUD and benchmark links · `?n=1000` sprites (default 0) · `?backend=webgpu|webgl2` · `?bench=30` (scripted pan/zoom,
seconds) · `?cache=64` (LRU tiles) · `?dpr=2` · `?depthscale=0.5` · `?lodbias=0` · `?seed=7` · `?view=57792,15680,2` (start at pyramid px X,Y and zoom; that one is the Matriz)
