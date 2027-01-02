//! Viewport-driven deep-zoom tile streaming & living TileMaterial shader pipeline (#9, #135, #263).
//!
//! Every frame:
//! 1. take up to [`Params::uploads`] decoded color tiles from the shell and turn them into GPU
//!    textures (a per-frame upload budget, so arrivals never spike a frame);
//! 2. pick the pyramid level whose texels best match the screen's physical pixels, biased to
//!    the finer level once the first view is complete ([`auto_lod_bias`], #164);
//! 3. send the shell the color tiles still missing, most urgent first (`tileWant`);
//! 4. draw each on-screen tile (`TileMaterial` on a unit `Mesh2d` quad); where one is missing or
//!    still fading in, draw its nearest loaded ancestor underneath, and its loaded children above;
//! 5. evict least-recently-used tiles beyond the cache cap;
//! 6. once [`TileCache::first_full_sent`] is true, stream optional `aux/` (`x/`), night `e/`
//!    (only when `light.night_mix > 0.01`), and `fg/` (`DeviceTier::Standard` only) pyramids and
//!    sync `TileMaterial` / `FgMaterial` uniforms with [`Daylight`], [`SkyLayer`], and cursor hover.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::OnceLock;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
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
use bevy::window::PrimaryWindow;

use crate::camera::CamState;
use crate::light::Daylight;
use crate::platform::{
    DeviceTier, Params, aux_manifest, aux_take, aux_want, fg_manifest, fg_take, fg_want,
    night_manifest, night_take, night_want, reduced_motion, send_event, tile_take, tile_want,
};
use crate::sky::SkyLayer;
use crate::world::*;

/// Levels 0..=COARSE_Z are loaded at start and kept: 18 tiles (18 MiB) cover the whole map,
/// so every on-screen tile always has an ancestor to fall back on.
pub const COARSE_Z: u32 = 3;
/// Cross-fade of a newly arrived tile over its fallback.
pub const FADE_SECS: f32 = 0.15;
/// How far ahead (seconds of the current pan velocity) to prefetch.
const LOOKAHEAD_SECS: f32 = 0.6;
/// At most this many tiles in one request list.
const MAX_WANT: usize = 96;
/// Auxiliary and Night pyramids top out at WORLD_Z (z=8); z9 color tiles map onto z8 ancestors.
const AUX_MAX_Z: u32 = WORLD_Z;
/// Maximum cached foreground hero cutouts (`standard` tier only).
const FG_CACHE_CAP: usize = 24;
/// Hero foreground cutout z-order: above beach sprites (-78/-77.9) and tide (-80), under sky-ground (-75).
const FG_Z: f32 = -76.0;
/// Neutral ground `aux` texel `[R=128, G=128, B=rough4, A=255]` (`cls=0`, `rough=4`, no puddle/glass).
const AUX_FALLBACK_PX: [u8; 4] = [128, 128, 4 << 2, 255];

/// Per-aux-tile feature bitmask recorded during `downsample_semantic_64_with_flags` so static
/// tiles without animated features don't advance `tile_clock` at 60 Hz.
const AUX_FLAG_WATER: u8 = 1 << 0;
const AUX_FLAG_FOLIAGE: u8 = 1 << 1;
const AUX_FLAG_PUDDLE: u8 = 1 << 2;
const AUX_FLAG_GLASS: u8 = 1 << 3;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TileKey {
    pub z: u32,
    pub x: u32,
    pub y: u32,
}

/// Tiles that exist, from `manifest.txt` (handed over by `web/loader.js`), and which grid
/// cells have a drawing: detail (a z 8 tile) or the low-zoom base layer (#137, the `# base`
/// comment lines the tiler writes at the top of the manifest).
#[derive(Resource, Debug)]
pub struct TileSet {
    have: HashSet<TileKey>,
    /// Precomputed coarse tiles (`z <= COARSE_Z`) overlapping `bounds`, sorted by `(z, y, x)`.
    coarse: Vec<TileKey>,
    /// The map rectangle (world coordinates; the manifest's `# rect` line, or the whole
    /// pyramid): pan and zoom limits, and where the frame starts (`paper.rs`).
    pub bounds: Rect,
    /// Grid cells over the pyramid, [`CELL_PX`] square from its origin.
    pub cols: u32,
    pub rows: u32,
    /// Per cell: bit 0 detail, bit 1 base.
    cells: Vec<u8>,
    /// `sat[y * (cols + 1) + x]` = drawn cells in columns `< x`, rows `< y`.
    sat: Vec<u32>,
}

impl TileSet {
    pub fn has(&self, z: u32, x: u32, y: u32) -> bool {
        self.have.contains(&TileKey { z, x, y })
    }

    /// Whether grid cell (`cx`, `cy`) has detail.
    fn cell_detail(&self, cx: u32, cy: u32) -> bool {
        let (c, t) = (CELL_PX as u32, TILE);
        let inside = |c0: u32| (c0 * c).div_ceil(t)..((c0 + 1) * c) / t;
        inside(cx).any(|x| inside(cy).any(|y| self.has(WORLD_Z, x, y)))
    }

    /// Whether grid cell (`cx`, `cy`) is drawn: detail or base.
    pub fn cell_drawn(&self, cx: i32, cy: i32) -> bool {
        self.cell_bits(cx, cy) != 0
    }

    /// Whether cell (`cx`, `cy`) lies inside the map rectangle.
    pub fn cell_in_rect(&self, cx: i32, cy: i32) -> bool {
        let p = Vec2::new(cx as f32 + 0.5, -(cy as f32 + 0.5)) * CELL_PX;
        self.bounds.contains(p)
    }

    fn cell_bits(&self, cx: i32, cy: i32) -> u8 {
        if cx < 0 || cy < 0 || cx as u32 >= self.cols || cy as u32 >= self.rows {
            return 0;
        }
        self.cells[(cy as u32 * self.cols + cx as u32) as usize]
    }

    /// Drawn cells in columns `x0..x1`, rows `y0..y1` (clamped to the grid), in O(1).
    pub fn drawn_cells(&self, x0: i32, y0: i32, x1: i32, y1: i32) -> u32 {
        let cx = |v: i32| v.clamp(0, self.cols as i32) as usize;
        let cy = |v: i32| v.clamp(0, self.rows as i32) as usize;
        let (x0, x1, y0, y1) = (cx(x0), cx(x1), cy(y0), cy(y1));
        if x1 <= x0 || y1 <= y0 {
            return 0;
        }
        let w = self.cols as usize + 1;
        let at = |x: usize, y: usize| self.sat[y * w + x];
        at(x1, y1) + at(x0, y0) - at(x0, y1) - at(x1, y0)
    }

    /// Whether any drawn cell touches a world rectangle (sharing more than an edge).
    pub fn any_drawn(&self, r: Rect) -> bool {
        let c = CELL_PX;
        let x0 = (r.min.x / c).floor() as i32;
        let x1 = (r.max.x / c).ceil() as i32;
        let y0 = (-r.max.y / c).floor() as i32;
        let y1 = (-r.min.y / c).ceil() as i32;
        self.drawn_cells(x0, y0, x1, y1) > 0
    }

    /// Whether every cell under a world rectangle is drawn, in O(1).
    pub fn rect_drawn(&self, r: Rect) -> bool {
        let c = CELL_PX;
        let x0 = (r.min.x / c).floor() as i32;
        let x1 = (r.max.x / c).ceil() as i32;
        let y0 = (-r.max.y / c).floor() as i32;
        let y1 = (-r.min.y / c).ceil() as i32;
        if x1 <= x0 || y1 <= y0 {
            return true;
        }
        if x0 < 0 || y0 < 0 || x1 > self.cols as i32 || y1 > self.rows as i32 {
            return false;
        }
        let needed = (x1 - x0) as u32 * (y1 - y0) as u32;
        self.drawn_cells(x0, y0, x1, y1) == needed
    }

    /// Share of `r` covered by drawn cells (detail or base), and the centre of that drawn part.
    pub fn drawn_in(&self, r: Rect) -> (f32, Option<Vec2>) {
        if r.width() <= 0.0 || r.height() <= 0.0 {
            return (0.0, None);
        }
        let c = CELL_PX;
        let (x0, x1) = (
            (r.min.x / c).floor().max(0.0) as i32,
            ((r.max.x / c).ceil().max(0.0) as i32).min(self.cols as i32),
        );
        let (y0, y1) = (
            (-r.max.y / c).floor().max(0.0) as i32,
            ((-r.min.y / c).ceil().max(0.0) as i32).min(self.rows as i32),
        );
        let drawn = self.drawn_cells(x0, y0, x1, y1);
        if drawn == 0 {
            return (0.0, None);
        }
        let all_in_grid = r.min.x >= 0.0
            && r.max.x <= self.cols as f32 * c
            && -r.max.y >= 0.0
            && -r.min.y <= self.rows as f32 * c;
        if all_in_grid && drawn == (x1 - x0) as u32 * (y1 - y0) as u32 {
            return (1.0, Some(r.center()));
        }
        let (mut area, mut sum) = (0.0, Vec2::ZERO);
        for y in y0..y1 {
            for x in x0..x1 {
                if !self.cell_drawn(x, y) {
                    continue;
                }
                let cell = Rect::new(
                    x as f32 * c,
                    -(y as f32 + 1.0) * c,
                    (x as f32 + 1.0) * c,
                    -(y as f32) * c,
                );
                let o = cell.intersect(r);
                let s = o.size();
                if s.x > 0.0 && s.y > 0.0 {
                    area += s.x * s.y;
                    sum += o.center() * s.x * s.y;
                }
            }
        }
        let total = (r.width() * r.height()).max(1.0);
        (area / total, (area > 0.0).then(|| sum / area))
    }

    pub fn parse(text: &str) -> Self {
        let mut have = HashSet::new();
        let mut rect: Option<[i64; 4]> = None;
        let mut base: Vec<[i64; 4]> = Vec::new();
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix('#') {
                let mut it = rest.split_whitespace();
                let kind = it.next();
                let v: Vec<i64> = it.filter_map(|v| v.parse().ok()).collect();
                if let (Some(k @ ("rect" | "base")), &[x0, y0, x1, y1]) = (kind, v.as_slice()) {
                    if k == "rect" {
                        rect = Some([x0, y0, x1, y1]);
                    } else {
                        base.push([x0, y0, x1, y1]);
                    }
                }
                continue;
            }
            let mut it = line.split_whitespace().map(|v| v.parse::<u32>());
            let (Some(Ok(z)), Some(Ok(x)), Some(Ok(y))) = (it.next(), it.next(), it.next()) else {
                continue;
            };
            if z > MAX_Z {
                continue;
            }
            have.insert(TileKey { z, x, y });
        }
        let (w, h) = itaverso_shared::pyramid::CANVAS_PX;
        let (cols, rows) = (
            (w as f32 / CELL_PX).ceil() as u32,
            (h as f32 / CELL_PX).ceil() as u32,
        );
        let bounds = rect.map_or_else(pyramid_rect, |[x0, y0, x1, y1]| {
            let c = CELL_PX;
            Rect::new(
                x0 as f32 * c,
                -(y1 as f32) * c,
                x1 as f32 * c,
                -(y0 as f32) * c,
            )
        });
        let mut coarse: Vec<TileKey> = have
            .iter()
            .copied()
            .filter(|k| k.z <= COARSE_Z && overlaps(k.rect(), bounds))
            .collect();
        coarse.sort_unstable_by_key(|k| (k.z, k.y, k.x));
        let mut set = Self {
            have,
            coarse,
            bounds,
            cols,
            rows,
            cells: vec![0; (cols * rows) as usize],
            sat: Vec::new(),
        };
        for cy in 0..rows {
            for cx in 0..cols {
                if set.cell_detail(cx, cy) {
                    set.cells[(cy * cols + cx) as usize] |= 1;
                }
            }
        }
        for [x0, y0, x1, y1] in base {
            for cy in y0.max(0)..y1.min(rows as i64) {
                for cx in x0.max(0)..x1.min(cols as i64) {
                    set.cells[(cy as u32 * cols + cx as u32) as usize] |= 2;
                }
            }
        }
        let w = cols as usize + 1;
        let mut sat = vec![0u32; w * (rows as usize + 1)];
        for y in 0..rows as usize {
            for x in 0..cols as usize {
                let d = (set.cells[y * cols as usize + x] != 0) as u32;
                sat[(y + 1) * w + x + 1] =
                    d + sat[y * w + x + 1] + sat[(y + 1) * w + x] - sat[y * w + x];
            }
        }
        set.sat = sat;
        set
    }
}

impl TileKey {
    pub fn parent(self) -> Option<TileKey> {
        (self.z > 0).then(|| TileKey {
            z: self.z - 1,
            x: self.x / 2,
            y: self.y / 2,
        })
    }
    fn children(self) -> impl Iterator<Item = TileKey> {
        (0..4u32)
            .filter(move |_| self.z < MAX_Z)
            .map(move |i| TileKey {
                z: self.z + 1,
                x: self.x * 2 + i % 2,
                y: self.y * 2 + i / 2,
            })
    }
    pub fn world_size(self) -> f32 {
        tile_world_size(self.z)
    }
    pub fn rect(self) -> Rect {
        let s = self.world_size();
        Rect::new(
            self.x as f32 * s,
            -(self.y as f32 + 1.0) * s,
            (self.x as f32 + 1.0) * s,
            -(self.y as f32) * s,
        )
    }
}

/// Optional sparse tile set parsed from `aux/`, `e/`, or `fg/` manifests (#262, #263).
#[derive(Debug, Default)]
pub struct LayerSet {
    have: HashSet<TileKey>,
    levels: Vec<u32>,
    coarse: Vec<TileKey>,
}

impl LayerSet {
    pub fn parse(text: &str, max_z: u32) -> Self {
        let mut have = HashSet::new();
        let mut levels = BTreeSet::new();
        for line in text.lines() {
            if line.trim_start().starts_with('#') {
                continue;
            }
            let mut it = line.split_whitespace().map(|v| v.parse::<u32>());
            let (Some(Ok(z)), Some(Ok(x)), Some(Ok(y))) = (it.next(), it.next(), it.next()) else {
                continue;
            };
            if z > max_z {
                continue;
            }
            have.insert(TileKey { z, x, y });
            levels.insert(z);
        }
        let mut coarse: Vec<TileKey> = have.iter().copied().filter(|k| k.z <= COARSE_Z).collect();
        coarse.sort_unstable_by_key(|k| (k.z, k.y, k.x));
        Self {
            have,
            levels: levels.into_iter().collect(),
            coarse,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.have.is_empty()
    }

    pub fn has(&self, k: TileKey) -> bool {
        self.have.contains(&k)
    }

    pub fn target_level(&self, color_z: u32) -> Option<u32> {
        self.levels.iter().copied().rev().find(|&z| z <= color_z)
    }
}

/// Resolves the sub-rectangle `(offset_x, offset_y, scale)` inside an ancestor `layer` tile
/// (`layer.z <= tile.z`) covered by `tile`. Returns `(0.0, 0.0, 1.0)` when equal.
pub fn map_layer_uv(tile: TileKey, layer: TileKey) -> Vec3 {
    if tile.z <= layer.z {
        return Vec3::new(0.0, 0.0, 1.0);
    }
    let dz = tile.z - layer.z;
    if (tile.x >> dz) != layer.x || (tile.y >> dz) != layer.y {
        return Vec3::new(0.0, 0.0, 1.0);
    }
    let scale = 1.0 / (1u32 << dz) as f32;
    let dx = tile.x - (layer.x << dz);
    let dy = tile.y - (layer.y << dz);
    Vec3::new(dx as f32 * scale, dy as f32 * scale, scale)
}

/// Downsamples an opaque `aux/` RGBA buffer (`cls = B[7:5]`) to a `64 x 64` CPU lookup grid
/// and records a 1-byte bitmask of animated features (water, foliage, puddle, window glass).
fn downsample_semantic_64_with_flags(w: u32, h: u32, px: &[u8]) -> (Box<[u8; 4096]>, u8) {
    let mut grid = Box::new([0u8; 4096]);
    if w == 0 || h == 0 || px.len() < (w as usize * h as usize * 4) {
        return (grid, 0);
    }
    let mut flags = 0u8;
    for c in px.as_chunks::<4>().0 {
        let b = c[2];
        let cls = (b >> 5) & 7;
        if cls == 1 {
            flags |= AUX_FLAG_WATER;
        } else if cls == 3 {
            flags |= AUX_FLAG_FOLIAGE;
        }
        if (b & 0b10) != 0 {
            flags |= AUX_FLAG_PUDDLE;
        }
        if (b & 0b01) != 0 {
            flags |= AUX_FLAG_GLASS;
        }
        if flags == (AUX_FLAG_WATER | AUX_FLAG_FOLIAGE | AUX_FLAG_PUDDLE | AUX_FLAG_GLASS) {
            break;
        }
    }
    for row in 0..64u32 {
        let sy = ((row * h + h / 2) / 64).min(h - 1) as usize;
        for col in 0..64u32 {
            let sx = ((col * w + w / 2) / 64).min(w - 1) as usize;
            let idx = (sy * w as usize + sx) * 4 + 2;
            grid[(row * 64 + col) as usize] = (px[idx] >> 5) & 7;
        }
    }
    (grid, flags)
}

/// Downsamples an opaque `aux/` RGBA buffer (`cls = B[7:5]`) to a `64 x 64` CPU lookup grid.
#[cfg(test)]
pub fn downsample_semantic_64(w: u32, h: u32, px: &[u8]) -> Box<[u8; 4096]> {
    downsample_semantic_64_with_flags(w, h, px).0
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

const LIN_TO_SRGB_STEPS: usize = 1024;

struct PremultiplyTables {
    srgb_to_lin: [f32; 256],
    /// 1D `linear_to_srgb(t^2) * 255` LUT indexed by `sqrt(lin)` (`1025` entries, ~4 KB, 64x fewer `powf`s).
    sqrt_to_srgb255: Box<[f32; LIN_TO_SRGB_STEPS + 1]>,
}

fn premultiply_tables() -> &'static PremultiplyTables {
    static TABLES: OnceLock<PremultiplyTables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut srgb_to_lin = [0.0f32; 256];
        for (i, lin) in srgb_to_lin.iter_mut().enumerate() {
            *lin = srgb_to_linear(i as f32 / 255.0);
        }
        let mut sqrt_to_srgb255 = vec![0.0f32; LIN_TO_SRGB_STEPS + 1].into_boxed_slice();
        for (i, out) in sqrt_to_srgb255.iter_mut().enumerate() {
            let s = i as f32 / LIN_TO_SRGB_STEPS as f32;
            *out = linear_to_srgb(s * s) * 255.0;
        }
        PremultiplyTables {
            srgb_to_lin,
            sqrt_to_srgb255: sqrt_to_srgb255.try_into().expect("1025 f32s"),
        }
    })
}

#[inline]
fn linear_to_srgb_u8(lin: f32, lut: &[f32; LIN_TO_SRGB_STEPS + 1]) -> u8 {
    if lin <= 0.0031308 {
        return (lin * (12.92 * 255.0)).round() as u8;
    }
    if lin >= 1.0 {
        return 255;
    }
    let t = lin.sqrt() * LIN_TO_SRGB_STEPS as f32;
    let idx = (t as usize).min(LIN_TO_SRGB_STEPS - 1);
    let frac = t - idx as f32;
    let v = lut[idx] + (lut[idx + 1] - lut[idx]) * frac;
    v.clamp(0.0, 255.0).round() as u8
}

/// Converts unpremultiplied sRGB RGBA8 bytes into linear-premultiplied sRGB RGBA8 bytes
/// so `BlendFactor::One / OneMinusSrcAlpha` avoids dark/bright fringes along cutout edges.
pub fn premultiply_srgb_rgba(px: &mut [u8]) {
    let mut tables: Option<&'static PremultiplyTables> = None;
    for c in px.as_chunks_mut::<4>().0 {
        let a = c[3];
        if a == 0 {
            c[0] = 0;
            c[1] = 0;
            c[2] = 0;
        } else if a < 255 {
            let t = *tables.get_or_insert_with(premultiply_tables);
            let af = f32::from(a) * (1.0 / 255.0);
            c[0] = linear_to_srgb_u8(t.srgb_to_lin[usize::from(c[0])] * af, &t.sqrt_to_srgb255);
            c[1] = linear_to_srgb_u8(t.srgb_to_lin[usize::from(c[1])] * af, &t.sqrt_to_srgb255);
            c[2] = linear_to_srgb_u8(t.srgb_to_lin[usize::from(c[2])] * af, &t.sqrt_to_srgb255);
        }
    }
}

/// Unified tile material (#263): strictly 3 textures + 1 sampler (`color_tex`, `aux_tex`,
/// `lightmap_tex`) for WebGL2 compatibility.
#[derive(ShaderType, Debug, Clone, Copy, Default, PartialEq)]
pub struct TileParams {
    /// rgb: linear daylight tint; w: fade-in alpha (0..1).
    pub tint_alpha: Vec4,
    /// xy: aux sub-rect UV offset; z: aux UV scale; w: 1.0 if real aux bound else 0.0.
    pub aux_uv: Vec4,
    /// xy: night sub-rect UV offset; z: night UV scale; w: 1.0 if real night bound else 0.0.
    pub night_uv: Vec4,
    /// xyz: camera/tile-space `L_cam`; w: daytime `sun_factor` (0..1).
    pub sun: Vec4,
    /// x: `night_mix` (0..1); y: `rain_mm_h`; z: `wind_ms`; w: wrapped shader clock (`0.0` reduced motion).
    pub env: Vec4,
    /// xy: cursor world pos; z: hovered class (`0..7`, `< 0` inactive); w: quality (`1.0` std, `0.0` low).
    pub hover: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct TileMaterial {
    #[uniform(0)]
    pub params: TileParams,
    #[texture(1)]
    #[sampler(2)]
    pub color_tex: Handle<Image>,
    #[texture(3)]
    pub aux_tex: Handle<Image>,
    #[texture(4)]
    pub lightmap_tex: Handle<Image>,
}

impl Material2d for TileMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/tile.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

#[derive(ShaderType, Debug, Clone, Copy, Default, PartialEq)]
pub struct FgParams {
    /// rgb: linear daylight tint; w: fade-in alpha (0..1).
    pub tint_alpha: Vec4,
    /// xy: night sub-rect UV offset; z: night UV scale; w: 1.0 if real night bound else 0.0.
    pub night_uv: Vec4,
    /// xy: cursor world pos; z: hover active (`>= 0.0`, `< 0.0` inactive); w: `night_mix` (0..1).
    pub hover: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct FgMaterial {
    #[uniform(0)]
    pub params: FgParams,
    #[texture(1)]
    #[sampler(2)]
    pub color_tex: Handle<Image>,
    #[texture(3)]
    pub lightmap_tex: Handle<Image>,
}

impl Material2d for FgMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/fg.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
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

/// Shared unit quad mesh (UV top-left `(0, 0)` to bottom-right `(1, 1)`) and fallback textures.
#[derive(Resource)]
pub struct TileLayerAssets {
    pub quad: Handle<Mesh>,
    pub fallback_aux: Handle<Image>,
    pub fallback_night: Handle<Image>,
}

fn unit_tile_mesh() -> Mesh {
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

pub fn setup_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut fallback_aux = Image::new(
        Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        AUX_FALLBACK_PX.to_vec(),
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    fallback_aux.sampler = ImageSampler::nearest();

    let fallback_night = Image::new(
        Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        vec![0, 0, 0, 255],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );

    commands.insert_resource(TileLayerAssets {
        quad: meshes.add(unit_tile_mesh()),
        fallback_aux: images.add(fallback_aux),
        fallback_night: images.add(fallback_night),
    });

    commands.insert_resource(AuxNightCaches {
        aux_set: LayerSet::parse(&aux_manifest(), AUX_MAX_Z),
        night_set: LayerSet::parse(&night_manifest(), AUX_MAX_Z),
        fg_set: LayerSet::parse(&fg_manifest(), AUX_MAX_Z),
        aux: LayerTileCache::default(),
        night: LayerTileCache::default(),
        fg: HashMap::new(),
        fg_sent: Vec::new(),
        visible_rect: Rect::default(),
        visible_center: Vec2::ZERO,
        visible_z: 0,
        last_layer_key: None,
    });
}

struct Entry {
    _image: Handle<Image>,
    entity: Entity,
    material: Handle<TileMaterial>,
    arrived: f64,
    last_used: u64,
    pinned: bool,
    visible: bool,
    cur_alpha: f32,
    last_aux: Option<TileKey>,
    last_night: Option<TileKey>,
    last_params: TileParams,
}

struct LayerEntry {
    image: Handle<Image>,
    last_used: u64,
    pinned: bool,
    sem64: Option<Box<[u8; 4096]>>,
    aux_flags: u8,
}

#[derive(Default)]
struct LayerTileCache {
    entries: HashMap<TileKey, LayerEntry>,
    sent: Vec<u32>,
}

struct FgEntry {
    _image: Handle<Image>,
    entity: Entity,
    material: Handle<FgMaterial>,
    arrived: f64,
    last_used: u64,
    visible: bool,
    last_night: Option<TileKey>,
    last_params: FgParams,
}

#[derive(Resource, Default)]
pub struct AuxNightCaches {
    aux_set: LayerSet,
    night_set: LayerSet,
    fg_set: LayerSet,
    aux: LayerTileCache,
    night: LayerTileCache,
    fg: HashMap<TileKey, FgEntry>,
    fg_sent: Vec<u32>,
    visible_rect: Rect,
    visible_center: Vec2,
    visible_z: u32,
    last_layer_key: Option<(u32, Vec2, Vec2, bool, bool)>,
}

#[derive(Resource, Default)]
pub struct TileCache {
    entries: HashMap<TileKey, Entry>,
    frame: u64,
    /// Request list last sent to the shell.
    sent: Vec<u32>,
    last_center: Option<Vec2>,
    last_scale: f32,
    last_viewport: Vec2,
    last_dpr: f32,
    any_fading: bool,
    last_blank: usize,
    /// Smoothed camera velocity (world px / s) and zoom rate (d ln scale / s).
    velocity: Vec2,
    zoom_rate: f32,
    pub level: u32,
    pub wanted: usize,
    pub loaded_wanted: usize,
    pub visible: usize,
    pub evicted_total: u64,
    /// Tiles received from the shell and uploaded.
    pub requested_total: u64,
    pub uploaded_bytes: u64,
    first_tile_sent: bool,
    pub first_full_sent: bool,
    /// Bench metric (#135): frames with a blank tile, after the first full view / in total.
    pub blank_frames: u64,
    pub blank_frames_total: u64,
    pub frames_after_full: u64,
    /// Requests the shell still has to serve (last list length).
    pub pending: usize,
    last_jump_seq: u64,
    jump_complete_sent: bool,
}

#[derive(Default)]
pub struct StreamScratch {
    visible: Vec<TileKey>,
    order: Vec<TileKey>,
    roots: Vec<TileKey>,
    tmp: Vec<TileKey>,
    seen: HashSet<TileKey>,
    want: Vec<u32>,
    show: HashMap<TileKey, f32>,
    lru: Vec<(u64, TileKey)>,
}

#[derive(Default)]
pub struct SyncScratch {
    need: Vec<TileKey>,
    order: Vec<TileKey>,
    seen: HashSet<TileKey>,
    want: Vec<u32>,
    active_fg: HashSet<TileKey>,
    bump_aux: Vec<TileKey>,
    bump_night: Vec<TileKey>,
    lru: Vec<(u64, TileKey)>,
}

impl TileCache {
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    fn loaded(&self, k: &TileKey) -> bool {
        self.entries.contains_key(k)
    }
}

pub fn auto_lod_bias(dpr: f32) -> f32 {
    if dpr >= 2.5 { 0.2 } else { 0.45 }
}

pub fn choose_level(cam: &CamState, bias: f32) -> u32 {
    let k = (cam.world_per_physical_px().log2() - bias + 0.5).floor();
    (WORLD_Z as i32 - k as i32).clamp(0, MAX_Z as i32) as u32
}

/// Existing tiles at level `z` touching `r`, nearest to `c` first.
fn tiles_in_into(set: &TileSet, z: u32, r: Rect, c: Vec2, out: &mut Vec<TileKey>) {
    out.clear();
    let s = tile_world_size(z);
    let (cols, rows) = itaverso_shared::pyramid::level_tiles(z as u8);
    let x0 = (r.min.x / s).floor().max(0.0) as u32;
    let x1 = ((r.max.x / s).ceil().max(0.0) as u32).min(cols);
    let y0 = (-r.max.y / s).floor().max(0.0) as u32;
    let y1 = ((-r.min.y / s).ceil().max(0.0) as u32).min(rows);
    for y in y0..y1 {
        for x in x0..x1 {
            let key = TileKey { z, x, y };
            if set.have.contains(&key) && overlaps(key.rect(), r) {
                out.push(key);
            }
        }
    }
    out.sort_unstable_by(|a, b| {
        a.rect()
            .center()
            .distance_squared(c)
            .total_cmp(&b.rect().center().distance_squared(c))
    });
}

/// Sparse layer tile coverage (`aux/`, `e/`, `fg/`), walking up to the finest existing ancestor.
fn cover_sparse_into(
    set: &LayerSet,
    z: u32,
    r: Rect,
    c: Vec2,
    seen: &mut HashSet<TileKey>,
    out: &mut Vec<TileKey>,
) {
    out.clear();
    if set.is_empty() {
        return;
    }
    let Some(tz) = set.target_level(z) else {
        return;
    };
    let s = tile_world_size(tz);
    let (cols, rows) = itaverso_shared::pyramid::level_tiles(tz as u8);
    let x0 = (r.min.x / s).floor().max(0.0) as u32;
    let x1 = ((r.max.x / s).ceil().max(0.0) as u32).min(cols);
    let y0 = (-r.max.y / s).floor().max(0.0) as u32;
    let y1 = ((-r.min.y / s).ceil().max(0.0) as u32).min(rows);

    seen.clear();
    for y in y0..y1 {
        for x in x0..x1 {
            let mut cur = Some(TileKey { z: tz, x, y });
            while let Some(k) = cur {
                if set.has(k) {
                    if seen.insert(k) {
                        out.push(k);
                    }
                    break;
                }
                cur = k.parent();
            }
        }
    }
    out.sort_unstable_by(|a, b| {
        a.rect()
            .center()
            .distance_squared(c)
            .total_cmp(&b.rect().center().distance_squared(c))
    });
}

#[cfg(test)]
fn cover_sparse(set: &LayerSet, z: u32, r: Rect, c: Vec2) -> Vec<TileKey> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    cover_sparse_into(set, z, r, c, &mut seen, &mut out);
    out
}

fn cover_into(
    set: &TileSet,
    z: u32,
    r: Rect,
    c: Vec2,
    roots: &mut Vec<TileKey>,
    out: &mut Vec<TileKey>,
) {
    fn walk(set: &TileSet, t: TileKey, z: u32, r: Rect, out: &mut Vec<TileKey>) {
        if t.z == z {
            out.push(t);
            return;
        }
        let mut gap = false;
        for ch in t.children() {
            let cr = ch.rect();
            if !overlaps(cr, r) {
                continue;
            }
            if set.have.contains(&ch) {
                walk(set, ch, z, r, out);
            } else if !gap && set.any_drawn(cr.intersect(r)) {
                gap = true;
            }
        }
        if gap {
            out.push(t);
        }
    }
    out.clear();
    tiles_in_into(set, 0, r, c, roots);
    for &t in roots.iter() {
        walk(set, t, z, r, out);
    }
    out.sort_unstable_by(|a, b| {
        a.rect()
            .center()
            .distance_squared(c)
            .total_cmp(&b.rect().center().distance_squared(c))
    });
}

#[cfg(test)]
fn cover(set: &TileSet, z: u32, r: Rect, c: Vec2) -> Vec<TileKey> {
    let mut roots = Vec::new();
    let mut out = Vec::new();
    cover_into(set, z, r, c, &mut roots, &mut out);
    out
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.min.x < b.max.x && b.min.x < a.max.x && a.min.y < b.max.y && b.min.y < a.max.y
}

fn spawn_tile_entity(
    commands: &mut Commands,
    assets: &TileLayerAssets,
    key: TileKey,
    material: Handle<TileMaterial>,
) -> Entity {
    let s = key.world_size() * 1.0002;
    commands
        .spawn((
            Mesh2d(assets.quad.clone()),
            MeshMaterial2d(material),
            Transform::from_translation(key.rect().center().extend(-100.0))
                .with_scale(Vec3::new(s, s, 1.0)),
            Visibility::Hidden,
            RenderLayers::layer(0),
        ))
        .id()
}

fn spawn_fg_entity(
    commands: &mut Commands,
    assets: &TileLayerAssets,
    key: TileKey,
    material: Handle<FgMaterial>,
) -> Entity {
    let s = key.world_size() * 1.0002;
    commands
        .spawn((
            Mesh2d(assets.quad.clone()),
            MeshMaterial2d(material),
            Transform::from_translation(key.rect().center().extend(FG_Z))
                .with_scale(Vec3::new(s, s, 1.0)),
            Visibility::Hidden,
            RenderLayers::layer(0),
        ))
        .id()
}

fn fade(now: f64, arrived: f64) -> f32 {
    if reduced_motion() {
        return 1.0;
    }
    let k = (((now - arrived) as f32) / FADE_SECS).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

#[allow(clippy::too_many_arguments)]
pub fn stream_tiles(
    mut commands: Commands,
    cam: Res<CamState>,
    params: Res<Params>,
    set: Res<TileSet>,
    time: Res<Time<Real>>,
    assets: Res<TileLayerAssets>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<TileMaterial>>,
    mut cache: ResMut<TileCache>,
    mut layers: ResMut<AuxNightCaches>,
    mut q: Query<(&mut Visibility, &mut Transform)>,
    mut scratch: Local<StreamScratch>,
) {
    cache.frame += 1;
    let frame = cache.frame;
    if cache.last_jump_seq != cam.jump_seq {
        cache.last_jump_seq = cam.jump_seq;
        cache.jump_complete_sent = false;
    }
    let layers = &mut *layers;
    let now = time.elapsed_secs_f64();
    let dt = time.delta_secs().max(1e-4);

    // 1. arrivals, within the per-frame upload budget
    let mut uploaded = false;
    for _ in 0..params.uploads {
        let Some(([z, x, y], w, h, px)) = tile_take() else {
            break;
        };
        let key = TileKey { z, x, y };
        if z > MAX_Z || cache.entries.contains_key(&key) {
            continue;
        }
        uploaded = true;
        cache.uploaded_bytes += px.len() as u64;
        let image = images.add(Image::new(
            Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            px,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        ));
        let initial_params = TileParams {
            tint_alpha: Vec4::new(1.0, 1.0, 1.0, 0.0),
            aux_uv: Vec4::new(0.0, 0.0, 1.0, 0.0),
            night_uv: Vec4::new(0.0, 0.0, 1.0, 0.0),
            sun: Vec4::Z,
            env: Vec4::ZERO,
            hover: Vec4::new(0.0, 0.0, -1.0, 1.0),
        };
        let material = materials.add(TileMaterial {
            params: initial_params,
            color_tex: image.clone(),
            aux_tex: assets.fallback_aux.clone(),
            lightmap_tex: assets.fallback_night.clone(),
        });
        let entity = spawn_tile_entity(&mut commands, &assets, key, material.clone());
        cache.requested_total += 1;
        cache.entries.insert(
            key,
            Entry {
                _image: image,
                entity,
                material,
                arrived: now,
                last_used: frame,
                pinned: z <= COARSE_Z,
                visible: false,
                cur_alpha: 0.0,
                last_aux: None,
                last_night: None,
                last_params: initial_params,
            },
        );
    }

    let cam_unchanged = cache.last_center == Some(cam.center)
        && cache.last_scale == cam.scale
        && cache.last_viewport == cam.viewport
        && cache.last_dpr == cam.dpr;

    // camera motion, smoothed, for the look-ahead
    if let Some(c) = cache.last_center {
        let v = (cam.center - c) / dt;
        let zr = (cam.scale / cache.last_scale.max(1e-6)).ln() / dt;
        let a = (dt * 8.0).min(1.0);
        cache.velocity = cache.velocity.lerp(v, a);
        cache.zoom_rate += (zr - cache.zoom_rate) * a;
    }
    cache.last_center = Some(cam.center);
    cache.last_scale = cam.scale;
    cache.last_viewport = cam.viewport;
    cache.last_dpr = cam.dpr;

    // 2. level and on-screen tiles (compute before idle fast-path so post-first_full_sent
    // auto_lod_bias upgrades are never skipped when `any_fading` is false, e.g. reduced motion)
    let bias = params.lod_bias.unwrap_or(if cache.first_full_sent {
        auto_lod_bias(cam.dpr)
    } else {
        0.0
    });
    let z = choose_level(&cam, bias);

    // Idle fast-path: nothing arrived, camera & DPR unchanged, level unchanged, no fades/jumps pending
    let cap = params.effective_tile_cache(cam.viewport.min_element());
    let jump_pending = cache.last_jump_seq != 0 && !cache.jump_complete_sent;
    if !uploaded
        && cam_unchanged
        && cache.level == z
        && !cache.any_fading
        && cache.first_full_sent
        && !jump_pending
        && !cam.moving
        && cache.velocity.length_squared() < 1e-2
        && cache.zoom_rate.abs() < 1e-2
        && cache.entries.len() <= cap
    {
        cache.frames_after_full += 1;
        if cache.last_blank > 0 {
            cache.blank_frames_total += 1;
            cache.blank_frames += 1;
        }
        return;
    }

    cache.level = z;
    let view = cam.view_rect();
    let c = cam.center;
    layers.visible_rect = view;
    layers.visible_center = c;
    layers.visible_z = z;
    let scratch = &mut *scratch;
    cover_into(&set, z, view, c, &mut scratch.roots, &mut scratch.visible);

    // 3. request list, most urgent first
    let s = tile_world_size(z);
    scratch.order.clear();
    scratch.order.extend_from_slice(&scratch.visible);
    scratch
        .order
        .extend(set.coarse.iter().copied().filter(|k| k.z <= z));
    cover_into(
        &set,
        z,
        view.inflate(s),
        c,
        &mut scratch.roots,
        &mut scratch.tmp,
    );
    scratch.order.extend_from_slice(&scratch.tmp);
    if cam.moving && cache.velocity.length() > cam.scale * 30.0 {
        let ahead =
            Rect::from_center_size(view.center() + cache.velocity * LOOKAHEAD_SECS, view.size());
        cover_into(
            &set,
            z,
            ahead.inflate(s * 0.5),
            ahead.center(),
            &mut scratch.roots,
            &mut scratch.tmp,
        );
        scratch.order.extend_from_slice(&scratch.tmp);
    }
    if cache.zoom_rate > 0.2 && z > 0 {
        cover_into(
            &set,
            z - 1,
            view.inflate(s),
            c,
            &mut scratch.roots,
            &mut scratch.tmp,
        );
        scratch.order.extend_from_slice(&scratch.tmp);
    }
    scratch.seen.clear();
    scratch.want.clear();
    for &k in &scratch.order {
        if !scratch.seen.insert(k) {
            continue;
        }
        if let Some(e) = cache.entries.get_mut(&k) {
            e.last_used = frame;
        } else if scratch.want.len() < MAX_WANT * 3 {
            scratch.want.extend([k.z, k.x, k.y]);
        }
    }
    if scratch.want != cache.sent {
        tile_want(&scratch.want);
        cache.pending = scratch.want.len() / 3;
        cache.sent.clear();
        cache.sent.extend_from_slice(&scratch.want);
    }

    // 4. what to draw: on-screen tiles, plus fallbacks under the missing / fading ones
    scratch.show.clear();
    let mut loaded_wanted = 0;
    let mut blank = 0;
    let mut any_fading = false;
    for k in &scratch.visible {
        let mut covered = false;
        if let Some(e) = cache.entries.get(k) {
            loaded_wanted += 1;
            let a = fade(now, e.arrived);
            if a < 1.0 {
                any_fading = true;
            }
            scratch.show.insert(*k, a);
            if a >= 1.0 {
                continue;
            }
            covered = true;
        }
        let mut a = k.parent();
        let mut found = false;
        while let Some(p) = a {
            if cache.loaded(&p) {
                scratch.show.insert(p, 1.0);
                found = true;
                break;
            }
            a = p.parent();
        }
        let mut kids = 0;
        let mut kids_loaded = 0;
        for ch in k.children().filter(|ch| set.has(ch.z, ch.x, ch.y)) {
            kids += 1;
            if let Some(e) = cache.entries.get(&ch) {
                kids_loaded += 1;
                let ka = fade(now, e.arrived);
                if ka < 1.0 {
                    any_fading = true;
                }
                scratch.show.entry(ch).or_insert(ka);
            }
        }
        if !covered && !found && (kids == 0 || kids_loaded < kids) {
            blank += 1;
        }
    }
    cache.any_fading = any_fading;
    cache.last_blank = blank;
    let all_loaded = loaded_wanted == scratch.visible.len();
    cache.wanted = scratch.visible.len();
    cache.loaded_wanted = loaded_wanted;
    if blank > 0 {
        cache.blank_frames_total += 1;
    }
    if cache.first_full_sent {
        cache.frames_after_full += 1;
        if blank > 0 {
            cache.blank_frames += 1;
        }
    }

    if !cache.first_tile_sent && loaded_wanted > 0 {
        cache.first_tile_sent = true;
        send_event("first_tile", &format!("{{\"t\":{now:.3}}}"));
    }
    if !cache.first_full_sent && all_loaded {
        cache.first_full_sent = true;
        send_event(
            "viewport_complete",
            &format!("{{\"t\":{now:.3},\"tiles\":{}}}", scratch.visible.len()),
        );
    }
    if cache.last_jump_seq != 0 && !cache.jump_complete_sent && all_loaded {
        cache.jump_complete_sent = true;
        send_event(
            "view_complete",
            &format!(
                "{{\"t\":{now:.3},\"seq\":{},\"tiles\":{}}}",
                cache.last_jump_seq,
                scratch.visible.len()
            ),
        );
    }

    // draw order: current level on top, then children, then ancestors nearest first
    for (key, e) in cache.entries.iter_mut() {
        let Ok((mut vis, mut tf)) = q.get_mut(e.entity) else {
            continue;
        };
        let alpha = scratch.show.get(key).copied();
        e.visible = alpha.is_some();
        if e.visible {
            e.last_used = frame;
        }
        let v = if e.visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != v {
            *vis = v;
        }
        if let Some(a) = alpha {
            e.cur_alpha = a;
            let order = match key.z.cmp(&z) {
                std::cmp::Ordering::Equal => -100.0,
                std::cmp::Ordering::Greater => -101.0,
                std::cmp::Ordering::Less => -102.0 - (z - key.z) as f32,
            };
            if tf.translation.z != order {
                tf.translation.z = order;
            }
        }
    }
    cache.visible = scratch.show.len();

    // 5. LRU eviction above the memory cap
    if cache.entries.len() > cap {
        scratch.lru.clear();
        scratch.lru.extend(
            cache
                .entries
                .iter()
                .filter(|(_, e)| e.last_used != frame && !e.pinned)
                .map(|(k, e)| (e.last_used, *k)),
        );
        scratch.lru.sort_unstable_by_key(|x| x.0);
        let excess = cache.entries.len() - cap;
        for &(_, k) in scratch.lru.iter().take(excess) {
            if let Some(e) = cache.entries.remove(&k) {
                commands.entity(e.entity).despawn();
                cache.evicted_total += 1;
            }
        }
    }
}

fn find_loaded_ancestor(key: TileKey, layer: &LayerTileCache) -> Option<(TileKey, &LayerEntry)> {
    let mut cur = Some(TileKey {
        z: key.z.min(AUX_MAX_Z),
        x: if key.z > AUX_MAX_Z {
            key.x >> (key.z - AUX_MAX_Z)
        } else {
            key.x
        },
        y: if key.z > AUX_MAX_Z {
            key.y >> (key.z - AUX_MAX_Z)
        } else {
            key.y
        },
    });
    while let Some(k) = cur {
        if let Some(e) = layer.entries.get(&k) {
            return Some((k, e));
        }
        cur = k.parent();
    }
    None
}

fn lookup_hover_class(world: Vec2, aux: &LayerTileCache) -> Option<u8> {
    let (w, h) = itaverso_shared::pyramid::CANVAS_PX;
    let pyr = Vec2::new(world.x, -world.y);
    if pyr.x < 0.0 || pyr.y < 0.0 || pyr.x >= w as f32 || pyr.y >= h as f32 {
        return None;
    }
    // Check from deepest level down to 0 inside loaded aux entries.
    for z in (0..=AUX_MAX_Z).rev() {
        let s = tile_world_size(z);
        let tx = (pyr.x / s).floor() as u32;
        let ty = (pyr.y / s).floor() as u32;
        let k = TileKey { z, x: tx, y: ty };
        if let Some(e) = aux.entries.get(&k)
            && let Some(grid) = e.sem64.as_ref()
        {
            let lx = ((pyr.x / s - tx as f32) * 64.0).clamp(0.0, 63.0) as usize;
            let ly = ((pyr.y / s - ty as f32) * 64.0).clamp(0.0, 63.0) as usize;
            return Some(grid[ly * 64 + lx]);
        }
    }
    None
}

fn take_layer_uploads(
    cache: &mut LayerTileCache,
    take: fn() -> Option<([u32; 3], u32, u32, Vec<u8>)>,
    uploads: usize,
    frame: u64,
    is_aux: bool,
    images: &mut Assets<Image>,
) -> bool {
    let mut uploaded = false;
    for _ in 0..uploads {
        let Some(([z, x, y], w, h, px)) = take() else {
            break;
        };
        let key = TileKey { z, x, y };
        if z > AUX_MAX_Z || cache.entries.contains_key(&key) {
            continue;
        }
        uploaded = true;
        let (sem64, aux_flags) = if is_aux {
            let (g, f) = downsample_semantic_64_with_flags(w, h, &px);
            (Some(g), f)
        } else {
            (None, 0)
        };
        let mut img = Image::new(
            Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            px,
            if is_aux {
                TextureFormat::Rgba8Unorm
            } else {
                TextureFormat::Rgba8UnormSrgb
            },
            RenderAssetUsages::RENDER_WORLD,
        );
        if is_aux {
            img.sampler = ImageSampler::nearest();
        }
        cache.entries.insert(
            key,
            LayerEntry {
                image: images.add(img),
                last_used: frame,
                pinned: z <= COARSE_Z,
                sem64,
                aux_flags,
            },
        );
    }
    uploaded
}

fn sync_layer_wants(
    set: &LayerSet,
    cache: &mut LayerTileCache,
    visible: &[TileKey],
    want_fn: fn(&[u32]),
    frame: u64,
    order: &mut Vec<TileKey>,
    seen: &mut HashSet<TileKey>,
    want: &mut Vec<u32>,
) {
    order.clear();
    order.extend_from_slice(visible);
    order.extend_from_slice(&set.coarse);
    seen.clear();
    want.clear();
    for &k in order.iter() {
        if !seen.insert(k) || !set.has(k) {
            continue;
        }
        if let Some(e) = cache.entries.get_mut(&k) {
            e.last_used = frame;
        } else if want.len() < MAX_WANT * 3 {
            want.extend([k.z, k.x, k.y]);
        }
    }
    if *want != cache.sent {
        want_fn(want);
        cache.sent.clear();
        cache.sent.extend_from_slice(want);
    }
}

fn evict_layer_cache(
    cache: &mut LayerTileCache,
    cap: usize,
    frame: u64,
    lru: &mut Vec<(u64, TileKey)>,
) {
    if cache.entries.len() > cap {
        lru.clear();
        lru.extend(
            cache
                .entries
                .iter()
                .filter(|(_, e)| e.last_used != frame && !e.pinned)
                .map(|(k, e)| (e.last_used, *k)),
        );
        lru.sort_unstable_by_key(|x| x.0);
        let excess = cache.entries.len() - cap;
        for &(_, k) in lru.iter().take(excess) {
            cache.entries.remove(&k);
        }
    }
}

/// Streams `aux/`, `e/`, and `fg/` after `first_full_sent` and keeps `TileMaterial` +
/// `FgMaterial` synchronized with `Daylight`, `SkyLayer`, and pointer hover.
#[allow(clippy::too_many_arguments)]
pub fn sync_materials(
    mut commands: Commands,
    params: Res<Params>,
    cam: Res<CamState>,
    time: Res<Time<Real>>,
    light: Res<Daylight>,
    sky: Res<SkyLayer>,
    windows: Query<&Window, With<PrimaryWindow>>,
    assets: Res<TileLayerAssets>,
    mut images: ResMut<Assets<Image>>,
    mut cache: ResMut<TileCache>,
    mut layers: ResMut<AuxNightCaches>,
    mut tile_mats: ResMut<Assets<TileMaterial>>,
    mut fg_mats: ResMut<Assets<FgMaterial>>,
    mut vis_q: Query<&mut Visibility>,
    mut scratch: Local<SyncScratch>,
) {
    let frame = cache.frame;
    let layers = &mut *layers;
    let scratch = &mut *scratch;
    let now = time.elapsed_secs_f64();
    let layer_cap = params.effective_depth_cache();
    let active_z = layers.visible_z.min(AUX_MAX_Z);
    let night_active = light.night_mix > 0.01;
    let fg_active =
        active_z >= 6 && params.tier == DeviceTier::Standard && !layers.fg_set.is_empty();

    if cache.first_full_sent {
        let mut aux_uploaded = false;
        if !layers.aux_set.is_empty() {
            aux_uploaded = take_layer_uploads(
                &mut layers.aux,
                aux_take,
                params.uploads,
                frame,
                true,
                &mut images,
            );
        }

        let mut night_uploaded = false;
        if night_active && !layers.night_set.is_empty() {
            night_uploaded = take_layer_uploads(
                &mut layers.night,
                night_take,
                params.uploads,
                frame,
                false,
                &mut images,
            );
        } else {
            if !layers.night.sent.is_empty() {
                night_want(&[]);
                layers.night.sent.clear();
            }
            if !layers.night.entries.is_empty() {
                layers.night.entries.clear();
            }
        }

        let mut fg_uploaded = false;
        if fg_active {
            for _ in 0..params.uploads {
                let Some(([z, x, y], w, h, mut px)) = fg_take() else {
                    break;
                };
                let key = TileKey { z, x, y };
                if z > AUX_MAX_Z || layers.fg.contains_key(&key) {
                    continue;
                }
                fg_uploaded = true;
                premultiply_srgb_rgba(&mut px);
                let image = images.add(Image::new(
                    Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                    TextureDimension::D2,
                    px,
                    TextureFormat::Rgba8UnormSrgb,
                    RenderAssetUsages::RENDER_WORLD,
                ));
                let initial = FgParams {
                    tint_alpha: Vec4::new(1.0, 1.0, 1.0, 0.0),
                    night_uv: Vec4::new(0.0, 0.0, 1.0, 0.0),
                    hover: Vec4::new(0.0, 0.0, -1.0, 0.0),
                };
                let mat = fg_mats.add(FgMaterial {
                    params: initial,
                    color_tex: image.clone(),
                    lightmap_tex: assets.fallback_night.clone(),
                });
                let entity = spawn_fg_entity(&mut commands, &assets, key, mat.clone());
                layers.fg.insert(
                    key,
                    FgEntry {
                        _image: image,
                        entity,
                        material: mat,
                        arrived: now,
                        last_used: frame,
                        visible: false,
                        last_night: None,
                        last_params: initial,
                    },
                );
            }
        }

        let layer_key = (
            active_z,
            layers.visible_rect.min,
            layers.visible_rect.max,
            night_active,
            fg_active,
        );
        let view_changed = layers.last_layer_key != Some(layer_key);
        layers.last_layer_key = Some(layer_key);

        if (view_changed || aux_uploaded) && !layers.aux_set.is_empty() {
            cover_sparse_into(
                &layers.aux_set,
                active_z,
                layers.visible_rect,
                layers.visible_center,
                &mut scratch.seen,
                &mut scratch.need,
            );
            sync_layer_wants(
                &layers.aux_set,
                &mut layers.aux,
                &scratch.need,
                aux_want,
                frame,
                &mut scratch.order,
                &mut scratch.seen,
                &mut scratch.want,
            );
        }

        if (view_changed || night_uploaded) && night_active && !layers.night_set.is_empty() {
            cover_sparse_into(
                &layers.night_set,
                active_z,
                layers.visible_rect,
                layers.visible_center,
                &mut scratch.seen,
                &mut scratch.need,
            );
            sync_layer_wants(
                &layers.night_set,
                &mut layers.night,
                &scratch.need,
                night_want,
                frame,
                &mut scratch.order,
                &mut scratch.seen,
                &mut scratch.want,
            );
        }

        if fg_active {
            if view_changed || fg_uploaded {
                cover_sparse_into(
                    &layers.fg_set,
                    active_z,
                    layers.visible_rect,
                    layers.visible_center,
                    &mut scratch.seen,
                    &mut scratch.need,
                );
                scratch.want.clear();
                scratch.active_fg.clear();
                for &k in &scratch.need {
                    scratch.active_fg.insert(k);
                    if let Some(e) = layers.fg.get_mut(&k) {
                        e.last_used = frame;
                    } else if scratch.want.len() < MAX_WANT * 3 {
                        scratch.want.extend([k.z, k.x, k.y]);
                    }
                }
                if scratch.want != layers.fg_sent {
                    fg_want(&scratch.want);
                    layers.fg_sent.clear();
                    layers.fg_sent.extend_from_slice(&scratch.want);
                }
                if layers.fg.len() > FG_CACHE_CAP {
                    scratch.lru.clear();
                    scratch.lru.extend(
                        layers
                            .fg
                            .iter()
                            .filter(|(_, e)| e.last_used != frame)
                            .map(|(k, e)| (e.last_used, *k)),
                    );
                    scratch.lru.sort_unstable_by_key(|x| x.0);
                    let excess = layers.fg.len() - FG_CACHE_CAP;
                    for &(_, k) in scratch.lru.iter().take(excess) {
                        if let Some(e) = layers.fg.remove(&k) {
                            commands.entity(e.entity).despawn();
                        }
                    }
                }
                for (k, e) in layers.fg.iter_mut() {
                    e.visible = scratch.active_fg.contains(k);
                    let Ok(mut vis) = vis_q.get_mut(e.entity) else {
                        continue;
                    };
                    let target_v = if e.visible {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    };
                    if *vis != target_v {
                        *vis = target_v;
                    }
                }
            }
        } else {
            if !layers.fg_sent.is_empty() {
                fg_want(&[]);
                layers.fg_sent.clear();
            }
            for e in layers.fg.values_mut() {
                if e.visible {
                    e.visible = false;
                }
                if let Ok(mut vis) = vis_q.get_mut(e.entity)
                    && *vis != Visibility::Hidden
                {
                    *vis = Visibility::Hidden;
                }
            }
        }
    }

    // Touch last_used on loaded aux/night ancestors actually referenced by visible color tiles
    scratch.bump_aux.clear();
    scratch.bump_night.clear();

    let cursor_world = windows
        .single()
        .ok()
        .and_then(|w| w.cursor_position())
        .map(|p| cam.screen_to_world(p));
    let hover_cls = cursor_world.and_then(|w| lookup_hover_class(w, &layers.aux));
    let quality = if params.tier == DeviceTier::Low {
        0.0
    } else {
        1.0
    };
    let hover_vec = match (cursor_world, hover_cls) {
        (Some(w), Some(cls)) => Vec4::new(w.x, w.y, f32::from(cls), quality),
        _ => Vec4::new(0.0, 0.0, -1.0, quality),
    };
    let fg_hover_vec = match cursor_world {
        Some(w) => Vec4::new(w.x, w.y, 1.0, light.night_mix),
        None => Vec4::new(0.0, 0.0, -1.0, light.night_mix),
    };
    let clock = if reduced_motion() {
        0.0
    } else {
        ((now % 600.0) as f32).max(0.001)
    };
    let rain_mm_h = sky.rain_mm_h();
    let wind_ms = sky.wind_ms();
    let rain_active = rain_mm_h > 0.05;
    let wind_active = wind_ms > 1.5;
    let sun_vec = light.sun_dir_cam.extend(light.sun_factor);
    let [tr, tg, tb] = light.tint;

    for (key, e) in cache.entries.iter_mut() {
        if !e.visible {
            continue;
        }
        let aux_hit = find_loaded_ancestor(*key, &layers.aux);
        let (aux_key, aux_handle, aux_uv, aux_flags) = match aux_hit {
            Some((ak, entry)) => {
                scratch.bump_aux.push(ak);
                (
                    Some(ak),
                    Some(&entry.image),
                    map_layer_uv(*key, ak).extend(1.0),
                    entry.aux_flags,
                )
            }
            None => (None, None, Vec4::new(0.0, 0.0, 1.0, 0.0), 0),
        };

        let night_hit = if night_active {
            find_loaded_ancestor(*key, &layers.night)
        } else {
            None
        };
        let (night_key, night_handle, night_uv) = match night_hit {
            Some((nk, entry)) => {
                scratch.bump_night.push(nk);
                (
                    Some(nk),
                    Some(&entry.image),
                    map_layer_uv(*key, nk).extend(1.0),
                )
            }
            None => (None, None, Vec4::new(0.0, 0.0, 1.0, 0.0)),
        };

        // Only advance the animation clock on tiles with an active animated feature
        let needs_clock = (aux_flags & AUX_FLAG_WATER) != 0
            || (wind_active && (aux_flags & AUX_FLAG_FOLIAGE) != 0)
            || (rain_active && (aux_flags & AUX_FLAG_PUDDLE) != 0)
            || (night_active && night_key.is_some() && (aux_flags & AUX_FLAG_GLASS) != 0);
        let tile_clock = if needs_clock { clock } else { 0.0 };
        let env_vec = Vec4::new(light.night_mix, rain_mm_h, wind_ms, tile_clock);

        let next_params = TileParams {
            tint_alpha: Vec4::new(tr, tg, tb, e.cur_alpha),
            aux_uv,
            night_uv,
            sun: sun_vec,
            env: env_vec,
            hover: hover_vec,
        };
        let aux_changed = aux_key != e.last_aux;
        let night_changed = night_key != e.last_night;
        if (aux_changed || night_changed || next_params != e.last_params)
            && let Some(mut mat) = tile_mats.get_mut(&e.material)
        {
            mat.params = next_params;
            if aux_changed {
                mat.aux_tex = aux_handle
                    .cloned()
                    .unwrap_or_else(|| assets.fallback_aux.clone());
                e.last_aux = aux_key;
            }
            if night_changed {
                mat.lightmap_tex = night_handle
                    .cloned()
                    .unwrap_or_else(|| assets.fallback_night.clone());
                e.last_night = night_key;
            }
            e.last_params = next_params;
        }
    }

    for (key, e) in layers.fg.iter_mut() {
        if !e.visible {
            continue;
        }
        let night_hit = if night_active {
            find_loaded_ancestor(*key, &layers.night)
        } else {
            None
        };
        let (night_key, night_handle, night_uv) = match night_hit {
            Some((nk, entry)) => {
                scratch.bump_night.push(nk);
                (
                    Some(nk),
                    Some(&entry.image),
                    map_layer_uv(*key, nk).extend(1.0),
                )
            }
            None => (None, None, Vec4::new(0.0, 0.0, 1.0, 0.0)),
        };
        let next_params = FgParams {
            tint_alpha: Vec4::new(tr, tg, tb, fade(now, e.arrived)),
            night_uv,
            hover: fg_hover_vec,
        };
        let night_changed = night_key != e.last_night;
        if (night_changed || next_params != e.last_params)
            && let Some(mut mat) = fg_mats.get_mut(&e.material)
        {
            mat.params = next_params;
            if night_changed {
                mat.lightmap_tex = night_handle
                    .cloned()
                    .unwrap_or_else(|| assets.fallback_night.clone());
                e.last_night = night_key;
            }
            e.last_params = next_params;
        }
    }

    for &ak in &scratch.bump_aux {
        if let Some(e) = layers.aux.entries.get_mut(&ak) {
            e.last_used = frame;
        }
    }
    for &nk in &scratch.bump_night {
        if let Some(e) = layers.night.entries.get_mut(&nk) {
            e.last_used = frame;
        }
    }
    if cache.first_full_sent {
        evict_layer_cache(&mut layers.aux, layer_cap, frame, &mut scratch.lru);
        evict_layer_cache(&mut layers.night, layer_cap, frame, &mut scratch.lru);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparse_z9_streams_over_z8_detail_without_breaking_cells() {
        let man = "# rect 0 0 128 32\n\
                   0 0 0 a0\n\
                   6 28 7 b0\n\
                   7 56 15 c0\n\
                   8 112 30 d0\n\
                   8 113 30 d1\n\
                   9 224 60 e0\n";
        let set = TileSet::parse(man);
        assert!(set.has(WORLD_Z, 112, 30));
        assert!(set.has(MAX_Z, 224, 60));
        assert_eq!(
            TileKey {
                z: 9,
                x: 224,
                y: 60
            }
            .world_size(),
            256.0
        );
        assert_eq!(
            TileKey {
                z: 8,
                x: 112,
                y: 30
            }
            .world_size(),
            512.0
        );

        let mut cam = CamState::new(set.bounds);
        cam.dpr = 1.0;
        cam.scale = 0.25;
        assert_eq!(choose_level(&cam, 0.45), 9);
        cam.scale = 1.0;
        assert_eq!(choose_level(&cam, 0.0), 8);

        let r = TileKey {
            z: 8,
            x: 112,
            y: 30,
        }
        .rect();
        let mut full_man = String::from("# rect 0 0 128 32\n8 112 30 a\n9 224 60 b\n");
        let mut cur = TileKey {
            z: 8,
            x: 112,
            y: 30,
        };
        while let Some(p) = cur.parent() {
            full_man.push_str(&format!("{} {} {} x\n", p.z, p.x, p.y));
            cur = p;
        }
        let set_full = TileSet::parse(&full_man);
        let cov = cover(&set_full, 9, r, r.center());
        assert!(cov.contains(&TileKey {
            z: 9,
            x: 224,
            y: 60
        }));
        assert!(cov.contains(&TileKey {
            z: 8,
            x: 112,
            y: 30
        }));
    }

    #[test]
    fn map_layer_uv_maps_quadrants_and_multi_zoom_ancestors() {
        let z8 = TileKey {
            z: 8,
            x: 112,
            y: 30,
        };
        assert_eq!(map_layer_uv(z8, z8), Vec3::new(0.0, 0.0, 1.0));

        let tl = TileKey {
            z: 9,
            x: 224,
            y: 60,
        };
        let tr = TileKey {
            z: 9,
            x: 225,
            y: 60,
        };
        let bl = TileKey {
            z: 9,
            x: 224,
            y: 61,
        };
        let br = TileKey {
            z: 9,
            x: 225,
            y: 61,
        };
        assert_eq!(map_layer_uv(tl, z8), Vec3::new(0.0, 0.0, 0.5));
        assert_eq!(map_layer_uv(tr, z8), Vec3::new(0.5, 0.0, 0.5));
        assert_eq!(map_layer_uv(bl, z8), Vec3::new(0.0, 0.5, 0.5));
        assert_eq!(map_layer_uv(br, z8), Vec3::new(0.5, 0.5, 0.5));

        let z7 = z8.parent().unwrap();
        assert_eq!(map_layer_uv(br, z7), Vec3::new(0.25, 0.25, 0.25));
    }

    #[test]
    fn downsample_semantic_64_preserves_3bit_class_at_sample_points() {
        let mut px = vec![0u8; 256 * 256 * 4];
        for y in 0..256usize {
            for x in 0..256usize {
                let p = (y * 256 + x) * 4;
                let cls = if x < 128 && y < 128 {
                    3u8
                } else if x >= 128 && y >= 128 {
                    6u8
                } else {
                    1u8
                };
                px[p + 2] = (cls << 5) | 0b0001_0000;
                px[p + 3] = 255;
            }
        }
        let g = downsample_semantic_64(256, 256, &px);
        assert_eq!(g[0], 3);
        assert_eq!(g[31 * 64 + 31], 3);
        assert_eq!(g[32 * 64 + 32], 6);
        assert_eq!(g[63 * 64 + 63], 6);
        assert_eq!(g[0 * 64 + 63], 1);
    }

    #[test]
    fn layer_set_ignores_comments_and_out_of_range_levels() {
        let ls = LayerSet::parse(
            "# aux pyramid\n3 4 1 abc\n8 112 30 def\n10 0 0 bad\n",
            AUX_MAX_Z,
        );
        assert!(ls.has(TileKey { z: 3, x: 4, y: 1 }));
        assert!(ls.has(TileKey {
            z: 8,
            x: 112,
            y: 30
        }));
        assert!(!ls.has(TileKey { z: 10, x: 0, y: 0 }));
        assert_eq!(ls.target_level(9), Some(8));
        assert_eq!(ls.target_level(5), Some(3));
        assert_eq!(ls.target_level(2), None);
        assert!(
            cover_sparse(
                &ls,
                2,
                Rect::from_corners(Vec2::new(0.0, -512.0), Vec2::new(512.0, 0.0)),
                Vec2::new(256.0, -256.0),
            )
            .is_empty()
        );
    }

    #[test]
    fn unit_tile_mesh_orients_top_left_uv_to_positive_world_y() {
        let m = unit_tile_mesh();
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(pos)) =
            m.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            unreachable!()
        };
        let Some(bevy::mesh::VertexAttributeValues::Float32x2(uv)) =
            m.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            unreachable!()
        };
        // Top-left vertex (+Y world) maps to UV (0, 0), bottom-right (-Y world) to (1, 1)
        assert!(pos[0][0] < 0.0 && pos[0][1] > 0.0 && uv[0] == [0.0, 0.0]);
        assert!(pos[2][0] > 0.0 && pos[2][1] < 0.0 && uv[2] == [1.0, 1.0]);
    }

    #[test]
    fn premultiply_srgb_rgba_preserves_transparent_opaque_and_linear_half() {
        let mut px = [200, 100, 50, 0, 200, 100, 50, 255, 255, 255, 255, 128];
        premultiply_srgb_rgba(&mut px);
        assert_eq!(&px[0..4], &[0, 0, 0, 0]);
        assert_eq!(&px[4..8], &[200, 100, 50, 255]);
        // Linear 0.502^(1/2.4) in sRGB is ~188, much brighter than naive sRGB multiply (128).
        assert!(px[8] > 175 && px[8] < 200, "got {}", px[8]);
        assert_eq!(px[8], px[9]);
        assert_eq!(px[9], px[10]);
        assert_eq!(px[11], 128);
    }

    #[test]
    fn premultiply_lut_matches_exact_powf_for_all_alpha_srgb_pairs() {
        let mut buf = [0u8; 256 * 4];
        for a in 0..=255u8 {
            for (c, px) in buf.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let v = c as u8;
                *px = [v, v, v, a];
            }
            premultiply_srgb_rgba(&mut buf);
            for (c, px) in buf.as_chunks::<4>().0.iter().enumerate() {
                let v = c as u8;
                let expected = if a == 0 {
                    0
                } else if a == 255 {
                    v
                } else {
                    let lin = srgb_to_linear(f32::from(v) / 255.0) * (f32::from(a) / 255.0);
                    (linear_to_srgb(lin).clamp(0.0, 1.0) * 255.0).round() as u8
                };
                assert_eq!(px[0], expected, "mismatch at a={a}, srgb={v}");
                assert_eq!(px[1], expected);
                assert_eq!(px[2], expected);
                assert_eq!(px[3], a);
            }
        }
    }
}
