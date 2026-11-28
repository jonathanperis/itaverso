//! The paper under the map (#129): where nothing is drawn yet, a faint cell grid with small
//! registration ticks and an "em desenho" / "being drawn" note, instead of a flat void.
//!
//! One mesh far behind the tiles, one small material:
//! * the grid follows the cells of `docs/grid.md` (224 m = 896 px at z 8; the pyramid origin
//!   sits on a cell corner), with lines one physical pixel wide at every zoom;
//! * a coverage mask, one texel per z 8 tile from `manifest.txt` and sampled bilinearly, fades
//!   the grid out before it reaches a drawn tile, so it never stops at a tile edge;
//! * the note is a small RGBA image the shell renders with the system font at the device
//!   pixel ratio ([`crate::platform::undrawn_label`]), drawn 1:1 in screen pixels at the
//!   centre of each undrawn cell once cells are big enough on screen.
//!
//! The mesh covers only the deepest-level tiles that have nothing drawn (merged into runs per
//! row) plus a wide frame around the pyramid, so the paper costs fill only where no tile is
//! drawn. It is also hidden whenever every tile in view is drawn, or the cells are too small on
//! screen to show a grid, (a summed-area table over the
//! coverage mask answers the first in O(1) per frame), so the usual case costs no extra fill.

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::mesh::{Indices, Mesh2d, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat,
};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{Material2d, MeshMaterial2d};

use crate::camera::CamState;
use crate::tiles::TileSet;
use crate::world::*;

/// Cell size at the deepest level, px (`docs/grid.md`).
const CELL_PX: f32 = 896.0;

#[derive(ShaderType, Debug, Clone, Copy)]
pub struct PaperParams {
    /// xy: pyramid px → mask uv; z: cell size in px; w: device pixel ratio.
    pub grid: Vec4,
    /// xy: note size in physical px (0 = no note).
    pub label: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct PaperMaterial {
    #[uniform(0)]
    pub params: PaperParams,
    #[texture(1)]
    #[sampler(2)]
    pub mask: Handle<Image>,
    #[texture(3)]
    pub label: Handle<Image>,
}

impl Material2d for PaperMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/paper.wesl".into()
    }
}

/// The paper quad and a summed-area table of drawn z 8 tiles.
#[derive(Resource)]
pub struct Paper {
    entity: Entity,
    cols: u32,
    rows: u32,
    /// `sat[(y) * (cols + 1) + x]` = drawn tiles in columns `< x`, rows `< y`.
    sat: Vec<u32>,
}

impl Paper {
    fn drawn_in(&self, x0: u32, y0: u32, x1: u32, y1: u32) -> u32 {
        let w = self.cols as usize + 1;
        let at = |x: u32, y: u32| self.sat[y as usize * w + x as usize];
        at(x1, y1) + at(x0, y0) - at(x0, y1) - at(x1, y0)
    }
}

/// Shows the paper only while some of the view is undrawn.
pub fn toggle(cam: Res<CamState>, paper: Option<Res<Paper>>, mut q: Query<&mut Visibility>) {
    let Some(paper) = paper else { return };
    let r = cam.view_rect();
    let s = TILE as f32;
    // view in z 8 tile columns / rows (pyramid y grows downwards)
    let (fx0, fx1, fy0, fy1) = (r.min.x / s, r.max.x / s, -r.max.y / s, -r.min.y / s);
    let inside = fx0 >= 0.0 && fy0 >= 0.0 && fx1 <= paper.cols as f32 && fy1 <= paper.rows as f32;
    // zoomed far out the grid and notes fade away (cells under 36 CSS px, see the shader):
    // the clear colour alone is the same paper
    let tiny = CELL_PX / cam.scale < 36.0;
    let undrawn = !tiny
        && (!inside || {
            let (x0, y0) = (fx0.floor() as u32, fy0.floor() as u32);
            let (x1, y1) = (fx1.ceil() as u32, fy1.ceil() as u32);
            paper.drawn_in(x0, y0, x1, y1) < (x1 - x0) * (y1 - y0)
        });
    let v = if undrawn {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if let Ok(mut vis) = q.get_mut(paper.entity)
        && *vis != v
    {
        *vis = v;
    }
}

pub fn setup(
    mut commands: Commands,
    set: Res<TileSet>,
    windows: Query<&Window>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<PaperMaterial>>,
) {
    let (cols, rows) = itaverso_shared::pyramid::level_tiles(MAX_Z as u8);
    let mut data = vec![0u8; (cols * rows) as usize];
    let w = cols as usize + 1;
    let mut sat = vec![0u32; w * (rows as usize + 1)];
    for y in 0..rows {
        for x in 0..cols {
            let drawn = set.has(MAX_Z, x, y);
            if drawn {
                data[(y * cols + x) as usize] = 255;
            }
            let (xi, yi) = (x as usize, y as usize);
            sat[(yi + 1) * w + xi + 1] =
                drawn as u32 + sat[yi * w + xi + 1] + sat[(yi + 1) * w + xi] - sat[yi * w + xi];
        }
    }
    let mut mask = Image::new(
        Extent3d {
            width: cols,
            height: rows,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    mask.sampler = ImageSampler::linear();

    let (lw, lh, px) = crate::platform::undrawn_label().unwrap_or((1, 1, vec![0; 4]));
    let label = Image::new(
        Extent3d {
            width: lw,
            height: lh,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        px,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    let dpr = windows.iter().next().map_or(1.0, |w| w.scale_factor());
    let label_size = if lw > 1 {
        Vec2::new(lw as f32, lh as f32)
    } else {
        Vec2::ZERO
    };

    let full = TILE as f32;
    let material = materials.add(PaperMaterial {
        params: PaperParams {
            grid: Vec4::new(
                1.0 / (cols as f32 * full),
                1.0 / (rows as f32 * full),
                CELL_PX,
                dpr,
            ),
            label: label_size.extend(0.0).extend(0.0),
        },
        mask: images.add(mask),
        label: images.add(label),
    });
    let entity = commands
        .spawn((
            Mesh2d(meshes.add(paper_mesh(&set, cols, rows))),
            MeshMaterial2d(material),
            Transform::from_xyz(0.0, 0.0, -300.0),
        ))
        .id();
    commands.insert_resource(Paper {
        entity,
        cols,
        rows,
        sat,
    });
}

/// Quads (world coordinates) over every run of undrawn z 8 tiles, plus a frame around the
/// pyramid far wider than any view: zoomed all the way out on a tall phone, the view is several
/// times the drawn area's height.
fn paper_mesh(set: &TileSet, cols: u32, rows: u32) -> Mesh {
    let s = TILE as f32;
    let mut quads: Vec<Rect> = Vec::new();
    for y in 0..rows {
        let mut x = 0;
        while x < cols {
            if set.has(MAX_Z, x, y) {
                x += 1;
                continue;
            }
            let x0 = x;
            while x < cols && !set.has(MAX_Z, x, y) {
                x += 1;
            }
            quads.push(Rect::new(
                x0 as f32 * s,
                -((y + 1) as f32) * s,
                x as f32 * s,
                -(y as f32) * s,
            ));
        }
    }
    let inner = Rect::new(0.0, -(rows as f32) * s, cols as f32 * s, 0.0);
    let outer = inner.inflate(inner.width() * 4.0);
    quads.push(Rect::new(
        outer.min.x,
        inner.max.y,
        outer.max.x,
        outer.max.y,
    )); // north
    quads.push(Rect::new(
        outer.min.x,
        outer.min.y,
        outer.max.x,
        inner.min.y,
    )); // south
    quads.push(Rect::new(
        outer.min.x,
        inner.min.y,
        inner.min.x,
        inner.max.y,
    )); // west
    quads.push(Rect::new(
        inner.max.x,
        inner.min.y,
        outer.max.x,
        inner.max.y,
    )); // east

    let mut pos = Vec::with_capacity(quads.len() * 4);
    let mut idx = Vec::with_capacity(quads.len() * 6);
    for q in &quads {
        let i = pos.len() as u32;
        pos.extend([
            [q.min.x, q.min.y, 0.0],
            [q.max.x, q.min.y, 0.0],
            [q.max.x, q.max.y, 0.0],
            [q.min.x, q.max.y, 0.0],
        ]);
        idx.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    }
    let n = pos.len();
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 0.0, 1.0]; n]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32, 0.0]; n]);
    mesh.insert_indices(Indices::U32(idx));
    mesh
}
