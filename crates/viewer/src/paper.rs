//! The paper and the frame around the map (#129, #137).
//!
//! "Drawn" means a grid cell has a drawing: detail (z 8 tiles) or the low-zoom base layer
//! (#137), as [`TileSet::cell_drawn`] reads it from `manifest.txt`.
//!
//! * **Paper:** where a cell inside the map rectangle is not drawn yet, a faint cell grid with
//!   small registration ticks and an "em desenho" / "being drawn" note, instead of a flat void.
//!   The grid follows the cells of `docs/grid.md` (224 m = 896 px at z 8; the pyramid origin
//!   sits on a cell corner), with lines one physical pixel wide at every zoom; a coverage mask,
//!   one texel per cell sampled bilinearly, fades it out before it reaches a drawn cell. The
//!   note is a small RGBA image the shell renders with the system font at the device pixel
//!   ratio ([`crate::platform::undrawn_label`]), drawn 1:1 in screen pixels at the centre of
//!   every other undrawn cell once cells are big enough on screen. The paper mesh covers only
//!   the undrawn cells (merged into runs per row) and sits just above the tiles, so it hides
//!   the flat background colour that coarse tiles carry there. It is hidden whenever every
//!   cell in view is drawn, or the cells are too small on screen to show a grid (a summed-area
//!   table over the cells answers the first in O(1) per frame); the tiles' background is the
//!   same paper colour.
//! * **Feather:** where a drawn cell meets an undrawn one inside the rectangle, a thin strip
//!   ([`FeatherMaterial`]) fades the drawing into the paper over ~16 CSS px with a slightly
//!   deckled edge, so the drawing never ends in a hard rectangle. Where detail meets base
//!   there is no strip: the tiler already blends detail into base (`crates/tiler/src/base.rs`).
//! * **Frame** ([`FrameMaterial`]): at the outer edge of the map rectangle the map fades
//!   softly onto a dark "map table" with a faint grid, which reaches far past any view. Only
//!   a ring is shaded: a band just inside the rectangle's edge and everything outside it.

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::mesh::{Indices, Mesh2d, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat,
};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, MeshMaterial2d};

use crate::camera::CamState;
use crate::tiles::TileSet;
use crate::world::*;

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

/// The paper mesh, shown only while some cell in view is undrawn.
#[derive(Resource)]
pub struct Paper {
    entity: Entity,
}

/// Shows the paper only while some of the view is undrawn.
pub fn toggle(
    cam: Res<CamState>,
    set: Res<TileSet>,
    paper: Option<Res<Paper>>,
    mut q: Query<&mut Visibility>,
) {
    let Some(paper) = paper else { return };
    // the view, in cells of the map rectangle (pyramid y grows downwards)
    let r = cam.view_rect().intersect(set.bounds);
    let c = CELL_PX;
    let (x0, x1) = ((r.min.x / c).floor() as i32, (r.max.x / c).ceil() as i32);
    let (y0, y1) = ((-r.max.y / c).floor() as i32, (-r.min.y / c).ceil() as i32);
    // zoomed far out the grid and notes fade away (cells under 36 CSS px, see the shader):
    // the tiles' background alone is the same paper
    let tiny = CELL_PX / cam.scale < 36.0;
    let cells = ((x1 - x0).max(0) * (y1 - y0).max(0)) as u32;
    let undrawn = !tiny && set.drawn_cells(x0, y0, x1, y1) < cells;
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

/// The soft edge of the drawing: paper fading in over the last few px of drawn cells.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct FeatherMaterial {
    /// x: device pixel ratio; y: feather width, CSS px.
    #[uniform(0)]
    pub params: Vec4,
}

impl Material2d for FeatherMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/feather.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// Strip width inside a drawn cell, world px: 16 CSS px of feather down to 12 world px per
/// CSS px (cells then ~75 CSS px wide); further out the edge is too small to matter.
const FEATHER_WORLD: f32 = 192.0;

/// One strip inside every drawn cell side that faces an undrawn cell inside the map rectangle
/// (at the rectangle's edge the frame takes over). UV.x = distance from the edge (world px),
/// UV.y = position along the edge (world px, for the deckle).
fn feather_mesh(set: &TileSet) -> Mesh {
    let (cw, ch) = (set.cols as i32, set.rows as i32);
    let (c, w) = (CELL_PX, FEATHER_WORLD);
    let mut pos: Vec<[f32; 3]> = Vec::new();
    let mut uv: Vec<[f32; 2]> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    // corners in pyramid px (y down) with their (distance, along) uvs
    let mut quad = |p: [[f32; 2]; 4], t: [[f32; 2]; 4]| {
        let i = pos.len() as u32;
        for k in 0..4 {
            pos.push([p[k][0], -p[k][1], 0.0]);
            uv.push(t[k]);
        }
        idx.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    };
    let paper = |x: i32, y: i32| set.cell_in_rect(x, y) && !set.cell_drawn(x, y);
    for cy in 0..ch {
        for cx in 0..cw {
            if !set.cell_drawn(cx, cy) {
                continue;
            }
            let (x0, y0) = (cx as f32 * c, cy as f32 * c);
            let (x1, y1) = (x0 + c, y0 + c);
            if paper(cx - 1, cy) {
                quad(
                    [[x0, y0], [x0 + w, y0], [x0 + w, y1], [x0, y1]],
                    [[0.0, y0], [w, y0], [w, y1], [0.0, y1]],
                );
            }
            if paper(cx + 1, cy) {
                quad(
                    [[x1, y0], [x1 - w, y0], [x1 - w, y1], [x1, y1]],
                    [[0.0, y0], [w, y0], [w, y1], [0.0, y1]],
                );
            }
            if paper(cx, cy - 1) {
                quad(
                    [[x0, y0], [x1, y0], [x1, y0 + w], [x0, y0 + w]],
                    [[0.0, x0], [0.0, x1], [w, x1], [w, x0]],
                );
            }
            if paper(cx, cy + 1) {
                quad(
                    [[x0, y1], [x1, y1], [x1, y1 - w], [x0, y1 - w]],
                    [[0.0, x0], [0.0, x1], [w, x1], [w, x0]],
                );
            }
        }
    }
    mesh_of(pos, uv, idx)
}

fn mesh_of(pos: Vec<[f32; 3]>, uv: Vec<[f32; 2]>, idx: Vec<u32>) -> Mesh {
    let n = pos.len();
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 0.0, 1.0]; n]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_indices(Indices::U32(idx));
    mesh
}

/// Quads (world coordinates) as one mesh, no uvs.
pub fn quads_mesh(quads: &[Rect]) -> Mesh {
    let mut pos = Vec::with_capacity(quads.len() * 4);
    let mut idx = Vec::with_capacity(quads.len() * 6);
    for q in quads {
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
    mesh_of(pos, vec![[0.0f32, 0.0]; n], idx)
}

/// The map table around the rectangle.
#[derive(ShaderType, Debug, Clone, Copy)]
pub struct FrameParams {
    /// The map rectangle in pyramid px (y down): x0, y0, x1, y1.
    pub rect: Vec4,
    /// x: device pixel ratio; y: cell size, px; z: fade width, world px (kept between 48 and
    /// 200 CSS px on screen by the shader); w: widest fade, world px.
    pub p: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct FrameMaterial {
    #[uniform(0)]
    pub params: FrameParams,
}

impl Material2d for FrameMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/frame.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// The fade from the map onto the table, world px (about 1.2 cells), kept between 48 and 200
/// CSS px on screen by the shader.
const FRAME_FADE_WORLD: f32 = 1075.0;
/// Widest the fade can get, world px: the frame mesh starts this far inside the rectangle.
const FRAME_BAND_WORLD: f32 = 2.0 * CELL_PX;

/// A ring: a band [`FRAME_BAND_WORLD`] wide just inside the rectangle, and a margin outside
/// it far wider than any view (zoomed all the way out on a tall phone, the view is several
/// times the rectangle's height).
fn frame_mesh(rect: Rect) -> Mesh {
    let inner = rect.inflate(-FRAME_BAND_WORLD);
    let outer = rect.inflate(rect.width() * 4.0);
    quads_mesh(&[
        Rect::new(outer.min.x, inner.max.y, outer.max.x, outer.max.y), // north
        Rect::new(outer.min.x, outer.min.y, outer.max.x, inner.min.y), // south
        Rect::new(outer.min.x, inner.min.y, inner.min.x, inner.max.y), // west
        Rect::new(inner.max.x, inner.min.y, outer.max.x, inner.max.y), // east
    ])
}

#[allow(clippy::too_many_arguments)]
pub fn setup(
    mut commands: Commands,
    set: Res<TileSet>,
    windows: Query<&Window>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<PaperMaterial>>,
    mut feathers: ResMut<Assets<FeatherMaterial>>,
    mut frames: ResMut<Assets<FrameMaterial>>,
) {
    let (cols, rows) = (set.cols, set.rows);
    let mut data = vec![0u8; (cols * rows) as usize];
    for y in 0..rows {
        for x in 0..cols {
            if set.cell_drawn(x as i32, y as i32) {
                data[(y * cols + x) as usize] = 255;
            }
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

    let material = materials.add(PaperMaterial {
        params: PaperParams {
            grid: Vec4::new(
                1.0 / (cols as f32 * CELL_PX),
                1.0 / (rows as f32 * CELL_PX),
                CELL_PX,
                dpr,
            ),
            label: label_size.extend(0.0).extend(0.0),
        },
        mask: images.add(mask),
        label: images.add(label),
    });
    // just above the tiles (z -100 and below): it hides the background colour coarse tiles
    // carry over undrawn cells
    let entity = commands
        .spawn((
            Mesh2d(meshes.add(paper_mesh(&set))),
            MeshMaterial2d(material),
            Transform::from_xyz(0.0, 0.0, -60.0),
        ))
        .id();
    // the feather lies inside drawn cells, the paper over undrawn ones: no overlap
    commands.spawn((
        Mesh2d(meshes.add(feather_mesh(&set))),
        MeshMaterial2d(feathers.add(FeatherMaterial {
            params: Vec4::new(dpr, 16.0, 0.0, 0.0),
        })),
        Transform::from_xyz(0.0, 0.0, -50.0),
    ));
    // the frame over both, under the sprites (z 10)
    let b = set.bounds;
    commands.spawn((
        Mesh2d(meshes.add(frame_mesh(b))),
        MeshMaterial2d(frames.add(FrameMaterial {
            params: FrameParams {
                rect: Vec4::new(b.min.x, -b.max.y, b.max.x, -b.min.y),
                p: Vec4::new(dpr, CELL_PX, FRAME_FADE_WORLD, FRAME_BAND_WORLD),
            },
        })),
        Transform::from_xyz(0.0, 0.0, -40.0),
    ));
    commands.insert_resource(Paper { entity });
}

/// Quads (world coordinates) over every run of undrawn cells inside the map rectangle.
fn paper_mesh(set: &TileSet) -> Mesh {
    quads_mesh(&cell_runs(set, |x, y| {
        set.cell_in_rect(x, y) && !set.cell_drawn(x, y)
    }))
}

/// World rectangles over the cells where `pick(x, y)` holds, merged into runs along each row.
pub fn cell_runs(set: &TileSet, pick: impl Fn(i32, i32) -> bool) -> Vec<Rect> {
    let c = CELL_PX;
    let mut quads: Vec<Rect> = Vec::new();
    for y in 0..set.rows as i32 {
        let mut x = 0;
        while x < set.cols as i32 {
            if !pick(x, y) {
                x += 1;
                continue;
            }
            let x0 = x;
            while x < set.cols as i32 && pick(x, y) {
                x += 1;
            }
            quads.push(Rect::new(
                x0 as f32 * c,
                -((y + 1) as f32) * c,
                x as f32 * c,
                -(y as f32) * c,
            ));
        }
    }
    quads
}
