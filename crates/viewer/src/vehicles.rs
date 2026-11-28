//! N moving sprites in a single mesh with a depth-occlusion material (issue #10).
//!
//! * All sprites live in ONE `Mesh2d` (4 vertices per sprite) so the whole fleet is one
//!   draw call on both WebGPU and WebGL2 (WebGL2 has no storage buffers, so this is the
//!   portable way to "instance"). Positions are simulated on the CPU every frame and the
//!   vertex buffer is re-uploaded, which is what the real app will do with live data.
//! * Cars and boats are projected flat onto the isometric ground; planes are upright
//!   billboards that are never occluded.
//! * Occlusion: a second camera renders the per-tile *depth* textures (same pyramid,
//!   render layer 1) into an off-screen target that matches the screen. The sprite
//!   fragment shader reads that target at its own pixel and discards itself where a
//!   building's ground depth is in front of the sprite's ground depth (passed per vertex
//!   in `COLOR.a`).

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::camera::{ClearColorConfig, RenderTarget};
use bevy::mesh::Mesh2d;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, TextureFormat};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, MeshMaterial2d};
use bevy::window::PrimaryWindow;

use crate::camera::DepthCam;
use crate::platform::Params;
use crate::world::*;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct VehicleMaterial {
    #[texture(0)]
    #[sampler(1)]
    pub atlas: Handle<Image>,
    #[texture(2)]
    pub depth: Handle<Image>,
}

impl Material2d for VehicleMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/vehicles.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

#[derive(Clone, Copy)]
enum Path {
    /// Rectangle of road centre-lines in ground units, driven clockwise or not.
    Loop { a: Vec2, b: Vec2, rev: bool },
    /// Ellipse in Bevy world space (boats at sea).
    Ellipse { c: Vec2, r: Vec2 },
    /// Straight line in Bevy world space, wrapping at the world edge (planes).
    Line { p: Vec2, d: Vec2 },
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Car = 0,
    Boat = 1,
    Plane = 2,
}

struct Vehicle {
    kind: Kind,
    path: Path,
    s: f32,
    speed: f32,
    tint: [f32; 3],
}

#[derive(Resource)]
pub struct Fleet {
    vehicles: Vec<Vehicle>,
    pub mesh: Handle<Mesh>,
    pub material: Handle<VehicleMaterial>,
    pub depth_target: Option<Handle<Image>>,
    depth_size: UVec2,
}

impl Fleet {
    pub fn len(&self) -> usize {
        self.vehicles.len()
    }
    pub fn depth_size(&self) -> UVec2 {
        self.depth_size
    }
}

/// Tiny deterministic RNG (keeps `rand` out of the bundle).
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
    fn int(&mut self, n: u32) -> u32 {
        ((self.next() * n as f32) as u32).min(n - 1)
    }
}

fn make_fleet(n: usize, seed: u64) -> Vec<Vehicle> {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let road = |k: u32| k as f32 * BLOCK + ROAD / 2.0;
    let palette = [
        [0.85, 0.2, 0.2],
        [0.2, 0.4, 0.85],
        [0.95, 0.85, 0.25],
        [0.95, 0.95, 0.95],
        [0.25, 0.25, 0.28],
        [0.2, 0.7, 0.35],
        [0.95, 0.55, 0.15],
    ];
    (0..n)
        .map(|i| {
            let r = i as f32 / n.max(1) as f32;
            if r < 0.80 {
                let i0 = rng.int(BLOCKS);
                let i1 = (i0 + 1 + rng.int(3)).min(BLOCKS);
                let j0 = rng.int(BLOCKS);
                let j1 = (j0 + 1 + rng.int(3)).min(BLOCKS);
                Vehicle {
                    kind: Kind::Car,
                    path: Path::Loop {
                        a: Vec2::new(road(i0), road(j0)),
                        b: Vec2::new(road(i1), road(j1)),
                        rev: rng.next() < 0.5,
                    },
                    s: rng.range(0.0, 10_000.0),
                    speed: rng.range(35.0, 90.0),
                    tint: palette[rng.int(palette.len() as u32) as usize],
                }
            } else if r < 0.92 {
                let top = rng.next() < 0.5;
                let cy = if top {
                    rng.range(600.0, 1300.0)
                } else {
                    rng.range(6700.0, 7600.0)
                };
                Vehicle {
                    kind: Kind::Boat,
                    path: Path::Ellipse {
                        c: Vec2::new(rng.range(1500.0, 6700.0), -cy),
                        r: Vec2::new(rng.range(200.0, 1000.0), rng.range(60.0, 240.0)),
                    },
                    s: rng.range(0.0, 10_000.0),
                    speed: rng.range(15.0, 40.0) * if rng.next() < 0.5 { 1.0 } else { -1.0 },
                    tint: [[0.95, 0.95, 0.95], [0.9, 0.35, 0.3], [0.3, 0.5, 0.8]]
                        [rng.int(3) as usize],
                }
            } else {
                let a = rng.range(0.0, std::f32::consts::TAU);
                Vehicle {
                    kind: Kind::Plane,
                    path: Path::Line {
                        p: Vec2::new(rng.range(0.0, WORLD), -rng.range(0.0, WORLD)),
                        d: Vec2::from_angle(a),
                    },
                    s: 0.0,
                    speed: rng.range(120.0, 260.0),
                    tint: [1.0, 1.0, 1.0],
                }
            }
        })
        .collect()
}

pub fn setup_fleet(
    mut commands: Commands,
    params: Res<Params>,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<VehicleMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let vehicles = make_fleet(params.sprites, params.seed);
    let n = vehicles.len();
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; n * 4]);
    let mut uvs = Vec::with_capacity(n * 4);
    let mut indices = Vec::with_capacity(n * 6);
    // draw order inside the mesh: cars, boats, then planes on top
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&i| vehicles[i].kind as u8);
    let vehicles: Vec<Vehicle> = {
        let mut v: Vec<Option<Vehicle>> = vehicles.into_iter().map(Some).collect();
        order.iter().map(|&i| v[i].take().unwrap()).collect()
    };
    for (i, v) in vehicles.iter().enumerate() {
        let cell = v.kind as u32 as f32;
        let (u0, u1) = (cell / 4.0, (cell + 1.0) / 4.0);
        uvs.extend_from_slice(&[[u0, 0.0], [u1, 0.0], [u1, 1.0], [u0, 1.0]]);
        let b = (i * 4) as u32;
        indices.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0f32; 4]; n * 4]);
    mesh.insert_indices(Indices::U32(indices));
    let mesh = meshes.add(mesh);

    // Placeholder 1x1 "no occluder" depth target until the real one is sized to the canvas.
    let blank = images.add(Image::new_target_texture(
        1,
        1,
        TextureFormat::Rgba8UnormSrgb,
        None,
    ));
    let material = materials.add(VehicleMaterial {
        atlas: assets.load("sprites.png"),
        depth: blank,
    });
    commands.spawn((
        Mesh2d(mesh.clone()),
        MeshMaterial2d(material.clone()),
        // the sprites live in the POC sandbox, moved onto the map around the Matriz
        Transform::from_translation(SANDBOX_OFFSET.extend(10.0)),
        NoFrustumCulling,
        RenderLayers::layer(0),
    ));
    commands.insert_resource(Fleet {
        vehicles,
        mesh,
        material,
        depth_target: None,
        depth_size: UVec2::ZERO,
    });
}

/// Keeps the depth render target the same aspect as the canvas, at `depthscale` resolution.
pub fn resize_depth_target(
    params: Res<Params>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut fleet: ResMut<Fleet>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<VehicleMaterial>>,
    mut cams: Query<&mut RenderTarget, With<DepthCam>>,
    mut commands: Commands,
) {
    if !params.occlusion {
        return;
    }
    let Ok(win) = windows.single() else { return };
    let size = UVec2::new(
        ((win.physical_width() as f32 * params.depth_scale).round() as u32).max(1),
        ((win.physical_height() as f32 * params.depth_scale).round() as u32).max(1),
    );
    if size == fleet.depth_size || win.physical_width() == 0 {
        return;
    }
    let image = images.add(Image::new_target_texture(
        size.x,
        size.y,
        TextureFormat::Rgba8UnormSrgb,
        None,
    ));
    fleet.depth_size = size;
    fleet.depth_target = Some(image.clone());
    if let Some(mut m) = materials.get_mut(&fleet.material) {
        m.depth = image.clone();
    }
    if let Ok(mut target) = cams.single_mut() {
        *target = RenderTarget::Image(image.into());
    } else {
        commands.spawn((
            Camera2d,
            Camera {
                order: -1,
                clear_color: ClearColorConfig::Custom(Color::NONE),
                ..default()
            },
            RenderTarget::Image(image.into()),
            bevy::render::view::Msaa::Off,
            bevy::render::view::Tonemapping::None,
            bevy::render::view::DebandDither::Disabled,
            RenderLayers::layer(1),
            DepthCam,
        ));
    }
}

const CAR: Vec2 = Vec2::new(13.0, 6.5); // half length / half width in ground units
const BOAT: Vec2 = Vec2::new(22.0, 9.0);
const PLANE: f32 = 40.0; // half size in world px

fn loop_pos(a: Vec2, b: Vec2, rev: bool, s: f32) -> (Vec2, Vec2) {
    let w = b.x - a.x;
    let h = b.y - a.y;
    let per = 2.0 * (w + h);
    let mut t = s.rem_euclid(per);
    if rev {
        t = per - t;
    }
    let (p, d) = if t < w {
        (Vec2::new(a.x + t, a.y), Vec2::X)
    } else if t < w + h {
        (Vec2::new(b.x, a.y + t - w), Vec2::Y)
    } else if t < 2.0 * w + h {
        (Vec2::new(b.x - (t - w - h), b.y), -Vec2::X)
    } else {
        (Vec2::new(a.x, b.y - (t - 2.0 * w - h)), -Vec2::Y)
    };
    let d = if rev { -d } else { d };
    // keep right: offset to the right-hand lane
    (p + Vec2::new(-d.y, d.x) * 7.0, d)
}

pub fn simulate(
    time: Res<Time>,
    params: Res<Params>,
    mut fleet: ResMut<Fleet>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let dt = time.delta_secs();
    let fleet = &mut *fleet;
    let Some(mut mesh) = meshes.get_mut(&fleet.mesh) else {
        return;
    };
    let n = fleet.vehicles.len();
    let mut pos: Vec<[f32; 3]> = Vec::with_capacity(n * 4);
    let mut col: Vec<[f32; 4]> = Vec::with_capacity(n * 4);
    for v in fleet.vehicles.iter_mut() {
        v.s += v.speed * dt;
        let (corners, depth) = match v.path {
            Path::Loop { a, b, rev } => {
                let (g, f) = loop_pos(a, b, rev, v.s);
                (ground_quad(g, f, CAR), depth_of(g))
            }
            Path::Ellipse { c, r } => {
                let mean = (r.x + r.y) / 2.0;
                let th = v.s / mean;
                let p = c + Vec2::new(r.x * th.cos(), r.y * th.sin());
                let vel = Vec2::new(-r.x * th.sin(), r.y * th.cos()) * v.speed.signum();
                let g = world_to_ground(p);
                let f = (world_to_ground(p + vel.normalize_or_zero()) - g).normalize_or(Vec2::X);
                (ground_quad(g, f, BOAT), depth_of(g))
            }
            Path::Line { p, d } => {
                let mut q = p + d * v.s;
                q.x = q.x.rem_euclid(WORLD + 400.0) - 200.0;
                q.y = -((-q.y).rem_euclid(WORLD + 400.0) - 200.0);
                let f = d * PLANE;
                let s = Vec2::new(-d.y, d.x) * PLANE;
                ([q - f - s, q + f - s, q + f + s, q - f + s], -1.0)
            }
        };
        // with occlusion off, tell the shader to skip the depth test entirely
        let depth = if params.occlusion { depth } else { -1.0 };
        let z = if v.kind == Kind::Plane { 0.2 } else { 0.0 };
        for c in corners {
            pos.push([c.x, c.y, z]);
            col.push([v.tint[0], v.tint[1], v.tint[2], depth]);
        }
    }
    if let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        *p = pos;
    }
    if let Some(VertexAttributeValues::Float32x4(c)) = mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR) {
        *c = col;
    }
}

/// A sprite lying on the isometric ground: centre `g`, unit forward `f` (ground units).
fn ground_quad(g: Vec2, f: Vec2, half: Vec2) -> [Vec2; 4] {
    let s = Vec2::new(-f.y, f.x);
    let (fl, sw) = (f * half.x, s * half.y);
    [g - fl - sw, g + fl - sw, g + fl + sw, g - fl + sw].map(ground_to_world)
}
