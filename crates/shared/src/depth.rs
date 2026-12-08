//! Orthographic depth encoding and occlusion helpers (#68).
//!
//! All camera cells in `docs/grid.md` / `pipeline/grid.mjs` share one fixed orthographic
//! orientation (`heading = 330°`, `pitch = -45°`) in the Matriz ENU frame:
//!
//! ```text
//! right R = ( cos h,        -sin h,        0     )
//! up    U = ( sin h * sin t, cos h * sin t, cos t )
//! dir   D = ( sin h * cos t, cos h * cos t,-sin t )
//! ```
//!
//! For any 3D point `P = (e, n, u)` projecting to screen `(X, Y) = (P·R, P·U)`:
//! `u = P·e_z = Y * cos(t) - (P·D) * sin(t)`, so along a fixed screen ray `(X, Y)`
//! camera depth `depth(P) = P·D + backM = (Y * cos(t) - u) / sin(t) + backM`.
//! Since `sin(t) = sin(45°) > 0`, comparing camera depth between two points on the same ray:
//!
//! `depth(P_surface) < depth(P_sprite)  <==>  u_surface > u_sprite`.
//!
//! For a ground-anchored sprite whose foot rests on terrain elevation `h_ground(foot)` and whose
//! pixel sits `ΔY_m = (y_world_frag - y_world_foot) * 0.25` metres up-screen above its foot,
//! `u_sprite = h_ground(foot) + max(0, ΔY_m) / cos(t) + OCCLUDE_SLACK_M`.
//!
//! Each depth pyramid tile is a `256 × 256` lossless WebP (`RGBA8`, `A = 255`):
//! - `R, G`: 12-bit quantized `u_surface` (`1..=4095` -> `-32.0..+991.5 m` in `0.25 m` steps; `0` invalid)
//! - `B`: `h_ground` (`1..=255` -> `-32.0..+222.0 m` in `1.0 m` steps; `0` invalid; raw source rasters store `255` before terrain extraction).

use crate::grid::{METRES_PER_PX, PITCH_DEG, camera_axes_enu};

/// Depth tile size, px (`256 × 256` keeps added bytes <= 25% of `512 × 512` colour tiles).
pub const DEPTH_TILE_PX: u32 = 256;

/// Pyramid levels included in the depth pyramid: coarse city-wide (`3`, `5`) and high-zoom (`6`, `7`, `8`).
pub const DEPTH_LEVELS: [u8; 5] = [3, 5, 6, 7, 8];

/// Minimum encoded surface elevation (`u`), metres above the Matriz ENU origin tangent plane.
pub const Z_MIN_M: f32 = -32.0;
/// Quantisation step for surface elevation (`u`), metres.
pub const Z_STEP_M: f32 = 0.25;
/// Maximum 12-bit valid code (`1..=4095`; `0` marks invalid/no-mesh pixels).
pub const Z_MAX_Q: u16 = 4095;

/// Minimum encoded stripped ground elevation (`h_ground`), metres.
pub const G_MIN_M: f32 = -32.0;
/// Quantisation step for stripped ground elevation (`h_ground`), metres.
pub const G_STEP_M: f32 = 1.0;

/// Vertical slack (metres) above terrain floor to avoid clipping ground sprites against low curbs/walls.
pub const OCCLUDE_SLACK_M: f32 = 1.0;

#[inline]
pub fn cos_tilt() -> f32 {
    ((-PITCH_DEG) as f32).to_radians().cos()
}

/// Encodes surface elevation `z_m` (metres) into `(R, G)` bytes (`1..=4095`).
pub fn encode_surface_m(z_m: f32) -> (u8, u8) {
    let q = ((z_m - Z_MIN_M) / Z_STEP_M)
        .round()
        .clamp(0.0, f32::from(Z_MAX_Q - 1)) as u16
        + 1;
    ((q >> 8) as u8, (q & 0xff) as u8)
}

/// Decodes `(R, G)` into surface elevation in metres (`None` when invalid `q == 0`).
pub fn decode_surface_m(r: u8, g: u8) -> Option<f32> {
    let q = (u16::from(r) << 8) | u16::from(g);
    (q > 0 && q <= Z_MAX_Q).then(|| Z_MIN_M + f32::from(q - 1) * Z_STEP_M)
}

/// Encodes local ground elevation `h_m` (metres) into `B` (`1..=255`).
pub fn encode_ground_m(h_m: f32) -> u8 {
    ((h_m - G_MIN_M) / G_STEP_M).round().clamp(0.0, 254.0) as u8 + 1
}

/// Decodes `B` into local ground elevation in metres (`None` when `b == 0`).
pub fn decode_ground_m(b: u8) -> Option<f32> {
    (b > 0).then(|| G_MIN_M + f32::from(b - 1) * G_STEP_M)
}

/// Encodes `(surface_m, ground_m)` into RGB8 (keep `A = 255` opaque).
pub fn encode_pixel(surface_m: Option<f32>, ground_m: Option<f32>) -> [u8; 3] {
    match surface_m {
        Some(s) => {
            let (r, g) = encode_surface_m(s);
            let b = ground_m.map_or(255, encode_ground_m);
            [r, g, b]
        }
        None => [0, 0, 0],
    }
}

/// Decodes an RGB8 depth pixel into `(surface_m, ground_m)`.
pub fn decode_pixel(rgb: [u8; 3]) -> (Option<f32>, Option<f32>) {
    if rgb[2] == 0 {
        return (None, None);
    }
    (decode_surface_m(rgb[0], rgb[1]), decode_ground_m(rgb[2]))
}

/// Vertical elevation budget above `h_ground(foot)` for a sprite pixel at `world_y` above `foot_y`.
#[inline]
pub fn sprite_above_ground_m(world_y: f32, foot_y: f32) -> f32 {
    let dy_m = (world_y - foot_y).max(0.0) * METRES_PER_PX as f32;
    dy_m / cos_tilt() + OCCLUDE_SLACK_M
}

/// Returns `true` when the encoded surface sits strictly in front of the sprite along the ray.
#[inline]
pub fn is_occluded(surface_m: f32, ground_m: f32, above_ground_m: f32) -> bool {
    above_ground_m >= 0.0 && surface_m > ground_m + above_ground_m
}

/// Camera depth `(e, n, u) · DIR + back_m` for an ENU point, used to verify ray equivalence.
pub fn orthographic_depth_m(enu: [f64; 3], back_m: f64) -> f64 {
    let (_, _, dir) = camera_axes_enu();
    enu[0] * dir[0] + enu[1] * dir[1] + enu[2] * dir[2] + back_m
}

/// Screen projection `(X_m, Y_m)` of an ENU point.
pub fn enu_to_screen_m(enu: [f64; 3]) -> (f64, f64) {
    let (right, up, _) = camera_axes_enu();
    let x = enu[0] * right[0] + enu[1] * right[1] + enu[2] * right[2];
    let y = enu[0] * up[0] + enu[1] * up[1] + enu[2] * up[2];
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_decode_round_trips_within_step() {
        for z in [-28.5f32, -11.0, 0.0, 2.25, 14.5, 55.75, 210.0, 650.0] {
            let px = encode_pixel(Some(z), Some(2.0));
            let (s, g) = decode_pixel(px);
            assert!((s.unwrap() - z).abs() <= Z_STEP_M * 0.5 + 1e-5, "z={z}");
            assert!((g.unwrap() - 2.0).abs() <= G_STEP_M * 0.5 + 1e-5);
        }
        assert_eq!(encode_pixel(None, None), [0, 0, 0]);
        assert_eq!(decode_pixel([0, 0, 0]), (None, None));
        assert_eq!(decode_pixel([12, 34, 0]), (None, None));
    }

    #[test]
    fn height_comparison_matches_orthographic_ray_depth() {
        // Fix a screen ray (X_m, Y_m) and sweep surface/sprite heights u along that ray.
        let back_m = 3000.0;
        let tilt = (-PITCH_DEG).to_radians();
        let (right, up, dir) = camera_axes_enu();
        for &(x_m, y_m) in &[(0.0, 0.0), (-348.27, -331.72), (-2010.37, -478.24)] {
            let point_on_ray = |u: f64| -> [f64; 3] {
                let d = (y_m * tilt.cos() - u) / tilt.sin();
                [
                    x_m * right[0] + y_m * up[0] + d * dir[0],
                    x_m * right[1] + y_m * up[1] + d * dir[1],
                    x_m * right[2] + y_m * up[2] + d * dir[2],
                ]
            };
            let p_roof = point_on_ray(15.0);
            let p_car = point_on_ray(3.0);
            let (sx0, sy0) = enu_to_screen_m(p_roof);
            let (sx1, sy1) = enu_to_screen_m(p_car);
            assert!((sx0 - x_m).abs() < 1e-9 && (sy0 - y_m).abs() < 1e-9);
            assert!((sx1 - x_m).abs() < 1e-9 && (sy1 - y_m).abs() < 1e-9);
            assert!((p_roof[2] - 15.0).abs() < 1e-9);
            assert!((p_car[2] - 3.0).abs() < 1e-9);
            assert!(orthographic_depth_m(p_roof, back_m) < orthographic_depth_m(p_car, back_m));
            assert!(is_occluded(15.0, 2.0, sprite_above_ground_m(2.0, 0.0)));
            // Street in front of building (u = 2.0 == h_ground) is visible.
            assert!(!is_occluded(2.0, 2.0, sprite_above_ground_m(2.0, 0.0)));
        }
    }
}
