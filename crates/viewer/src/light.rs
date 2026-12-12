//! Day, golden hour, dusk and night from the real sun (#59, #263).
//!
//! The sun's elevation over the Igreja Matriz comes from the NOAA formula in
//! [`itaverso_shared::sun`], and [`itaverso_shared::daylight::tint`] turns it into a linear-RGB
//! multiplier plus directional sun vectors. Instead of drawing a separate multiply quad over
//! the map, every shader (`TileMaterial`, `FgMaterial`, `tide.wesl`, `beach.wesl`, `sky-ground.wesl`,
//! `ships.wesl`, `planes.wesl`, `easter_eggs.wesl`) reads [`Daylight`] directly.
//!
//! `?time=2026-12-24T19:30-03:00` freezes the clock at that moment, to preview it
//! ([`itaverso_shared::daylight::parse_time`]; without an offset the time is Itanhaém's).

use bevy::prelude::*;
use itaverso_shared::{daylight, grid, sun};

use crate::platform::Params;

/// How often the sun is recomputed. Around sunset it drops about 0.25° a minute, so a 20 s step
/// changes the tint by under 1.5% (see the shared tests).
pub const REFRESH_SECS: f64 = 20.0;

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Projects sun `(elevation_deg, azimuth_deg)` from ENU onto the camera/tile tangent frame
/// (`+X` right on screen, `+Y` up on screen, `+Z` vertical normal matching `(128,128,255)` ground).
pub fn sun_dir_cam(elevation_deg: f64, azimuth_deg: f64) -> Vec3 {
    let el = elevation_deg.to_radians();
    let az = azimuth_deg.to_radians();
    let (se, ce) = el.sin_cos();
    let (sa, ca) = az.sin_cos();
    let enu = [ce * sa, ce * ca, se];
    let (right, _, _) = grid::camera_axes_enu();
    let h = grid::HEADING_DEG.to_radians();
    let up_horiz = [h.sin(), h.cos(), 0.0];
    let lx = enu[0] * right[0] + enu[1] * right[1] + enu[2] * right[2];
    let ly = enu[0] * up_horiz[0] + enu[1] * up_horiz[1] + enu[2] * up_horiz[2];
    let lz = enu[2].max(0.0);
    Vec3::new(lx as f32, ly as f32, lz as f32).normalize_or(Vec3::Z)
}

/// Daytime sun weight (`0.0` below `-1°`, `1.0` above `10°`), used for directional relief & cloud shadows.
pub fn sun_factor_for(elevation_deg: f64) -> f32 {
    smoothstep(-1.0, 10.0, elevation_deg as f32)
}

/// Night lightmap weight (`0.0` above `0°`, `1.0` below `-8°`).
pub fn night_mix_for(elevation_deg: f64) -> f32 {
    smoothstep(0.0, -8.0, elevation_deg as f32)
}

/// The current solar state, consumed by map/sprite materials and the stats HUD.
#[derive(Resource, Debug)]
pub struct Daylight {
    /// When the grade was last computed, app seconds (`None` = never).
    last: Option<f64>,
    /// Unix seconds the light is computed for.
    pub unix_s: f64,
    pub elevation_deg: f64,
    pub azimuth_deg: f64,
    pub tint: [f32; 3],
    pub sun_dir_cam: Vec3,
    pub sun_factor: f32,
    pub night_mix: f32,
}

impl Daylight {
    pub fn stats_json(&self) -> String {
        let [r, g, b] = self.tint;
        format!(
            "{{\"t\":{:.0},\"elev\":{:.2},\"tint\":[{r:.3},{g:.3},{b:.3}]}}",
            self.unix_s, self.elevation_deg
        )
    }
}

pub fn setup(mut commands: Commands) {
    commands.insert_resource(Daylight {
        last: None,
        unix_s: 0.0,
        elevation_deg: 90.0,
        azimuth_deg: 0.0,
        tint: [1.0; 3],
        sun_dir_cam: Vec3::Z,
        sun_factor: 1.0,
        night_mix: 0.0,
    });
}

/// Recomputes the sun every [`REFRESH_SECS`] (or once, for a fixed `?time=`).
pub fn update(time: Res<Time<Real>>, params: Res<Params>, mut light: ResMut<Daylight>) {
    let now = time.elapsed_secs_f64();
    match light.last {
        Some(_) if params.time.is_some() => return,
        Some(t) if now - t < REFRESH_SECS => return,
        _ => {}
    }
    light.last = Some(now);
    let unix_s = params
        .time
        .unwrap_or_else(|| crate::live::now_ms() / 1000.0);
    let (lon, lat) = daylight::TOWN;
    let pos = sun::position(unix_s, lon, lat);
    light.unix_s = unix_s;
    light.elevation_deg = pos.elevation_deg;
    light.azimuth_deg = pos.azimuth_deg;
    light.tint = daylight::tint(pos.elevation_deg);
    light.sun_dir_cam = sun_dir_cam(pos.elevation_deg, pos.azimuth_deg);
    light.sun_factor = sun_factor_for(pos.elevation_deg);
    light.night_mix = night_mix_for(pos.elevation_deg);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solar_factors_bracket_day_and_night() {
        assert_eq!(sun_factor_for(30.0), 1.0);
        assert_eq!(sun_factor_for(-5.0), 0.0);
        assert_eq!(night_mix_for(10.0), 0.0);
        assert_eq!(night_mix_for(-12.0), 1.0);
    }

    #[test]
    fn sun_dir_cam_points_east_right_and_zenith_up() {
        let zenith = sun_dir_cam(90.0, 0.0);
        assert!((zenith.z - 1.0).abs() < 1e-3, "{zenith:?}");
        assert!(zenith.xy().length() < 1e-3, "{zenith:?}");

        let morning_east = sun_dir_cam(25.0, 90.0);
        assert!(morning_east.x > 0.5, "morning east -> +X: {morning_east:?}");
        assert!(morning_east.z > 0.3, "{morning_east:?}");

        let dusk_west = sun_dir_cam(15.0, 270.0);
        assert!(dusk_west.x < -0.5, "dusk west -> -X: {dusk_west:?}");
    }
}
