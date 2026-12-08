//! Code shared by the Itaverso viewer (wasm32), the live server and the tile pipeline.
//!
//! - [`aircraft`]: how the viewer draws a live aircraft: sprite group by ICAO type
//!   designator, compressed display altitude, shadow by altitude (#58).
//! - [`depth`]: orthographic depth encoding and occlusion helpers (#68).
//! - [`grid`]: projection and tile grid maths from `docs/grid.md` (#4). The Python reference
//!   implementation is `tools/grid/itaverso_grid.py`; both must give the same numbers.
//! - [`pyramid`]: deep-zoom pyramid geometry (#36, #40).
//! - [`sun`]: sun position, sunrise and sunset (NOAA formula, #53, #59).
//! - [`daylight`]: the map's day / golden hour / dusk / night grade from the sun, and the
//!   viewer's `?time=` override (#59).
//! - [`season`]: seasonal, holiday, weekend and Centro Sant'Ana crowd multipliers (#65).
//! - [`vessel`]: how the viewer draws and filters live vessels: AIS ship-type groups,
//!   stationary status, and the OSM land/water mask (#57).

pub mod aircraft;
pub mod daylight;
pub mod depth;
pub mod grid;
pub mod pyramid;
pub mod season;
pub mod sun;
pub mod vessel;

pub use season::{crowd_factor, crowd_factor_at, crowd_factor_centro};
