//! Landmarks and seasonal easter eggs (#79):
//!
//! 1. **Cama de Anchieta** (`n4371192397` on the Praia dos Sonhos headland): subtle rock-plaque
//!    marker visible on close-up; tapping opens the `#42` place panel with the PT/EN legend on
//!    Padre José de Anchieta (sourced from Wikipedia / Wikidata).
//! 2. **Festa de Sant'Ana** (26 July and its weekend, via [`itaverso_shared::season`]):
//!    *bandeirinhas* garlands (with warm dusk/night lanterns) and a small daytime/evening crowd
//!    around Igreja Matriz de Sant'Ana / Praça Narciso de Andrade.
//! 3. **Fishing boats returning** (05:00–08:00 BRT): three simulated fishing boats entering from
//!    the sea through Boca da Barra into Rio Itanhaém using `#57` ship sprites (`ships.png`),
//!    clearly labelled simulated on tap.
//! 4. **Réveillon** (31 Dec 23:57 – 1 Jan 00:10 BRT): animated fireworks over the drawn beaches
//!    (static under `prefers-reduced-motion`).
//!
//! All time-based eggs read `?time=` ([`crate::platform::Params::time`]) or local wall time in
//! Itanhaém's BRT timezone (UTC−3).

use std::sync::OnceLock;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, Mesh2d, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, MeshMaterial2d};
use itaverso_shared::daylight::BRT_OFFSET_S;
use itaverso_shared::pyramid::MATRIZ_PYRAMID_PX;
use itaverso_shared::season::{self, Date, Weekday};
use itaverso_shared::vessel::Group;

use crate::camera::CamState;
use crate::light::Daylight;
use crate::live::ground_basis;
use crate::platform::{self, Params};
use crate::ships::{self, ShipHit, ShipLayer, ShipMaterial};

const EGGS_Z: f32 = 22.0;
const BOATS_Z: f32 = 20.0;
const FIREWORKS_Z: f32 = 32.0;
const SECONDS_PER_DAY: i64 = 86_400;

/// Cama de Anchieta (OSM node 4371192397, `-46.80240, -24.19757`), canvas px (docs/grid.md).
pub const CAMA_CANVAS_PX: Vec2 = Vec2::new(-8041.4613, 1912.9548);
const CAMA_MAX_DRAW_SCALE: f32 = 8.0;
const CAMA_MAX_TAP_SCALE: f32 = 12.0;
const CAMA_BASE_CSS: f32 = 28.0;
const SANT_ANA_MAX_SCALE: f32 = 12.0;
const TAP_SLACK_CSS: f32 = 12.0;

/// Water-verified spline from open sea outside Boca da Barra upstream into Rio Itanhaém.
const BOAT_CHANNEL: &[(f32, f32)] = &[
    (-920.0, 1920.0),
    (-1180.0, 1450.0),
    (-1380.0, 1220.0),
    (-1850.0, 1020.0),
    (-2600.0, 860.0),
    (-3500.0, 720.0),
    (-4250.0, 480.0),
    (-4420.0, -150.0),
    (-3850.0, -680.0),
    (-2900.0, -1180.0),
    (-2180.0, -1720.0),
];

const BOAT_SPECS: [(&str, f32, f32); 3] = [
    ("Pesqueiro Barra I", 0.12, 0.0046),
    ("Pesqueiro Caiçara", 0.02, 0.0042),
    ("Pesqueiro Itanhaém", 0.28, 0.0048),
];

/// Garlands across the open cobblestone square of Praça Narciso de Andrade (`way 444654386`).
const GARLANDS: [((f32, f32), (f32, f32), f32); 4] = [
    ((-268.0, -45.0), (-155.0, -18.0), 18.0),
    ((-238.0, 22.0), (-115.0, 58.0), 18.0),
    ((-228.0, 74.0), (-72.0, 92.0), 19.0),
    ((-65.0, 86.0), (68.0, 78.0), 19.0),
];

/// Small crowd spots on open Praça Narciso de Andrade cobblestone & south church forecourt.
const CROWD_SPOTS: &[(f32, f32, bool, [f32; 3])] = &[
    (-276.0, -42.0, false, [0.98, 0.88, 0.72]),
    (-254.0, -34.0, true, [0.95, 0.74, 0.64]),
    (-236.0, -24.0, false, [0.76, 0.88, 0.96]),
    (-222.0, -14.0, true, [0.98, 0.94, 0.84]),
    (-204.0, 62.0, false, [0.80, 0.92, 0.80]),
    (-188.0, 74.0, true, [0.96, 0.82, 0.66]),
    (-172.0, 68.0, false, [0.92, 0.72, 0.72]),
    (-156.0, 84.0, true, [0.80, 0.86, 0.96]),
    (-142.0, 72.0, true, [0.98, 0.90, 0.72]),
    (-124.0, 88.0, false, [0.94, 0.76, 0.64]),
    (-106.0, 76.0, true, [0.76, 0.90, 0.88]),
    (-88.0, 92.0, false, [0.98, 0.94, 0.84]),
    (-72.0, 80.0, true, [0.94, 0.80, 0.68]),
    (-54.0, 94.0, false, [0.78, 0.88, 0.96]),
    (-36.0, 82.0, true, [0.96, 0.78, 0.66]),
    (-16.0, 90.0, false, [0.98, 0.92, 0.76]),
    (6.0, 78.0, true, [0.78, 0.90, 0.84]),
    (28.0, 86.0, false, [0.94, 0.84, 0.72]),
    (46.0, 76.0, true, [0.98, 0.86, 0.68]),
    (62.0, 84.0, false, [0.82, 0.90, 0.96]),
];

/// Beach firework burst anchors: (canvas_x, canvas_y, world_lift_y, world_radius, color).
const FIREWORK_BURSTS: [(f32, f32, f32, f32, [f32; 3]); 6] = [
    (-140.0, 1280.0, 65.0, 260.0, [1.0, 0.84, 0.42]),
    (760.0, 1300.0, 70.0, 275.0, [0.98, 0.48, 0.44]),
    (-880.0, 1340.0, 65.0, 255.0, [0.46, 0.88, 0.92]),
    (-2850.0, 1820.0, 75.0, 280.0, [0.98, 0.78, 0.36]),
    (-5580.0, 1740.0, 70.0, 275.0, [0.94, 0.56, 0.86]),
    (-6860.0, 1720.0, 65.0, 265.0, [0.62, 0.96, 0.68]),
];

#[derive(ShaderType, Debug, Clone, Copy, Default, PartialEq)]
pub struct EggParams {
    /// x: animation clock s (0 under reduced motion), y: firework cycle (0..1), z: dusk/night, w: 0.
    pub anim: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct EggMaterial {
    #[texture(0)]
    #[sampler(1)]
    pub atlas: Handle<Image>,
    #[uniform(2)]
    pub params: EggParams,
}

impl Material2d for EggMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/easter_eggs.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

#[derive(Component)]
pub struct EggEntity;

#[derive(Clone, Debug)]
pub enum EggHitKind {
    Landmark { json: &'static str },
    Ship(ShipHit),
}

#[derive(Clone, Debug)]
pub struct EggHit {
    pub center: Vec2,
    pub radius: f32,
    pub kind: EggHitKind,
}

#[derive(Resource, Default)]
pub struct EggHits(pub Vec<EggHit>);

impl EggHits {
    pub fn at(&self, w: Vec2) -> Option<&EggHit> {
        self.0
            .iter()
            .rev()
            .find(|h| h.center.distance(w) <= h.radius)
    }
}

/// Active easter eggs last frame, exposed via `?debug=1` (`window.itaverso.eggsDebug()`).
#[derive(Resource, Default)]
pub struct EggStats {
    pub unix_s: f64,
    pub cama_visible: bool,
    pub cama_at: Option<Vec2>,
    pub sant_ana: bool,
    pub sant_ana_crowd: bool,
    pub morning_boats: bool,
    pub reveillon: bool,
    pub boats: Vec<(String, Vec2)>,
    pub fireworks: usize,
}

impl EggStats {
    pub fn json(&self) -> String {
        let cama = self
            .cama_at
            .map_or_else(|| "null".into(), |p| format!("[{:.0},{:.0}]", p.x, p.y));
        let boats: Vec<String> = self
            .boats
            .iter()
            .map(|(n, p)| format!("{{\"name\":\"{n}\",\"at\":[{:.0},{:.0}]}}", p.x, p.y))
            .collect();
        format!(
            "{{\"t\":{:.0},\"cama_visible\":{},\"cama_at\":{cama},\"sant_ana\":{},\"sant_ana_crowd\":{},\"morning_boats\":{},\"reveillon\":{},\"boats\":[{}],\"fireworks\":{}}}",
            self.unix_s,
            self.cama_visible,
            self.sant_ana,
            self.sant_ana_crowd,
            self.morning_boats,
            self.reveillon,
            boats.join(","),
            self.fireworks,
        )
    }
}

struct BoatSlot {
    wake: Entity,
    ship: Entity,
    wake_mesh: Handle<Mesh>,
    ship_mesh: Handle<Mesh>,
    last_heading_q: i32,
    last_wake: u8,
    last_tint: [u16; 3],
}

#[derive(Resource)]
pub struct EggLayer {
    material: Handle<EggMaterial>,
    atlas_loaded: bool,
    cama: Entity,
    cama_mesh: Handle<Mesh>,
    cama_tint: Option<[u16; 3]>,
    sant_ana: Vec<Entity>,
    sant_ana_tint: Option<[u16; 3]>,
    fireworks: Vec<Entity>,
    boats: Vec<BoatSlot>,
    phase: f32,
}

fn effective_unix_s(params: &Params) -> f64 {
    params
        .time
        .unwrap_or_else(|| crate::live::now_ms() / 1000.0)
}

/// Local Itanhaém calendar date + `(hour, minute, second)` in BRT (UTC−3).
pub fn local_brt_hms(unix_s: f64) -> Option<(Date, u8, u8, u8)> {
    let date = Date::from_unix_s(unix_s)?;
    let local_s = unix_s.floor() as i64 + BRT_OFFSET_S;
    let tod = local_s.rem_euclid(SECONDS_PER_DAY);
    let hour = (tod / 3_600) as u8;
    let minute = ((tod % 3_600) / 60) as u8;
    let second = (tod % 60) as u8;
    Some((date, hour, minute, second))
}

/// Festa de Sant'Ana (26 July) and its weekend (`#65` calendar).
pub fn is_sant_ana_festival(date: Date) -> bool {
    if season::is_sant_ana(date) {
        return true;
    }
    if date.month != 7 || !date.is_weekend() {
        return false;
    }
    let feast = Date::new(date.year, 7, 26);
    let (sat, sun) = match feast.weekday() {
        Weekday::Mon => (feast.add_days(-2), feast.add_days(-1)),
        Weekday::Tue => (feast.add_days(-3), feast.add_days(-2)),
        Weekday::Wed => (feast.add_days(3), feast.add_days(4)),
        Weekday::Thu => (feast.add_days(2), feast.add_days(3)),
        Weekday::Fri => (feast.add_days(1), feast.add_days(2)),
        Weekday::Sat => (feast, feast.add_days(1)),
        Weekday::Sun => (feast.add_days(-1), feast),
    };
    date == sat || date == sun
}

/// Small Festa de Sant'Ana crowd window (08:00–21:59 BRT on the feast day and its weekend).
#[cfg(test)]
pub fn sant_ana_crowd_active(unix_s: f64) -> bool {
    local_brt_hms(unix_s)
        .is_some_and(|(d, h, _, _)| is_sant_ana_festival(d) && (8..22).contains(&h))
}

/// Early-morning fishing boats returning window (05:00–07:59 BRT).
#[cfg(test)]
pub fn morning_boats_active(unix_s: f64) -> bool {
    local_brt_hms(unix_s).is_some_and(|(_, h, _, _)| (5..8).contains(&h))
}

/// Réveillon beach fireworks window (31 Dec 23:57:00 – 1 Jan 00:10:00 BRT).
#[cfg(test)]
pub fn reveillon_fireworks_active(unix_s: f64) -> bool {
    local_brt_hms(unix_s).is_some_and(|(d, h, m, _)| {
        (d.month == 12 && d.day == 31 && h == 23 && m >= 57)
            || (d.month == 1 && d.day == 1 && h == 0 && m < 10)
    })
}

fn catmull_rom(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: f32) -> Vec2 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * p1)
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

/// Position and canvas tangent along the Boca da Barra -> Rio Itanhaém channel (`u` in `0..1`).
pub fn boat_channel_sample(u: f32) -> (Vec2, Vec2) {
    let pt = |idx: usize| Vec2::new(BOAT_CHANNEL[idx].0, BOAT_CHANNEL[idx].1);
    let len = BOAT_CHANNEL.len();
    let segs = len - 1;
    let s = u.clamp(0.0, 0.9999) * segs as f32;
    let i = (s.floor() as usize).min(segs - 1);
    let t = s - i as f32;
    let p0 = pt(i.saturating_sub(1));
    let p1 = pt(i);
    let p2 = pt(i + 1);
    let p3 = pt((i + 2).min(len - 1));
    let pos = catmull_rom(p0, p1, p2, p3, t);
    let dt = 0.01;
    let ahead = catmull_rom(p0, p1, p2, p3, (t + dt).min(1.0));
    let behind = catmull_rom(p0, p1, p2, p3, (t - dt).max(0.0));
    (pos, (ahead - behind).normalize_or(Vec2::NEG_X))
}

/// Converts a canvas direction vector to compass heading (degrees clockwise from true north).
pub fn canvas_dir_to_heading_deg(dir_canvas: Vec2, basis: (Vec2, Vec2)) -> f32 {
    let (east, north) = basis;
    let v = Vec2::new(dir_canvas.x, -dir_canvas.y);
    let det = east.x * north.y - east.y * north.x;
    if det.abs() < 1e-6 {
        return 0.0;
    }
    let e = (v.x * north.y - v.y * north.x) / det;
    let n = (east.x * v.y - east.y * v.x) / det;
    e.atan2(n).to_degrees().rem_euclid(360.0)
}

fn world_pos(canvas: Vec2) -> Vec2 {
    let (ox, oy) = (MATRIZ_PYRAMID_PX.0 as f32, MATRIZ_PYRAMID_PX.1 as f32);
    Vec2::new(canvas.x + ox, -(canvas.y + oy))
}

fn quad_mesh(c: Vec2, right: Vec2, down: Vec2, color: [f32; 4], cell: usize, mode: usize) -> Mesh {
    let tag_u = 4.0 * cell as f32;
    let tag_v = 4.0 * mode as f32;
    let mut pos = Vec::with_capacity(4);
    let mut uv = Vec::with_capacity(4);
    for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let p = c + right * a + down * b;
        pos.push([p.x, p.y, 0.0]);
        uv.push([tag_u + 0.5 + 0.5 * a, tag_v + 0.5 + 0.5 * b]);
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![color; 4]);
    mesh.insert_indices(Indices::U16(vec![0, 1, 2, 0, 2, 3]));
    mesh
}

fn cama_landmark_json() -> &'static str {
    static JSON: OnceLock<String> = OnceLock::new();
    JSON.get_or_init(|| {
        let (ox, oy) = (MATRIZ_PYRAMID_PX.0 as f32, MATRIZ_PYRAMID_PX.1 as f32);
        format!(
            "{{\"id\":\"n4371192397\",\"p\":[{:.0},{:.0}]}}",
            CAMA_CANVAS_PX.x + ox,
            CAMA_CANVAS_PX.y + oy,
        )
    })
}

fn build_cama_mesh(tint: [f32; 3]) -> Mesh {
    let half = 0.5 * CAMA_BASE_CSS;
    quad_mesh(
        Vec2::ZERO,
        Vec2::new(half, 0.0),
        Vec2::new(0.0, -half),
        [tint[0], tint[1], tint[2], 0.96],
        0,
        0,
    )
}

pub fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<EggMaterial>>,
) {
    let material = materials.add(EggMaterial {
        atlas: images.add(platform::blank_transparent_image()),
        params: EggParams::default(),
    });
    let cama_mesh = meshes.add(build_cama_mesh([1.0; 3]));
    let cama = commands
        .spawn((
            EggEntity,
            Mesh2d(cama_mesh.clone()),
            MeshMaterial2d(material.clone()),
            Transform::from_xyz(0.0, 0.0, EGGS_Z),
            NoFrustumCulling,
            Visibility::Hidden,
        ))
        .id();

    let mut fireworks = Vec::with_capacity(FIREWORK_BURSTS.len());
    for (seed, &(_, _, _, _, col)) in FIREWORK_BURSTS.iter().enumerate() {
        let mesh = meshes.add(quad_mesh(
            Vec2::ZERO,
            Vec2::new(1.0, 0.0),
            Vec2::new(0.0, -1.0),
            [col[0], col[1], col[2], 0.95],
            seed,
            2,
        ));
        fireworks.push(
            commands
                .spawn((
                    EggEntity,
                    Mesh2d(mesh),
                    MeshMaterial2d(material.clone()),
                    Transform::from_xyz(0.0, 0.0, FIREWORKS_Z),
                    NoFrustumCulling,
                    Visibility::Hidden,
                ))
                .id(),
        );
    }

    commands.insert_resource(EggLayer {
        material,
        atlas_loaded: false,
        cama,
        cama_mesh,
        cama_tint: None,
        sant_ana: Vec::new(),
        sant_ana_tint: None,
        fireworks,
        boats: Vec::new(),
        phase: 0.0,
    });
    commands.init_resource::<EggHits>();
    commands.init_resource::<EggStats>();
}

fn spawn_sant_ana(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    material: &Handle<EggMaterial>,
    tint: [f32; 3],
    night_glow: f32,
) -> Vec<Entity> {
    let mut out = Vec::new();
    for (a_c, b_c, half_h) in GARLANDS {
        let a_w = world_pos(Vec2::new(a_c.0, a_c.1));
        let b_w = world_pos(Vec2::new(b_c.0, b_c.1));
        for seg in 0..2 {
            let t0 = seg as f32 * 0.5;
            let t1 = t0 + 0.5;
            let p0 = a_w.lerp(b_w, t0);
            let p1 = a_w.lerp(b_w, t1);
            let mid = 0.5 * (p0 + p1);
            let right = 0.5 * (p1 - p0);
            let mesh = meshes.add(quad_mesh(
                Vec2::ZERO,
                right,
                Vec2::new(0.0, -half_h),
                [tint[0], tint[1], tint[2], 0.98],
                1,
                0,
            ));
            out.push(
                commands
                    .spawn((
                        EggEntity,
                        Mesh2d(mesh),
                        MeshMaterial2d(material.clone()),
                        Transform::from_xyz(mid.x, mid.y, EGGS_Z + 1.2),
                        NoFrustumCulling,
                        Visibility::Hidden,
                    ))
                    .id(),
            );
        }
        // Subtle warm paper lanterns along each garland for dusk/night
        for step in 1..=3 {
            let t = step as f32 / 4.0;
            let sag = 1.0 - (2.0 * t - 1.0).powi(2);
            let p = a_w.lerp(b_w, t) + Vec2::new(0.0, -3.5 * sag + 4.0);
            let bulb = meshes.add(quad_mesh(
                Vec2::ZERO,
                Vec2::new(7.5, 0.0),
                Vec2::new(0.0, -7.5),
                [1.0, 0.84, 0.44, night_glow],
                step,
                1,
            ));
            out.push(
                commands
                    .spawn((
                        EggEntity,
                        Mesh2d(bulb),
                        MeshMaterial2d(material.clone()),
                        Transform::from_xyz(p.x, p.y, EGGS_Z + 1.5),
                        NoFrustumCulling,
                        Visibility::Hidden,
                    ))
                    .id(),
            );
        }
    }

    for &(cx, cy, hat, col) in CROWD_SPOTS {
        let p = world_pos(Vec2::new(cx, cy));
        let cell = if hat { 3 } else { 2 };
        let mesh = meshes.add(quad_mesh(
            Vec2::ZERO,
            Vec2::new(15.0, 0.0),
            Vec2::new(0.0, -15.0),
            [tint[0] * col[0], tint[1] * col[1], tint[2] * col[2], 0.98],
            cell,
            0,
        ));
        let y_bias = ((-p.y) * 1e-6).clamp(-0.2, 0.2);
        out.push(
            commands
                .spawn((
                    EggEntity,
                    Mesh2d(mesh),
                    MeshMaterial2d(material.clone()),
                    Transform::from_xyz(p.x, p.y, EGGS_Z + y_bias),
                    NoFrustumCulling,
                    Visibility::Hidden,
                ))
                .id(),
        );
    }
    out
}

/// Updates all landmarks and seasonal easter eggs cleanly on each frame.
/// Defers downloading `easter_eggs.png` until initial map tiles are ready (#264).
pub fn load_atlas(
    assets: Res<AssetServer>,
    params: Res<Params>,
    tiles: Res<crate::tiles::TileCache>,
    mut layer: ResMut<EggLayer>,
    mut materials: ResMut<Assets<EggMaterial>>,
) {
    if !layer.atlas_loaded
        && tiles.first_full_sent
        && let Some(mut mat) = materials.get_mut(&layer.material)
    {
        platform::load_tiered_atlas(
            &assets,
            params.tier,
            true,
            &mut layer.atlas_loaded,
            "easter_eggs.png",
            "easter_eggs_low.png",
            &mut mat.atlas,
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw(
    mut commands: Commands,
    time: Res<Time<Real>>,
    params: Res<Params>,
    cam: Res<CamState>,
    light: Res<Daylight>,
    mut layer: ResMut<EggLayer>,
    mut ship_layer: ResMut<ShipLayer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<EggMaterial>>,
    mut ship_materials: ResMut<Assets<ShipMaterial>>,
    mut hits: ResMut<EggHits>,
    mut stats: ResMut<EggStats>,
    mut q: Query<(&mut Transform, &mut Visibility), With<EggEntity>>,
    mut basis: Local<Option<(Vec2, Vec2)>>,
) {
    let unix_s = effective_unix_s(&params);
    let brt = local_brt_hms(unix_s);
    let sant_ana = brt.is_some_and(|(d, _, _, _)| is_sant_ana_festival(d));
    let sant_ana_crowd = sant_ana && brt.is_some_and(|(_, h, _, _)| (8..22).contains(&h));
    let morning_boats = brt.is_some_and(|(_, h, _, _)| (5..8).contains(&h));
    let reveillon = brt.is_some_and(|(d, h, m, _)| {
        (d.month == 12 && d.day == 31 && h == 23 && m >= 57)
            || (d.month == 1 && d.day == 1 && h == 0 && m < 10)
    });

    let reduced = platform::reduced_motion();
    let elapsed = time.elapsed_secs_f64() as f32;
    let egg_animated = !reduced && (sant_ana || reveillon);
    if egg_animated {
        layer.phase = (layer.phase + time.delta_secs().min(0.25) * 0.34).rem_euclid(1.0);
    }

    let tint = light.tint;
    let tint_q = tint.map(|c| (c * 1000.0).round() as u16);
    let night_glow = ((6.0 - light.elevation_deg as f32) / 10.0).clamp(0.0, 1.0);
    let scale = cam.scale;
    let view = cam.view_rect();
    let to_screen = |w: Vec2| {
        let d = w - cam.center;
        Vec2::new(d.x, -d.y) / scale + cam.viewport / 2.0
    };

    let next_params = EggParams {
        anim: Vec4::new(
            if egg_animated { elapsed } else { 0.0 },
            layer.phase,
            night_glow,
            0.0,
        ),
    };
    if materials
        .get(&layer.material)
        .is_some_and(|mat| mat.params != next_params)
        && let Some(mut mat) = materials.get_mut(&layer.material)
    {
        mat.params = next_params;
    }

    hits.0.clear();
    stats.unix_s = unix_s;
    stats.sant_ana = sant_ana;
    stats.sant_ana_crowd = sant_ana_crowd;
    stats.morning_boats = morning_boats;
    stats.reveillon = reveillon;
    stats.boats.clear();
    stats.fireworks = 0;

    // 1. Cama de Anchieta rock marker & tap hitbox
    let cama_world = world_pos(CAMA_CANVAS_PX);
    let cama_in_view = view.inflate(64.0 * scale).contains(cama_world);
    let cama_drawn = cama_in_view && scale <= CAMA_MAX_DRAW_SCALE;
    if layer.cama_tint != Some(tint_q)
        && let Some(mut m) = meshes.get_mut(&layer.cama_mesh)
    {
        *m = build_cama_mesh(tint);
        layer.cama_tint = Some(tint_q);
    }
    if let Ok((mut tf, mut vis)) = q.get_mut(layer.cama) {
        if cama_drawn {
            let target_pos = cama_world.extend(EGGS_Z);
            let target_scale = Vec3::new(scale, scale, 1.0);
            if tf.translation != target_pos {
                tf.translation = target_pos;
            }
            if tf.scale != target_scale {
                tf.scale = target_scale;
            }
        }
        let next_v = if cama_drawn {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != next_v {
            *vis = next_v;
        }
    }
    stats.cama_visible = cama_drawn;
    stats.cama_at = cama_in_view.then(|| to_screen(cama_world));
    if scale <= CAMA_MAX_TAP_SCALE {
        hits.0.push(EggHit {
            center: cama_world,
            radius: (0.5 * CAMA_BASE_CSS + TAP_SLACK_CSS) * scale,
            kind: EggHitKind::Landmark {
                json: cama_landmark_json(),
            },
        });
    }

    // 2. Festa de Sant'Ana bandeirinhas & small crowd
    if sant_ana && scale <= SANT_ANA_MAX_SCALE {
        if layer.sant_ana.is_empty() || layer.sant_ana_tint != Some(tint_q) {
            for e in layer.sant_ana.drain(..) {
                commands.entity(e).despawn();
            }
            let mat = layer.material.clone();
            layer.sant_ana = spawn_sant_ana(&mut commands, &mut meshes, &mat, tint, night_glow);
            layer.sant_ana_tint = Some(tint_q);
        }
        let garlands_end = GARLANDS.len() * (2 + 3);
        for (idx, &e) in layer.sant_ana.iter().enumerate() {
            let Ok((mut tf, mut vis)) = q.get_mut(e) else {
                continue;
            };
            if idx < garlands_end {
                let is_lantern = (idx % 5) >= 2;
                let v = if !is_lantern || night_glow > 0.08 {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                if *vis != v {
                    *vis = v;
                }
            } else {
                let person_idx = idx - garlands_end;
                let (cx, cy, _, _) = CROWD_SPOTS[person_idx];
                let step = if !reduced && sant_ana_crowd {
                    let t = elapsed * 1.4 + person_idx as f32 * 1.7;
                    Vec2::new(t.sin() * 2.2, (t * 0.7).cos() * 1.4)
                } else {
                    Vec2::ZERO
                };
                let p = world_pos(Vec2::new(cx, cy)) + step;
                let target_pos = p.extend(tf.translation.z);
                if tf.translation != target_pos {
                    tf.translation = target_pos;
                }
                let v = if sant_ana_crowd {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                if *vis != v {
                    *vis = v;
                }
            }
        }
    } else if !layer.sant_ana.is_empty() {
        for &e in &layer.sant_ana {
            if let Ok((_, mut vis)) = q.get_mut(e)
                && *vis != Visibility::Hidden
            {
                *vis = Visibility::Hidden;
            }
        }
        if !sant_ana {
            for e in layer.sant_ana.drain(..) {
                commands.entity(e).despawn();
            }
            layer.sant_ana_tint = None;
        }
    }

    // 3. Simulated early-morning fishing boats returning via Boca da Barra -> Rio Itanhaém
    if morning_boats {
        let basis = *basis.get_or_insert_with(|| ground_basis(Vec2::ZERO));
        if layer.boats.is_empty() {
            let ship_mat = ship_layer.ship_material().clone();
            for _ in 0..BOAT_SPECS.len() {
                let blank = || quad_mesh(Vec2::ZERO, Vec2::ZERO, Vec2::ZERO, [0.0; 4], 0, 0);
                let wm = meshes.add(blank());
                let sm = meshes.add(blank());
                let mut spawn_part = |mesh: &Handle<Mesh>| {
                    commands
                        .spawn((
                            EggEntity,
                            Mesh2d(mesh.clone()),
                            MeshMaterial2d(ship_mat.clone()),
                            Transform::from_xyz(0.0, 0.0, BOATS_Z),
                            NoFrustumCulling,
                            Visibility::Hidden,
                        ))
                        .id()
                };
                layer.boats.push(BoatSlot {
                    wake: spawn_part(&wm),
                    ship: spawn_part(&sm),
                    wake_mesh: wm,
                    ship_mesh: sm,
                    last_heading_q: i32::MIN,
                    last_wake: u8::MAX,
                    last_tint: [u16::MAX; 3],
                });
            }
        }
        let tod_s = (unix_s.floor() as i64 + BRT_OFFSET_S).rem_euclid(SECONDS_PER_DAY) as f32;
        let morning_prog = ((tod_s - 5.0 * 3_600.0) / (3.0 * 3_600.0)).clamp(0.0, 1.0);
        let live_step = if reduced { 0.0 } else { elapsed };
        let mut any_boat_wake = false;
        for (i, &(name, base_u, speed)) in BOAT_SPECS.iter().enumerate() {
            let u = (base_u + morning_prog * 0.25 + live_step * speed).rem_euclid(1.0);
            let (canvas_p, tan) = boat_channel_sample(u);
            if !ship_layer.water().is_water(canvas_p.x, canvas_p.y) {
                continue;
            }
            let ground = world_pos(canvas_p);
            let heading = canvas_dir_to_heading_deg(tan, basis);
            let wake_tenth = if reduced {
                0
            } else {
                ships::wake_bucket(0, Some(2.2))
            };
            let slot = &mut layer.boats[i];
            let heading_q = (heading * 2.0).round() as i32;
            if slot.last_heading_q != heading_q
                || slot.last_wake != wake_tenth
                || slot.last_tint != tint_q
            {
                let (wm, sm) =
                    ships::vessel_meshes(Group::Fishing, heading, wake_tenth, basis, tint);
                if let Some(mut m) = meshes.get_mut(&slot.wake_mesh) {
                    *m = wm;
                }
                if let Some(mut m) = meshes.get_mut(&slot.ship_mesh) {
                    *m = sm;
                }
                slot.last_heading_q = heading_q;
                slot.last_wake = wake_tenth;
                slot.last_tint = tint_q;
            }
            let visible = view.inflate(80.0 * scale).contains(ground);
            let s_vis = if visible {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            let w_vis = if visible && wake_tenth > 0 {
                any_boat_wake = true;
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            let y_bias = ((-ground.y) * 1e-6).clamp(-0.2, 0.2);
            for ((e, z), v) in [slot.wake, slot.ship]
                .into_iter()
                .zip([BOATS_Z + y_bias, BOATS_Z + 0.5 + y_bias])
                .zip([w_vis, s_vis])
            {
                if let Ok((mut tf, mut vis)) = q.get_mut(e) {
                    if visible {
                        let target_pos = ground.extend(z);
                        let target_scale = Vec3::new(scale, scale, 1.0);
                        if tf.translation != target_pos {
                            tf.translation = target_pos;
                        }
                        if tf.scale != target_scale {
                            tf.scale = target_scale;
                        }
                    }
                    if *vis != v {
                        *vis = v;
                    }
                }
            }
            if visible {
                let half = 0.5 * 36.0 * Group::Fishing.size() * scale;
                if params.debug {
                    stats.boats.push((name.to_string(), to_screen(ground)));
                }
                hits.0.push(EggHit {
                    center: ground,
                    radius: half + TAP_SLACK_CSS * scale,
                    kind: EggHitKind::Ship(ShipHit {
                        center: ground,
                        radius: half + TAP_SLACK_CSS * scale,
                        name: name.to_string(),
                        group: Group::Fishing,
                        ship_type: 30,
                        nav_status: 0,
                        updated_ms: (unix_s * 1000.0) as u64,
                        simulated: true,
                    }),
                });
            }
        }
        if any_boat_wake {
            ship_layer.advance_wake(&time, &mut ship_materials);
        }
    } else if !layer.boats.is_empty() {
        for slot in layer.boats.drain(..) {
            commands.entity(slot.wake).despawn();
            commands.entity(slot.ship).despawn();
        }
    }

    // 4. Réveillon fireworks over the beaches (31 Dec 23:57 – 1 Jan 00:10 BRT)
    for (i, &e) in layer.fireworks.iter().enumerate() {
        let Ok((mut tf, mut vis)) = q.get_mut(e) else {
            continue;
        };
        if !reveillon {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            continue;
        }
        let (cx, cy, lift_y, radius, _) = FIREWORK_BURSTS[i];
        let p = world_pos(Vec2::new(cx, cy)) + Vec2::new(0.0, lift_y);
        let r = radius.min(180.0 * scale);
        let visible = view.inflate(r).contains(p);
        if visible {
            let target_pos = p.extend(FIREWORKS_Z + i as f32 * 0.01);
            let target_scale = Vec3::new(r, r, 1.0);
            if tf.translation != target_pos {
                tf.translation = target_pos;
            }
            if tf.scale != target_scale {
                tf.scale = target_scale;
            }
            stats.fireworks += 1;
        }
        let next_v = if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != next_v {
            *vis = next_v;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use itaverso_shared::daylight::parse_time;
    use itaverso_shared::vessel;

    #[test]
    fn sant_ana_covers_feast_day_and_weekend_across_years() {
        // 2025: 26 Jul is Sat -> Sat 26, Sun 27
        assert!(is_sant_ana_festival(Date::new(2025, 7, 26)));
        assert!(is_sant_ana_festival(Date::new(2025, 7, 27)));
        assert!(!is_sant_ana_festival(Date::new(2025, 7, 25)));
        // 2026: 26 Jul is Sun -> Sat 25, Sun 26
        assert!(is_sant_ana_festival(Date::new(2026, 7, 25)));
        assert!(is_sant_ana_festival(Date::new(2026, 7, 26)));
        assert!(!is_sant_ana_festival(Date::new(2026, 7, 27)));
        // 2027: 26 Jul is Mon -> Sat 24, Sun 25, Mon 26
        assert!(is_sant_ana_festival(Date::new(2027, 7, 24)));
        assert!(is_sant_ana_festival(Date::new(2027, 7, 25)));
        assert!(is_sant_ana_festival(Date::new(2027, 7, 26)));
        assert!(!is_sant_ana_festival(Date::new(2027, 7, 31)));
        // 2028: 26 Jul is Wed -> Wed 26 + Sat 29, Sun 30
        assert!(is_sant_ana_festival(Date::new(2028, 7, 26)));
        assert!(is_sant_ana_festival(Date::new(2028, 7, 29)));
        assert!(is_sant_ana_festival(Date::new(2028, 7, 30)));
        assert!(!is_sant_ana_festival(Date::new(2028, 7, 27)));
        // Non-July dates never match
        assert!(!is_sant_ana_festival(Date::new(2026, 6, 26)));
        assert!(!is_sant_ana_festival(Date::new(2026, 12, 26)));
    }

    #[test]
    fn time_windows_trigger_only_at_expected_brt_moments() {
        let feast_day = parse_time("2026-07-26T16:00-03:00").unwrap();
        let feast_night = parse_time("2026-07-26T23:30-03:00").unwrap();
        assert!(sant_ana_crowd_active(feast_day));
        assert!(!sant_ana_crowd_active(feast_night));
        assert!(!morning_boats_active(feast_day));
        assert!(!reveillon_fireworks_active(feast_day));

        let dawn = parse_time("2026-12-24T06:15-03:00").unwrap();
        assert!(morning_boats_active(dawn));
        assert!(!morning_boats_active(
            parse_time("2026-12-24T04:59-03:00").unwrap()
        ));
        assert!(!morning_boats_active(
            parse_time("2026-12-24T08:00-03:00").unwrap()
        ));

        let pre_rev = parse_time("2026-12-31T23:55-03:00").unwrap();
        let rev_eve = parse_time("2026-12-31T23:59-03:00").unwrap();
        let rev_new = parse_time("2027-01-01T00:05-03:00").unwrap();
        let post_rev = parse_time("2027-01-01T00:12-03:00").unwrap();
        assert!(!reveillon_fireworks_active(pre_rev));
        assert!(reveillon_fireworks_active(rev_eve));
        assert!(reveillon_fireworks_active(rev_new));
        assert!(!reveillon_fireworks_active(post_rev));
    }

    #[test]
    fn morning_boat_channel_stays_strictly_in_water() {
        let mask = vessel::parse_water(include_bytes!("../data/water.bin")).unwrap();
        for step in 0..=200 {
            let u = step as f32 / 200.0;
            let (p, tan) = boat_channel_sample(u);
            assert!(
                mask.is_water(p.x, p.y),
                "channel u={u:.3} ({p:?}) hits land in water.bin"
            );
            assert!(tan.is_finite() && tan.length() > 0.5);
        }
    }

    #[test]
    fn sant_ana_crowd_stays_outside_matriz_roof() {
        for &(cx, cy, _, _) in CROWD_SPOTS {
            let in_roof = (-78.0..=78.0).contains(&cx) && (-62.0..=35.0).contains(&cy);
            assert!(!in_roof, "crowd spot ({cx}, {cy}) overlaps Matriz building");
        }
    }

    #[test]
    fn simulated_boat_hit_marks_simulated_flag() {
        let h = ShipHit {
            center: Vec2::ZERO,
            radius: 10.0,
            name: "Pesqueiro Barra I".into(),
            group: Group::Fishing,
            ship_type: 30,
            nav_status: 0,
            updated_ms: 1_700_000_000_000,
            simulated: true,
        };
        assert!(h.json().contains("\"sim\":true"));
        assert!(cama_landmark_json().contains("n4371192397"));
    }
}
