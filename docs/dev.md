# Development

## Layout

One Cargo workspace at the repo root (#27). The Rust toolchain is pinned in
[`rust-toolchain.toml`](../rust-toolchain.toml); rustup installs it, with rustfmt, clippy and the
`wasm32-unknown-unknown` target, the first time you run `cargo` in the repo.

| Crate | Path | What | Issue |
|---|---|---|---|
| `itaverso-viewer` | [`crates/viewer`](../crates/viewer) | The map viewer: Bevy → wasm32, WebGPU and WebGL2 builds, deployed to Pages. Starts from the POC (epic #6) | #40 |
| `itaverso-shared` | [`crates/shared`](../crates/shared) | Tile grid and pyramid maths from [`grid.md`](grid.md), shared types. No dependencies, builds for wasm32 and native | #4 |
| `itaverso-proto` | [`crates/proto`](../crates/proto) | Live WebSocket protocol: FlatBuffers schema [`live.fbs`](../crates/proto/schema/live.fbs), Rust code generated at build time by planus. Builds for wasm32 and native | #50 |
| `itaverso-server` | [`crates/server`](../crates/server) | Live server, Axum + Tokio: world state, `/ws` (snapshot + viewport deltas), `/healthz`, `/metrics`, `--demo` fake feed. Protocol in its [README](../crates/server/README.md) | #50 |
| `itaverso-tiler` | [`crates/tiler`](../crates/tiler) | Pyramid builder: stylized frames and cores (private source bucket, #142) → 512 px WebP pyramid (incremental), and the public progress page | #36, #37 |
| `itaverso-gen-tiles` | [`crates/gen-tiles`](../crates/gen-tiles) | Generates the procedural sprite and aircraft atlases (`sprites.png`, `planes.png`) for the viewer | #9, #58 |

Not here yet, added when their issues start: the city simulation (#64, `sim`), and the non-Rust
pipeline steps (base render #33 is Playwright + CesiumJS, the job runner #34).

## Everyday commands

```sh
cargo fmt --all                    # format everything
cargo clippy --all-targets         # lint the native crates (all but the viewer)
cargo test                         # test the native crates
cargo run -p itaverso-server -- --demo   # live server with the fake feed: ws://127.0.0.1:8080/ws
cargo run -p itaverso-tiler -- layout   # print the pyramid layout
```

Plain `cargo build|test|clippy` uses `default-members`, which leaves out the viewer: it targets
wasm32 and does not build natively on Linux (no winit desktop backend is enabled). Check it with
the wasm target and one backend feature:

```sh
cargo clippy -p itaverso-viewer --target wasm32-unknown-unknown --no-default-features --features webgl2
cargo clippy -p itaverso-viewer --target wasm32-unknown-unknown --no-default-features --features webgpu
```

## Live server

`itaverso-server` listens on `127.0.0.1:8080` (`ITAVERSO_ADDR` to change) and serves
`GET /healthz`, `GET /metrics` (Prometheus text), `POST /report` (anonymous client errors and
load timings, #73) and `GET /ws` (the binary FlatBuffers protocol).
Without real ingestors (#51–#53) the world is empty, so run it with `--demo` for a deterministic
fake feed: three ships off the beach, a trainer circling SDIM, an airliner crossing the map every
150 s and one weather/tide point. It never calls an external service.

```sh
cargo run -p itaverso-server -- --demo
curl -s 127.0.0.1:8080/metrics | grep itaverso_world_entities
RUST_LOG=itaverso_server=debug cargo run -p itaverso-server -- --demo   # per-session logs
```

Browsers may connect only from `ITAVERSO_ALLOWED_ORIGINS` (default `https://jonathanperis.dev`
and `http://localhost` / `http://127.0.0.1` on any port). Ctrl-C or SIGTERM closes every session
with code 1001 and exits. The protocol, the subscription rules and the environment are in
[`crates/server/README.md`](../crates/server/README.md); the schema is
[`crates/proto/schema/live.fbs`](../crates/proto/schema/live.fbs). Changing the schema needs no
extra tool: `build.rs` regenerates the Rust code with planus on the next build.

## Viewer build

```sh
cargo install wasm-bindgen-cli --version =0.2.130 --locked   # must match wasm-bindgen in Cargo.lock
cargo install wasm-opt --locked                               # or binaryen from a package manager
# the map pyramid and progress page: metadata from the `tiles` branch, images from the private
# source bucket (#142, docs/source-bucket.md; needs the R2_SOURCE_* variables)
git fetch origin tiles && mkdir -p /tmp/itaverso-git && git archive origin/tiles tiles | tar -x -C /tmp/itaverso-git
node pipeline/sourcesync.mjs pull --git /tmp/itaverso-git --dir /tmp/itaverso-src --only frames,stitched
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
only where something is drawn, plus `manifest.txt` (one line per tile with a hash
of its inputs; with a base layer, `# rect` / `# base` comment lines first, see
[`stitched-tiles.md`](stitched-tiles.md#complete-map-open-sea-and-the-base-layer-137)). Run it again into the same directory and it only re-encodes tiles whose inputs
changed.

Sharpness settings (#164, measured in [`perf/164-sharpness.md`](perf/164-sharpness.md)). All
three are tile inputs, so changing one rewrites the whole pyramid (and `atlas` must get the same
values so its hashes match):

| Flag | Default | What |
|---|---|---|
| `--quality` | 85 (was 70) | libwebp lossy quality, method 5 |
| `--filter` | `lanczos3` (was a 2 x 2 box) | how each level is halved from the one below: `lanczos3`, `catmull-rom` or `box`. A parent is filtered from a 1024 px mosaic of its four children over its base layer, so the filter reads across their shared edges |
| `--sharpen` | 0.2 | unsharp-mask amount (3 x 3 binomial blur) on the downsampled levels, z 7 and up; 0 turns it off | The viewer reads `manifest.txt` so it never requests an empty tile, and clears to the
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
| [`ci.yml`](../.github/workflows/ci.yml) | PRs and pushes to main touching `crates/**`, `Cargo.*`, `rust-toolchain.toml`, `tools/grid/params.json` | `cargo fmt --all --check`, `cargo clippy --all-targets -D warnings` (native crates) plus `itaverso-shared` and `itaverso-proto` for wasm32, `cargo test` (includes the server's WebSocket integration tests) |
| [`viewer.yml`](../.github/workflows/viewer.yml) | PRs and pushes to main touching `crates/viewer/**`, `crates/gen-tiles/**`, `crates/tiler/**`, `crates/shared/**`, `crates/proto/**`, `crates/server/**`, `pipeline/cells.json`, `tools/places/**`, the grid maths, `Cargo.*`, `rust-toolchain.toml`; by hand after a generation run | Viewer clippy for both backends; the map pyramid and progress page from the source bucket and the `tiles` branch metadata (cached by a hash of their inputs, incremental on a miss); the places data (`tools/places`, API responses cached per month); `build.sh`; the 8 MB size check; headless Chromium smoke tests (the debug run also starts `itaverso-server --demo` for the live client, #155); on main, deploys to Pages |

- Both workflows cache with `Swatinem/rust-cache`.
- Both cancel an older run on the same branch when a new commit arrives.
- The wasm build runs only in `viewer.yml`, once per change.


## Live server (#30)

`itaverso-server` runs on the owner's VPS behind the Traefik already there. Traefik uses the docker
provider, the external network `traefik`, and Let's Encrypt via HTTP challenge. It answers at
`wss://live.jonathanperis.dev/ws` and only accepts the origin `https://jonathanperis.dev`.

**Image.** Actions → "Server image" (or push a `server-vX.Y.Z` tag) builds `crates/server/Dockerfile`
and pushes `ghcr.io/jonathanperis/itaverso-server:{sha-<12>,latest[,vX.Y.Z]}`. It is free (public
repo); the workflow never deploys.

**Deploy** (from a machine with the `hostinger-root` SSH alias):

```sh
scp deploy/itaverso/compose.yml hostinger-root:/docker/itaverso/compose.yml   # first time, or when it changes
ssh hostinger-root 'cd /docker/itaverso && docker compose pull && docker compose up -d'
curl -fsS https://live.jonathanperis.dev/healthz
```

`up -d` replaces the container. The old one gets SIGTERM, sends every session `Error { Closing }`
and close code 1001, and the viewers reconnect once, on their own.

**Roll back:** `ITAVERSO_TAG=sha-<previous 12> docker compose up -d` in `/docker/itaverso`. The
image tags are listed under the repo's Packages.

**Secrets.** None are needed today: ADS-B and Open-Meteo need no key. When AIS (#51) goes live,
`AISSTREAM_API_KEY` goes in `/docker/itaverso/.env` on the VPS (mode 600), never in the repo or
the image.

**DNS.** `live.jonathanperis.dev` is an A record to the VPS, DNS-only (not proxied), like the
other records on the host.

## Analytics & error monitoring (#73)

- **Visits (Cloudflare Web Analytics, `PUBLIC_CF_ANALYTICS_TOKEN` / `PUBLIC_GA_ID`):** injected
  only into deployed GitHub Pages builds (`dist/index.html` and `dist/progress/index.html`) after
  the smoke test, never on PR or local builds. When `PUBLIC_CF_ANALYTICS_TOKEN` is set, only the
  cookieless Cloudflare Web Analytics beacon (`https://static.cloudflareinsights.com/beacon.min.js`
  with `"spa":false`, zero cookies, zero `localStorage` IDs, no query strings) is injected. While
  `PUBLIC_CF_ANALYTICS_TOKEN` is unset, `viewer.yml` falls back to `PUBLIC_GA_ID` (GA4) if set, or
  skips injection when neither secret is configured.
- **Errors & load timing (`POST /report` → `/metrics`):** when a live server URL is configured
  (`?live=` or `<meta name="itaverso-live">`), `crates/viewer/web/report.js` sends anonymous
  counts (`backend_init_failure`, `wasm_panic`, `webgl_context_loss`, `tile_fetch_failure` as
  `itaverso_client_errors_total`) and load milestone timings (`first_tile`, `viewport_complete`
  as `itaverso_client_load_seconds_{bucket,sum,count}`) to `POST /report` on `itaverso-server`,
  tagged only by coarse browser family (`chrome`, `edge`, `firefox`, `safari`, `other`),
  backend (`webgpu`, `webgl2`, `none`, `unknown`), and app version (`0.1.0`).
- **Disclosure & zero-cookie guarantee:** the About sheet displays
  `"Estatísticas anônimas, sem cookies"` (`"Anonymous stats, no cookies"` in English). Neither the
  viewer code nor `POST /report` reads or sets any cookies or `localStorage` identifiers (only
  `itaverso.lang` is stored for the PT/EN language preference). No IP addresses or raw User-Agent
  strings are stored in metrics, and no page URLs, `?view=`, `?b=`, or `?list=` query parameters
  or tile keys (`z/x/y`) are sent. `POST /report` strictly rejects query strings and unknown JSON
  fields with `400 Bad Request`.
