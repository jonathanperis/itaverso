# Development

## Layout

One Cargo workspace at the repo root (#27). The Rust toolchain is pinned in
[`rust-toolchain.toml`](../rust-toolchain.toml); rustup installs it, with rustfmt, clippy and the
`wasm32-unknown-unknown` target, the first time you run `cargo` in the repo.

| Crate | Path | What | Issue |
|---|---|---|---|
| `itaverso-viewer` | [`crates/viewer`](../crates/viewer) | The map viewer: Bevy → wasm32, WebGPU and WebGL2 builds, deployed to Pages. Starts from the POC (epic #6) | #40 |
| `itaverso-shared` | [`crates/shared`](../crates/shared) | Tile grid and pyramid maths from [`grid.md`](grid.md), shared types. No dependencies, builds for wasm32 and native | #4 |
| `itaverso-server` | [`crates/server`](../crates/server) | Live server, Axum + Tokio. Skeleton: `GET /healthz` only | #50 |
| `itaverso-tiler` | [`crates/tiler`](../crates/tiler) | Pyramid builder: stylized frames from the `tiles` branch → 512 px WebP pyramid (incremental), and the public progress page | #36, #37 |
| `itaverso-gen-tiles` | [`crates/gen-tiles`](../crates/gen-tiles) | Generates the POC's placeholder tile, depth and sprite assets; the viewer now only uses its sprite atlas | #9 |

Not here yet, added when their issues start: the FlatBuffers schema (#50, likely in `shared` or
its own `proto` crate), the city simulation (#64, `sim`), and the non-Rust pipeline steps (base
render #33 is Playwright + CesiumJS, the job runner #34).

## Everyday commands

```sh
cargo fmt --all                    # format everything
cargo clippy --all-targets         # lint the native crates (all but the viewer)
cargo test                         # test the native crates
cargo run -p itaverso-server       # http://127.0.0.1:8080/healthz (ITAVERSO_ADDR to change)
cargo run -p itaverso-tiler -- layout   # print the pyramid layout
```

Plain `cargo build|test|clippy` uses `default-members`, which leaves out the viewer: it targets
wasm32 and does not build natively on Linux (no winit desktop backend is enabled). Check it with
the wasm target and one backend feature:

```sh
cargo clippy -p itaverso-viewer --target wasm32-unknown-unknown --no-default-features --features webgl2
cargo clippy -p itaverso-viewer --target wasm32-unknown-unknown --no-default-features --features webgpu
```

## Viewer build

```sh
cargo install wasm-bindgen-cli --version =0.2.130 --locked   # must match wasm-bindgen in Cargo.lock
cargo install wasm-opt --locked                               # or binaryen from a package manager
# the map pyramid and progress page, from the stylized tiles on the `tiles` branch
git fetch origin tiles && mkdir -p /tmp/itaverso-src && git archive origin/tiles tiles | tar -x -C /tmp/itaverso-src
cargo run --release -p itaverso-tiler -- build --tiles /tmp/itaverso-src/tiles --out /tmp/itaverso-pyramid
cargo run --release -p itaverso-tiler -- progress --cells pipeline/cells.json \
  --coverage /tmp/itaverso-src/tiles/coverage.json --out /tmp/itaverso-progress
# the clickable places (#42): OSM + Wikidata + Commons + Wikipedia, cached in tools/places/cache
python3 -I tools/places/build_places.py --out /tmp/itaverso-places
PYRAMID=/tmp/itaverso-pyramid PROGRESS=/tmp/itaverso-progress PLACES=/tmp/itaverso-places \
  crates/viewer/build.sh   # needs gzip and brotli too
python3 -m http.server -d crates/viewer/dist 8080
```

`itaverso-tiler build` reads the seam stitcher's 896 px cores from `tiles/stitched/` (#35,
[`stitched-tiles.md`](stitched-tiles.md)) when they exist; otherwise it stitches the frames
listed in `coverage.json` (status `done` or `flagged`) with the v0 rule of `pipeline/seams.mjs`
(14 px feather each side of the core edge). `--source stitched|frames` forces one. It cuts the 512 px pyramid of [`grid.md`](grid.md) (z 0 to 8, fixed origin) and writes lossy WebP
(quality 70) only where something is drawn, plus `manifest.txt` (one line per tile with a hash
of its inputs). Run it again into the same directory and it only re-encodes tiles whose inputs
changed. The viewer reads `manifest.txt` so it never requests an empty tile, and clears to the
same background colour (232, 228, 220).

`build.sh` builds both backends with the `wasm-release` profile (size-optimised, fat LTO, defined
in the root `Cargo.toml`), runs wasm-bindgen and wasm-opt, and writes `dist/sizes.json`. The
native crates use the normal `release` profile. A cold build of both backends takes about 6 min
on an M-series laptop; the second backend reuses most of the first one's dependencies.

Sizes on 2026-11-28, with the map-first interface of #129 (viewer_bg.wasm + viewer.js):

| Build | Raw | gzip -9 | brotli -q 11 |
|---|---:|---:|---:|
| WebGPU | 10.23 MiB | 2.93 MiB | 1.97 MiB |
| WebGL2 | 11.73 MiB | 3.54 MiB | 2.42 MiB |

The budget is 8 MB compressed per build (ADR-002). `crates/viewer/check-size.sh` checks the
gzip -9 size, because GitHub Pages serves gzip, not brotli, and fails above 8,000,000 B
(`BUDGET_BYTES` overrides it).

## Lints

Workspace lints live in the root `Cargo.toml` and every crate opts in with `[lints] workspace =
true`: `unsafe_code` is denied, `dbg!`, `todo!` and `unimplemented!` warn, and clippy's
`too_many_arguments` and `type_complexity` are allowed because Bevy systems trip them on normal
code. CI runs clippy with `-D warnings`.

## Grid maths

`itaverso_shared::grid` is a port of [`tools/grid/itaverso_grid.py`](../tools/grid/itaverso_grid.py).
Its tests check the test vectors from [`grid.md`](grid.md) to 0.01 px, the seed-cell camera, the
inverse round trip (under 1 mm) and that the constants still match
[`tools/grid/params.json`](../tools/grid/params.json). If you change `params.json`, re-run the
Python script and update both the Rust constants and the test vectors.

## CI

Two workflows, so that each change runs only what it touches (Actions minutes are limited):

| Workflow | Runs when | Does |
|---|---|---|
| [`ci.yml`](../.github/workflows/ci.yml) | PRs and pushes to main touching `crates/**`, `Cargo.*`, `rust-toolchain.toml`, `tools/grid/params.json` | `cargo fmt --all --check`, `cargo clippy --all-targets -D warnings` (native crates) plus `itaverso-shared` for wasm32, `cargo test` |
| [`viewer.yml`](../.github/workflows/viewer.yml) | PRs and pushes to main touching `crates/viewer/**`, `crates/gen-tiles/**`, `crates/tiler/**`, `crates/shared/**`, `pipeline/cells.json`, `tools/places/**`, the grid maths, `Cargo.*`, `rust-toolchain.toml`; by hand after a generation run | Viewer clippy for both backends; the map pyramid and progress page from the `tiles` branch (cached by a hash of their inputs, incremental on a miss); the places data (`tools/places`, API responses cached per month); `build.sh`; the 8 MB size check; headless Chromium smoke tests; on main, deploys to Pages |

- Both workflows cache with `Swatinem/rust-cache`.
- Both cancel an older run on the same branch when a new commit arrives.
- The wasm build runs only in `viewer.yml`, once per change.

