//! Code shared by the Itaverso viewer (wasm32), the live server and the tile pipeline.
//!
//! - [`grid`]: projection and tile grid maths from `docs/grid.md` (#4). The Python reference
//!   implementation is `tools/grid/itaverso_grid.py`; both must give the same numbers.
//! - [`pyramid`]: deep-zoom pyramid geometry (#36, #40).

pub mod grid;
pub mod pyramid;
