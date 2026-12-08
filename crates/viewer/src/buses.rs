//! Scheduled buses on real routes (#66): distinct intercity (ARTESP) and municipal sprites.
//!
//! * The atlas `buses.png` (drawn by `crates/gen-tiles --buses`) holds two 128 px cells:
//!   cell 0 = ARTESP intercity coach, cell 1 = Prefeitura de Itanhaém municipal bus.
//! * Buses are always timetable-simulated (`scheduled = true`), never live telemetry.
//! * Sprites align with road headings via [`crate::live::ground_basis`], tint by
//!   [`crate::light::Daylight`], and open the scheduled bus panel on tap ([`BusHits`]).

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, Mesh2d, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, MeshMaterial2d};
use itaverso_proto::{
    Kind,
    live::{BusKind, Payload},
};
use itaverso_shared::pyramid::MATRIZ_PYRAMID_PX;

use crate::camera::CamState;
use crate::light::Daylight;
use crate::live::{LiveStore, ground_basis};

/// Above the map, light grade, paper, and frame; under ships (20), roads debug (22), planes (25).
const BUSES_Z: f32 = 16.0;
/// Base CSS-px icon size for an intercity coach when zoomed out.
const INTERCITY_CSS: f32 = 24.0;
/// Base CSS-px icon size for a municipal bus when zoomed out.
const MUNICIPAL_CSS: f32 = 20.0;
/// Real-world approximate coach/city-bus length in world px (`4 px = 1 m`) so buses match street width when zoomed in.
const INTERCITY_WORLD_LEN_PX: f32 = 52.0;
const MUNICIPAL_WORLD_LEN_PX: f32 = 44.0;
const TAP_SLACK_CSS: f32 = 8.0;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct BusMaterial {
    #[texture(0)]
    #[sampler(1)]
    pub atlas: Handle<Image>,
    #[texture(2)]
    pub depth: Handle<Image>,
}

impl Material2d for BusMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/buses.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// What a tap on a scheduled bus sends to `web/places.js`.
#[derive(Clone, Debug)]
pub struct BusHit {
    pub center: Vec2,
    pub radius: f32,
    pub line: String,
    pub name: String,
    pub headsign: String,
    pub kind: BusKind,
    pub delay_s: i16,
    pub scheduled: bool,
}

impl BusHit {
    pub fn json(&self) -> String {
        let kind_str = match self.kind {
            BusKind::Intercity => "intercity",
            BusKind::Municipal => "municipal",
        };
        format!(
            "{{\"line\":\"{}\",\"name\":\"{}\",\"headsign\":\"{}\",\"kind\":\"{kind_str}\",\"delay_s\":{},\"scheduled\":{}}}",
            json_clean(&self.line, 16),
            json_clean(&self.name, 72),
            json_clean(&self.headsign, 72),
            self.delay_s,
            self.scheduled
        )
    }
}

fn json_clean(s: &str, max_chars: usize) -> String {
    s.chars()
        .filter(|&c| !matches!(c, '"' | '\\' | '<' | '>') && !c.is_control())
        .take(max_chars)
        .collect::<String>()
        .trim()
        .to_string()
}

/// Buses drawn on screen last frame, topmost last, for `camera.rs` single-tap hits.
#[derive(Resource, Default)]
pub struct BusHits(pub Vec<BusHit>);

impl BusHits {
    pub fn at(&self, w: Vec2) -> Option<&BusHit> {
        self.0
            .iter()
            .rev()
            .find(|h| h.center.distance(w) <= h.radius)
    }
}

/// Bus HUD & smoke stats (`?debug=1`).
#[derive(Resource, Default)]
pub struct BusStats {
    pub drawn: Vec<(u64, BusKind, String, Vec2)>,
    pub all: Vec<(u64, BusKind, String, Vec2)>,
}

impl BusStats {
    pub fn json(&self) -> String {
        let kind_str = |k: BusKind| match k {
            BusKind::Intercity => "intercity",
            BusKind::Municipal => "municipal",
        };
        let list: Vec<String> = self
            .drawn
            .iter()
            .take(12)
            .map(|(id, k, line, p)| {
                format!(
                    "{{\"id\":\"{id:x}\",\"k\":\"{}\",\"line\":\"{}\",\"at\":[{:.0},{:.0}]}}",
                    kind_str(*k),
                    json_clean(line, 16),
                    p.x,
                    p.y
                )
            })
            .collect();
        let all: Vec<String> = self
            .all
            .iter()
            .take(32)
            .map(|(id, k, line, p)| {
                format!(
                    "{{\"id\":\"{id:x}\",\"k\":\"{}\",\"line\":\"{}\",\"at\":[{:.0},{:.0}]}}",
                    kind_str(*k),
                    json_clean(line, 16),
                    p.x,
                    p.y
                )
            })
            .collect();
        let ic = self
            .all
            .iter()
            .filter(|b| b.1 == BusKind::Intercity)
            .count();
        let mn = self
            .all
            .iter()
            .filter(|b| b.1 == BusKind::Municipal)
            .count();
        format!(
            "{{\"n\":{},\"intercity\":{ic},\"municipal\":{mn},\"list\":[{}],\"all\":[{}]}}",
            self.drawn.len(),
            list.join(","),
            all.join(",")
        )
    }
}

#[derive(Resource)]
pub struct BusLayer {
    material: Handle<BusMaterial>,
    slots: HashMap<u64, Slot>,
}

struct Slot {
    entity: Entity,
    mesh: Handle<Mesh>,
    look: Option<Look>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Look {
    cell: usize,
    heading_deg: i32,
    tint: [u16; 3],
}

pub fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    occlusion: Res<crate::occlusion::OcclusionState>,
    mut materials: ResMut<Assets<BusMaterial>>,
) {
    let material = materials.add(BusMaterial {
        atlas: assets.load("buses.png"),
        depth: occlusion.target.clone(),
    });
    commands.insert_resource(BusLayer {
        material,
        slots: HashMap::new(),
    });
    commands.init_resource::<BusHits>();
    commands.init_resource::<BusStats>();
}

pub fn bus_css_length(kind: BusKind, cam_scale: f32) -> f32 {
    let (base_css, world_len) = match kind {
        BusKind::Intercity => (INTERCITY_CSS, INTERCITY_WORLD_LEN_PX),
        BusKind::Municipal => (MUNICIPAL_CSS, MUNICIPAL_WORLD_LEN_PX),
    };
    let css_from_world = world_len / cam_scale.max(0.05);
    base_css.max(css_from_world).min(64.0)
}

fn quad_mesh(f: Vec2, r: Vec2, color: [f32; 4], cell: usize) -> Mesh {
    let tag_u = 4.0 * cell as f32;
    let mut pos = Vec::with_capacity(4);
    let mut uv = Vec::with_capacity(4);
    let mut col = Vec::with_capacity(4);
    for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let p = f * a + r * b;
        // Pack ground-referenced height budget (`1.0..3.5 m` for buses) in `COLOR.a` (#68).
        let above = itaverso_shared::depth::OCCLUDE_SLACK_M + p.y.max(0.0) * 5.0;
        pos.push([p.x, p.y, 0.0]);
        uv.push([tag_u + 0.5 + 0.5 * a, 0.5 + 0.5 * b]);
        col.push([color[0], color[1], color[2], above]);
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    mesh.insert_indices(Indices::U16(vec![0, 1, 2, 0, 2, 3]));
    mesh
}

fn build_bus_mesh(look: &Look, heading_deg: f32, basis: (Vec2, Vec2), tint: [f32; 3]) -> Mesh {
    let (east, north) = basis;
    let (s, c) = heading_deg.to_radians().sin_cos();
    let fwd = east * s + north * c;
    let right = east * c - north * s;
    let half = 0.5;
    quad_mesh(
        fwd * half,
        right * half,
        [tint[0], tint[1], tint[2], 1.0],
        look.cell,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn draw(
    mut commands: Commands,
    time: Res<Time<Real>>,
    cam: Res<CamState>,
    store: Res<LiveStore>,
    light: Res<Daylight>,
    occlusion: Res<crate::occlusion::OcclusionState>,
    mut layer: ResMut<BusLayer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<BusMaterial>>,
    mut hits: ResMut<BusHits>,
    mut stats: ResMut<BusStats>,
    mut q: Query<(&mut Transform, &mut Visibility)>,
    mut basis: Local<Option<(Vec2, Vec2)>>,
) {
    if let Some(mut mat) = materials.get_mut(&layer.material)
        && mat.depth != occlusion.target
    {
        mat.depth = occlusion.target.clone();
    }
    if layer.slots.is_empty() && !store.entities.values().any(|t| t.kind == Kind::Bus) {
        if !hits.0.is_empty() || !stats.all.is_empty() {
            hits.0.clear();
            stats.drawn.clear();
            stats.all.clear();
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

    layer.slots.retain(|id, slot| {
        let keep = store.entities.contains_key(id);
        if !keep {
            commands.entity(slot.entity).despawn();
        }
        keep
    });

    let mut drawn: Vec<(u64, BusKind, String, Vec2, BusHit)> = Vec::new();
    stats.all.clear();

    for (id, t) in &store.entities {
        if t.kind != Kind::Bus {
            continue;
        }
        let (line, name, headsign, bkind, delay_s, scheduled) = match &t.entity.payload {
            Some(Payload::Bus(b)) => (
                b.line.clone().unwrap_or_default(),
                b.name.clone().unwrap_or_default(),
                b.headsign.clone().unwrap_or_default(),
                b.kind,
                b.delay_s,
                b.scheduled,
            ),
            _ => (
                String::new(),
                String::new(),
                String::new(),
                BusKind::Municipal,
                0,
                true,
            ),
        };
        let cell = match bkind {
            BusKind::Intercity => 0,
            BusKind::Municipal => 1,
        };
        let p = t.position(now);
        let ground = Vec2::new(p.x + ox, -(p.y + oy));
        stats
            .all
            .push((*id, bkind, line.clone(), Vec2::new(ground.x, -ground.y)));

        let css_len = bus_css_length(bkind, scale);
        let half_world = 0.5 * css_len * scale;
        let visible = !(ground.x < view.min.x - half_world
            || ground.x > view.max.x + half_world
            || ground.y > view.max.y + half_world
            || ground.y < view.min.y - half_world);

        let slot = layer.slots.entry(*id).or_insert_with(|| {
            let blank = quad_mesh(Vec2::ZERO, Vec2::ZERO, [1.0; 4], cell);
            let mesh = meshes.add(blank);
            let entity = commands
                .spawn((
                    Mesh2d(mesh.clone()),
                    MeshMaterial2d(layer.material.clone()),
                    Transform::from_xyz(0.0, 0.0, BUSES_Z),
                    NoFrustumCulling,
                    Visibility::Hidden,
                ))
                .id();
            Slot {
                entity,
                mesh,
                look: None,
            }
        });

        let heading = t
            .entity
            .heading_deg
            .filter(|h| h.is_finite())
            .unwrap_or(0.0);
        let look = Look {
            cell,
            heading_deg: heading.round() as i32,
            tint: tint_q,
        };
        if visible && slot.look != Some(look) {
            let m = build_bus_mesh(&look, heading, basis, tint);
            if let Some(mut existing) = meshes.get_mut(&slot.mesh) {
                *existing = m;
            }
            slot.look = Some(look);
        }

        let vis_state = if visible && slot.look.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let z = BUSES_Z
            + if bkind == BusKind::Intercity {
                0.2
            } else {
                0.0
            };
        if let Ok((mut tf, mut vis)) = q.get_mut(slot.entity) {
            if visible {
                tf.translation = ground.extend(z);
                tf.scale = Vec3::new(css_len * scale, css_len * scale, 1.0);
            }
            if *vis != vis_state {
                *vis = vis_state;
            }
        }

        if visible {
            drawn.push((
                *id,
                bkind,
                line.clone(),
                ground,
                BusHit {
                    center: ground,
                    radius: half_world + TAP_SLACK_CSS * scale,
                    line,
                    name,
                    headsign,
                    kind: bkind,
                    delay_s,
                    scheduled,
                },
            ));
        }
    }

    drawn.sort_by_key(|d| (matches!(d.1, BusKind::Intercity), d.0));
    stats.drawn = drawn
        .iter()
        .map(|d| (d.0, d.1, d.2.clone(), to_screen(d.3)))
        .collect();
    hits.0 = drawn.into_iter().map(|d| d.4).collect();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tap_json_always_carries_scheduled_flag() {
        let h = BusHit {
            center: Vec2::ZERO,
            radius: 1.0,
            line: "10-1".into(),
            name: "Equitação / Centro \"Via CDHU\"<x>".into(),
            headsign: "Centro (Piscina Municipal)".into(),
            kind: BusKind::Municipal,
            delay_s: 12,
            scheduled: true,
        };
        let json = h.json();
        assert_eq!(
            json,
            "{\"line\":\"10-1\",\"name\":\"Equitação / Centro Via CDHUx\",\"headsign\":\"Centro (Piscina Municipal)\",\"kind\":\"municipal\",\"delay_s\":12,\"scheduled\":true}"
        );
    }

    #[test]
    fn intercity_and_municipal_sizes_remain_distinct() {
        let ic = bus_css_length(BusKind::Intercity, 4.0);
        let mun = bus_css_length(BusKind::Municipal, 4.0);
        assert!(ic > mun, "intercity={ic} municipal={mun}");
    }
}
