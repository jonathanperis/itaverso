//! Rain, wind and cloud shadows (#60), from the live `Weather` entity (#53) and its satellite
//! cloud mask (#54).
//!
//! Two layers, both hidden (so they cost nothing and the map looks exactly as before) while
//! there is no weather to show:
//!
//! * **Ground** ([`GroundMaterial`], `assets/shaders/sky-ground.wesl`): one mesh over the drawn
//!   cells, between the tiles and the day / night layer, so the light tints it like the map
//!   (#59). It darkens the map slightly under rain, draws soft cloud shadows and a light fog
//!   veil. The mask is a coarse lon/lat grid (about 1.1 km a cell); it is uploaded as a small
//!   texture (R = cover, G = low cloud) and placed on the map by an affine map from world px to
//!   the mask's uv ([`mask_affine`]: the grid's projection is orthographic, so over the map box
//!   it is affine to well under a mask cell). The shadows themselves are soft value-noise
//!   patches whose share of the ground follows the mask's cover, so they have edges at the
//!   map's scale even though a mask cell spans a whole screen at the default zoom. Patches and
//!   mask drift with the wind: the mask is advected from its image time to now (capped), the
//!   noise drifts continuously.
//! * **Air** ([`AirMaterial`], `assets/shaders/sky-air.wesl`): one screen-sized quad above the
//!   map and the planes with rain streaks (density from `precipitation_mm_h`, slanted by the
//!   wind; off below [`RAIN_MIN_MM_H`]) and small drifting specks (foam / leaves) whose number and
//!   speed follow `wind_speed_ms`. It is above the light layer, so its colour is multiplied by
//!   [`Daylight::tint`] in the shader. Patterns move with the map when it is panned.
//!
//! Every pattern repeats exactly where its offsets and clock wrap, so nothing reshuffles at a
//! wrap: the shaders' hashes are periodic ([`AIR_PERIOD_CSS`], [`NOISE_PERIOD_PX`]), the streak
//! speeds are whole [`RAIN_SPEED_STEP`]s and the fog noise is scaled by [`FOG_NOISE_SCALE`]. The
//! rain's offset is kept across and along its fall direction, so a wrap there is a whole number
//! of streak cells whatever the wind (see the tests).
//!
//! The sky is rebuilt (and its mask uploaded) only when the weather entity changes
//! ([`live_key`]); the `?weather=` sky is built once.
//!
//! Wind direction on screen: the ground vector the wind blows towards, projected with the
//! grid's camera ([`crate::live::velocity_px`]; for a wind from the south it points along
//! [`itaverso_shared::grid::north_on_screen_deg`], see the tests).
//!
//! Under `prefers-reduced-motion` nothing moves: no streaks, no specks, and the shadows and fog
//! stay where they are (the slight rain darkening stays, as it does not move).
//!
//! `?weather=rain,wind,fog,clouds` (any of them; `?weather=clear` for none) replaces the live
//! weather with a fixed test sky, with or without a live server ([`Sky::from_override`]).

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::mesh::{Indices, Mesh2d, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, BlendComponent, BlendFactor, BlendOperation, BlendState, Extent3d,
    RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError, TextureDimension,
    TextureFormat,
};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{
    AlphaMode2d, Material2d, Material2dKey, Material2dPipeline, MeshMaterial2d,
};
use itaverso_proto::live::{CloudMask, Payload};
use itaverso_shared::grid;
use itaverso_shared::pyramid::MATRIZ_PYRAMID_PX;

use crate::camera::CamState;
use crate::light::Daylight;
use crate::live::{LiveStore, velocity_px};
use crate::paper::{cell_runs, quads_mesh};
use crate::platform::{self, Params};
use crate::tiles::TileSet;

/// Above the tiles (−100 and below), under the day / night layer (−70), so it is tinted too.
const GROUND_Z: f32 = -75.0;
/// Above the planes (25–27), under the `?debug=1` markers (30).
const AIR_Z: f32 = 28.0;
/// No rain below this rate, mm/h (the issue's threshold).
pub const RAIN_MIN_MM_H: f32 = 0.1;
/// No specks below this wind, m/s.
pub const WIND_MIN_MS: f32 = 1.5;
/// The mask is advected from its image time by the wind for at most this long, s...
const ADVECT_MAX_S: f32 = 3600.0;
/// ... and at most this far, world px (8 km): it never slides off the map box.
const ADVECT_MAX_PX: f32 = 32_000.0;
/// Time constant of the ease when the advection target jumps (new image, new wind), s.
const ADVECT_EASE_S: f32 = 4.0;
/// Cloud shadows move a little faster than the surface wind.
const CLOUD_SPEED_K: f32 = 1.3;
/// The shadow noise repeats every this many world px (256 cells of its coarsest octave), so
/// its drift is wrapped there without a jump.
const NOISE_PERIOD_PX: f32 = 1200.0 * 256.0;
/// The air layer's offsets wrap here, CSS px: a multiple of every cell size in the shader
/// ([`RAIN_CELLS`], [`SPECK_CELL_CSS`]), whose hash repeats there (`PERIOD` in sky-air.wesl).
const AIR_PERIOD_CSS: f32 = 7680.0;
/// Shader clock wrap, s (every period in the shader divides it).
const CLOCK_PERIOD_S: f64 = 600.0;
/// Streak speeds are whole multiples of this, px/s (`SPEED_STEP` in sky-air.wesl), so each one
/// moves a whole [`AIR_PERIOD_CSS`] in a [`CLOCK_PERIOD_S`] (here for the tests).
#[cfg(test)]
const RAIN_SPEED_STEP: f32 = 12.8;
/// The air shader's streak layers: column width and cell length, CSS px, and base fall speed,
/// px/s (in sky-air.wesl; here for the tests).
#[cfg(test)]
const RAIN_CELLS: [(f32, f32, f32); 2] = [(8.0, 96.0, 620.0), (12.0, 160.0, 900.0)];
/// The air shader's speck cell, CSS px, and its sway and fade cycles, s.
#[cfg(test)]
const SPECK_CELL_CSS: f32 = 48.0;
#[cfg(test)]
const SPECK_CYCLES_S: [f64; 2] = [2.0, 10.0];
/// The fog noise's scale against the shadows' coarse octave (`FOG_SCALE` in sky-ground.wesl):
/// 45 / 64, so 256 of its coarse cells are a whole 180 of the fog's.
#[cfg(test)]
const FOG_NOISE_SCALE: f32 = 45.0 / 64.0;

/// The map box of the server's mask (`crates/server/src/clouds.rs`), for the `?weather=` test sky.
const TEST_BOX: [f64; 4] = [-47.10, -24.35, -46.55, -23.95];
const TEST_COLS: u16 = 50;
const TEST_ROWS: u16 = 40;

#[derive(ShaderType, Debug, Clone, Copy, Default, PartialEq)]
pub struct GroundParams {
    /// Mask u = x·a + y·b + c over Bevy world px (xyz).
    pub to_u: Vec4,
    /// Mask v, likewise.
    pub to_v: Vec4,
    /// xy: mask advection, world px; z: 1 with a mask; w: rain darkening (0..1).
    pub mask: Vec4,
    /// xy: noise drift, world px; z: device pixel ratio.
    pub drift: Vec4,
    /// rgb: linear daylight tint; w: daytime sun factor for cloud shadows (0 at night, 1 by day).
    pub tint: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct GroundMaterial {
    #[uniform(0)]
    pub params: GroundParams,
    /// R: cover, G: low cloud / fog, linear 0..1.
    #[texture(1)]
    #[sampler(2)]
    pub mask: Handle<Image>,
}

impl Material2d for GroundMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/sky-ground.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
    // premultiplied: rgb = fog colour × fog, a = 1 − (1 − shade)(1 − fog), so one pass both
    // darkens (shadow, rain) and veils (fog)
    fn specialize(
        _pipeline: &Material2dPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: Material2dKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(target) = descriptor
            .fragment
            .as_mut()
            .and_then(|f| f.targets.first_mut())
            .and_then(|t| t.as_mut())
        {
            target.blend = Some(BlendState {
                color: BlendComponent {
                    src_factor: BlendFactor::One,
                    dst_factor: BlendFactor::OneMinusSrcAlpha,
                    operation: BlendOperation::Add,
                },
                alpha: BlendComponent {
                    src_factor: BlendFactor::Zero,
                    dst_factor: BlendFactor::One,
                    operation: BlendOperation::Add,
                },
            });
        }
        Ok(())
    }
}

#[derive(ShaderType, Debug, Clone, Copy, Default, PartialEq)]
pub struct AirParams {
    /// xy: viewport, CSS px; z: device pixel ratio; w: clock, s (wrapped).
    pub view: Vec4,
    /// xy: speck offset (pan minus drift), CSS px; zw: rain offset (pan across and along the
    /// fall direction), CSS px. All wrapped at [`AIR_PERIOD_CSS`].
    pub offset: Vec4,
    /// x: rain density (0 = none); y: streak alpha; zw: fall direction on screen (unit, y down).
    pub rain: Vec4,
    /// x: speck density (0 = none); y: strength 0..1; zw: wind direction on screen (unit, y down).
    pub wind: Vec4,
    /// rgb: daylight tint.
    pub tint: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct AirMaterial {
    #[uniform(0)]
    pub params: AirParams,
}

impl Material2d for AirMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/sky-air.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// The weather to draw, from the live entity or `?weather=`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sky {
    pub rain_mm_h: f32,
    pub wind_ms: f32,
    /// Direction the wind blows from, degrees clockwise from true north.
    pub wind_from_deg: f32,
    pub mask: Option<Mask>,
}

/// A cloud mask as the layer uses it.
#[derive(Clone, Debug, PartialEq)]
pub struct Mask {
    /// Image time, Unix ms (0 for the test sky).
    pub image_ms: u64,
    /// west, south, east, north (degrees).
    pub bbox: [f64; 4],
    pub cols: u16,
    pub rows: u16,
    /// Interleaved RGBA8 texels: cover, low, 0, 255.
    pub texels: Vec<u8>,
    /// Mean cloud cover fraction (0..1), precomputed once from `texels` R channel.
    pub mean_cover: f32,
    /// Any cloud or fog at all (else the shadows are skipped).
    pub any: bool,
}

impl Mask {
    /// From the wire; `None` when the arrays do not match the grid.
    pub fn from_wire(m: &CloudMask) -> Option<Self> {
        let b = m.bbox.as_ref()?;
        let n = usize::from(m.cols) * usize::from(m.rows);
        let (cover, low) = (m.cover.as_deref()?, m.low.as_deref()?);
        if n == 0 || cover.len() != n || low.len() != n || !(b.east > b.west && b.north > b.south) {
            return None;
        }
        Some(Self::from_bytes(
            m.image_ms,
            [b.west, b.south, b.east, b.north],
            m.cols,
            m.rows,
            cover,
            low,
        ))
    }

    fn from_bytes(
        image_ms: u64,
        bbox: [f64; 4],
        cols: u16,
        rows: u16,
        cover: &[u8],
        low: &[u8],
    ) -> Self {
        let mut texels = Vec::with_capacity(cover.len() * 4);
        let mut cover_sum: u32 = 0;
        let mut any = false;
        for (c, l) in cover.iter().zip(low) {
            // fog is cloud too: the shadow and the veil never disagree
            let r = (*c).max(*l);
            cover_sum += u32::from(r);
            if r > 8 {
                any = true;
            }
            texels.extend([r, *l, 0, 255]);
        }
        let mean_cover = if cover.is_empty() {
            0.0
        } else {
            cover_sum as f32 / (255.0 * cover.len() as f32)
        };
        Self {
            image_ms,
            bbox,
            cols,
            rows,
            texels,
            mean_cover,
            any,
        }
    }
}

/// What [`Sky::from_live`] depends on, cheap to compare every frame: the entity's id and report
/// time, and its mask's image time. The server upserts the entity only with new values (which
/// move `updated_ms`) or when the mask appears, changes or ages out (which moves the image time).
pub fn live_key(w: Option<&itaverso_proto::live::Entity>) -> Option<(u64, u64, Option<u64>)> {
    let w = w?;
    let image_ms = match &w.payload {
        Some(Payload::Weather(x)) => x.clouds.as_ref().map(|c| c.image_ms),
        _ => None,
    };
    Some((w.id, w.updated_ms, image_ms))
}

impl Sky {
    /// From the live weather entity, if there is one.
    pub fn from_live(w: Option<&itaverso_proto::live::Entity>) -> Self {
        let Some(Payload::Weather(x)) = w.and_then(|w| w.payload.as_ref()) else {
            return Self::default();
        };
        let finite = |v: Option<f32>| v.filter(|v| v.is_finite());
        Self {
            rain_mm_h: finite(x.precipitation_mm_h).unwrap_or(0.0).max(0.0),
            wind_ms: finite(x.wind_speed_ms).unwrap_or(0.0).max(0.0),
            wind_from_deg: finite(x.wind_from_deg).unwrap_or(0.0),
            mask: x.clouds.as_deref().and_then(Mask::from_wire),
        }
    }

    /// The fixed test sky of `?weather=rain,wind,fog,clouds` (`clear` or an empty list: none).
    pub fn from_override(list: &str) -> Self {
        let has = |k: &str| list.split(',').any(|t| t.trim().eq_ignore_ascii_case(k));
        let (clouds, fog) = (has("clouds"), has("fog"));
        let mut sky = Self {
            rain_mm_h: if has("rain") { 4.0 } else { 0.0 },
            // a sea breeze from the east-south-east
            wind_ms: if has("wind") { 7.0 } else { 0.0 },
            wind_from_deg: 120.0,
            mask: None,
        };
        if clouds || fog {
            let (cols, rows) = (TEST_COLS, TEST_ROWS);
            let (mut cover, mut low) = (Vec::new(), Vec::new());
            for row in 0..rows {
                for col in 0..cols {
                    let (x, y) = (f32::from(col), f32::from(row));
                    let c = if clouds {
                        // banks a few km across with gaps, about half the sky
                        let s = (x / 4.0).sin() * (y / 3.0 + x / 9.0).cos();
                        (0.5 + 0.7 * s).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let f = if fog {
                        0.8 + 0.2 * (x / 3.0 + y / 5.0).sin()
                    } else {
                        0.0
                    };
                    cover.push((c * 255.0) as u8);
                    low.push((f * 255.0) as u8);
                }
            }
            sky.mask = Some(Mask::from_bytes(0, TEST_BOX, cols, rows, &cover, &low));
        }
        sky
    }

    fn raining(&self) -> bool {
        self.rain_mm_h >= RAIN_MIN_MM_H
    }

    fn windy(&self) -> bool {
        self.wind_ms >= WIND_MIN_MS
    }

    /// The slight darkening of the map under rain, 0..0.1.
    pub fn rain_darkening(&self) -> f32 {
        if !self.raining() {
            return 0.0;
        }
        0.1 * smoothstep(RAIN_MIN_MM_H, 8.0, self.rain_mm_h)
    }

    /// Share of streak cells with a drop, 0..0.75 (light drizzle to a downpour).
    pub fn rain_density(&self) -> f32 {
        if !self.raining() {
            return 0.0;
        }
        let r = self.rain_mm_h;
        (0.08 + 0.67 * ((1.0 + r).ln() / (1.0 + 30.0_f32).ln())).min(0.75)
    }

    /// Unit screen direction (CSS px, y down) the wind blows towards; zero when calm.
    pub fn wind_dir_css(&self) -> Vec2 {
        if self.wind_ms < 0.05 {
            return Vec2::ZERO;
        }
        velocity_px(Vec2::ZERO, self.wind_from_deg + 180.0, 10.0).normalize_or_zero()
    }

    /// Cloud drift on the map, world px per second (Bevy axes, y up).
    pub fn cloud_velocity_world(&self) -> Vec2 {
        let v = velocity_px(
            Vec2::ZERO,
            self.wind_from_deg + 180.0,
            self.wind_ms * CLOUD_SPEED_K,
        );
        Vec2::new(v.x, -v.y)
    }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The affine map from Bevy world px to the mask's uv (u east, v south, 0..1 over `bbox`):
/// `(u coefficients, v coefficients)` as `x·a + y·b + c`. Fitted on three points around the
/// map; the grid's camera is orthographic, so the error is only the Earth's curvature (tens of
/// metres over the map, against 1.1 km mask cells).
pub fn mask_affine(bbox: [f64; 4]) -> (Vec3, Vec3) {
    let [west, south, east, north] = bbox;
    let (ox, oy) = MATRIZ_PYRAMID_PX;
    // Bevy world (x, y) → canvas px (x − ox, −y − oy) → lon / lat → uv
    let uv = |x: f64, y: f64| {
        let ll = grid::px_to_lonlat(x - ox, -y - oy, 0.0);
        (
            (ll.lon - west) / (east - west),
            (north - ll.lat) / (north - south),
        )
    };
    // the map's middle (the canvas is 94,976 × 19,712 px) and two points 20,000 px off it
    let (cx, cy) = (47_488.0, -9_856.0);
    let d = 20_000.0;
    let p0 = uv(cx, cy);
    let px = uv(cx + d, cy);
    let py = uv(cx, cy + d);
    let (ua, ub) = ((px.0 - p0.0) / d, (py.0 - p0.0) / d);
    let (va, vb) = ((px.1 - p0.1) / d, (py.1 - p0.1) / d);
    (
        Vec3::new(ua as f32, ub as f32, (p0.0 - ua * cx - ub * cy) as f32),
        Vec3::new(va as f32, vb as f32, (p0.1 - va * cx - vb * cy) as f32),
    )
}

/// The layers' entities and what they last showed.
#[derive(Resource)]
pub struct SkyLayer {
    ground: Entity,
    air: Entity,
    ground_mat: Handle<GroundMaterial>,
    air_mat: Handle<AirMaterial>,
    /// `?weather=` replaces the live weather (`sky` is built once, at setup).
    fixed: bool,
    /// The weather drawn now.
    pub sky: Sky,
    /// The [`live_key`] `sky` was built from.
    built: Option<(u64, u64, Option<u64>)>,
    /// `sky` changed since the mask and cached wind vectors were last computed.
    dirty: bool,
    /// Mask dimensions + 64-bit FNV-1a hash last uploaded (to skip identical re-sends without duplicating bytes).
    uploaded: Option<(u16, u16, u64)>,
    /// Cached wind-derived vectors, recomputed only when `dirty` is true.
    cloud_vel: Vec2,
    wind_dir_css: Vec2,
    fall_dir: Vec2,
    /// Image time last told to the shell (`None`: never told).
    told_image_ms: Option<u64>,
    advect: Vec2,
    /// The image time the ground layer showed last frame (`None` while hidden): a layer
    /// appearing starts at its advection target instead of easing from zero.
    shown_ms: Option<u64>,
    /// Under reduced motion: the advection held for this image time.
    frozen: Option<(u64, Vec2)>,
    drift: Vec2,
    /// The air shader's offsets (see [`AirParams::offset`]).
    speck_off: Vec2,
    rain_off: Vec2,
    last_center: Option<Vec2>,
    last_bbox: Option<([f64; 4], Vec3, Vec3)>,
    pub ground_on: bool,
    pub air_on: bool,
}

impl SkyLayer {
    pub fn rain_mm_h(&self) -> f32 {
        self.sky.rain_mm_h
    }
    pub fn wind_ms(&self) -> f32 {
        self.sky.wind_ms
    }
    pub fn stats_json(&self) -> String {
        let s = &self.sky;
        let d = s.wind_dir_css();
        format!(
            "{{\"rain\":{:.2},\"wind\":{:.1},\"from\":{:.0},\"dir\":[{:.3},{:.3}],\"mask\":{},\"image_ms\":{},\
             \"ground\":{},\"air\":{},\"fixed\":{},\"reduced\":{}}}",
            s.rain_mm_h,
            s.wind_ms,
            s.wind_from_deg,
            d.x,
            d.y,
            s.mask.as_ref().is_some_and(|m| m.any),
            s.mask.as_ref().map_or(0, |m| m.image_ms),
            self.ground_on,
            self.air_on,
            self.fixed,
            platform::reduced_motion(),
        )
    }
}

fn mask_image(cols: u16, rows: u16, texels: Vec<u8>) -> Image {
    let mut img = Image::new(
        Extent3d {
            width: u32::from(cols),
            height: u32::from(rows),
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        texels,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::linear();
    img
}

/// A unit quad (−0.5..0.5) with uv (0, 0) at the top left, for the screen-sized air layer.
fn unit_quad() -> Mesh {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_POSITION,
        vec![
            [-0.5, 0.5, 0.0],
            [0.5, 0.5, 0.0],
            [0.5, -0.5, 0.0],
            [-0.5, -0.5, 0.0],
        ],
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
    );
    mesh.insert_indices(Indices::U16(vec![0, 1, 2, 0, 2, 3]));
    mesh
}

pub fn setup(
    mut commands: Commands,
    set: Res<TileSet>,
    params: Res<Params>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut ground_mats: ResMut<Assets<GroundMaterial>>,
    mut air_mats: ResMut<Assets<AirMaterial>>,
) {
    let ground_mat = ground_mats.add(GroundMaterial {
        params: GroundParams::default(),
        mask: images.add(mask_image(1, 1, vec![0, 0, 0, 255])),
    });
    let air_mat = air_mats.add(AirMaterial {
        params: AirParams::default(),
    });
    let ground = commands
        .spawn((
            Mesh2d(meshes.add(quads_mesh(&cell_runs(&set, |x, y| set.cell_drawn(x, y))))),
            MeshMaterial2d(ground_mat.clone()),
            Transform::from_xyz(0.0, 0.0, GROUND_Z),
            Visibility::Hidden,
        ))
        .id();
    let air = commands
        .spawn((
            Mesh2d(meshes.add(unit_quad())),
            MeshMaterial2d(air_mat.clone()),
            Transform::from_xyz(0.0, 0.0, AIR_Z),
            Visibility::Hidden,
        ))
        .id();
    let initial_sky = params
        .weather
        .as_deref()
        .map(Sky::from_override)
        .unwrap_or_default();
    let cloud_vel = initial_sky.cloud_velocity_world();
    let wind_dir_css = initial_sky.wind_dir_css();
    let fall_dir_v = fall_dir(&initial_sky);
    commands.insert_resource(SkyLayer {
        ground,
        air,
        ground_mat,
        air_mat,
        fixed: params.weather.is_some(),
        sky: initial_sky,
        built: None,
        dirty: true,
        uploaded: None,
        cloud_vel,
        wind_dir_css,
        fall_dir: fall_dir_v,
        told_image_ms: None,
        advect: Vec2::ZERO,
        shown_ms: None,
        frozen: None,
        drift: Vec2::ZERO,
        speck_off: Vec2::ZERO,
        rain_off: Vec2::ZERO,
        last_center: None,
        last_bbox: None,
        ground_on: false,
        air_on: false,
    });
}

fn wrap(v: Vec2, period: f32) -> Vec2 {
    Vec2::new(v.x.rem_euclid(period), v.y.rem_euclid(period))
}

/// The air shader's offsets after the map panned by `pan` and the specks drifted by `drift`
/// (CSS px): the specks' in screen axes, the rain's across (`fall.perp()`) and along `fall`,
/// as the shader measures its streak columns and cells. Both wrapped at [`AIR_PERIOD_CSS`].
fn air_offsets(speck: Vec2, rain: Vec2, pan: Vec2, drift: Vec2, fall: Vec2) -> (Vec2, Vec2) {
    (
        wrap(speck + pan - drift, AIR_PERIOD_CSS),
        wrap(
            rain + Vec2::new(pan.dot(fall.perp()), pan.dot(fall)),
            AIR_PERIOD_CSS,
        ),
    )
}

fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// The rain's fall direction on screen (CSS px, y down): straight down, pushed by the wind.
fn fall_dir_from(wind_dir: Vec2, wind_ms: f32) -> Vec2 {
    (Vec2::Y + wind_dir * (wind_ms / 9.0).min(0.7)).normalize_or(Vec2::Y)
}

fn fall_dir(sky: &Sky) -> Vec2 {
    fall_dir_from(sky.wind_dir_css(), sky.wind_ms)
}

/// Follows the weather, moves the patterns and shows or hides the two layers.
/// The air quad covers a little more than the viewport, so its edges never show while panning.
const AIR_OVERSCAN: f32 = 1.02;

#[allow(clippy::too_many_arguments)]
pub fn update(
    time: Res<Time<Real>>,
    cam: Res<CamState>,
    store: Res<LiveStore>,
    light: Res<Daylight>,
    mut layer: ResMut<SkyLayer>,
    mut images: ResMut<Assets<Image>>,
    mut ground_mats: ResMut<Assets<GroundMaterial>>,
    mut air_mats: ResMut<Assets<AirMaterial>>,
    mut q: Query<(&mut Transform, &mut Visibility)>,
) {
    let layer = &mut *layer;
    if !layer.fixed {
        let key = live_key(store.weather.as_ref());
        if key != layer.built {
            layer.built = key;
            layer.sky = Sky::from_live(store.weather.as_ref());
            layer.dirty = true;
        }
    }
    let sky = &layer.sky;
    // the About sheet's time only while a mask is actually drawn
    let image_ms = sky
        .mask
        .as_ref()
        .filter(|m| m.any)
        .map_or(0, |m| m.image_ms);
    if layer.told_image_ms != Some(image_ms) {
        layer.told_image_ms = Some(image_ms);
        platform::send_sky(image_ms as f64);
    }
    let reduced = platform::reduced_motion();
    let dt = time.delta_secs().min(0.25);
    let mask = sky.mask.as_ref().filter(|m| m.any);
    let darken = sky.rain_darkening();
    let ground_on = mask.is_some() || darken > 0.0;
    let rain = if reduced { 0.0 } else { sky.rain_density() };
    let specks = if reduced || !sky.windy() {
        0.0
    } else {
        0.5 * smoothstep(WIND_MIN_MS, 10.0, sky.wind_ms)
    };
    let air_on = rain > 0.0 || specks > 0.0;

    // the mask texture & wind vectors, recomputed only when the sky changed
    if layer.dirty {
        layer.cloud_vel = layer.sky.cloud_velocity_world();
        layer.wind_dir_css = layer.sky.wind_dir_css();
        layer.fall_dir = fall_dir_from(layer.wind_dir_css, layer.sky.wind_ms);
        if let Some(m) = layer.sky.mask.as_ref().filter(|m| m.any) {
            let sig = (m.cols, m.rows, hash_bytes(&m.texels));
            if layer.uploaded != Some(sig) {
                let handle = images.add(mask_image(m.cols, m.rows, m.texels.clone()));
                if let Some(mut mat) = ground_mats.get_mut(&layer.ground_mat) {
                    mat.mask = handle;
                }
                layer.uploaded = Some(sig);
            }
        }
        layer.dirty = false;
    }

    let sky = &layer.sky;
    let mask = sky.mask.as_ref().filter(|m| m.any);
    let cloud_vel = layer.cloud_vel;
    if ground_on {
        // advect the mask from its image time to now, eased so a new image or wind never jumps
        let age_s = if image_ms == 0 {
            0.0
        } else {
            ((store.server_now_ms() - image_ms as f64) / 1000.0).clamp(0.0, f64::from(ADVECT_MAX_S))
                as f32
        };
        let target = (cloud_vel * age_s).clamp_length_max(ADVECT_MAX_PX);
        if reduced {
            // static: frozen where it was when this image arrived; only a new image moves it
            if layer.frozen.is_none_or(|(ms, _)| ms != image_ms) {
                // a new image is placed at its target; toggling mid-session freezes where it is
                let at = if layer.frozen.is_some() || layer.shown_ms == Some(image_ms) {
                    layer.advect
                } else {
                    target
                };
                layer.frozen = Some((image_ms, at));
            }
            layer.advect = layer.frozen.map_or(target, |(_, a)| a);
        } else {
            layer.frozen = None;
            if layer.shown_ms.is_none() {
                // first shown (load, or the layer turning back on): start where the clouds are,
                // not at zero, so the field does not sweep kilometres in the first seconds
                layer.advect = target;
            }
            layer.advect += (target - layer.advect) * (dt / ADVECT_EASE_S).min(1.0);
            layer.drift = wrap(layer.drift + cloud_vel * dt, NOISE_PERIOD_PX);
        }
        let (u, v) = match mask {
            Some(m) => {
                if let Some((bbox, u, v)) = layer.last_bbox
                    && bbox == m.bbox
                {
                    (u, v)
                } else {
                    let (u, v) = mask_affine(m.bbox);
                    layer.last_bbox = Some((m.bbox, u, v));
                    (u, v)
                }
            }
            None => (Vec3::ZERO, Vec3::ZERO),
        };
        let p = GroundParams {
            to_u: u.extend(0.0),
            to_v: v.extend(0.0),
            mask: Vec4::new(
                layer.advect.x,
                layer.advect.y,
                if mask.is_some() { 1.0 } else { 0.0 },
                darken,
            ),
            drift: Vec4::new(layer.drift.x, layer.drift.y, cam.dpr, 0.0),
            tint: Vec3::from(light.tint).extend(light.sun_factor),
        };
        // touching the asset re-uploads its uniform: only call get_mut when something changed
        if ground_mats
            .get(&layer.ground_mat)
            .is_some_and(|mat| mat.params != p)
            && let Some(mut mat) = ground_mats.get_mut(&layer.ground_mat)
        {
            mat.params = p;
        }
    }

    // the map's pan, in CSS px, so the air's patterns move with the map
    let mut pan = Vec2::ZERO;
    if let Some(c) = layer.last_center {
        let d = (cam.center - c) / cam.scale.max(1e-3);
        if d.is_finite() && d.length() < 4000.0 {
            pan = Vec2::new(d.x, -d.y);
        }
    }
    layer.last_center = Some(cam.center);
    let dir = layer.wind_dir_css;
    // rain falls straight down the screen (verticals point up it), pushed by the wind
    let fall = layer.fall_dir;
    let drift = if air_on {
        dir * (6.0 + 4.0 * sky.wind_ms.min(15.0)) * dt
    } else {
        Vec2::ZERO
    };
    (layer.speck_off, layer.rain_off) =
        air_offsets(layer.speck_off, layer.rain_off, pan, drift, fall);
    if air_on {
        let clock = (time.elapsed_secs_f64() % CLOCK_PERIOD_S) as f32;
        let [r, g, b] = light.tint;
        let p = AirParams {
            // the quad's real CSS size (overscanned), so the pattern pans 1:1 with the map
            view: Vec4::new(
                cam.viewport.x * AIR_OVERSCAN,
                cam.viewport.y * AIR_OVERSCAN,
                cam.dpr,
                clock,
            ),
            offset: Vec4::new(
                layer.speck_off.x,
                layer.speck_off.y,
                layer.rain_off.x,
                layer.rain_off.y,
            ),
            rain: Vec4::new(rain, 0.3 + 0.15 * (rain / 0.75), fall.x, fall.y),
            wind: Vec4::new(
                specks,
                smoothstep(WIND_MIN_MS, 12.0, sky.wind_ms),
                dir.x,
                dir.y,
            ),
            tint: Vec4::new(r, g, b, 1.0),
        };
        if air_mats
            .get(&layer.air_mat)
            .is_some_and(|mat| mat.params != p)
            && let Some(mut mat) = air_mats.get_mut(&layer.air_mat)
        {
            mat.params = p;
        }
        let target_pos = Vec3::new(cam.render_center().x, cam.render_center().y, AIR_Z);
        let target_scale = (cam.viewport * cam.scale * AIR_OVERSCAN).extend(1.0);
        if q.get(layer.air)
            .is_ok_and(|(tf, _)| tf.translation != target_pos || tf.scale != target_scale)
            && let Ok((mut tf, _)) = q.get_mut(layer.air)
        {
            tf.translation = target_pos;
            // a little larger than the screen, so a pixel-snapped edge never shows
            tf.scale = target_scale;
        }
    }

    for (e, on) in [(layer.ground, ground_on), (layer.air, air_on)] {
        let v = if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if let Ok((_, mut vis)) = q.get_mut(e)
            && *vis != v
        {
            *vis = v;
        }
    }
    layer.ground_on = ground_on;
    layer.shown_ms = ground_on.then_some(image_ms);
    layer.air_on = air_on;
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::DVec2;
    use itaverso_proto::live::{Entity as LEntity, LonLatBox, Weather};
    use itaverso_shared::grid::LonLat;

    fn weather(rain: f32, wind: f32, from: f32, clouds: Option<CloudMask>) -> LEntity {
        LEntity {
            id: itaverso_proto::entity_id(itaverso_proto::Kind::Weather, 1),
            pos: None,
            heading_deg: None,
            speed_ms: None,
            altitude_m: None,
            updated_ms: 0,
            payload: Some(Payload::Weather(Box::new(Weather {
                precipitation_mm_h: Some(rain),
                wind_speed_ms: Some(wind),
                wind_from_deg: Some(from),
                clouds: clouds.map(Box::new),
                ..Default::default()
            }))),
        }
    }

    fn mask(cover: u8, low: u8) -> CloudMask {
        CloudMask {
            image_ms: 1_700_000_000_000,
            bbox: Some(LonLatBox {
                west: TEST_BOX[0],
                south: TEST_BOX[1],
                east: TEST_BOX[2],
                north: TEST_BOX[3],
            }),
            cols: 4,
            rows: 3,
            cover: Some(vec![cover; 12]),
            low: Some(vec![low; 12]),
        }
    }

    #[test]
    fn no_weather_draws_nothing() {
        let s = Sky::from_live(None);
        assert_eq!(s, Sky::default());
        assert_eq!(s.rain_darkening(), 0.0);
        assert_eq!(s.rain_density(), 0.0);
        assert!(!s.windy() && s.mask.is_none());
        // a clear, calm, dry entity draws nothing either
        let s = Sky::from_live(Some(&weather(0.0, 0.5, 90.0, Some(mask(0, 0)))));
        assert_eq!(s.rain_darkening(), 0.0);
        assert!(!s.windy());
        assert!(!s.mask.unwrap().any);
    }

    #[test]
    fn rain_starts_at_a_tenth_of_a_mm() {
        let dry = Sky::from_live(Some(&weather(0.09, 0.0, 0.0, None)));
        assert_eq!(dry.rain_density(), 0.0);
        let drizzle = Sky::from_live(Some(&weather(0.1, 0.0, 0.0, None)));
        let heavy = Sky::from_live(Some(&weather(20.0, 0.0, 0.0, None)));
        assert!(drizzle.rain_density() > 0.0);
        assert!(heavy.rain_density() > drizzle.rain_density());
        assert!(heavy.rain_density() <= 0.75);
        // the darkening stays slight
        assert!(heavy.rain_darkening() <= 0.1 && heavy.rain_darkening() > 0.09);
    }

    #[test]
    fn bad_masks_are_ignored() {
        let mut m = mask(200, 0);
        m.cover = Some(vec![1; 5]);
        assert!(
            Sky::from_live(Some(&weather(0.0, 0.0, 0.0, Some(m))))
                .mask
                .is_none()
        );
        let mut m = mask(200, 0);
        m.bbox = None;
        assert!(
            Sky::from_live(Some(&weather(0.0, 0.0, 0.0, Some(m))))
                .mask
                .is_none()
        );
        let s = Sky::from_live(Some(&weather(0.0, 0.0, 0.0, Some(mask(10, 120)))));
        let m = s.mask.unwrap();
        // fog counts as cover for the shadow
        assert_eq!(&m.texels[..4], &[120, 120, 0, 255]);
    }

    #[test]
    fn wind_from_the_south_points_to_the_map_north() {
        let s = Sky {
            wind_ms: 5.0,
            wind_from_deg: 180.0,
            ..Default::default()
        };
        let d = s.wind_dir_css();
        // clockwise from screen-up, CSS y down
        let ang = f64::from(d.x).atan2(f64::from(-d.y)).to_degrees();
        assert!(
            (ang - grid::north_on_screen_deg()).abs() < 1.0,
            "{ang} vs {}",
            grid::north_on_screen_deg()
        );
        // the clouds drift the same way (world y up)
        let v = s.cloud_velocity_world();
        assert!(v.x > 0.0 && v.y > 0.0, "{v:?}");
        // 4 px per metre, foreshortened by at most the 45° view
        let full = 5.0 * CLOUD_SPEED_K * 4.0;
        assert!(v.length() > 0.7 * full && v.length() < 1.01 * full, "{v:?}");
    }

    #[test]
    fn mask_lines_up_with_the_map() {
        let (u, v) = mask_affine(TEST_BOX);
        let [west, south, east, north] = TEST_BOX;
        let (ox, oy) = MATRIZ_PYRAMID_PX;
        // the Matriz and the far ends of the map land where the projection puts them
        for (cx, cy) in [(0.0, 0.0), (-57_000.0, 4_000.0), (37_000.0, -15_000.0)] {
            let ll = grid::px_to_lonlat(cx, cy, 0.0);
            let (x, y) = ((cx + ox) as f32, (-(cy + oy)) as f32);
            let mu = u.x * x + u.y * y + u.z;
            let mv = v.x * x + v.y * y + v.z;
            let eu = ((ll.lon - west) / (east - west)) as f32;
            let ev = ((north - ll.lat) / (north - south)) as f32;
            // a tenth of a 50 × 40 mask cell
            assert!(
                (mu - eu).abs() < 0.002 && (mv - ev).abs() < 0.0025,
                "{cx},{cy}: {mu},{mv} vs {eu},{ev}"
            );
            assert!((0.0..1.0).contains(&mu) && (0.0..1.0).contains(&mv));
        }
        // the Matriz is the town
        let m = grid::lonlat_to_px(LonLat::new(-46.78859, -24.18321, 0.0));
        assert!(m.0.abs() < 1.0 && m.1.abs() < 1.0);
    }

    /// The air shader's streak cell at `css` for one layer, as `(column, cell)` reduced by the
    /// hash's period, and where in the cell (the shader's sums, in f64).
    fn streak_cell(
        css: Vec2,
        off: Vec2,
        d: Vec2,
        t: f64,
        (cw, cl, base): (f32, f32, f32),
    ) -> (i64, i64, f64, f64) {
        let (cw, cl) = (f64::from(cw), f64::from(cl));
        let n = (
            f64::from(AIR_PERIOD_CSS) / cw,
            f64::from(AIR_PERIOD_CSS) / cl,
        );
        let across = f64::from(css.dot(d.perp())) + f64::from(off.x);
        let col = (across / cw).floor();
        // any column speed the shader can pick
        let step = f64::from(RAIN_SPEED_STEP);
        let v = (f64::from(base) * 0.97 / step).round() * step;
        let along = f64::from(css.dot(d)) + f64::from(off.y) - t * v;
        let cell = (along / cl).floor();
        (
            (col as i64).rem_euclid(n.0 as i64),
            (cell as i64).rem_euclid(n.1 as i64),
            across - col * cw,
            along - cell * cl,
        )
    }

    #[test]
    fn every_pattern_repeats_at_its_wrap() {
        let period = f64::from(AIR_PERIOD_CSS);
        // the speed step is one period per clock wrap
        let step = period / CLOCK_PERIOD_S;
        assert_eq!(RAIN_SPEED_STEP, step as f32);
        for (cw, cl, base) in RAIN_CELLS {
            assert_eq!(period % f64::from(cw), 0.0);
            assert_eq!(period % f64::from(cl), 0.0);
            // every rounded column speed moves whole periods in the clock's 600 s
            for h in 0..=100 {
                let v = f64::from(base) * (0.85 + 0.3 * f64::from(h) / 100.0);
                let q = (v / step).round() * step;
                assert!((q - v).abs() <= 6.4 + 1e-9);
                let laps = q * CLOCK_PERIOD_S / period;
                assert!(
                    (laps - laps.round()).abs() < 1e-9,
                    "{q} px/s: {laps} periods"
                );
            }
        }
        assert_eq!(period % f64::from(SPECK_CELL_CSS), 0.0);
        for c in SPECK_CYCLES_S {
            assert_eq!(CLOCK_PERIOD_S % c, 0.0);
        }
        // the shadow octaves (x1, x4) and the fog's repeat in whole lattice cells at the drift wrap
        let cells = NOISE_PERIOD_PX / 1200.0;
        assert_eq!(cells, 256.0);
        for k in [1.0, 4.0, FOG_NOISE_SCALE] {
            assert_eq!((cells * k).fract(), 0.0, "scale {k}");
        }
        assert_eq!(cells * FOG_NOISE_SCALE, 180.0);
    }

    #[test]
    fn rain_and_specks_do_not_reshuffle_at_a_wrap() {
        // a slanted fall, so a pan along a screen axis is a fraction of a cell across it
        let s = Sky {
            rain_mm_h: 4.0,
            wind_ms: 7.0,
            wind_from_deg: 120.0,
            mask: None,
        };
        let fall = fall_dir(&s);
        assert!(fall.x.abs() > 0.2, "{fall:?}");
        // pan in steps across the wrap, keeping the unwrapped offsets beside the wrapped ones
        let (mut speck, mut rain) = (Vec2::ZERO, Vec2::ZERO);
        let (mut speck_raw, mut rain_raw) = (DVec2::ZERO, DVec2::ZERO);
        let (pan, drift) = (Vec2::new(37.25, -11.5), Vec2::new(-3.0, 4.5));
        let mut wrapped = 0;
        for _ in 0..400 {
            let before = (speck, rain);
            (speck, rain) = air_offsets(speck, rain, pan, drift, fall);
            speck_raw += (pan - drift).as_dvec2();
            rain_raw += DVec2::new(f64::from(pan.dot(fall.perp())), f64::from(pan.dot(fall)));
            if (speck - before.0).abs().max_element() > 1000.0
                || (rain - before.1).abs().max_element() > 1000.0
            {
                wrapped += 1;
            }
            // the wrapped offsets differ from the true ones by whole periods
            for (w, r) in [(speck, speck_raw), (rain, rain_raw)] {
                let k = (r - w.as_dvec2()) / f64::from(AIR_PERIOD_CSS);
                assert!((k - k.round()).abs().max_element() < 1e-3, "{w} vs {r}");
            }
        }
        assert!(wrapped >= 2, "the walk crossed no wrap");

        // so the streak cells are the same with the wrapped and the true offsets, and across the
        // clock's wrap
        let rain_true = rain_raw.as_vec2();
        for css in [
            Vec2::new(3.0, 5.0),
            Vec2::new(201.5, 640.25),
            Vec2::new(388.0, 13.0),
        ] {
            for layer in RAIN_CELLS {
                for t in [0.0, 123.4, 599.9] {
                    let a = streak_cell(css, rain, fall, t, layer);
                    let b = streak_cell(css, rain_true, fall, t, layer);
                    let c = streak_cell(css, rain, fall, t + CLOCK_PERIOD_S, layer);
                    for (x, y) in [(a, b), (a, c)] {
                        assert_eq!((x.0, x.1), (y.0, y.1), "{css} t {t}");
                        assert!((x.2 - y.2).abs() < 0.05 && (x.3 - y.3).abs() < 0.05);
                    }
                }
            }
        }
    }

    #[test]
    fn the_live_sky_is_rebuilt_only_on_change() {
        let a = weather(1.0, 5.0, 90.0, Some(mask(100, 0)));
        let k = live_key(Some(&a));
        assert!(k.is_some() && live_key(None).is_none());
        assert_eq!(live_key(Some(&a.clone())), k);
        // a new report
        let mut b = a.clone();
        b.updated_ms += 60_000;
        assert_ne!(live_key(Some(&b)), k);
        // a new mask image, or the mask ageing out, with the same report time
        let mut c = a.clone();
        let Some(Payload::Weather(w)) = c.payload.as_mut() else {
            unreachable!()
        };
        w.clouds.as_mut().unwrap().image_ms += 600_000;
        assert_ne!(live_key(Some(&c)), k);
        let mut d = a.clone();
        let Some(Payload::Weather(w)) = d.payload.as_mut() else {
            unreachable!()
        };
        w.clouds = None;
        assert_ne!(live_key(Some(&d)), k);
    }

    #[test]
    fn the_test_sky_follows_the_list() {
        assert_eq!(Sky::from_override("clear"), Sky::from_override(""));
        let s = Sky::from_override("clear");
        assert!(s.rain_density() == 0.0 && !s.windy() && s.mask.is_none());
        let s = Sky::from_override("rain,WIND");
        assert!(s.rain_density() > 0.0 && s.windy() && s.mask.is_none());
        let s = Sky::from_override("fog");
        let m = s.mask.unwrap();
        assert!(m.any && m.texels.chunks(4).all(|t| t[1] > 140));
        let s = Sky::from_override("clouds");
        let m = s.mask.unwrap();
        let clear = m.texels.chunks(4).filter(|t| t[0] < 20).count();
        let full = m.texels.chunks(4).filter(|t| t[0] > 235).count();
        assert!(clear > 100 && full > 100, "{clear} clear, {full} full");
    }

    /// The constants above are copies of shader literals: fail if a shader changes without them.
    #[test]
    fn shader_literals_match_the_wrap_constants() {
        let air = include_str!("../web/assets/shaders/sky-air.wesl");
        let ground = include_str!("../web/assets/shaders/sky-ground.wesl");
        assert!(
            air.contains(&format!("const PERIOD: f32 = {AIR_PERIOD_CSS:?};")),
            "PERIOD"
        );
        assert!(
            air.contains(&format!("const SPEED_STEP: f32 = {RAIN_SPEED_STEP:?};")),
            "SPEED_STEP"
        );
        for (cw, cl, base) in RAIN_CELLS {
            let call = format!(", d, {cw:?}, {cl:?}, ");
            assert!(air.contains(&call), "rain layer {call}");
            assert!(air.contains(&format!(", {base:?}, ")), "rain speed {base}");
        }
        assert!(
            air.contains(&format!("floor(q / {SPECK_CELL_CSS:?})")),
            "speck cell"
        );
        assert!(
            air.contains(&format!("PERIOD / {SPECK_CELL_CSS:?}")),
            "speck period"
        );
        // the sway (0.5 Hz) and the fade (0.1 Hz) cycles
        let [sway, fade] = SPECK_CYCLES_S;
        assert!(
            air.contains(&format!("({:?} * t + h.z)", 1.0 / sway)),
            "sway"
        );
        assert!(
            air.contains(&format!("fract({:?} * t + h.w)", 1.0 / fade)),
            "fade"
        );
        assert!(
            ground.contains(&format!("const FOG_SCALE: f32 = {:?};", FOG_NOISE_SCALE)),
            "FOG_SCALE"
        );
    }
}
