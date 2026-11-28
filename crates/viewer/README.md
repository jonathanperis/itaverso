# Itaverso viewer (`crates/viewer`)

The production viewer (#40) starts from the Bevy POC of epic #6, moved here unchanged from
`poc/bevy-viewer` in #27. What follows describes the POC as it stands.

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
| `../gen-tiles/` (crate `itaverso-gen-tiles`) | generates the placeholder colour + depth pyramids and sprite atlas (no downloaded imagery) |
| `build.sh` | builds everything into `dist/` and writes `dist/sizes.json` |
| `tests/smoke.mjs` | headless Chromium smoke test used by CI |

## Run locally

```sh
# toolchain + wasm32 target come from rust-toolchain.toml at the repo root
cargo install wasm-bindgen-cli --version =0.2.130 --locked   # must match Cargo.lock
cargo install wasm-opt --locked                               # or binaryen from your package manager
./build.sh                                                    # from crates/viewer; needs brotli + gzip too
python3 -m http.server -d dist 8080                           # open http://localhost:8080/
```

To try it on a phone on the same Wi-Fi, open `http://<your-ip>:8080/`. WebGPU needs a secure
context, so plain-HTTP LAN addresses get the WebGL2 build; use the Pages URL to test WebGPU.

## URL parameters

`?n=1000` sprites · `?backend=webgpu|webgl2` · `?occlusion=0` · `?bench=30` (scripted pan/zoom,
seconds) · `?cache=64` (LRU tiles) · `?dpr=2` · `?depthscale=0.5` · `?lodbias=0` · `?seed=7` · `?view=3928,3664,0.7` (start at image px X,Y and zoom)
