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
| Viewer | Rust + Bevy → WASM/WebGPU (**pending mobile POC**), fallback: TypeScript + PixiJS v8 |
| Live server | Rust (Axum + Tokio), binary WebSocket (FlatBuffers) |
| Tile pipeline | Headless 3D render → image model (style-referenced img2img) → seam stitch → Rust pyramid builder |
| Hosting | Cloudflare R2 + CDN for tiles, small VPS / Fly.io for the server |
