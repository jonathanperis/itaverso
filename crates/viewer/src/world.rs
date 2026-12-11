//! World constants and coordinate helpers.
//!
//! Spaces:
//! * pyramid px (X right, Y down): the deepest level (z 8, 0.25 m/px) of the real map pyramid
//!   from `docs/grid.md`, built by `crates/tiler` (#36). Canvas px = pyramid px + origin.
//! * Bevy world (x right, y up): `(X, -Y)`.
//! * sprite ground (u, v): the POC's isometric sandbox for the benchmark sprites (#10). It
//!   is the old placeholder island, `WORLD` px square, moved so its centre sits on the
//!   Matriz. Sprites drive on its fake road grid, not on real streets.

use bevy::math::{Rect, Vec2};
use itaverso_shared::pyramid;

pub const TILE: u32 = pyramid::TILE_PX;
pub const WORLD_Z: u32 = pyramid::WORLD_LEVEL as u32;
pub const MAX_Z: u32 = pyramid::MAX_LEVEL as u32;

/// World px width of one tile at pyramid level `z` (`512.0` at `z 8`, `256.0` at `z 9`).
pub fn tile_world_size(z: u32) -> f32 {
    if z <= WORLD_Z {
        (TILE << (WORLD_Z - z)) as f32
    } else {
        (TILE >> (z - WORLD_Z)) as f32
    }
}
/// Grid cell size at the deepest level, px (224 m at 0.25 m/px, `docs/grid.md`); the pyramid
/// origin sits on a cell corner.
pub const CELL_PX: f32 = 896.0;

/// The Igreja Matriz (cell 0, 0) in Bevy world coordinates: where the view starts.
pub const MATRIZ: Vec2 = Vec2::new(
    pyramid::MATRIZ_PYRAMID_PX.0 as f32,
    -(pyramid::MATRIZ_PYRAMID_PX.1 as f32),
);

/// The whole pyramid (all phases), Bevy world coordinates.
pub fn pyramid_rect() -> Rect {
    let (w, h) = pyramid::CANVAS_PX;
    Rect::new(0.0, -(h as f32), w as f32, 0.0)
}

// Sprite sandbox (unchanged from the POC, keep in sync with crates/gen-tiles).
pub const WORLD: f32 = 8192.0;
pub const ORIGIN_X: f32 = 4096.0;
pub const ORIGIN_Y: f32 = 2048.0;
pub const BLOCK: f32 = 504.0;
pub const ROAD: f32 = 40.0;
pub const BLOCKS: u32 = 8;
pub const GROUND: f32 = BLOCK * BLOCKS as f32 + ROAD;

/// Translation from the sandbox to the map: the sandbox's ground centre lands on the Matriz.
pub const SANDBOX_OFFSET: Vec2 = Vec2::new(MATRIZ.x - ORIGIN_X, MATRIZ.y + ORIGIN_Y + GROUND / 2.0);

/// Sandbox ground (u, v) to sandbox world position (add [`SANDBOX_OFFSET`] for the map).
pub fn ground_to_world(g: Vec2) -> Vec2 {
    Vec2::new(ORIGIN_X + g.x - g.y, -(ORIGIN_Y + (g.x + g.y) / 2.0))
}

/// Sandbox world position to ground (u, v).
pub fn world_to_ground(w: Vec2) -> Vec2 {
    let xp = w.x - ORIGIN_X;
    let yp = -w.y - ORIGIN_Y;
    Vec2::new(yp + xp / 2.0, yp - xp / 2.0)
}
