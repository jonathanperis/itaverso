//! World constants shared with `crates/gen-tiles` (keep in sync) and coordinate helpers.
//!
//! Three spaces:
//! * image px  (X right, Y down), the pyramid's full-resolution pixel grid, 0..WORLD
//! * Bevy world (x right, y up): `(X, -Y)`
//! * ground    (u, v): isometric ground plane. `X = ORIGIN_X + u - v`, `Y = ORIGIN_Y + (u + v) / 2`.
//!   Isometric depth is `u + v` (bigger is closer to the viewer).

use bevy::math::Vec2;

pub const TILE: u32 = 512;
pub const MAX_Z: u32 = 4;
pub const WORLD: f32 = (TILE << MAX_Z) as f32; // 8192
pub const ORIGIN_X: f32 = 4096.0;
pub const ORIGIN_Y: f32 = 2048.0;
pub const BLOCK: f32 = 504.0;
pub const ROAD: f32 = 40.0;
pub const BLOCKS: u32 = 8;
pub const GROUND: f32 = BLOCK * BLOCKS as f32 + ROAD;
pub const DEPTH_RANGE: f32 = 8192.0;

/// Ground (u, v) to Bevy world position.
pub fn ground_to_world(g: Vec2) -> Vec2 {
    Vec2::new(ORIGIN_X + g.x - g.y, -(ORIGIN_Y + (g.x + g.y) / 2.0))
}

/// Bevy world position to ground (u, v).
pub fn world_to_ground(w: Vec2) -> Vec2 {
    let xp = w.x - ORIGIN_X;
    let yp = -w.y - ORIGIN_Y;
    Vec2::new(yp + xp / 2.0, yp - xp / 2.0)
}

/// Normalised depth used by the occlusion shader: (u + v) / DEPTH_RANGE.
pub fn depth_of(g: Vec2) -> f32 {
    (g.x + g.y) / DEPTH_RANGE
}
