# Itaverso

An illustrated, live, isometric map of **Itanhaém, SP, Brazil**, drawn one tile at a time and brought to life with real ships, planes, weather, tides, and a simulated city.

Inspired by [Small SF](https://smallsf.com/about) and [Isometric Seattle](https://isometricseattle.fun).

## Status

🧪 **Phase 0: Feasibility & POCs.** Nothing to see yet.

The whole plan lives on GitHub:

- **Milestones** = phases
- **Issues labeled `epic`** = epics, with their tasks as sub-issues
- **Issues labeled `decision`** = architecture decisions (ADRs) waiting on data

## Planned stack (subject to Phase 0 results)

| Layer | Choice |
|---|---|
| Viewer | Rust + Bevy → WASM, WebGPU + WebGL2 fallback ([ADR-002](docs/adr/002-viewer.md)) |
| Live server | Rust (Axum + Tokio), binary WebSocket (FlatBuffers) |
| Tile pipeline | Google Photorealistic 3D Tiles render ([ADR-001](docs/adr/001-base-imagery.md)) → image model (style-referenced edit) → seam stitch → Rust pyramid builder |
| Hosting | Cloudflare R2 + CDN for tiles, small VPS / Fly.io for the server |

## Build

Rust workspace, toolchain pinned in `rust-toolchain.toml`. Details in [`docs/dev.md`](docs/dev.md).

```sh
cargo fmt --all --check && cargo clippy --all-targets && cargo test   # native crates
crates/viewer/build.sh                                                # viewer, both wasm builds -> crates/viewer/dist
```

| Path | What |
|---|---|
| `crates/viewer` | Bevy viewer (wasm, WebGPU + WebGL2), live at <https://jonathanperis.dev/itaverso/> |
| `crates/shared` | tile grid and pyramid maths ([`docs/grid.md`](docs/grid.md)) |
| `crates/server` | live server (Axum + Tokio, WebSocket); `--demo` fake feed ([README](crates/server/README.md)) |
| `crates/proto` | live WebSocket protocol: FlatBuffers schema + generated code |
| `crates/tiler` | pyramid builder placeholder |
| `crates/gen-tiles` | placeholder assets for the viewer |
| `tools/` | Python research scripts (grid, coverage, surveys) |

## License

**All rights reserved** for now. The repository is private and has no open-source license yet. The license for the code and for the drawn tiles will be chosen before the project goes public (#31). Third-party data keeps its own license and attribution. See the ADRs and `docs/research/`.

Contributing: see [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md).
