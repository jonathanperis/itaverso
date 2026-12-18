# Itaverso

An illustrated, live, isometric map of **Itanhaém, SP, Brazil**, drawn one tile at a time and brought to life with real ships, planes, weather, satellite clouds, tides, and seasonal beach scenes.

Inspired by [Small SF](https://smallsf.com/about) and [Isometric Seattle](https://isometricseattle.fun).

## Status

**Complete & live at <https://jonathanperis.dev/itaverso/>:** all 2,332 map cells are drawn, stitched, and photo-audited, with hybrid depth occlusion, live aircraft, ships (AIS), weather, satellite cloud shadows, tides, seasonal beach life, and local easter eggs. History, ADRs, and research live in [`docs/`](docs/):

- **Milestones & issues** on GitHub track history and any future work
- **ADRs** live in [`docs/adr/`](docs/adr/) (`decision` issues on GitHub)

## Stack

| Layer | Choice |
|---|---|
| Viewer | Rust + Bevy → WASM, WebGPU and WebGL2 fallback ([ADR-002](docs/adr/002-viewer.md)) |
| Live server | Rust (Axum + Tokio), binary WebSocket (FlatBuffers) |
| Tile pipeline | Google Photorealistic 3D Tiles render ([ADR-001](docs/adr/001-base-imagery.md)) → image model (xAI Grok Imagine / Google Gemini Nano Banana 2.1, [ADR-003](docs/adr/003-image-model.md)) → seam stitch → Rust pyramid builder |
| Hosting | Cloudflare R2 + CDN for tiles (`tiles.jonathanperis.dev`), VPS for live server (`live.jonathanperis.dev`), GitHub Pages for the viewer |

## Build

Rust workspace, toolchain pinned in `rust-toolchain.toml`. Details in [`docs/dev.md`](docs/dev.md).

```sh
cargo fmt --all --check && cargo clippy --all-targets && cargo test   # native crates
crates/viewer/build.sh                                                # viewer, both wasm builds -> crates/viewer/dist
```

| Path | What |
|---|---|
| `crates/viewer` | Bevy viewer (wasm, WebGPU + WebGL2), live at <https://jonathanperis.dev/itaverso/> |
| `crates/shared` | tile grid and pyramid maths ([`docs/grid.md`](docs/grid.md)), sun/aircraft helpers |
| `crates/server` | live server (Axum + Tokio, WebSocket); `--demo` fake feed ([README](crates/server/README.md)) |
| `crates/proto` | live WebSocket protocol: FlatBuffers schema + generated code |
| `crates/tiler` | WebP pyramid builder, progress page, and tile atlas exporter |
| `crates/gen-tiles` | procedural sprite, aircraft, vessel, easter-egg, and beach-life atlas generator |
| `tools/` | grid maths ([`tools/grid`](tools/grid)), clickable places builder ([`tools/places`](tools/places)), and OSM building import helper ([`tools/osm`](tools/osm)) |

## Tile pipeline workflows

All are manual dispatches (Actions → workflow → Run workflow) on `main`, and write only to the `tiles` branch (and `R2_SOURCE_BUCKET`). Details in [`docs/stitched-tiles.md`](docs/stitched-tiles.md).

| Workflow | Cost | What |
|---|---|---|
| `Generate tiles [paid]` (`generate-tiles.yml`) | Google 3D Tiles + xAI or Gemini, capped in code | renders and stylizes the given `cells` or next cells from the tracker, then stitches (`stitch`, default on) |
| `Audit tiles against photos` (`photo-audit.yml`) | Google 3D/2D Tiles ($0 xAI) | scores stitched cores against transient Google 3D renders, 2D satellite, and OSM data |
| `Stitch tiles and QA (free)` (`stitch-tiles.yml`) | free | records QA marks and picks, stitches, writes the QA sheets, the land/water audit and the tile atlas |
| `Viewer` (`viewer.yml`) | free | builds the pyramid from the stitched cores and deploys the site |

**Stitching is incremental** (#125): a run restitches only the cells whose inputs changed and the neighbours the change reaches, from a step cache kept in the Actions cache, and the result is the full stitch's (see the doc for the one documented tolerance). `Stitch tiles and QA` with `full_stitch` restitches everything (about 35 min); needed only if you suspect the cache.

**Dispatching several runs.** Dispatch as many as you like, in the order you want them to run. `Generate tiles`, `Stitch tiles and QA` and the photo audit (`photo-audit.yml`, every writer of the `tiles` branch) share one first-in, first-out queue: each run's first job (`queue`) waits until every earlier unfinished run of any of them has finished, so no run is ever cancelled by a newer one (they have no concurrency group, which is what used to cancel a queued run) and no two runs write the `tiles` branch at once. A waiting run shows `queue` in progress and logs which run ids it waits for. Notes:

- Batches without `cells` take the next cells from the tracker when they *start*, so two queued batches never draw the same cells.
- Waiting burns runner minutes, not API money; the queue job gives up after 6 hours.
- To drop a queued run, cancel it in the Actions UI; the runs after it move up.
- Don't re-run an old failed run while newer ones are queued: a re-run keeps its old run id and would not wait for them. Dispatch a new run instead.

## License

**All rights reserved** for the code, pipeline, and drawn tiles — see [LICENSE](LICENSE). Third-party data, APIs, and software dependencies retain their own licenses and attribution — see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) (and [`docs/adr/`](docs/adr/), [`docs/research/`](docs/research/)).

Contributing: see [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md).
