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
| `itaverso-tiler` | [`crates/tiler`](../crates/tiler) | Pyramid builder (AVIF/WebP → R2). Placeholder: prints the pyramid layout | #36 |
| `itaverso-gen-tiles` | [`crates/gen-tiles`](../crates/gen-tiles) | Generates the viewer's placeholder tile, depth and sprite assets | #9 |

Not here yet, added when their issues start: the FlatBuffers schema (#50, likely in `shared` or
its own `proto` crate), the city simulation (#64, `sim`), and the non-Rust pipeline steps (base
render #33 is Playwright + CesiumJS, the job runner #34).

## Everyday commands

```sh
cargo fmt --all                    # format everything
cargo clippy --all-targets         # lint the native crates (all but the viewer)
cargo test                         # test the native crates
cargo run -p itaverso-server       # http://127.0.0.1:8080/healthz (ITAVERSO_ADDR to change)
cargo run -p itaverso-tiler        # print the pyramid layout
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
crates/viewer/build.sh                                        # needs gzip and brotli too
python3 -m http.server -d crates/viewer/dist 8080
```

`build.sh` builds both backends with the `wasm-release` profile (size-optimised, fat LTO, defined
in the root `Cargo.toml`), runs wasm-bindgen and wasm-opt, and writes `dist/sizes.json`. The
native crates use the normal `release` profile. A cold build of both backends takes about 6 min
on an M-series laptop; the second backend reuses most of the first one's dependencies.

Sizes on 2026-11-27 (viewer_bg.wasm + viewer.js):

| Build | Raw | gzip -9 | brotli -q 11 |
|---|---:|---:|---:|
| WebGPU | 9.93 MiB | 2.86 MiB | 1.92 MiB |
| WebGL2 | 11.44 MiB | 3.47 MiB | 2.37 MiB |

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
| [`viewer.yml`](../.github/workflows/viewer.yml) | PRs and pushes to main touching `crates/viewer/**`, `crates/gen-tiles/**`, `Cargo.*`, `rust-toolchain.toml` | Viewer clippy for both backends, `build.sh`, the 8 MB size check, a headless Chromium smoke test; on main, deploys to Pages |

- Both workflows cache with `Swatinem/rust-cache`.
- Both cancel an older run on the same branch when a new commit arrives.
- The wasm build runs only in `viewer.yml`, once per change.

