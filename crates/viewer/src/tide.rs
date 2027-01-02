//! Tide and waves (#61): the water's edge on the beaches moves with the real sea level, and a
//! band of foam runs up and back with the waves, from the live `Weather` entity's `sea_level_m`
//! and `wave_height_m` (#53, Open-Meteo's modelled sea level and wave height).
//!
//! **The shoreline** is OpenStreetMap's (`data/shore.bin`, written by
//! `pipeline/build_shore.mjs`): the mainland coastline the pipeline's water composite already
//! uses (`osm-water-v4`), cut to the stretches that are beach (OSM `natural=beach` behind it),
//! resampled every 25 m. Each point carries its landward normal in pyramid px per metre of
//! ground, how far landward the water may climb there ([`ShorePoint::clamp_m`]: a share of the
//! sand in front of the first road, building or pier, so it never reaches the promenade) and a
//! fade at the beach's ends. The clamp is smoothed along the beach (eroded, then blurred, so it
//! never rises above the raw value), so the edge never steps between neighbouring points.
//!
//! **The layer** is one mesh, a strip along every beach from [`SEA_REACH_M`] seaward of the line
//! to just past its clamp landward, and one material (`assets/shaders/tide.wesl`). Its uv is
//! (metres of ground landward of the OSM line, clamp at this point); the end fade rides in the
//! normal's x (the 2D vertex shader passes the normal through unnormalised). The shader moves the
//! edge `sea_level_m × BEACH_SLOPE` metres landward (seaward when the level is negative), at most
//! the clamp, and draws: shallow water over the sand the tide covers (opaque enough to read as one
//! band over drawn sand and drawn sea alike), wet sand over
//! the drawn water a low tide uncovers and in a band behind the edge, and foam at the edge. It
//! sits between the tiles and the day / night layer, so the light tints it like the rest of the
//! map ([`crate::light`]); cloud shadows and fog (z −75) fall on it too.
//!
//! **Motion.** A new sea level does not jump: the drawn level eases to it over [`RAMP_S`] (the
//! server reports every 15 min). The foam's run-up (width and reach from the wave height, period
//! [`swash_period_s`]) is a phase advanced here and wrapped at 2π. Under
//! `prefers-reduced-motion` the foam stands still and a new level is drawn at once.
//!
//! **Rising or falling** comes from the trend between two different reports ([`Trend`]); the
//! About sheet shows it with the note that this is a model, not for navigation
//! ([`crate::platform::send_tide`]).
//!
//! `?tide=-0.6` (sea level, m) or `?tide=-0.6,1.4` (and wave height, m) replaces the live values
//! with fixed ones, with or without a live server ([`parse_override`]). Without either the layer
//! is hidden and the map looks as before.

use std::sync::OnceLock;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, Mesh2d, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, BlendComponent, BlendFactor, BlendOperation, BlendState, RenderPipelineDescriptor,
    ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{
    AlphaMode2d, Material2d, Material2dKey, Material2dPipeline, MeshMaterial2d,
};
use itaverso_proto::live::Payload;

use crate::camera::CamState;
use crate::light::Daylight;
use crate::live::LiveStore;
use crate::occlusion::OcclusionState;
use crate::platform::{self, Params};

/// Above the tiles (−100 and below), under the weather's ground layer (−75) and the day / night
/// layer (−70), so both fall on it like on the rest of the map.
const TIDE_Z: f32 = -80.0;

/// Metres of beach (ground, across the shore) the edge moves per metre of sea level: a 1:40
/// slope, typical of the fine-sand, dissipative beaches of the Itanhaém coast, and checked by
/// eye on the drawing (#61): at ±0.8 m the edge moves 32 m,
/// about 90 CSS px at one pyramid px per CSS px, which reads clearly at street zoom and stays
/// inside the clamp on most beaches. The clamp (from `pipeline/build_shore.mjs`) decides where it
/// stops on the narrow ones.
pub const BEACH_SLOPE: f32 = 40.0;
/// The drawn sea level is held within ±this, m (Itanhaém's tides stay well inside ±1 m).
pub const LEVEL_MAX_M: f32 = 1.2;
/// The strip reaches this far seaward of the OSM line, m: the lowest edge plus the foam and a
/// fade into the drawn water.
pub const SEA_REACH_M: f32 = LEVEL_MAX_M * BEACH_SLOPE + 18.0;
/// ... and this far landward of a point's clamp, m: the wet band behind the highest edge.
pub const LAND_PAST_CLAMP_M: f32 = WET_M + 3.0;
/// Width of the wet sand behind the edge, m (`WET` in tide.wesl).
pub const WET_M: f32 = 7.0;
/// Seconds over which a new sea level is eased in.
pub const RAMP_S: f64 = 300.0;
/// Wave height assumed for `?tide=<level>` without one, m.
const DEFAULT_WAVE_M: f32 = 1.0;
/// The layer fades out as the map zooms out: full up to this scale (world px per CSS px; a
/// metre is then 0.4 CSS px) ...
const FADE_FROM_SCALE: f32 = 10.0;
/// ... and gone from this one (the foam would be under a pixel wide).
const FADE_TO_SCALE: f32 = 20.0;

/// The shoreline asset (see `pipeline/build_shore.mjs` for the format).
const SHORE_BIN: &[u8] = include_bytes!("../data/shore.bin");

/// Parses the embedded shoreline asset once and shares it across layers (`tide`, `beach_life`).
pub fn shared_shore() -> &'static [Vec<ShorePoint>] {
    static SHORE_LINES: OnceLock<Vec<Vec<ShorePoint>>> = OnceLock::new();
    SHORE_LINES.get_or_init(|| parse_shore(SHORE_BIN).unwrap_or_default())
}

/// One resampled point of a beach's OSM shoreline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShorePoint {
    /// Pyramid px at z 8 (x right, y down).
    pub pos: Vec2,
    /// Pyramid px per metre of ground towards the land.
    pub normal: Vec2,
    /// The furthest the edge may move landward here, m.
    pub clamp_m: f32,
    /// 0 at a beach's ends, 1 inside.
    pub end: f32,
}

/// Parses `data/shore.bin`: a text header ending in `\n\0`, then the lines. `None` if malformed.
pub fn parse_shore(bytes: &[u8]) -> Option<Vec<Vec<ShorePoint>>> {
    let head = bytes.windows(2).position(|w| w == b"\n\0")?;
    if !bytes.starts_with(b"itaverso-shore 1\n") {
        return None;
    }
    let mut rest = &bytes[head + 2..];
    let u32_at = |r: &mut &[u8]| -> Option<u32> {
        let (a, b) = r.split_first_chunk::<4>()?;
        *r = b;
        Some(u32::from_le_bytes(*a))
    };
    let n = u32_at(&mut rest)? as usize;
    let mut lines = Vec::with_capacity(n.min(1024));
    for _ in 0..n {
        let m = u32_at(&mut rest)? as usize;
        if rest.len() < m * 24 {
            return None;
        }
        let mut pts = Vec::with_capacity(m);
        for c in rest[..m * 24].as_chunks::<24>().0 {
            let f = |k: usize| f32::from_le_bytes([c[k], c[k + 1], c[k + 2], c[k + 3]]);
            let p = ShorePoint {
                pos: Vec2::new(f(0), f(4)),
                normal: Vec2::new(f(8), f(12)),
                clamp_m: f(16),
                end: f(20),
            };
            if !(p.pos.is_finite() && p.normal.is_finite() && p.clamp_m.is_finite()) {
                return None;
            }
            pts.push(p);
        }
        rest = &rest[m * 24..];
        lines.push(pts);
    }
    rest.is_empty().then_some(lines)
}

/// The strip mesh: two vertices per shore point (seaward and landward ends), Bevy world
/// coordinates (y up). uv = (metres landward of the OSM line, clamp m); normal.x = end fade.
pub fn strip_mesh(lines: &[Vec<ShorePoint>]) -> Mesh {
    let n: usize = lines.iter().map(Vec::len).sum();
    let mut pos = Vec::with_capacity(n * 2);
    let mut uv = Vec::with_capacity(n * 2);
    let mut nrm = Vec::with_capacity(n * 2);
    let mut idx = Vec::with_capacity(n * 6);
    for line in lines {
        for (k, p) in line.iter().enumerate() {
            let i = pos.len() as u32;
            let land = p.clamp_m.max(0.0) + LAND_PAST_CLAMP_M;
            for d in [-SEA_REACH_M, land] {
                let w = p.pos + p.normal * d;
                pos.push([w.x, -w.y, 0.0]);
                uv.push([d, p.clamp_m.max(0.0)]);
                nrm.push([p.end.clamp(0.0, 1.0), 0.0, 1.0]);
            }
            if k > 0 {
                idx.extend([i - 2, i - 1, i + 1, i - 2, i + 1, i]);
            }
        }
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nrm);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_indices(Indices::U32(idx));
    mesh
}

#[derive(ShaderType, Debug, Clone, Copy, Default, PartialEq)]
pub struct TideParams {
    /// x: edge, m landward of the OSM line (before the clamp); y: foam run-up, m; z: foam width,
    /// m; w: run-up phase, radians (wrapped).
    pub edge: Vec4,
    /// x: layer opacity (zoom fade); y: device pixel ratio.
    pub look: Vec4,
    /// rgb: linear daylight tint; w: depth occlusion active flag (0 or 1).
    pub tint: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct TideMaterial {
    #[uniform(0)]
    pub params: TideParams,
    #[texture(1)]
    pub depth: Handle<Image>,
}

impl Material2d for TideMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/tide.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
    // premultiplied output: water, sand and foam are composited in the shader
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

/// `?tide=-0.6` or `?tide=-0.6,1.4`: (sea level m, wave height m). `None` if not two finite
/// numbers in range (−2..2 m, 0..8 m).
pub fn parse_override(v: &str) -> Option<(f32, f32)> {
    let mut it = v.split(',').map(|s| s.trim().parse::<f32>().ok());
    let level = it.next()??;
    let wave = match it.next() {
        None => DEFAULT_WAVE_M,
        Some(w) => w?,
    };
    if it.next().is_some()
        || !level.is_finite()
        || !wave.is_finite()
        || !(-2.0..=2.0).contains(&level)
        || !(0.0..=8.0).contains(&wave)
    {
        return None;
    }
    Some((level, wave))
}

/// Sea level and wave height from the live weather entity, if it has a finite sea level.
pub fn from_live(w: Option<&itaverso_proto::live::Entity>) -> Option<(f32, f32)> {
    let Some(Payload::Weather(x)) = w.and_then(|w| w.payload.as_ref()) else {
        return None;
    };
    let level = x.sea_level_m.filter(|v| v.is_finite())?;
    let wave = x
        .wave_height_m
        .filter(|v| v.is_finite())
        .unwrap_or(0.0)
        .clamp(0.0, 8.0);
    Some((level, wave))
}

/// What [`from_live`] depends on, as bits, cheap to compare every frame: only a new value moves
/// the edge or the trend (a report with the same numbers changes nothing).
fn live_key(v: Option<(f32, f32)>) -> Option<(u32, u32)> {
    v.map(|(l, w)| (l.to_bits(), w.to_bits()))
}

/// Whether the tide is coming in or going out, from the last two different reports.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Trend {
    /// Fewer than two different reports yet (or a fixed `?tide=`).
    #[default]
    Unknown,
    Rising,
    Falling,
}

impl Trend {
    /// Smaller changes than this, m, keep the previous trend (the model's noise).
    const MIN_STEP_M: f32 = 0.005;

    pub fn after(self, prev: f32, next: f32) -> Self {
        let d = next - prev;
        if d > Self::MIN_STEP_M {
            Self::Rising
        } else if d < -Self::MIN_STEP_M {
            Self::Falling
        } else {
            self
        }
    }

    fn sign(self) -> i8 {
        match self {
            Self::Unknown => 0,
            Self::Rising => 1,
            Self::Falling => -1,
        }
    }
}

/// Foam run-up, m: how far up the sand a wave's foam reaches beyond the still edge.
pub fn swash_m(wave_m: f32) -> f32 {
    (2.5 * wave_m).min(8.0)
}

/// Foam band width, m.
pub fn foam_width_m(wave_m: f32) -> f32 {
    (1.2 + 1.6 * wave_m).min(6.0)
}

/// Seconds per run-up and back: bigger waves break faster and harder at the edge.
pub fn swash_period_s(wave_m: f32) -> f32 {
    (11.0 - 2.0 * wave_m).clamp(6.0, 11.0)
}

/// The edge's offset landward of the OSM line, m, for a sea level (before the per-point clamp).
pub fn edge_m(level_m: f32) -> f32 {
    level_m.clamp(-LEVEL_MAX_M, LEVEL_MAX_M) * BEACH_SLOPE
}

/// A level eased from `from` to `to` over [`RAMP_S`], `t` seconds after the new value came.
pub fn ramp(from: f32, to: f32, t: f64) -> f32 {
    let x = (t / RAMP_S).clamp(0.0, 1.0) as f32;
    from + (to - from) * x * x * (3.0 - 2.0 * x)
}

#[derive(Resource)]
pub struct TideLayer {
    entity: Entity,
    material: Handle<TideMaterial>,
    /// `?tide=`: fixed values instead of the live ones.
    fixed: Option<(f32, f32)>,
    lines: usize,
    points: usize,
    /// The [`live_key`] last read.
    built: Option<(u32, u32)>,
    /// Target sea level and wave height (the last report or the override).
    pub target: Option<(f32, f32)>,
    /// The ease towards `target`: values it started from and when (app seconds).
    from: (f32, f32),
    since: f64,
    /// Drawn now.
    pub level: f32,
    pub wave: f32,
    pub trend: Trend,
    /// Foam run-up phase, radians in 0..2π.
    phase: f32,
    fade: f32,
    pub on: bool,
    /// The target and trend last sent to the shell (`None`: nothing sent yet).
    told: Option<(Option<(f32, f32)>, Trend)>,
}

impl TideLayer {
    pub fn stats_json(&self) -> String {
        let (tl, tw) = self.target.unwrap_or((f32::NAN, f32::NAN));
        let num = |v: f32| {
            if v.is_finite() {
                format!("{v:.3}")
            } else {
                "null".into()
            }
        };
        format!(
            "{{\"on\":{},\"fixed\":{},\"reduced\":{},\"target\":{},\"target_wave\":{},\"level\":{:.3},\"wave\":{:.2},\
             \"edge_m\":{:.2},\"swash_m\":{:.2},\"foam_m\":{:.2},\"period_s\":{:.1},\"phase\":{:.3},\"fade\":{:.2},\
             \"trend\":{},\"lines\":{},\"points\":{}}}",
            self.on,
            self.fixed.is_some(),
            platform::reduced_motion(),
            num(tl),
            num(tw),
            self.level,
            self.wave,
            edge_m(self.level),
            swash_m(self.wave),
            foam_width_m(self.wave),
            swash_period_s(self.wave),
            self.phase,
            self.fade,
            self.trend.sign(),
            self.lines,
            self.points,
        )
    }

    /// The About sheet's line: level, wave and trend, or `{"level":null}` with no tide.
    fn shell_json(&self) -> String {
        match self.target {
            Some((l, w)) => format!(
                "{{\"level\":{l:.2},\"wave\":{w:.1},\"trend\":{},\"fixed\":{}}}",
                self.trend.sign(),
                self.fixed.is_some()
            ),
            None => "{\"level\":null}".into(),
        }
    }
}

pub fn setup(
    mut commands: Commands,
    params: Res<Params>,
    occlusion: Res<OcclusionState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<TideMaterial>>,
) {
    let lines = shared_shore();
    let points = lines.iter().map(Vec::len).sum();
    let material = materials.add(TideMaterial {
        params: TideParams::default(),
        depth: occlusion.target.clone(),
    });
    let entity = commands
        .spawn((
            Mesh2d(meshes.add(strip_mesh(lines))),
            MeshMaterial2d(material.clone()),
            Transform::from_xyz(0.0, 0.0, TIDE_Z),
            Visibility::Hidden,
        ))
        .id();
    let fixed = params.tide;
    commands.insert_resource(TideLayer {
        entity,
        material,
        fixed,
        lines: lines.len(),
        points,
        built: None,
        target: fixed,
        from: fixed.unwrap_or_default(),
        since: f64::NEG_INFINITY,
        level: fixed.map_or(0.0, |f| f.0),
        wave: fixed.map_or(0.0, |f| f.1),
        trend: Trend::Unknown,
        phase: 0.0,
        fade: 0.0,
        on: false,
        told: None,
    });
}

/// Follows the sea level, eases the edge, runs the foam and shows or hides the layer.
#[allow(clippy::too_many_arguments)]
pub fn update(
    time: Res<Time<Real>>,
    cam: Res<CamState>,
    store: Res<LiveStore>,
    light: Res<Daylight>,
    occlusion: Res<OcclusionState>,
    mut layer: ResMut<TideLayer>,
    mut materials: ResMut<Assets<TideMaterial>>,
    mut q: Query<&mut Visibility>,
) {
    let layer = &mut *layer;
    let now = time.elapsed_secs_f64();
    let reduced = platform::reduced_motion();
    if layer.fixed.is_none() {
        let v = from_live(store.weather.as_ref());
        let key = live_key(v);
        if key != layer.built {
            layer.built = key;
            match (layer.target, v) {
                (Some((prev, _)), Some((next, _))) => {
                    layer.trend = layer.trend.after(prev, next);
                    // ease from what is drawn now
                    layer.from = (layer.level, layer.wave);
                    layer.since = now;
                }
                (None, Some(t)) => {
                    // the first value is drawn at once, not eased in from zero
                    layer.trend = Trend::Unknown;
                    layer.from = t;
                    layer.since = f64::NEG_INFINITY;
                }
                (_, None) => layer.trend = Trend::Unknown,
            }
            layer.target = v;
        }
    }

    // the About sheet's line, only when what it says changed (not a string a frame)
    let said = (layer.target, layer.trend);
    if layer.told != Some(said) {
        layer.told = Some(said);
        platform::send_tide(&layer.shell_json());
    }

    let fade = 1.0 - smoothstep(FADE_FROM_SCALE, FADE_TO_SCALE, cam.scale);
    layer.fade = fade;
    let on = layer.target.is_some() && layer.points > 0 && fade > 0.0;
    if let Some((tl, tw)) = layer.target {
        if reduced {
            // drawn at once, and no ease left over to replay if reduced motion is turned off
            (layer.level, layer.wave) = (tl, tw);
            layer.from = (tl, tw);
            layer.since = f64::NEG_INFINITY;
        } else {
            let t = now - layer.since;
            layer.level = ramp(layer.from.0, tl, t);
            layer.wave = ramp(layer.from.1, tw, t);
        }
    }
    if on {
        if reduced {
            // the foam rests half-way up its run (`sin` = 0 in the shader), and the stats say so
            layer.phase = 0.0;
        } else {
            let dt = time.delta_secs().min(0.25);
            layer.phase = (layer.phase + dt * std::f32::consts::TAU / swash_period_s(layer.wave))
                .rem_euclid(std::f32::consts::TAU);
        }
        let p = TideParams {
            edge: Vec4::new(
                edge_m(layer.level),
                swash_m(layer.wave),
                foam_width_m(layer.wave),
                layer.phase,
            ),
            look: Vec4::new(fade, cam.dpr, 0.0, 0.0),
            tint: Vec3::from(light.tint).extend(if occlusion.active { 1.0 } else { 0.0 }),
        };
        if let Some(mat) = materials.get(&layer.material)
            && (mat.params != p || mat.depth != occlusion.target)
            && let Some(mut mat) = materials.get_mut(&layer.material)
        {
            mat.params = p;
            if mat.depth != occlusion.target {
                mat.depth = occlusion.target.clone();
            }
        }
    } else if materials
        .get(&layer.material)
        .is_some_and(|mat| mat.depth != occlusion.target)
        && let Some(mut mat) = materials.get_mut(&layer.material)
    {
        mat.depth = occlusion.target.clone();
    }
    let v = if on {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if let Ok(mut vis) = q.get_mut(layer.entity)
        && *vis != v
    {
        *vis = v;
    }
    layer.on = on;
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use itaverso_proto::live::{Entity as LEntity, Weather};
    use itaverso_shared::pyramid::CANVAS_PX;

    fn weather(level: Option<f32>, wave: Option<f32>) -> LEntity {
        LEntity {
            id: itaverso_proto::entity_id(itaverso_proto::Kind::Weather, 1),
            pos: None,
            heading_deg: None,
            speed_ms: None,
            altitude_m: None,
            updated_ms: 0,
            payload: Some(Payload::Weather(Box::new(Weather {
                sea_level_m: level,
                wave_height_m: wave,
                ..Default::default()
            }))),
        }
    }

    #[test]
    fn the_shore_asset_is_small_and_on_the_map() {
        assert!(SHORE_BIN.len() < 40_000, "{} B", SHORE_BIN.len());
        let head = SHORE_BIN.split(|&b| b == 0).next().unwrap_or_default();
        assert!(
            String::from_utf8_lossy(head).contains("OpenStreetMap contributors, ODbL"),
            "ODbL credit in the header"
        );
        let lines = parse_shore(SHORE_BIN).expect("shore.bin parses");
        // the Centro beaches, Praia dos Sonhos and the long beaches east of the Boca da Barra
        assert!(lines.len() >= 3, "{} beaches", lines.len());
        let total: usize = lines.iter().map(Vec::len).sum();
        assert!(total > 200, "{total} points");
        let (w, h) = (CANVAS_PX.0 as f32, CANVAS_PX.1 as f32);
        for line in &lines {
            assert!(line.len() >= 2);
            for p in line {
                assert!(
                    (0.0..=w).contains(&p.pos.x) && (0.0..=h).contains(&p.pos.y),
                    "{p:?}"
                );
                // the land is up the screen from the sea, and a metre is 2.8..4 px on screen
                assert!(p.normal.y < 0.0, "{p:?}");
                let n = p.normal.length();
                assert!((2.7..=4.05).contains(&n), "{p:?}");
                assert!((0.0..=40.0).contains(&p.clamp_m), "{p:?}");
                assert!((0.0..=1.0).contains(&p.end));
            }
            // the clamp is smoothed along the beach: no step between neighbours
            for w in line.windows(2) {
                let step = (w[1].clamp_m - w[0].clamp_m).abs();
                assert!(step < 3.0, "clamp steps {step} m at {:?}", w[0].pos);
            }
            assert_eq!(line[0].end, 0.0);
            assert_eq!(line[line.len() - 1].end, 0.0);
        }
        // the Centro: the beach in front of the Matriz is in
        let m = itaverso_shared::pyramid::MATRIZ_PYRAMID_PX;
        let near = lines
            .iter()
            .flatten()
            .any(|p| (p.pos.x - m.0 as f32).abs() < 4_000.0);
        assert!(near, "no beach near the Centro");
    }

    #[test]
    fn bad_assets_are_rejected() {
        assert!(parse_shore(b"").is_none());
        assert!(parse_shore(b"nope\n\0").is_none());
        let mut b = b"itaverso-shore 1\nx\n\0".to_vec();
        b.extend(1u32.to_le_bytes());
        b.extend(2u32.to_le_bytes());
        b.extend([0u8; 24]); // one point short
        assert!(parse_shore(&b).is_none());
        b.extend([0u8; 24]);
        assert_eq!(parse_shore(&b).map(|l| l[0].len()), Some(2));
        b.push(0); // trailing junk
        assert!(parse_shore(&b).is_none());
    }

    #[test]
    fn the_strip_spans_sea_to_clamp() {
        let p = |x: f32, clamp: f32| ShorePoint {
            pos: Vec2::new(x, 1000.0),
            normal: Vec2::new(0.0, -2.83),
            clamp_m: clamp,
            end: 1.0,
        };
        let mesh = strip_mesh(&[vec![p(0.0, 20.0), p(100.0, 5.0), p(200.0, 0.0)]]);
        assert_eq!(mesh.count_vertices(), 6);
        assert_eq!(mesh.indices().map(|i| i.len()), Some(12));
        let Some(bevy::mesh::VertexAttributeValues::Float32x2(uv)) =
            mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            unreachable!()
        };
        assert_eq!(uv[0], [-SEA_REACH_M, 20.0]);
        assert_eq!(uv[1], [20.0 + LAND_PAST_CLAMP_M, 20.0]);
        assert_eq!(uv[5], [LAND_PAST_CLAMP_M, 0.0]);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(pos)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            unreachable!()
        };
        // landward is up the screen: world y grows
        assert!(pos[1][1] > pos[0][1]);
        assert!((pos[0][1] - (-1000.0 - SEA_REACH_M * 2.83)).abs() < 0.01);
    }

    #[test]
    fn the_edge_moves_visibly_but_within_the_clamp() {
        // ±0.8 m: 32 m of beach, more than a hundred px at full zoom
        assert_eq!(edge_m(0.8), 32.0);
        assert_eq!(edge_m(-0.8), -32.0);
        assert!(edge_m(0.8) * 2.8 > 80.0);
        // held within the strip whatever the input
        assert_eq!(edge_m(5.0), LEVEL_MAX_M * BEACH_SLOPE);
        assert!(-edge_m(-5.0) + foam_width_m(8.0) < SEA_REACH_M);
        // the shader stops the edge (and the run-up) at each point's clamp: `min(..., c)`
        let shader = include_str!("../web/assets/shaders/tide.wesl");
        assert!(shader.contains("let still = min(t.edge.x, c);"));
        assert!(shader.contains("let edge = min(still + 0.5 * t.edge.y * s, c);"));
    }

    #[test]
    fn waves_set_the_foam() {
        assert!(foam_width_m(2.0) > foam_width_m(0.5));
        assert!(swash_m(2.0) > swash_m(0.5));
        assert!(swash_period_s(2.0) < swash_period_s(0.5));
        assert_eq!(foam_width_m(100.0), 6.0);
        assert_eq!(swash_period_s(100.0), 6.0);
        assert_eq!(swash_period_s(0.0), 11.0);
        // the run-up never climbs past the clamp either: the shader clamps edge + run-up
        assert!(swash_m(8.0) <= 8.0);
    }

    #[test]
    fn the_override_parses_level_and_waves() {
        assert_eq!(parse_override("-0.6"), Some((-0.6, DEFAULT_WAVE_M)));
        assert_eq!(parse_override("-0.6,1.4"), Some((-0.6, 1.4)));
        assert_eq!(parse_override(" 0.8 , 0 "), Some((0.8, 0.0)));
        for bad in [
            "", "x", "0.5,", "0.5,x", "3", "0.1,9", "1,2,3", "NaN", "inf",
        ] {
            assert_eq!(parse_override(bad), None, "{bad}");
        }
    }

    #[test]
    fn live_values_and_trend() {
        assert_eq!(from_live(None), None);
        assert_eq!(from_live(Some(&weather(None, Some(1.4)))), None);
        assert_eq!(from_live(Some(&weather(Some(f32::NAN), None))), None);
        assert_eq!(
            from_live(Some(&weather(Some(-0.11), Some(1.4)))),
            Some((-0.11, 1.4))
        );
        assert_eq!(from_live(Some(&weather(Some(0.2), None))), Some((0.2, 0.0)));
        // the key only moves with the numbers
        let a = live_key(from_live(Some(&weather(Some(-0.11), Some(1.4)))));
        let mut e = weather(Some(-0.11), Some(1.4));
        e.updated_ms += 900_000;
        assert_eq!(live_key(from_live(Some(&e))), a);
        assert_ne!(
            live_key(from_live(Some(&weather(Some(-0.10), Some(1.4))))),
            a
        );

        let t = Trend::Unknown.after(-0.11, -0.05);
        assert_eq!(t, Trend::Rising);
        assert_eq!(
            t.after(-0.05, -0.052),
            Trend::Rising,
            "noise keeps the trend"
        );
        assert_eq!(t.after(-0.05, -0.2), Trend::Falling);
        assert_eq!(Trend::Unknown.after(0.1, 0.1), Trend::Unknown);
    }

    #[test]
    fn a_new_level_eases_in() {
        assert_eq!(ramp(0.0, 1.0, 0.0), 0.0);
        assert_eq!(ramp(0.0, 1.0, RAMP_S), 1.0);
        assert_eq!(ramp(0.0, 1.0, 1e9), 1.0);
        assert_eq!(ramp(0.3, 0.7, f64::INFINITY), 0.7);
        let mid = ramp(-0.4, 0.4, RAMP_S / 2.0);
        assert!(mid.abs() < 1e-6);
        // monotonic, no overshoot
        let mut last = -0.4;
        for k in 0..=100 {
            let v = ramp(-0.4, 0.4, RAMP_S * f64::from(k) / 100.0);
            assert!(v >= last - 1e-6 && v <= 0.4 + 1e-6);
            last = v;
        }
    }

    /// The constants above are copies of shader literals: fail if a shader changes without them.
    #[test]
    fn shader_literals_match_the_constants() {
        let s = include_str!("../web/assets/shaders/tide.wesl");
        assert!(s.contains(&format!("const WET: f32 = {WET_M:?};")), "WET");
        assert!(
            s.contains(&format!("const SEA_REACH: f32 = {SEA_REACH_M:?};")),
            "SEA_REACH"
        );
    }
}
