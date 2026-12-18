# Third-party notices

Itaverso's original source code, pipeline, and drawn/stitched map tiles are
**All rights reserved** (`LICENSE`). Third-party data sources, APIs, services,
and software libraries retain their own licenses and terms.

## External data sources and APIs

| Source | License / Terms | Usage & notes |
|---|---|---|
| **OpenStreetMap** (`© OpenStreetMap contributors`) | [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/) | Map reference and place data. **Scope boundary:** stylized map tiles are treated as *Produced Works* (requiring visible `© OpenStreetMap contributors` attribution, present in the viewer credit bar and About sheet). Any *Derivative Database* derived from OSM POIs/geometries carries ODbL Share-Alike obligations if redistributed. |
| **adsb.fi / adsb.lol** | [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/) | Live aircraft positions (see `docs/research/adsb.md`). |
| **Open-Meteo.com** | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | Live weather, waves, and tide model data (see `docs/research/weather-marine-tides.md`). **Important notice:** the free Open-Meteo API tier is restricted to **non-commercial use**. Note that `crates/viewer/web/index.html` currently includes Buy Me a Coffee and Pix support links; before any commercial monetization or revenue-generating use, upgrade to an Open-Meteo commercial plan or switch providers. |
| **E.U. Copernicus Marine Service** | Copernicus Marine Service terms (attribution required) | Marine/wave model attribution required via Open-Meteo ("generated using E.U. Copernicus Marine Service Information"). |
| **NASA GIBS / NOAA GOES-19** | U.S. Government public data (attribution requested) | Satellite cloud imagery (`GeoColor: NOAA/NESDIS/STAR`; see `docs/research/clouds-gibs.md`). |
| **aisstream.io** | Service terms of use | Live vessel AIS feed (see `docs/research/ais.md`). |
| **Google Photorealistic 3D Tiles** | Google Map Tiles API policies | Transient base render input only — never committed, stored, or published raw. See [`docs/adr/001-base-imagery.md`](docs/adr/001-base-imagery.md) for the documented terms conflict and guardrails. |
| **xAI Grok Imagine / Google Gemini** | Respective provider API terms | Tile stylization services (see `docs/adr/003-image-model.md`). |

## Software dependencies

### Rust workspace (`Cargo.toml` / `crates/*/Cargo.toml`)

All direct Rust dependencies are permissive open-source crates (MIT / Apache-2.0):

- `bevy` (0.20.1) — MIT OR Apache-2.0
- `axum` (0.8.9), `tokio` (1.54.1), `tower-http` (0.6), `tracing` / `tracing-subscriber` — MIT
- `serde` / `serde_json`, `futures-util`, `reqwest`, `rayon`, `rusqlite` (bundled SQLite: public domain), `png`, `image-webp` — MIT OR Apache-2.0 / MIT
- `planus` / `planus-codegen` / `planus-translation` (1.3.0) — MIT OR Apache-2.0
- `wasm-bindgen` / `js-sys` / `web-sys` (wasm32 target) — MIT OR Apache-2.0

### Tile pipeline (`pipeline/package.json`)

- `cesium` (1.147.0) — Apache-2.0
- `playwright` (1.65.1) — Apache-2.0
- `sharp` (0.35.5) — Apache-2.0
