//! Live aircraft (#58): a sprite per aircraft by type group, drawn above its shadow.
//!
//! * The sprite group comes from the ICAO type designator
//!   ([`itaverso_shared::aircraft::group_of`]); the atlas `planes.png` is drawn procedurally by
//!   `crates/gen-tiles` in the map's palette, one 128 px cell per group, seen from above.
//! * The shadow sits on the aircraft's ground point; the plane is drawn straight up the screen
//!   from it by a **compressed display altitude** in CSS px
//!   ([`itaverso_shared::aircraft::lift_css`], logarithmic, capped at 120 px), so plane and
//!   shadow are always in the same view (the true lift of an airliner would be thousands of px).
//!   Shadow size, blur and opacity follow the altitude
//!   ([`itaverso_shared::aircraft::shadow`]); below 3,000 ft sprites are larger.
//! * Both lie flat on the ground plane: each quad is turned to the aircraft's heading on the
//!   ground and foreshortened by the map's 45° view, like the cars and boats of the benchmark.
//! * Positions between reports come from the live store (dead-reckoned from speed and
//!   heading, eased onto each new report: [`crate::live::Tracked::position`]).
//! * Each aircraft is two small entities, its shadow and its plane, each one quad built in CSS
//!   px around the ground point. A mesh is rebuilt only when the heading (1°), altitude (25 m),
//!   group or daylight tint changes; otherwise only the transforms move (translation: the ground
//!   point, scale: the zoom), so a frame uploads no vertex data. The shader blurs the shadow's
//!   alpha by a radius tagged in its UVs.
//! * They are drawn above the day / night layer, which therefore does not reach them, so every
//!   colour is multiplied by [`Daylight::tint`] here (see `LIGHT_Z` in `light.rs`).
//! * A tap on a plane opens the place panel with its callsign, type and altitude
//!   ([`PlaneHits`], used by `camera.rs`; the panel is `web/places.js`).

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, Mesh2d, PrimitiveTopology, VertexAttributeValues};
use std::collections::HashMap;

use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, MeshMaterial2d};
use itaverso_proto::{Kind, live::Payload};
use itaverso_shared::aircraft::{self, Group};
use itaverso_shared::pyramid::MATRIZ_PYRAMID_PX;

use crate::camera::CamState;
use crate::light::Daylight;
use crate::live::{LiveStore, ground_basis};

/// Above the map, the light layer, the paper and its frame (−60 and below); under the
/// `?debug=1` markers (30).
const PLANES_Z: f32 = 25.0;
/// Sprite length of a narrow-body at cruise, CSS px.
const BASE_CSS: f32 = 44.0;
/// Shadow colour, linear RGB: a dark, slightly cool grey (multiplied by the daylight tint).
const SHADOW_RGB: [f32; 3] = [0.02, 0.02, 0.03];
/// A tap this far outside a plane's sprite (CSS px) still selects it.
const TAP_SLACK_CSS: f32 = 10.0;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct PlaneMaterial {
    #[texture(0)]
    #[sampler(1)]
    pub atlas: Handle<Image>,
}

impl Material2d for PlaneMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/planes.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// What a tap on a plane shows.
#[derive(Clone, Debug)]
pub struct PlaneHit {
    /// Sprite centre, Bevy world px.
    pub center: Vec2,
    /// Hit radius, world px.
    pub radius: f32,
    pub callsign: String,
    pub type_code: String,
    pub group: Group,
    pub altitude_m: Option<f32>,
    pub on_ground: bool,
}

impl PlaneHit {
    /// JSON for the shell's panel (`itaverso.aircraft`). Strings are reduced to the characters a
    /// callsign or designator can have, so they need no escaping.
    pub fn json(&self) -> String {
        let clean = |s: &str| -> String {
            s.chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == ' ')
                .take(12)
                .collect::<String>()
                .trim()
                .to_string()
        };
        let alt = self
            .altitude_m
            .filter(|a| a.is_finite())
            .map_or_else(|| "null".into(), |a| format!("{:.0}", a.max(0.0)));
        format!(
            "{{\"callsign\":\"{}\",\"type\":\"{}\",\"group\":\"{}\",\"alt_m\":{alt},\"ground\":{}}}",
            clean(&self.callsign),
            clean(&self.type_code).to_ascii_uppercase(),
            self.group.key(),
            self.on_ground
        )
    }
}

/// The planes drawn last frame, topmost last, for the tap hit test in `camera.rs`.
#[derive(Resource, Default)]
pub struct PlaneHits(pub Vec<PlaneHit>);

impl PlaneHits {
    /// The topmost plane under world point `w`, if any.
    pub fn at(&self, w: Vec2) -> Option<&PlaneHit> {
        self.0
            .iter()
            .rev()
            .find(|h| h.center.distance(w) <= h.radius)
    }
}

/// Planes on screen last frame, for the stats / smoke test: id, group, plane and shadow centre
/// in CSS px from the top-left of the screen; and every aircraft known, with its ground point in
/// pyramid px (so a test can move the view to it).
#[derive(Resource, Default)]
pub struct PlaneStats {
    pub drawn: Vec<(u64, Group, Vec2, Vec2)>,
    pub all: Vec<(u64, Group, Vec2)>,
}

impl PlaneStats {
    pub fn json(&self) -> String {
        let list: Vec<String> = self
            .drawn
            .iter()
            .take(8)
            .map(|(id, g, p, s)| {
                format!(
                    "{{\"id\":\"{id:x}\",\"g\":\"{}\",\"plane\":[{:.0},{:.0}],\"shadow\":[{:.0},{:.0}]}}",
                    g.key(),
                    p.x,
                    p.y,
                    s.x,
                    s.y
                )
            })
            .collect();
        let all: Vec<String> = self
            .all
            .iter()
            .take(16)
            .map(|(id, g, p)| {
                format!(
                    "{{\"id\":\"{id:x}\",\"g\":\"{}\",\"at\":[{:.0},{:.0}]}}",
                    g.key(),
                    p.x,
                    p.y
                )
            })
            .collect();
        format!(
            "{{\"n\":{},\"list\":[{}],\"all\":[{}]}}",
            self.drawn.len(),
            list.join(","),
            all.join(",")
        )
    }
}

/// The shared material and, per aircraft, its shadow and plane entities.
#[derive(Resource)]
pub struct PlaneLayer {
    material: Handle<PlaneMaterial>,
    slots: HashMap<u64, Slot>,
    atlas_loaded: bool,
}

/// One aircraft's two entities. Their meshes are built in CSS px around the ground point and
/// rebuilt only when [`Look`] changes; each frame only the transforms move them (translation:
/// the ground point; scale: the zoom).
struct Slot {
    shadow: Entity,
    plane: Entity,
    shadow_mesh: Handle<Mesh>,
    plane_mesh: Handle<Mesh>,
    look: Option<Look>,
}

/// What the meshes depend on, quantised so small changes don't rebuild them.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Look {
    group: Group,
    heading_deg: i32,
    altitude_25m: i32,
    tint: [u16; 3],
}

pub fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<PlaneMaterial>>,
) {
    let material = materials.add(PlaneMaterial {
        atlas: images.add(crate::platform::blank_transparent_image()),
    });
    commands.insert_resource(PlaneLayer {
        material,
        slots: HashMap::new(),
        atlas_loaded: false,
    });
    commands.init_resource::<PlaneHits>();
    commands.init_resource::<PlaneStats>();
}

/// A one-quad mesh: centre `c`, half-axes `f` (nose) and `r` (right wing), CSS px. The UVs carry
/// the cell-local coordinate plus whole-number tags the shader decodes (see planes.wesl):
/// `4 × cell` on u, `4 × round(blur × 1000)` on v (0 = the plane, else a shadow); `grow` widens
/// the quad and its UVs past the cell for the shadow's blur.
fn quad_mesh(
    c: Vec2,
    f: Vec2,
    r: Vec2,
    grow: f32,
    color: [f32; 4],
    cell: usize,
    blur: f32,
    octant: usize,
) -> Mesh {
    let tag_u = 4.0 * cell as f32;
    let blur_milli = (blur * 1000.0).round() as usize;
    let tag_v = 4.0 * (blur_milli * 8 + octant.min(7)) as f32;
    let mut pos = Vec::with_capacity(4);
    let mut uv = Vec::with_capacity(4);
    for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let p = c + f * a * grow + r * b * grow;
        pos.push([p.x, p.y, 0.0]);
        uv.push([tag_u + 0.5 + 0.5 * a * grow, tag_v + 0.5 + 0.5 * b * grow]);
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

/// Updates an existing one-quad mesh's vertex attributes in place without allocating a new `Mesh`.
#[allow(clippy::too_many_arguments)]
fn update_quad_mesh(
    mesh: &mut Mesh,
    c: Vec2,
    f: Vec2,
    r: Vec2,
    grow: f32,
    color: [f32; 4],
    cell: usize,
    blur: f32,
    octant: usize,
) {
    let tag_u = 4.0 * cell as f32;
    let blur_milli = (blur * 1000.0).round() as usize;
    let tag_v = 4.0 * (blur_milli * 8 + octant.min(7)) as f32;
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    if let Some(VertexAttributeValues::Float32x3(pos)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        && pos.len() == 4
    {
        for (i, &(a, b)) in corners.iter().enumerate() {
            let p = c + f * a * grow + r * b * grow;
            pos[i] = [p.x, p.y, 0.0];
        }
    }
    if let Some(VertexAttributeValues::Float32x2(uv)) = mesh.attribute_mut(Mesh::ATTRIBUTE_UV_0)
        && uv.len() == 4
    {
        for (i, &(a, b)) in corners.iter().enumerate() {
            uv[i] = [tag_u + 0.5 + 0.5 * a * grow, tag_v + 0.5 + 0.5 * b * grow];
        }
    }
    if let Some(VertexAttributeValues::Float32x4(col)) = mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR)
        && col.len() == 4
    {
        col.fill(color);
    }
}

/// Updates the shadow and plane meshes in place for a look, in CSS px around the ground point (y up).
#[allow(clippy::too_many_arguments)]
fn update_meshes(
    meshes: &mut Assets<Mesh>,
    shadow_handle: &Handle<Mesh>,
    plane_handle: &Handle<Mesh>,
    look: &Look,
    altitude_m: f32,
    heading_deg: f32,
    basis: (Vec2, Vec2),
    tint: [f32; 3],
) {
    let (s, c) = heading_deg.to_radians().sin_cos();
    let fwd = basis.0 * s + basis.1 * c;
    let octant = crate::platform::screen_dir_octant(fwd);
    let half = 0.5 * BASE_CSS * look.group.size() * aircraft::sprite_scale(altitude_m);
    let sh = aircraft::shadow(altitude_m);
    let rgb: [f32; 3] = std::array::from_fn(|i| SHADOW_RGB[i] * tint[i]);
    let right = Vec2::X * half;
    let down = Vec2::new(0.0, -half);
    if let Some(mut shadow_mesh) = meshes.get_mut(shadow_handle) {
        update_quad_mesh(
            &mut shadow_mesh,
            Vec2::ZERO,
            right * sh.scale,
            down * sh.scale,
            1.0 + 2.0 * sh.blur,
            [rgb[0], rgb[1], rgb[2], sh.opacity],
            look.group.cell(),
            sh.blur.max(0.001),
            octant,
        );
    }
    if let Some(mut plane_mesh) = meshes.get_mut(plane_handle) {
        update_quad_mesh(
            &mut plane_mesh,
            Vec2::Y * aircraft::lift_css(altitude_m),
            right,
            down,
            1.0,
            [tint[0], tint[1], tint[2], 1.0],
            look.group.cell(),
            0.0,
            octant,
        );
    }
}

/// Places every aircraft from the live store: spawns and despawns their entities, rebuilds a
/// mesh only when its look changed, and moves the rest by their transforms.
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
    mut layer: ResMut<PlaneLayer>,
    mut materials: ResMut<Assets<PlaneMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut hits: ResMut<PlaneHits>,
    mut stats: ResMut<PlaneStats>,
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
            "planes.png",
            "planes_low.png",
            &mut mat.atlas,
        );
    }
    if layer.slots.is_empty() && !store.entities.values().any(|t| t.kind == Kind::Aircraft) {
        if !hits.0.is_empty() || !stats.all.is_empty() {
            hits.0.clear();
            stats.drawn.clear();
            stats.all.clear();
        }
        return;
    }
    let now = time.elapsed_secs_f64();
    let (ox, oy) = (MATRIZ_PYRAMID_PX.0 as f32, MATRIZ_PYRAMID_PX.1 as f32);
    // the projection barely changes over the map: the basis at the Matriz serves everywhere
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

    // gone from the store: despawn
    layer.slots.retain(|id, slot| {
        let keep = store.entities.contains_key(id);
        if !keep {
            commands.entity(slot.shadow).despawn();
            commands.entity(slot.plane).despawn();
        }
        keep
    });

    let mut drawn: Vec<(f32, u64, Group, Vec2, Vec2, PlaneHit)> = Vec::new();
    let collect_debug = params.debug;
    if collect_debug {
        stats.all.clear();
    } else if !stats.all.is_empty() || !stats.drawn.is_empty() {
        stats.all.clear();
        stats.drawn.clear();
    }
    for (id, t) in &store.entities {
        if t.kind != Kind::Aircraft {
            continue;
        }
        // a report without its payload (kind taken from the id) is still an aircraft: draw it as
        // an untyped plane, so it keeps moving and stays tappable instead of freezing on screen
        let (on_ground, type_code, callsign) = match &t.entity.payload {
            Some(Payload::Aircraft(a)) => {
                (a.on_ground, a.type_code.as_deref(), a.callsign.as_deref())
            }
            _ => (false, None, None),
        };
        let p = t.position(now);
        let ground = Vec2::new(p.x + ox, -(p.y + oy));
        let alt = if on_ground {
            0.0
        } else {
            t.entity
                .altitude_m
                .filter(|a| a.is_finite())
                .unwrap_or(0.0)
                .max(0.0)
        };
        let group = aircraft::group_of(type_code);
        if collect_debug {
            // pyramid px (x right, y down)
            stats.all.push((*id, group, Vec2::new(ground.x, -ground.y)));
        }
        let plane = ground + Vec2::Y * aircraft::lift_css(alt) * scale;
        let half = 0.5 * BASE_CSS * group.size() * aircraft::sprite_scale(alt) * scale;
        // off screen (with room for the sprite, its shadow and the lift)
        let reach = half * 1.6;
        let visible = !(ground.x < view.min.x - reach
            || ground.x > view.max.x + reach
            || ground.y > view.max.y + reach
            || plane.y < view.min.y - reach);

        if !visible {
            if let Some(slot) = layer.slots.remove(id) {
                commands.entity(slot.shadow).despawn();
                commands.entity(slot.plane).despawn();
            }
            continue;
        }

        let slot = layer.slots.entry(*id).or_insert_with(|| {
            // a degenerate quad until the first build, so the mesh is always valid
            let blank = || quad_mesh(Vec2::ZERO, Vec2::ZERO, Vec2::ZERO, 1.0, [0.0; 4], 0, 0.0, 0);
            let shadow_mesh = meshes.add(blank());
            let plane_mesh = meshes.add(blank());
            let spawn = |commands: &mut Commands, mesh: &Handle<Mesh>| {
                commands
                    .spawn((
                        Mesh2d(mesh.clone()),
                        MeshMaterial2d(layer.material.clone()),
                        Transform::from_xyz(0.0, 0.0, PLANES_Z),
                        // the mesh is rebuilt in place: its first bounding box would be stale
                        NoFrustumCulling,
                        // placed below before it is drawn
                        Visibility::Hidden,
                    ))
                    .id()
            };
            Slot {
                shadow: spawn(&mut commands, &shadow_mesh),
                plane: spawn(&mut commands, &plane_mesh),
                shadow_mesh,
                plane_mesh,
                look: None,
            }
        });

        // heading on the ground, degrees clockwise from true north; unknown: north
        let heading = t
            .entity
            .heading_deg
            .filter(|h| h.is_finite())
            .unwrap_or(0.0);
        let look = Look {
            group,
            heading_deg: heading.round() as i32,
            altitude_25m: (alt / 25.0).round() as i32,
            tint: tint_q,
        };
        if slot.look != Some(look) {
            update_meshes(
                &mut meshes,
                &slot.shadow_mesh,
                &slot.plane_mesh,
                &look,
                alt,
                heading,
                basis,
                tint,
            );
            slot.look = Some(look);
        }
        let v = if slot.look.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        // shadows under every plane; higher planes over lower ones (clamped below AIR_Z)
        let z_off = (alt / 20_000.0).clamp(0.0, 1.5);
        let zs = [PLANES_Z, PLANES_Z + 1.0 + z_off];
        let target_scale = Vec3::new(scale, scale, 1.0);
        for (e, z) in [slot.shadow, slot.plane].into_iter().zip(zs) {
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
            alt,
            *id,
            group,
            plane,
            ground,
            PlaneHit {
                center: plane,
                radius: half + TAP_SLACK_CSS * scale,
                callsign: callsign.unwrap_or_default().to_owned(),
                type_code: type_code.unwrap_or_default().to_owned(),
                group,
                altitude_m: t.entity.altitude_m,
                on_ground,
            },
        ));
    }
    // topmost last, as drawn (lower planes first; ties by id)
    drawn.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    if collect_debug {
        stats.drawn = drawn
            .iter()
            .map(|d| (d.1, d.2, to_screen(d.3), to_screen(d.4)))
            .collect();
    }
    hits.0 = drawn.into_iter().map(|d| d.5).collect();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tap_json_is_clean() {
        let h = PlaneHit {
            center: Vec2::ZERO,
            radius: 1.0,
            callsign: "TAM3412\"<x>".into(),
            type_code: " a20n".into(),
            group: Group::NarrowBody,
            altitude_m: Some(10_668.4),
            on_ground: false,
        };
        assert_eq!(
            h.json(),
            "{\"callsign\":\"TAM3412x\",\"type\":\"A20N\",\"group\":\"narrow\",\"alt_m\":10668,\"ground\":false}"
        );
    }

    #[test]
    fn heading_turns_the_sprite_on_the_ground() {
        let (east, north) = ground_basis(Vec2::ZERO);
        // the 45° view foreshortens: both lie in the screen plane, neither longer than 1
        assert!(east.length() <= 1.01 && north.length() <= 1.01);
        assert!(east.length() > 0.6 && north.length() > 0.6);
        // north points up and to the right on screen (the compass), east down and to the right
        assert!(north.y > 0.0 && north.x > 0.0, "{north:?}");
        assert!(east.x > 0.0, "{east:?}");
    }
}
