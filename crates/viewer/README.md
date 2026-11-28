# Itaverso viewer (`crates/viewer`)

The production viewer (#40) starts from the Bevy POC of epic #6, moved here from
`poc/bevy-viewer` in #27. Since #36 it shows the real map: the WebP pyramid built by
`crates/tiler` from the stylized tiles (512 px, z 0 to 8, see `docs/grid.md`), starting at the
Igreja Matriz, with the attribution line at the bottom of the page. The benchmark sprites are
off by default (`?n=1000` turns them on); they still drive on the POC's fake road grid, now
placed around the Matriz, and depth occlusion is off because the real map has no depth pyramid
yet. The public progress page (#37) is served at `progress/`.

Rust + Bevy 0.20.1 compiled to wasm32: a deep-zoom tile pyramid (#9) with N moving
sprites hidden behind buildings by a per-tile depth texture (#10), one build for WebGPU
and one for WebGL2 (#8), and an on-screen stats overlay for the benchmark protocol in
[`docs/research/viewer-poc-protocol.md`](../../docs/research/viewer-poc-protocol.md) (#7).

Live build: https://jonathanperis.dev/itaverso/ (the account's Pages custom domain)

## Layout

| Path | What |
|---|---|
| `src/` | the Bevy app (`tiles.rs` streaming + LRU, `vehicles.rs` sprites + occlusion, `camera.rs` input, `stats.rs` overlay data) |
| `web/` | `index.html`, `loader.js` (backend pick + overlay), `assets/shaders/vehicles.wesl` |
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

`?n=1000` sprites (default 0) · `?backend=webgpu|webgl2` · `?bench=30` (scripted pan/zoom,
seconds) · `?cache=64` (LRU tiles) · `?dpr=2` · `?depthscale=0.5` · `?lodbias=0` · `?seed=7` · `?view=57792,15680,2` (start at pyramid px X,Y and zoom; that one is the Matriz)
