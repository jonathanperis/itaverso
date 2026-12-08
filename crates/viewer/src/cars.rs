//! Live simulated cars (#64): renders `Kind::Car` entities from [`LiveStore`] in a single
//! batched `Mesh2d` using cell 0 of `sprites.png`.
//!
//! * Positions and headings are smoothly dead-reckoned and eased in [`crate::live::Tracked`].
//! * Cars lie flat on the isometric ground (`basis` from [`ground_basis`]), scaled to real-world
//!   dimensions at street zoom (`~4.5 m × 2.0 m`) with a gentle visibility boost when zoomed out.
//! * Body colours come from a curated palette keyed by `Car::style` and multiplied by
//!   [`Daylight::tint`].

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, Mesh2d, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, MeshMaterial2d};
use itaverso_proto::{Kind, live::Payload};
use itaverso_shared::pyramid::MATRIZ_PYRAMID_PX;

use crate::camera::CamState;
use crate::light::Daylight;
use crate::live::{LiveStore, ground_basis};
use crate::occlusion::OcclusionState;
use crate::platform::{self, Params};

/// Drawn above ground/tide/light (−70) and below ships (20), aircraft (25), and weather (28).
const CARS_Z: f32 = 15.0;

/// Quad half-extents in ground metres matching `sprites.png` cell 0 (`44×22` body in `64×64`).
/// Wait: `44/64 = 0.6875` length ratio and `22/64 = 0.34375` width ratio -> ~4.5 m × 1.95 m car.
const CAR_HALF_LEN_M: f32 = 3.25;
const CAR_HALF_WID_M: f32 = 2.85;

const CAR_PALETTE: [[f32; 3]; 10] = [
    [0.92, 0.91, 0.88], // pearl white
    [0.72, 0.74, 0.76], // silver
    [0.24, 0.26, 0.29], // charcoal
    [0.18, 0.34, 0.56], // slate blue
    [0.68, 0.16, 0.16], // ruby red
    [0.42, 0.44, 0.46], // graphite
    [0.78, 0.70, 0.52], // sand beige
    [0.18, 0.42, 0.28], // forest green
    [0.20, 0.46, 0.72], // cobalt blue
    [0.82, 0.44, 0.16], // terracotta
];

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct CarMaterial {
    #[texture(0)]
    #[sampler(1)]
    pub atlas: Handle<Image>,
    #[texture(2)]
    pub depth: Handle<Image>,
}

impl Material2d for CarMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/cars.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

#[derive(Resource)]
pub struct CarLayer {
    entity: Entity,
    mesh: Handle<Mesh>,
    material: Handle<CarMaterial>,
}

/// Summary of rendered simulated cars for `?debug=1` and smoke assertions.
#[derive(Resource, Default)]
pub struct CarStats {
    pub total: usize,
    pub drawn: usize,
    pub sample: Vec<(u64, u8, Vec2)>,
}

impl CarStats {
    pub fn json(&self) -> String {
        let list: Vec<String> = self
            .sample
            .iter()
            .take(24)
            .map(|(id, style, at)| {
                format!(
                    "{{\"id\":\"{id:x}\",\"style\":{style},\"at\":[{:.0},{:.0}]}}",
                    at.x, at.y
                )
            })
            .collect();
        format!(
            "{{\"total\":{},\"drawn\":{},\"list\":[{}]}}",
            self.total,
            self.drawn,
            list.join(",")
        )
    }
}

fn empty_mesh() -> Mesh {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; 3]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32; 2]; 3]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0f32; 4]; 3]);
    mesh.insert_indices(Indices::U32(vec![0, 1, 2]));
    mesh
}

pub fn style_color(style: u8, tint: [f32; 3]) -> [f32; 4] {
    let base = CAR_PALETTE[usize::from(style) % CAR_PALETTE.len()];
    // Slight length/hue variety stays subtle across palette indices; convert to linear for Bevy.
    let lin = Color::srgb(base[0], base[1], base[2]).to_linear();
    [
        lin.red * tint[0],
        lin.green * tint[1],
        lin.blue * tint[2],
        1.0,
    ]
}

pub fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    occlusion: Res<OcclusionState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<CarMaterial>>,
) {
    let mesh = meshes.add(empty_mesh());
    let material = materials.add(CarMaterial {
        atlas: assets.load("sprites.png"),
        depth: occlusion.target.clone(),
    });
    let entity = commands
        .spawn((
            Mesh2d(mesh.clone()),
            MeshMaterial2d(material.clone()),
            Transform::from_xyz(0.0, 0.0, CARS_Z),
            NoFrustumCulling,
            Visibility::Hidden,
        ))
        .id();
    commands.insert_resource(CarLayer {
        entity,
        mesh,
        material,
    });
    commands.init_resource::<CarStats>();
}

/// Batches visible `Kind::Car` entities from [`LiveStore`] into one `Mesh2d`.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    time: Res<Time<Real>>,
    params: Res<Params>,
    cam: Res<CamState>,
    store: Res<LiveStore>,
    light: Res<Daylight>,
    occlusion: Res<OcclusionState>,
    layer: Res<CarLayer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<CarMaterial>>,
    mut stats: ResMut<CarStats>,
    mut q: Query<&mut Visibility>,
    mut basis: Local<Option<(Vec2, Vec2)>>,
    mut last_report: Local<Option<f64>>,
) {
    if let Some(mut mat) = materials.get_mut(&layer.material)
        && mat.depth != occlusion.target
    {
        mat.depth = occlusion.target.clone();
    }
    let now = time.elapsed_secs_f64();
    let has_cars = store.entities.values().any(|t| t.kind == Kind::Car);
    if !has_cars {
        if stats.total != 0 || stats.drawn != 0 {
            stats.total = 0;
            stats.drawn = 0;
            stats.sample.clear();
            if let Ok(mut vis) = q.get_mut(layer.entity)
                && *vis != Visibility::Hidden
            {
                *vis = Visibility::Hidden;
            }
            if params.debug {
                *last_report = Some(now);
                platform::send_cars(&stats.json());
            }
        }
        return;
    }

    let (ox, oy) = (MATRIZ_PYRAMID_PX.0 as f32, MATRIZ_PYRAMID_PX.1 as f32);
    let (east, north) = *basis.get_or_insert_with(|| ground_basis(Vec2::ZERO));
    let view = cam.view_rect();
    let scale = cam.scale;
    // Scale gently with zoom so street-level cars stay true-to-life while overview views stay crisp.
    let zoom_scale = scale.clamp(1.0, 4.0).powf(0.45);
    let size_mult = zoom_scale;
    let reach = 40.0 * size_mult;
    let tint = light.tint;

    let mut items: Vec<(f32, u64, u8, Vec2, f32)> = Vec::new();
    let mut total = 0usize;
    for (id, t) in &store.entities {
        if t.kind != Kind::Car {
            continue;
        }
        total += 1;
        let p = t.position(now);
        let ground = Vec2::new(p.x + ox, -(p.y + oy));
        if ground.x < view.min.x - reach
            || ground.x > view.max.x + reach
            || ground.y > view.max.y + reach
            || ground.y < view.min.y - reach
        {
            continue;
        }
        let style = match &t.entity.payload {
            Some(Payload::Car(c)) => c.style,
            _ => 0,
        };
        let heading = t.heading(now).unwrap_or(0.0);
        items.push((-ground.y, *id, style, ground, heading));
    }

    items.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));

    stats.total = total;
    stats.drawn = items.len();
    stats.sample.clear();

    if items.is_empty() {
        if let Ok(mut vis) = q.get_mut(layer.entity)
            && *vis != Visibility::Hidden
        {
            *vis = Visibility::Hidden;
        }
        if params.debug && last_report.is_none_or(|t| now - t >= 0.25) {
            *last_report = Some(now);
            platform::send_cars(&stats.json());
        }
        return;
    }

    let to_screen = |w: Vec2| {
        let d = w - cam.center;
        Vec2::new(d.x, -d.y) / scale + cam.viewport / 2.0
    };

    let n = items.len();
    let mut pos: Vec<[f32; 3]> = Vec::with_capacity(n * 4);
    let mut uv: Vec<[f32; 2]> = Vec::with_capacity(n * 4);
    let mut col: Vec<[f32; 4]> = Vec::with_capacity(n * 4);
    let mut idx: Vec<u32> = Vec::with_capacity(n * 6);

    for (i, (_, id, style, ground, heading)) in items.iter().enumerate() {
        if stats.sample.len() < 24 {
            stats.sample.push((*id, *style, to_screen(*ground)));
        }
        let (s, c) = heading.to_radians().sin_cos();
        let len_var = 0.92 + f32::from(*style % 4) * 0.06;
        let fwd = (east * s + north * c) * (CAR_HALF_LEN_M * len_var * size_mult);
        let right = (east * c - north * s) * (CAR_HALF_WID_M * size_mult);
        let z = (-ground.y * 1e-6).clamp(-0.5, 0.5);
        let corners = [
            *ground - fwd - right,
            *ground + fwd - right,
            *ground + fwd + right,
            *ground - fwd + right,
        ];
        let color = style_color(*style, tint);
        for corner in corners {
            let above = occlusion.sprite_above_ground_m(corner.y, ground.y);
            pos.push([corner.x, corner.y, z]);
            col.push([color[0], color[1], color[2], above]);
        }
        uv.extend_from_slice(&[[0.0, 0.0], [0.25, 0.0], [0.25, 1.0], [0.0, 1.0]]);
        let b = (i * 4) as u32;
        idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    mesh.insert_indices(Indices::U32(idx));
    if let Some(mut m) = meshes.get_mut(&layer.mesh) {
        *m = mesh;
    }

    if let Ok(mut vis) = q.get_mut(layer.entity)
        && *vis != Visibility::Inherited
    {
        *vis = Visibility::Inherited;
    }
    if params.debug && last_report.is_none_or(|t| now - t >= 0.25) {
        *last_report = Some(now);
        platform::send_cars(&stats.json());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn car_palette_wraps_and_applies_daylight_tint() {
        let day = style_color(0, [1.0, 1.0, 1.0]);
        let night = style_color(10, [0.4, 0.5, 0.7]);
        assert!((day[0] - style_color(10, [1.0, 1.0, 1.0])[0]).abs() < 1e-6);
        assert!(night[0] < day[0]);
        assert_eq!(night[3], 1.0);
    }

    #[test]
    fn car_stats_json_formats_cleanly() {
        let stats = CarStats {
            total: 120,
            drawn: 1,
            sample: vec![(0x0400_0000_0000_0007, 3, Vec2::new(640.0, 400.0))],
        };
        let json = stats.json();
        assert!(json.contains("\"total\":120"));
        assert!(json.contains("\"drawn\":1"));
        assert!(json.contains("\"style\":3"));
    }
}
