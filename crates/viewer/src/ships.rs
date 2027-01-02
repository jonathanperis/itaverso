//! Live vessels (#57): a sprite per vessel by AIS ship-type group, with a moving wake and
//! OSM land/water masking.
//!
//! * The sprite group comes from the AIS ship type ([`itaverso_shared::vessel::group_of`]); the
//!   atlas `ships.png` is drawn procedurally by `crates/gen-tiles` in the map's warm palette,
//!   one 128 px cell per group, seen from above.
//! * Both hull and wake lie flat on the ground plane, rotated to the vessel's interpolated heading
//!   and foreshortened by the map's 45° view. Positions and headings are smoothly interpolated in
//!   [`crate::live::Tracked`].
//! * Vessels with `nav_status` "at anchor" (1) or "moored" (5), or below [`MIN_WAKE_SPEED_MS`],
//!   stay stationary with no wake.
//! * Vessels whose ground point lands outside the OSM land/water mask (`data/water.bin`, matching
//!   `pipeline/osmwater.mjs`: sea outside coastline and islands, plus Rio Itanhaém polygons) are
//!   hidden and untappable so bad AIS fixes never appear on land.
//! * Drawn above the day / night layer (`LIGHT_Z` = −70) and below the aircraft (`PLANES_Z` = 25),
//!   multiplying colours by [`Daylight::tint`].
//! * A tap on a ship opens the place panel with its name, type and `"dados AIS de HH:MM"`
//!   ([`ShipHits`], used by `camera.rs`; the panel is `web/places.js`).

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, Mesh2d, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, MeshMaterial2d};
use itaverso_proto::{Kind, live::Payload};
use itaverso_shared::pyramid::MATRIZ_PYRAMID_PX;
use itaverso_shared::vessel::{self, Group, WaterMask};

use crate::camera::CamState;
use crate::light::Daylight;
use crate::live::{LiveStore, ground_basis};
use crate::platform;

/// Above the map, paper, frame (−40) and benchmark vehicles (10); under aircraft (25) and rain (28).
const SHIPS_Z: f32 = 20.0;
/// Base length of a vessel sprite, CSS px (scaled by `Group::size()`).
const BASE_CSS: f32 = 36.0;
/// Minimum speed over ground (m/s, ~0.4 kt) to show a wake.
pub const MIN_WAKE_SPEED_MS: f32 = 0.2;
/// A tap this far outside a vessel's sprite (CSS px) still selects it.
const TAP_SLACK_CSS: f32 = 10.0;
/// Wake phase advance rate, radians per second.
const WAKE_SPEED_RAD_S: f32 = 4.2;

/// OSM land/water mask embedded from `pipeline/build_water.mjs`.
const WATER_BIN: &[u8] = include_bytes!("../data/water.bin");

#[derive(ShaderType, Debug, Clone, Copy, Default, PartialEq)]
pub struct ShipParams {
    /// x: wake animation phase (radians, 0 under reduced motion); yzw: unused.
    pub anim: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct ShipMaterial {
    #[texture(0)]
    #[sampler(1)]
    pub atlas: Handle<Image>,
    #[uniform(2)]
    pub params: ShipParams,
}

impl Material2d for ShipMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/ships.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// What a tap on a vessel shows.
#[derive(Clone, Debug)]
pub struct ShipHit {
    /// Sprite centre, Bevy world px.
    pub center: Vec2,
    /// Hit radius, world px.
    pub radius: f32,
    pub name: String,
    pub group: Group,
    pub ship_type: u8,
    pub nav_status: u8,
    pub updated_ms: u64,
    /// True for scheduled easter-egg vessels (#79) that do not come from live AIS.
    pub simulated: bool,
}

fn json_clean(s: &str) -> String {
    let mut out = String::with_capacity(s.len().min(64));
    for c in s.trim().chars().take(64) {
        if c < ' ' || c == '\x7f' {
            continue;
        }
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            _ => out.push(c),
        }
    }
    out
}

impl ShipHit {
    /// JSON for the shell's panel (`itaverso.ship`).
    pub fn json(&self) -> String {
        let sim = if self.simulated { ",\"sim\":true" } else { "" };
        format!(
            "{{\"name\":\"{}\",\"group\":\"{}\",\"ship_type\":{},\"nav_status\":{},\"updated_ms\":{}{sim}}}",
            json_clean(&self.name),
            self.group.key(),
            self.ship_type,
            self.nav_status,
            self.updated_ms,
        )
    }
}

/// The vessels drawn last frame, topmost last, for the tap hit test in `camera.rs`.
#[derive(Resource, Default)]
pub struct ShipHits(pub Vec<ShipHit>);

impl ShipHits {
    /// The topmost vessel under world point `w`, if any.
    pub fn at(&self, w: Vec2) -> Option<&ShipHit> {
        self.0
            .iter()
            .rev()
            .find(|h| h.center.distance(w) <= h.radius)
    }
}

/// Vessels drawn and known last frame, for `?debug=1` stats and smoke tests.
#[derive(Resource, Default)]
pub struct ShipStats {
    /// Drawn on screen: (id, group, centre CSS px, moving, wake shown, nav_status).
    pub drawn: Vec<(u64, Group, Vec2, bool, bool, u8)>,
    /// Visible-on-water vessels in the live store: (id, group, pyramid px, moving, nav_status).
    pub all: Vec<(u64, Group, Vec2, bool, u8)>,
    /// Vessels hidden by the land/water mask.
    pub masked: usize,
}

impl ShipStats {
    pub fn json(&self) -> String {
        let list: Vec<String> = self
            .drawn
            .iter()
            .take(32)
            .map(|(id, g, p, moving, wake, nav)| {
                format!(
                    "{{\"id\":\"{id:x}\",\"g\":\"{}\",\"at\":[{:.0},{:.0}],\"moving\":{moving},\"wake\":{wake},\"nav\":{nav}}}",
                    g.key(),
                    p.x,
                    p.y,
                )
            })
            .collect();
        let all: Vec<String> = self
            .all
            .iter()
            .take(32)
            .map(|(id, g, p, moving, nav)| {
                format!(
                    "{{\"id\":\"{id:x}\",\"g\":\"{}\",\"at\":[{:.0},{:.0}],\"moving\":{moving},\"nav\":{nav}}}",
                    g.key(),
                    p.x,
                    p.y,
                )
            })
            .collect();
        format!(
            "{{\"n\":{},\"masked\":{},\"list\":[{}],\"all\":[{}]}}",
            self.drawn.len(),
            self.masked,
            list.join(","),
            all.join(","),
        )
    }
}

#[derive(Resource)]
pub struct ShipLayer {
    material: Handle<ShipMaterial>,
    water: WaterMask,
    slots: HashMap<u64, Slot>,
    water_cache: HashMap<u64, (Vec2, bool)>,
    phase: f32,
    last_wake_t: f64,
    atlas_loaded: bool,
}

impl ShipLayer {
    pub(crate) fn ship_material(&self) -> &Handle<ShipMaterial> {
        &self.material
    }

    pub(crate) fn water(&self) -> &WaterMask {
        &self.water
    }

    /// Advances the shared wake shader phase once per frame when live or simulated boats move.
    pub(crate) fn advance_wake(&mut self, time: &Time<Real>, materials: &mut Assets<ShipMaterial>) {
        let now = time.elapsed_secs_f64();
        if (now - self.last_wake_t).abs() < 1e-6 {
            return;
        }
        self.last_wake_t = now;
        if platform::reduced_motion() {
            self.phase = 0.0;
        } else {
            let dt = time.delta_secs().min(0.25);
            self.phase = (self.phase + dt * WAKE_SPEED_RAD_S).rem_euclid(std::f32::consts::TAU);
        }
        let next = ShipParams {
            anim: Vec4::new(self.phase, 0.0, 0.0, 0.0),
        };
        if let Some(mat) = materials.get(&self.material)
            && mat.params != next
            && let Some(mut mat) = materials.get_mut(&self.material)
        {
            mat.params = next;
        }
    }
}

struct Slot {
    wake: Entity,
    ship: Entity,
    wake_mesh: Handle<Mesh>,
    ship_mesh: Handle<Mesh>,
    look: Option<Look>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Look {
    group: Group,
    heading_half_deg: i32,
    wake_tenth: u8,
    tint: [u16; 3],
}

pub fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<ShipMaterial>>,
) {
    let material = materials.add(ShipMaterial {
        atlas: images.add(crate::platform::blank_transparent_image()),
        params: ShipParams::default(),
    });
    let water = vessel::parse_water(WATER_BIN).unwrap_or_default();
    commands.insert_resource(ShipLayer {
        material,
        water,
        slots: HashMap::new(),
        water_cache: HashMap::new(),
        phase: 0.0,
        last_wake_t: -1.0,
        atlas_loaded: false,
    });
    commands.init_resource::<ShipHits>();
    commands.init_resource::<ShipStats>();
}

fn quad_mesh(c: Vec2, f: Vec2, r: Vec2, color: [f32; 4], cell: usize, mode: usize) -> Mesh {
    let tag_u = 4.0 * cell as f32;
    let tag_v = 4.0 * mode as f32;
    let mut pos = Vec::with_capacity(4);
    let mut uv = Vec::with_capacity(4);
    for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let p = c + f * a + r * b;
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

fn update_quad_mesh(
    mesh: &mut Mesh,
    c: Vec2,
    f: Vec2,
    r: Vec2,
    color: [f32; 4],
    cell: usize,
    mode: usize,
) {
    let tag_u = 4.0 * cell as f32;
    let tag_v = 4.0 * mode as f32;
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    if let Some(VertexAttributeValues::Float32x3(pos)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        && pos.len() == 4
    {
        for (i, &(a, b)) in corners.iter().enumerate() {
            let p = c + f * a + r * b;
            pos[i] = [p.x, p.y, 0.0];
        }
    }
    if let Some(VertexAttributeValues::Float32x2(uv)) = mesh.attribute_mut(Mesh::ATTRIBUTE_UV_0)
        && uv.len() == 4
    {
        for (i, &(a, b)) in corners.iter().enumerate() {
            uv[i] = [tag_u + 0.5 + 0.5 * a, tag_v + 0.5 + 0.5 * b];
        }
    }
    if let Some(VertexAttributeValues::Float32x4(col)) = mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR)
        && col.len() == 4
    {
        col.fill(color);
    }
}

pub(crate) fn vessel_meshes(
    group: Group,
    heading_deg: f32,
    wake_tenth: u8,
    basis: (Vec2, Vec2),
    tint: [f32; 3],
) -> (Mesh, Mesh) {
    let look = Look {
        group,
        heading_half_deg: (heading_deg * 2.0).round() as i32,
        wake_tenth,
        tint: tint.map(|c| (c * 1000.0).round() as u16),
    };
    let mut wake = quad_mesh(Vec2::ZERO, Vec2::ZERO, Vec2::ZERO, [0.0; 4], 0, 8);
    let mut ship = quad_mesh(Vec2::ZERO, Vec2::ZERO, Vec2::ZERO, [0.0; 4], 0, 0);
    update_meshes(&mut wake, &mut ship, &look, heading_deg, basis, tint);
    (wake, ship)
}

fn update_meshes_by_handle(
    meshes: &mut Assets<Mesh>,
    wake_handle: &Handle<Mesh>,
    ship_handle: &Handle<Mesh>,
    look: &Look,
    heading_deg: f32,
    basis: (Vec2, Vec2),
    tint: [f32; 3],
) {
    let (east, north) = basis;
    let (s, c) = heading_deg.to_radians().sin_cos();
    let fwd = east * s + north * c;
    let right = east * c - north * s;
    let half = 0.5 * BASE_CSS * look.group.size();
    let wake_strength = f32::from(look.wake_tenth) / 10.0;

    if let Some(mut ship_mesh) = meshes.get_mut(ship_handle) {
        update_quad_mesh(
            &mut ship_mesh,
            Vec2::ZERO,
            Vec2::X * half,
            Vec2::new(0.0, -half),
            [tint[0], tint[1], tint[2], 1.0],
            look.group.cell(),
            crate::platform::screen_dir_octant(fwd),
        );
    }
    if let Some(mut wake_mesh) = meshes.get_mut(wake_handle) {
        if look.wake_tenth > 0 {
            let stern_off = -0.32 * half;
            let wake_len = half * (1.2 + 0.9 * wake_strength);
            let wake_hw = half * (0.52 + 0.25 * wake_strength);
            let alpha = 0.28 + 0.27 * wake_strength;
            update_quad_mesh(
                &mut wake_mesh,
                fwd * (stern_off - 0.5 * wake_len),
                fwd * (0.5 * wake_len),
                right * wake_hw,
                [tint[0], tint[1], tint[2], alpha],
                0,
                8,
            );
        } else {
            update_quad_mesh(
                &mut wake_mesh,
                Vec2::ZERO,
                Vec2::ZERO,
                Vec2::ZERO,
                [0.0; 4],
                0,
                8,
            );
        }
    }
}

fn update_meshes(
    wake_mesh: &mut Mesh,
    ship_mesh: &mut Mesh,
    look: &Look,
    heading_deg: f32,
    basis: (Vec2, Vec2),
    tint: [f32; 3],
) {
    let (east, north) = basis;
    let (s, c) = heading_deg.to_radians().sin_cos();
    let fwd = east * s + north * c;
    let right = east * c - north * s;
    let half = 0.5 * BASE_CSS * look.group.size();

    let wake_strength = f32::from(look.wake_tenth) / 10.0;
    update_quad_mesh(
        ship_mesh,
        Vec2::ZERO,
        Vec2::X * half,
        Vec2::new(0.0, -half),
        [tint[0], tint[1], tint[2], 1.0],
        look.group.cell(),
        crate::platform::screen_dir_octant(fwd),
    );
    if look.wake_tenth > 0 {
        let stern_off = -0.32 * half;
        let wake_len = half * (1.2 + 0.9 * wake_strength);
        let wake_hw = half * (0.52 + 0.25 * wake_strength);
        let alpha = 0.28 + 0.27 * wake_strength;
        update_quad_mesh(
            wake_mesh,
            fwd * (stern_off - 0.5 * wake_len),
            fwd * (0.5 * wake_len),
            right * wake_hw,
            [tint[0], tint[1], tint[2], alpha],
            0,
            8,
        );
    } else {
        update_quad_mesh(
            wake_mesh,
            Vec2::ZERO,
            Vec2::ZERO,
            Vec2::ZERO,
            [0.0; 4],
            0,
            8,
        );
    }
}

/// Computes wake intensity bucket (0 when stationary, 1..=10 when moving).
pub fn wake_bucket(nav_status: u8, speed_ms: Option<f32>) -> u8 {
    if vessel::is_stationary(nav_status) {
        return 0;
    }
    let speed = speed_ms
        .filter(|s| s.is_finite() && *s >= 0.0)
        .unwrap_or(0.0);
    if speed < MIN_WAKE_SPEED_MS {
        return 0;
    }
    let strength = ((speed - MIN_WAKE_SPEED_MS) / 8.0).clamp(0.15, 1.0);
    (strength * 10.0).round().clamp(1.0, 10.0) as u8
}

/// Places every vessel from the live store: masks bad fixes on land, interpolates position and
/// heading, hides wakes on anchored/moored ships, and updates tap hitboxes.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    mut commands: Commands,
    time: Res<Time<Real>>,
    params: Res<crate::platform::Params>,
    tiles: Res<crate::tiles::TileCache>,
    assets: Res<AssetServer>,
    cam: Res<CamState>,
    store: Res<LiveStore>,
    light: Res<Daylight>,
    mut layer: ResMut<ShipLayer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ShipMaterial>>,
    mut hits: ResMut<ShipHits>,
    mut stats: ResMut<ShipStats>,
    mut q: Query<(&mut Transform, &mut Visibility)>,
    mut basis: Local<Option<(Vec2, Vec2)>>,
) {
    if !layer.atlas_loaded
        && tiles.first_full_sent
        && let Some(mut mat) = materials.get_mut(&layer.material)
    {
        crate::platform::load_tiered_atlas(
            &assets,
            params.tier,
            true,
            &mut layer.atlas_loaded,
            "ships.png",
            "ships_low.png",
            &mut mat.atlas,
        );
    }
    if layer.slots.is_empty() && !store.entities.values().any(|t| t.kind == Kind::Vessel) {
        if !hits.0.is_empty() || !stats.all.is_empty() || stats.masked != 0 {
            hits.0.clear();
            stats.drawn.clear();
            stats.all.clear();
            stats.masked = 0;
        }
        return;
    }

    let now = time.elapsed_secs_f64();
    let (ox, oy) = (MATRIZ_PYRAMID_PX.0 as f32, MATRIZ_PYRAMID_PX.1 as f32);
    let basis = *basis.get_or_insert_with(|| ground_basis(Vec2::ZERO));
    let view = cam.view_rect();
    let scale = cam.scale;
    let to_screen = |w: Vec2| {
        let d = w - cam.center;
        Vec2::new(d.x, -d.y) / scale + cam.viewport / 2.0
    };
    let tint = light.tint;
    let tint_q = tint.map(|c| (c * 1000.0).round() as u16);
    let layer = &mut *layer;

    // Gone from the store: despawn
    layer.slots.retain(|id, slot| {
        let keep = store.entities.contains_key(id);
        if !keep {
            commands.entity(slot.wake).despawn();
            commands.entity(slot.ship).despawn();
        }
        keep
    });
    layer
        .water_cache
        .retain(|id, _| store.entities.contains_key(id));

    let mut drawn: Vec<(f32, u64, Group, Vec2, bool, bool, u8, ShipHit)> = Vec::new();
    let mut any_wake = false;
    let collect_debug = params.debug;
    if collect_debug {
        stats.all.clear();
        stats.masked = 0;
    } else if !stats.all.is_empty() || !stats.drawn.is_empty() || stats.masked != 0 {
        stats.all.clear();
        stats.drawn.clear();
        stats.masked = 0;
    }

    for (id, t) in &store.entities {
        if t.kind != Kind::Vessel {
            continue;
        }
        let (name, ship_type, nav_status) = match &t.entity.payload {
            Some(Payload::Vessel(v)) => (v.name.as_deref(), v.ship_type, v.nav_status),
            _ => (None, 0, 15),
        };
        let p = t.position(now);
        let is_water = match layer.water_cache.get(id) {
            Some(&(last_p, ok)) if last_p.distance_squared(p) <= 1.0 => ok,
            _ => {
                let ok = layer.water.is_water(p.x, p.y);
                layer.water_cache.insert(*id, (p, ok));
                ok
            }
        };
        if !is_water {
            if collect_debug {
                stats.masked += 1;
            }
            if let Some(slot) = layer.slots.remove(id) {
                commands.entity(slot.wake).despawn();
                commands.entity(slot.ship).despawn();
            }
            continue;
        }

        let group = vessel::group_of(ship_type);
        let wake_tenth = wake_bucket(nav_status, t.entity.speed_ms);
        let moving = wake_tenth > 0;
        let ground = Vec2::new(p.x + ox, -(p.y + oy));
        if collect_debug {
            stats.all.push((
                *id,
                group,
                Vec2::new(ground.x, -ground.y),
                moving,
                nav_status,
            ));
        }

        let half = 0.5 * BASE_CSS * group.size() * scale;
        let reach = half * 2.8;
        let visible = !(ground.x < view.min.x - reach
            || ground.x > view.max.x + reach
            || ground.y > view.max.y + reach
            || ground.y < view.min.y - reach);

        if !visible {
            if let Some(slot) = layer.slots.remove(id) {
                commands.entity(slot.wake).despawn();
                commands.entity(slot.ship).despawn();
            }
            continue;
        }

        let slot = layer.slots.entry(*id).or_insert_with(|| {
            let blank = || quad_mesh(Vec2::ZERO, Vec2::ZERO, Vec2::ZERO, [0.0; 4], 0, 0);
            let wake_mesh = meshes.add(blank());
            let ship_mesh = meshes.add(blank());
            let spawn = |commands: &mut Commands, mesh: &Handle<Mesh>| {
                commands
                    .spawn((
                        Mesh2d(mesh.clone()),
                        MeshMaterial2d(layer.material.clone()),
                        Transform::from_xyz(0.0, 0.0, SHIPS_Z),
                        NoFrustumCulling,
                        Visibility::Hidden,
                    ))
                    .id()
            };
            Slot {
                wake: spawn(&mut commands, &wake_mesh),
                ship: spawn(&mut commands, &ship_mesh),
                wake_mesh,
                ship_mesh,
                look: None,
            }
        });

        let heading = t.heading(now).unwrap_or(0.0);
        let look = Look {
            group,
            heading_half_deg: (heading * 2.0).round() as i32,
            wake_tenth,
            tint: tint_q,
        };
        if slot.look != Some(look) {
            update_meshes_by_handle(
                &mut meshes,
                &slot.wake_mesh,
                &slot.ship_mesh,
                &look,
                heading,
                basis,
                tint,
            );
            slot.look = Some(look);
        }

        let ship_vis = if slot.look.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let wake_vis = if ship_vis == Visibility::Inherited && wake_tenth > 0 {
            any_wake = true;
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        // Depth-sort hulls slightly by screen y (lower on screen = nearer camera = higher z).
        let y_bias = ((-ground.y) * 1e-6).clamp(-0.2, 0.2);
        let zs = [SHIPS_Z + y_bias, SHIPS_Z + 0.5 + y_bias];
        let target_scale = Vec3::new(scale, scale, 1.0);
        for ((e, z), v) in [slot.wake, slot.ship]
            .into_iter()
            .zip(zs)
            .zip([wake_vis, ship_vis])
        {
            if let Ok((mut tf, mut vis)) = q.get_mut(e) {
                let target_pos = ground.extend(z);
                if tf.translation != target_pos {
                    tf.translation = target_pos;
                }
                if tf.scale != target_scale {
                    tf.scale = target_scale;
                }
                if *vis != v {
                    *vis = v;
                }
            }
        }
        drawn.push((
            -ground.y,
            *id,
            group,
            ground,
            moving,
            wake_vis == Visibility::Inherited,
            nav_status,
            ShipHit {
                center: ground,
                radius: half + TAP_SLACK_CSS * scale,
                name: name.unwrap_or_default().to_owned(),
                group,
                ship_type,
                nav_status,
                updated_ms: t.entity.updated_ms,
                simulated: false,
            },
        ));
    }

    if any_wake {
        layer.advance_wake(&time, &mut materials);
    }

    // Topmost last, as drawn (vessels lower on screen draw in front; ties by id).
    drawn.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    if collect_debug {
        stats.drawn = drawn
            .iter()
            .map(|d| (d.1, d.2, to_screen(d.3), d.4, d.5, d.6))
            .collect();
    }
    hits.0 = drawn.into_iter().map(|d| d.7).collect();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tap_json_escapes_cleanly() {
        let h = ShipHit {
            center: Vec2::ZERO,
            radius: 1.0,
            name: "PESQUEIRO \"MAR\"\n\x07\\1".into(),
            group: Group::Fishing,
            ship_type: 30,
            nav_status: 7,
            updated_ms: 1_700_000_000_000,
            simulated: false,
        };
        assert_eq!(
            h.json(),
            "{\"name\":\"PESQUEIRO \\\"MAR\\\"\\\\1\",\"group\":\"fishing\",\"ship_type\":30,\"nav_status\":7,\"updated_ms\":1700000000000}"
        );
    }

    #[test]
    fn stationary_status_or_low_speed_hides_wake() {
        assert_eq!(wake_bucket(vessel::NAV_AT_ANCHOR, Some(4.0)), 0);
        assert_eq!(wake_bucket(vessel::NAV_MOORED, Some(4.0)), 0);
        assert_eq!(wake_bucket(0, Some(0.0)), 0);
        assert_eq!(wake_bucket(0, Some(0.1)), 0);
        assert_eq!(wake_bucket(0, None), 0);
        assert!(wake_bucket(0, Some(2.0)) > 0);
        assert!(wake_bucket(7, Some(1.5)) > 0);
    }

    #[test]
    fn water_asset_parses_for_viewer() {
        let mask = vessel::parse_water(WATER_BIN).expect("water.bin parses");
        assert!(!mask.is_water(0.0, 0.0));
        assert!(mask.is_water(0.0, 3600.0));
    }
}
