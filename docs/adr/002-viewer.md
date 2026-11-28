# ADR-002: Viewer stack

- **Status:** Accepted, 2026-11-27
- **Issue:** #13 (epic #6)
- **Evidence:** POC in #85, live at <https://jonathanperis.dev/itaverso/>; protocol in [`viewer-poc-protocol.md`](../research/viewer-poc-protocol.md)

## Context

The options were Rust + Bevy compiled to wasm, or TypeScript + PixiJS v8 (#11). The POC had to show four things working in a phone browser:

- a deep-zoom tile pyramid with pan and pinch-zoom;
- 1,000+ moving sprites hidden behind buildings by depth textures;
- WebGPU with a WebGL2 fallback;
- a download under 8 MB.

## Evidence

- **Download size:** 2.9 MB for WebGPU and 3.5 MB for WebGL2, compressed. Both are under the 8 MB budget.
- **CI:** builds and headless Chromium smoke tests pass for both backends.
- **Real phone:** the project owner tested the deployed POC on their phone on 2026-11-27 and reported that it "works like a charm".
  - This covers loading, panning, pinch-zoom and the sprites.
  - The 30 s benchmark numbers were not recorded.

## Decision

**Use Bevy (Rust → wasm), shipping WebGPU and WebGL2 builds.** The loader picks WebGPU when an adapter is available and falls back to WebGL2. Server and viewer share one language, Rust, which keeps the FlatBuffers schema (#50) and the simulation code (#64) shareable.

The PixiJS baseline (#11) is dropped. It only mattered if Bevy failed on phones.

## Consequences

- **Production viewer:** it builds on the POC code (#40), and the WASM size check stays in CI (#28).
- **Numbers still needed:** we never captured quantitative phone numbers. The performance pass on low-end phones (#70) must record fps, load time and memory with the POC's bench and soak buttons.
  - Revisit this ADR if a target device can't hold 30 fps.
- **Known gaps from the POC (#85):**
  - The canvas may render at 1× instead of the screen's full resolution.
  - Touch was only tested in emulation before the owner's test.
  - Both are tracked in #40 and #41.
- **Public site, private code:** the Pages site serves only compiled WASM, the loader and tiles. The repository stays private.
