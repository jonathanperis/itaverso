//! Auxiliary perception (`aux/` -> `x/`), Night lightmap (`night/` -> `e/`), and foreground
//! cutout (`fg/`) pyramid builders (#262).
//!
//! * `Aux`: `256 × 256` lossless `VP8L` (`A = 255`) across levels `[3, 5, 6, 7]` (matching the
//!   `0.875 m/px` per-cell `aux` source without redundant `z 8` 2× oversampling; keeps
//!   `x/ + e/ + fg/ <= 0.40 GB`), sampled at nearest-neighbor from per-cell `aux` bitfields and
//!   downsampled with bitfield-safe majority semantic voting (never blending discrete semantic
//!   class bits or normals across boundaries).
//! * `Night`: `256 × 256` lossy WebP (q85) across levels `[3, 5, 6, 7, 8]`; all-black tiles are
//!   omitted to keep storage near zero outside lit urban blocks.
//! * `Fg`: `512 × 512` transparent RGBA WebP (q90) at `[7, 8]` with premultiplied 2×2 halving at
//!   `z 7`, omitting empty (`< 0.2%` opaque) tiles.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use itaverso_shared::depth::{DEPTH_LEVELS, DEPTH_TILE_PX};
use itaverso_shared::grid::{CELL_PX, Cell, cell_core_px};
use itaverso_shared::pyramid::{ORIGIN_PX, TILE_PX, TileId, WORLD_LEVEL, tiles_touching};
use rayon::prelude::*;

use crate::build::{Hashes, LevelReport, read_manifest};
use crate::depth::read_empty_bands;
use crate::hash::Fnv;
use crate::img::{
    Rgb, Rgba, decode_webp, decode_webp_rgba, encode_webp, encode_webp_rgba,
    encode_webp_rgba_lossless,
};
use crate::source::{CellCache, safe_join};
use crate::tone::LegacyToneMap;

const AUX_LEVELS: [u8; 4] = [3, 5, 6, 7];
const FG_LEVELS: [u8; 2] = [7, 8];
const NIGHT_QUALITY: f32 = 85.0;
const FG_QUALITY: f32 = 90.0;
const FG_MIN_OPAQUE_SHARE_NUM: usize = 1;
const FG_MIN_OPAQUE_SHARE_DEN: usize = 500; // 0.2% of 512x512 = 524 px
const AUX_EMPTY_PX: [u8; 4] = [128, 128, 4 << 2, 255];
const LAYER_CACHE_CAP: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerKind {
    Aux,
    Night,
    Fg,
}

impl LayerKind {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "aux" | "x" => Ok(Self::Aux),
            "night" | "e" | "lightmap" => Ok(Self::Night),
            "fg" => Ok(Self::Fg),
            other => Err(format!("--layer {other}: expected aux, night, or fg")),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Aux => "aux",
            Self::Night => "night",
            Self::Fg => "fg",
        }
    }

    pub fn tile_px(self) -> u32 {
        match self {
            Self::Aux | Self::Night => DEPTH_TILE_PX,
            Self::Fg => TILE_PX,
        }
    }

    pub fn levels(self) -> &'static [u8] {
        match self {
            Self::Aux => &AUX_LEVELS,
            Self::Night => &DEPTH_LEVELS,
            Self::Fg => &FG_LEVELS,
        }
    }

    fn version(self) -> &'static str {
        match self {
            Self::Aux => "aux-pyr-v2",
            Self::Night => "night-pyr-v2",
            Self::Fg => "fg-pyr-v4",
        }
    }

    fn format_str(self) -> &'static str {
        match self {
            Self::Aux => "webp-lossless",
            Self::Night => "webp",
            Self::Fg => "webp-rgba",
        }
    }
}

pub struct LayerSummary {
    pub reports: Vec<(u8, LevelReport)>,
    pub total_tiles: usize,
    pub total_written: usize,
    pub total_bytes: u64,
}

#[derive(Clone)]
struct CellInput {
    cell: Cell,
    rel: String,
    file: PathBuf,
    input_hash: u64,
}

fn fnv_file_hash(path: &Path) -> Result<u64, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut h = Fnv::new();
    h.bytes(&bytes);
    Ok(h.finish())
}

fn load_inputs(
    kind: LayerKind,
    tiles_dir: &Path,
    tones: Option<&LegacyToneMap>,
) -> Result<Vec<CellInput>, String> {
    let src_root = tiles_dir.join(kind.name());
    let idx_path = src_root.join("index.json");
    let text =
        std::fs::read_to_string(&idx_path).map_err(|e| format!("{}: {e}", idx_path.display()))?;
    let idx: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", idx_path.display()))?;

    let mut raw = BTreeMap::new();
    if let Some(obj) = idx["cells"].as_object() {
        for (id, entry) in obj {
            let (Some(i), Some(j), Some(rel)) = (
                entry["i"].as_i64(),
                entry["j"].as_i64(),
                entry["file"].as_str(),
            ) else {
                return Err(format!("{} index cell {id}: missing i/j/file", kind.name()));
            };
            let prefix = format!("{}/", kind.name());
            let rel = rel.strip_prefix(&prefix).unwrap_or(rel).to_string();
            let file = safe_join(&src_root, &rel)?;
            let cell = Cell::new(i as i32, j as i32);
            raw.insert(cell, (cell, rel, file));
        }
    }

    let items: Vec<(Cell, String, PathBuf)> = raw.into_values().collect();
    let hashed: Vec<Result<CellInput, String>> = items
        .into_par_iter()
        .map(|(cell, rel, file)| {
            let mut h = Fnv::new();
            h.u64(fnv_file_hash(&file)?);
            if kind == LayerKind::Fg {
                let stitched_path = safe_join(&tiles_dir.join("stitched"), &rel)?;
                let stitched_exists = stitched_path.exists();
                let tone_spec = tones.and_then(|t| t.get(cell));
                if stitched_exists {
                    h.u64(1);
                    h.u64(fnv_file_hash(&stitched_path)?);
                } else {
                    h.u64(0);
                }
                if stitched_exists || tone_spec.is_some() {
                    let aux_path = safe_join(&tiles_dir.join("aux"), &rel)?;
                    if aux_path.exists() {
                        h.u64(1);
                        h.u64(fnv_file_hash(&aux_path)?);
                    } else {
                        h.u64(0);
                    }
                } else {
                    h.u64(0);
                }
                if let Some(spec) = tone_spec {
                    h.u64(1);
                    h.u64(spec.hash);
                } else {
                    h.u64(0);
                }
            }
            Ok(CellInput {
                cell,
                rel,
                file,
                input_hash: h.finish(),
            })
        })
        .collect();
    hashed.into_iter().collect()
}

fn z8_sources(cells: &[CellInput]) -> BTreeMap<TileId, Vec<usize>> {
    let mut sources: BTreeMap<TileId, Vec<usize>> = BTreeMap::new();
    for (idx, c) in cells.iter().enumerate() {
        let (rx, ry) = tiles_touching(WORLD_LEVEL, cell_core_px(c.cell));
        for y in ry {
            for x in rx.clone() {
                sources
                    .entry(TileId::new(WORLD_LEVEL, x, y))
                    .or_default()
                    .push(idx);
            }
        }
    }
    sources
}

/// Halves a `256x256` `aux` grid (`Option<[u8; 4]>`) preserving majority semantic class and
/// averaging normals/AO exclusively over pixels of the winning class.
fn downsample_aux_half(child: &[Option<[u8; 4]>], size: usize) -> Vec<Option<[u8; 4]>> {
    let half = size / 2;
    let mut out = vec![None; half * half];
    for y in 0..half {
        for x in 0..half {
            let mut valid = [[0u8; 4]; 4];
            let mut n = 0usize;
            for dy in 0..2 {
                for dx in 0..2 {
                    if let Some(px) = child[(2 * y + dy) * size + (2 * x + dx)] {
                        valid[n] = px;
                        n += 1;
                    }
                }
            }
            if n == 0 {
                continue;
            }

            let mut counts = [0u8; 8];
            for px in &valid[..n] {
                let cls = ((px[2] >> 5) & 0x07) as usize;
                counts[cls] += 1;
            }
            let mut win_cls = 0usize;
            let mut best = 0u8;
            for (cls, &cnt) in counts.iter().enumerate() {
                if cnt > best || (cnt > 0 && cnt == best && win_cls == 0 && cls > 0) {
                    win_cls = cls;
                    best = cnt;
                }
            }

            let mut sum_nx = 0u32;
            let mut sum_ny = 0u32;
            let mut sum_ao = 0u32;
            let mut win_n = 0u32;
            let mut puddle_n = 0u32;
            let mut win_glass = false;
            for px in &valid[..n] {
                let cls = ((px[2] >> 5) & 0x07) as usize;
                if cls == win_cls {
                    sum_nx += u32::from(px[0] >> 1);
                    sum_ny += u32::from(px[1] >> 1);
                    sum_ao += u32::from((px[2] >> 2) & 0x07);
                    puddle_n += u32::from((px[2] >> 1) & 1);
                    win_glass |= (px[2] & 1) != 0;
                    win_n += 1;
                }
            }

            let avg_nx = ((sum_nx + win_n / 2) / win_n).min(127) as u8;
            let avg_ny = ((sum_ny + win_n / 2) / win_n).min(127) as u8;
            let avg_ao = ((sum_ao + win_n / 2) / win_n).min(7) as u8;
            let puddle = u8::from(win_cls == 0 && puddle_n * 2 >= win_n);
            let glass = u8::from(win_cls == 6 || ((4..=7).contains(&win_cls) && win_glass));
            let b = ((win_cls as u8) << 5) | (avg_ao << 2) | (puddle << 1) | glass;
            out[y * half + x] = Some([avg_nx << 1, avg_ny << 1, b, 255]);
        }
    }
    out
}

fn paste_opt_quadrant<T: Copy>(
    dst: &mut [Option<T>],
    src: &[Option<T>],
    n: usize,
    qx: u32,
    qy: u32,
) {
    let half = n / 2;
    let ox = qx as usize * half;
    let oy = qy as usize * half;
    for y in 0..half {
        let s = y * half;
        let d = (oy + y) * n + ox;
        dst[d..d + half].copy_from_slice(&src[s..s + half]);
    }
}

#[inline]
fn clipped_tile_span(lo: f64, hi: f64, tile0: f64, step: f64, n: usize) -> (usize, usize) {
    let mut s = ((lo - tile0) / step - 0.5).ceil().clamp(0.0, n as f64) as usize;
    while s > 0 && tile0 + ((s - 1) as f64 + 0.5) * step >= lo {
        s -= 1;
    }
    while s < n && tile0 + (s as f64 + 0.5) * step < lo {
        s += 1;
    }
    let mut e = ((hi - tile0) / step - 0.5).ceil().clamp(0.0, n as f64) as usize;
    while e > s && tile0 + ((e - 1) as f64 + 0.5) * step >= hi {
        e -= 1;
    }
    while e < n && tile0 + (e as f64 + 0.5) * step < hi {
        e += 1;
    }
    (s, e)
}

fn decode_cell_file<T>(
    c: &CellInput,
    decode: impl Fn(&[u8]) -> Result<T, String>,
) -> Result<T, String> {
    let bytes = std::fs::read(&c.file).map_err(|e| format!("{}: {e}", c.file.display()))?;
    decode(&bytes)
}

/// Samples a single `z 8` tile using a bounded `CellCache`, iterating per cell over its clipped
/// integer tile rectangle instead of probing every cell on every pixel.
#[allow(clippy::too_many_arguments)]
fn sample_z8_tile<T, G>(
    tid: TileId,
    indices: &[usize],
    cells: &[CellInput],
    cache: &CellCache<usize, T>,
    tile_px: u32,
    load: &(impl Fn(&CellInput) -> Result<T, String> + Sync + Send),
    init: &(impl Fn() -> G + Sync),
    write_rect: &(impl Fn(&T, f64, f64, f64, f64, f64, usize, usize, usize, usize, &mut G) + Sync),
    keep: &(impl Fn(G) -> Option<G> + Sync),
) -> Result<Option<G>, String>
where
    T: Send + Sync,
{
    let n = tile_px as usize;
    let step = f64::from(TILE_PX / tile_px);
    let tile_x0 = f64::from(tid.x) * f64::from(TILE_PX) + ORIGIN_PX.0 as f64;
    let tile_y0 = f64::from(tid.y) * f64::from(TILE_PX) + ORIGIN_PX.1 as f64;
    let mut grid = init();
    for &cidx in indices {
        let core = cell_core_px(cells[cidx].cell);
        let (dx0, dx1) = clipped_tile_span(core.x0, core.x1, tile_x0, step, n);
        let (dy0, dy1) = clipped_tile_span(core.y0, core.y1, tile_y0, step, n);
        if dx0 >= dx1 || dy0 >= dy1 {
            continue;
        }
        let cell_img = cache.get_or_load(cidx, || load(&cells[cidx]))?;
        write_rect(
            &cell_img, tile_x0, tile_y0, step, core.x0, core.y0, dx0, dx1, dy0, dy1, &mut grid,
        );
    }
    Ok(keep(grid))
}

fn write_webp_tile(out_dir: &Path, tid: TileId, encoded: &[u8]) -> Result<u64, String> {
    let out_file = out_dir.join(tid.path("webp"));
    if let Some(dir) = out_file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&out_file, encoded).map_err(|e| e.to_string())?;
    Ok(encoded.len() as u64)
}

fn sample_bilinear_rgb(img: &Rgb, fx: f64, fy: f64) -> [u8; 3] {
    let max = (img.size - 1) as f64;
    let x = fx.clamp(0.0, max);
    let y = fy.clamp(0.0, max);
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let x1 = (x0 + 1).min(img.size as usize - 1);
    let y1 = (y0 + 1).min(img.size as usize - 1);
    let tx = (x - x0 as f64) as f32;
    let ty = (y - y0 as f64) as f32;
    let n = img.size as usize;
    let p00 = (y0 * n + x0) * 3;
    let p10 = (y0 * n + x1) * 3;
    let p01 = (y1 * n + x0) * 3;
    let p11 = (y1 * n + x1) * 3;
    let mut out = [0u8; 3];
    for (k, slot) in out.iter_mut().enumerate() {
        let top = f32::from(img.data[p00 + k]) * (1.0 - tx) + f32::from(img.data[p10 + k]) * tx;
        let bot = f32::from(img.data[p01 + k]) * (1.0 - tx) + f32::from(img.data[p11 + k]) * tx;
        *slot = (top * (1.0 - ty) + bot * ty).round().clamp(0.0, 255.0) as u8;
    }
    out
}

fn is_black_rgb(data: &[u8]) -> bool {
    data.iter().all(|&c| c <= 3)
}

const FG_ALPHA_CHECK: u8 = 64;
const FG_ALPHA_CELL: u8 = 128;
const FG_MAX_RGB_DIFF: i32 = 48;
const FG_MAX_WATER_RGB_DIFF: i32 = 30;
const FG_CELL_MAX_DIVERGENT_NUM: usize = 35;
const FG_CELL_MAX_DIVERGENT_DEN: usize = 100;
const FG_BLOCK_PX: usize = 32;
const FG_BLOCK_MIN_OPAQUE: usize = 64;
const FG_BLOCK_MAX_DIVERGENT_NUM: usize = 55;
const FG_BLOCK_MAX_DIVERGENT_DEN: usize = 100;
const FG_OFFSETS: [isize; 5] = [0, -2, 2, -4, 4];

/// Clears hallucinated `fg/` pixels that diverge from the canonical stitched RGB core (#280).
fn sanitize_fg_cell(fg: &mut Rgba, stitched: &Rgb, aux: Option<&Rgba>) {
    let sz = fg.size as usize;
    let s_sz = stitched.size as usize;
    if sz == 0 || s_sz == 0 {
        return;
    }

    let b_side = sz.div_ceil(FG_BLOCK_PX);
    let n_blocks = b_side * b_side;
    let mut stack_opaque = [0u16; 784];
    let mut stack_divergent = [0u16; 784];
    let mut heap_opaque = Vec::new();
    let mut heap_divergent = Vec::new();
    let (blk_opaque, blk_divergent): (&mut [u16], &mut [u16]) = if n_blocks <= 784 {
        (
            &mut stack_opaque[..n_blocks],
            &mut stack_divergent[..n_blocks],
        )
    } else {
        heap_opaque.resize(n_blocks, 0);
        heap_divergent.resize(n_blocks, 0);
        (&mut heap_opaque, &mut heap_divergent)
    };

    let same_size = s_sz == sz;
    let s_lut: Vec<usize> = if same_size {
        Vec::new()
    } else {
        (0..sz).map(|c| ((c * s_sz) / sz).min(s_sz - 1)).collect()
    };

    let a_sz = aux.map_or(0, |a| a.size as usize);
    let ax_lut: Vec<usize> = if a_sz > 0 {
        (0..sz).map(|x| ((x * a_sz) / sz).min(a_sz - 1)).collect()
    } else {
        Vec::new()
    };
    let mut water_row = vec![false; a_sz];
    let mut cached_ay = usize::MAX;

    let max_coord = sz as isize - 1;
    let mut cell_opaque = 0usize;
    let mut cell_divergent = 0usize;

    for y in 0..sz {
        if a_sz > 0 {
            let ay = ((y * a_sz) / sz).min(a_sz - 1);
            if ay != cached_ay {
                cached_ay = ay;
                let a = aux.expect("aux");
                let ay_m1 = ay.saturating_sub(1);
                let ay_p1 = (ay + 1).min(a_sz - 1);
                let cls_at =
                    |tx: usize, ty: usize| -> u8 { (a.data[(ty * a_sz + tx) * 4 + 2] >> 5) & 0x07 };
                for (ax, slot) in water_row.iter_mut().enumerate() {
                    *slot = cls_at(ax, ay) == 1
                        && cls_at(ax.saturating_sub(1), ay) == 1
                        && cls_at((ax + 1).min(a_sz - 1), ay) == 1
                        && cls_at(ax, ay_m1) == 1
                        && cls_at(ax, ay_p1) == 1;
                }
            }
        }

        let mut sy_offsets = [0usize; 5];
        for (idx, &dy) in FG_OFFSETS.iter().enumerate() {
            let fy = (y as isize + dy).clamp(0, max_coord) as usize;
            sy_offsets[idx] = if same_size { fy } else { s_lut[fy] } * s_sz;
        }

        let by_row = (y / FG_BLOCK_PX) * b_side;
        let row_p = y * sz;
        for x in 0..sz {
            let q = (row_p + x) * 4;
            let alpha = fg.data[q + 3];
            if alpha < FG_ALPHA_CHECK {
                continue;
            }

            let fr = i32::from(fg.data[q]);
            let fgreen = i32::from(fg.data[q + 1]);
            let fb = i32::from(fg.data[q + 2]);
            let thresh3 = if a_sz > 0 && water_row[ax_lut[x]] {
                FG_MAX_WATER_RGB_DIFF * 3
            } else {
                FG_MAX_RGB_DIFF * 3
            };

            let mut sx_offsets = [0usize; 5];
            for (idx, &dx) in FG_OFFSETS.iter().enumerate() {
                let fx = (x as isize + dx).clamp(0, max_coord) as usize;
                sx_offsets[idx] = if same_size { fx } else { s_lut[fx] };
            }

            let mut matched = false;
            'offsets: for &sy_row in &sy_offsets {
                for &sx in &sx_offsets {
                    let sk = (sy_row + sx) * 3;
                    let diff3 = (fr - i32::from(stitched.data[sk])).abs()
                        + (fgreen - i32::from(stitched.data[sk + 1])).abs()
                        + (fb - i32::from(stitched.data[sk + 2])).abs();
                    if diff3 <= thresh3 {
                        matched = true;
                        break 'offsets;
                    }
                }
            }

            let blk = by_row + (x / FG_BLOCK_PX);
            blk_opaque[blk] += 1;
            if !matched {
                blk_divergent[blk] += 1;
            }
            if alpha >= FG_ALPHA_CELL {
                cell_opaque += 1;
                if !matched {
                    cell_divergent += 1;
                }
            }
        }
    }

    if cell_opaque > 0
        && cell_divergent * FG_CELL_MAX_DIVERGENT_DEN > cell_opaque * FG_CELL_MAX_DIVERGENT_NUM
    {
        fg.data.fill(0);
        return;
    }

    for by_idx in 0..b_side {
        let by = by_idx * FG_BLOCK_PX;
        let y_end = (by + FG_BLOCK_PX).min(sz);
        for bx_idx in 0..b_side {
            let blk = by_idx * b_side + bx_idx;
            let bo = usize::from(blk_opaque[blk]);
            let bd = usize::from(blk_divergent[blk]);
            if bo >= FG_BLOCK_MIN_OPAQUE
                && bd * FG_BLOCK_MAX_DIVERGENT_DEN > bo * FG_BLOCK_MAX_DIVERGENT_NUM
            {
                let bx = bx_idx * FG_BLOCK_PX;
                let x_end = (bx + FG_BLOCK_PX).min(sz);
                let row_bytes = (x_end - bx) * 4;
                for y in by..y_end {
                    let q = (y * sz + bx) * 4;
                    fg.data[q..q + row_bytes].fill(0);
                }
            }
        }
    }
}

fn fg_opaque_ok(rgba: &[u8]) -> bool {
    let min_px = (rgba.len() / 4) * FG_MIN_OPAQUE_SHARE_NUM / FG_MIN_OPAQUE_SHARE_DEN;
    let count = rgba.as_chunks::<4>().0.iter().filter(|p| p[3] > 8).count();
    count >= min_px
}

fn write_layer_manifest(
    kind: LayerKind,
    path: &Path,
    hashes: &Hashes,
    empty_bands: &BTreeMap<(u8, u32), u64>,
) -> std::io::Result<()> {
    let levels = kind
        .levels()
        .iter()
        .map(u8::to_string)
        .collect::<Vec<_>>()
        .join(" ");
    let mut s = format!(
        "# z x y input-hash; {} pyramid ({} px {}, #262)\n\
         # tile-px {}\n\
         # levels {}\n",
        kind.name(),
        kind.tile_px(),
        kind.format_str(),
        kind.tile_px(),
        levels,
    );
    for (&(z, ry), &h) in empty_bands {
        s.push_str(&format!("# empty-band {z} {ry} {h:016x}\n"));
    }
    for (t, h) in hashes {
        s.push_str(&format!("{} {} {} {h:016x}\n", t.z, t.x, t.y));
    }
    std::fs::write(path, s)
}

fn has_dirty_self_or_ancestor(mut tid: TileId, dirty: &HashSet<TileId>) -> bool {
    loop {
        if dirty.contains(&tid) {
            return true;
        }
        let Some(p) = tid.parent() else {
            return false;
        };
        tid = p;
    }
}

fn build_aux_dirty(
    cells: &[CellInput],
    sources: &BTreeMap<TileId, Vec<usize>>,
    dirty_tiles: &HashSet<TileId>,
    out_dir: &Path,
) -> Result<(HashMap<TileId, u64>, HashSet<TileId>), String> {
    let n = DEPTH_TILE_PX as usize;
    let cache: CellCache<usize, Rgba> = CellCache::new(LAYER_CACHE_CAP);

    let mut need_z7: BTreeSet<TileId> = BTreeSet::new();
    for &z8t in sources.keys() {
        let p7 = z8t.parent().expect("z 8 parent");
        if has_dirty_self_or_ancestor(p7, dirty_tiles) {
            need_z7.insert(p7);
        }
    }

    // Stream needed `z 7` rows row-by-row so `z 8` opt grids are never stored globally.
    let mut z7_by_py: BTreeMap<u32, Vec<TileId>> = BTreeMap::new();
    for tid in need_z7 {
        z7_by_py.entry(tid.y).or_default().push(tid);
    }

    let load_aux = |c: &CellInput| decode_cell_file(c, decode_webp_rgba);
    let write_aux_rect = |img: &Rgba,
                          tile_x0: f64,
                          tile_y0: f64,
                          step: f64,
                          core_x0: f64,
                          core_y0: f64,
                          dx0: usize,
                          dx1: usize,
                          dy0: usize,
                          dy1: usize,
                          grid: &mut Vec<Option<[u8; 4]>>| {
        let sz = img.size as usize;
        if sz == 0 {
            return;
        }
        let scale = sz as f64 / CELL_PX;
        let max_idx = (sz - 1) as f64;
        for dy in dy0..dy1 {
            let cy = tile_y0 + (dy as f64 + 0.5) * step;
            let ly = ((cy - core_y0) * scale).floor().clamp(0.0, max_idx) as usize;
            let src_row = ly * sz;
            let dst_row = dy * n;
            for dx in dx0..dx1 {
                let cx = tile_x0 + (dx as f64 + 0.5) * step;
                let lx = ((cx - core_x0) * scale).floor().clamp(0.0, max_idx) as usize;
                let p = (src_row + lx) * 4;
                grid[dst_row + dx] = Some([
                    img.data[p] & 0xfe,
                    img.data[p + 1] & 0xfe,
                    img.data[p + 2],
                    255,
                ]);
            }
        }
    };

    let mut grids: BTreeMap<u8, BTreeMap<TileId, Vec<Option<[u8; 4]>>>> = BTreeMap::new();
    let mut z7_map: BTreeMap<TileId, Vec<Option<[u8; 4]>>> = BTreeMap::new();
    for (_py, row_tids) in z7_by_py {
        let built_row: Vec<Result<Option<(TileId, Vec<Option<[u8; 4]>>)>, String>> = row_tids
            .into_par_iter()
            .map(|pid| {
                let mut grid = vec![None; n * n];
                let mut any = false;
                for (cid, qx, qy) in pid.children() {
                    let Some(indices) = sources.get(&cid) else {
                        continue;
                    };
                    let Some(z8_opt) = sample_z8_tile(
                        cid,
                        indices,
                        cells,
                        &cache,
                        DEPTH_TILE_PX,
                        &load_aux,
                        &|| vec![None; n * n],
                        &write_aux_rect,
                        &|g| g.iter().any(Option::is_some).then_some(g),
                    )?
                    else {
                        continue;
                    };
                    let half = downsample_aux_half(&z8_opt, n);
                    paste_opt_quadrant(&mut grid, &half, n, qx, qy);
                    any = true;
                }
                Ok(any.then_some((pid, grid)))
            })
            .collect();
        for res in built_row {
            if let Some((pid, grid)) = res? {
                z7_map.insert(pid, grid);
            }
        }
    }
    if !z7_map.is_empty() {
        grids.insert(7, z7_map);
        for z in [6u8, 5, 4, 3] {
            let children = grids.get(&(z + 1)).expect("aux child level present");
            let mut groups: BTreeMap<TileId, Vec<(u32, u32, &Vec<Option<[u8; 4]>>)>> =
                BTreeMap::new();
            for (&cid, data) in children {
                if let Some(p) = cid.parent()
                    && has_dirty_self_or_ancestor(p, dirty_tiles)
                {
                    groups
                        .entry(p)
                        .or_default()
                        .push((cid.x % 2, cid.y % 2, data));
                }
            }
            let built: BTreeMap<TileId, Vec<Option<[u8; 4]>>> = groups
                .into_par_iter()
                .filter_map(|(pid, kids)| {
                    let mut grid = vec![None; n * n];
                    for (qx, qy, child) in kids {
                        let half = downsample_aux_half(child, n);
                        paste_opt_quadrant(&mut grid, &half, n, qx, qy);
                    }
                    grid.iter().any(Option::is_some).then_some((pid, grid))
                })
                .collect();
            if built.is_empty() {
                break;
            }
            grids.insert(z, built);
        }
    }

    let mut to_encode: Vec<(TileId, Vec<Option<[u8; 4]>>)> = Vec::new();
    let mut kept_dirty: HashSet<TileId> = HashSet::new();
    for &z in &AUX_LEVELS {
        if let Some(mut lvl) = grids.remove(&z) {
            for &tid in dirty_tiles.iter().filter(|t| t.z == z) {
                if let Some(grid) = lvl.remove(&tid) {
                    kept_dirty.insert(tid);
                    to_encode.push((tid, grid));
                }
            }
        }
    }

    let written_results: Vec<Result<(TileId, u64), String>> = to_encode
        .into_par_iter()
        .map(|(tid, grid)| {
            let mut rgba = Vec::with_capacity(n * n * 4);
            for slot in grid {
                rgba.extend_from_slice(&slot.unwrap_or(AUX_EMPTY_PX));
            }
            let encoded = encode_webp_rgba_lossless(&Rgba {
                size: DEPTH_TILE_PX,
                data: rgba,
            })?;
            let sz = write_webp_tile(out_dir, tid, &encoded)?;
            Ok((tid, sz))
        })
        .collect();
    let mut written_map = HashMap::new();
    for res in written_results {
        let (tid, sz) = res?;
        written_map.insert(tid, sz);
    }
    Ok((written_map, kept_dirty))
}

fn build_night_dirty(
    cells: &[CellInput],
    sources: &BTreeMap<TileId, Vec<usize>>,
    dirty_tiles: &HashSet<TileId>,
    out_dir: &Path,
) -> Result<(HashMap<TileId, u64>, HashSet<TileId>), String> {
    let cache: CellCache<usize, Rgb> = CellCache::new(LAYER_CACHE_CAP);
    let mut need_z8: BTreeSet<TileId> = BTreeSet::new();
    let mut need_for_z7: HashSet<TileId> = HashSet::new();
    for &z8t in sources.keys() {
        let mut p = z8t;
        let mut ancestor_dirty = dirty_tiles.contains(&z8t);
        while let Some(up) = p.parent() {
            if dirty_tiles.contains(&up) {
                ancestor_dirty = true;
                need_for_z7.insert(z8t);
                break;
            }
            p = up;
        }
        if ancestor_dirty {
            need_z8.insert(z8t);
        }
    }

    let load_night = |c: &CellInput| decode_cell_file(c, decode_webp);
    let n = DEPTH_TILE_PX as usize;
    let write_night_rect = |img: &Rgb,
                            tile_x0: f64,
                            tile_y0: f64,
                            step: f64,
                            core_x0: f64,
                            core_y0: f64,
                            dx0: usize,
                            dx1: usize,
                            dy0: usize,
                            dy1: usize,
                            rgb: &mut Rgb| {
        if img.size == 0 {
            return;
        }
        let scale = f64::from(img.size) / CELL_PX;
        for dy in dy0..dy1 {
            let cy = tile_y0 + (dy as f64 + 0.5) * step;
            let fy = (cy - core_y0) * scale - 0.5;
            let dst_row = dy * n;
            for dx in dx0..dx1 {
                let cx = tile_x0 + (dx as f64 + 0.5) * step;
                let fx = (cx - core_x0) * scale - 0.5;
                let p = (dst_row + dx) * 3;
                rgb.data[p..p + 3].copy_from_slice(&sample_bilinear_rgb(img, fx, fy));
            }
        }
    };

    // Process `z 8` row-by-row: encode dirty `z 8` immediately and keep only `z 7` parent
    // quadrants for tiles that have a dirty ancestor.
    let mut z8_by_py: BTreeMap<u32, Vec<TileId>> = BTreeMap::new();
    for tid in need_z8 {
        z8_by_py.entry(tid.y / 2).or_default().push(tid);
    }

    let mut written_map: HashMap<TileId, u64> = HashMap::new();
    let mut kept_dirty: HashSet<TileId> = HashSet::new();
    let mut z7_groups: BTreeMap<TileId, Vec<(u32, u32, Rgb)>> = BTreeMap::new();

    for (_py, row_tids) in z8_by_py {
        type NightZ8Out = (TileId, bool, Option<(TileId, u32, u32, Rgb)>, Option<u64>);
        let res_vec: Vec<Result<NightZ8Out, String>> = row_tids
            .into_par_iter()
            .map(|tid| {
                let indices = &sources[&tid];
                let Some(rgb) = sample_z8_tile(
                    tid,
                    indices,
                    cells,
                    &cache,
                    DEPTH_TILE_PX,
                    &load_night,
                    &|| Rgb::filled(DEPTH_TILE_PX, [0, 0, 0]),
                    &write_night_rect,
                    &|r| (!is_black_rgb(&r.data)).then_some(r),
                )?
                else {
                    return Ok((tid, false, None, None));
                };
                let sz = if dirty_tiles.contains(&tid) {
                    let enc = encode_webp(&rgb, NIGHT_QUALITY)?;
                    Some(write_webp_tile(out_dir, tid, &enc)?)
                } else {
                    None
                };
                let parent_quad = if need_for_z7.contains(&tid) {
                    tid.parent().map(|p| (p, tid.x % 2, tid.y % 2, rgb.half()))
                } else {
                    None
                };
                Ok((tid, true, parent_quad, sz))
            })
            .collect();
        for res in res_vec {
            let (tid, non_empty, parent_quad, sz) = res?;
            if non_empty && dirty_tiles.contains(&tid) {
                kept_dirty.insert(tid);
            }
            if let Some(sz) = sz {
                written_map.insert(tid, sz);
            }
            if let Some((p, qx, qy, half)) = parent_quad {
                z7_groups.entry(p).or_default().push((qx, qy, half));
            }
        }
    }

    let mut levels: BTreeMap<u8, BTreeMap<TileId, Rgb>> = BTreeMap::new();
    if !z7_groups.is_empty() {
        let z7: BTreeMap<TileId, Rgb> = z7_groups
            .into_par_iter()
            .filter_map(|(pid, kids)| {
                let mut rgb = Rgb::filled(DEPTH_TILE_PX, [0, 0, 0]);
                for (qx, qy, half) in kids {
                    rgb.paste(&half, qx * DEPTH_TILE_PX / 2, qy * DEPTH_TILE_PX / 2);
                }
                (!is_black_rgb(&rgb.data)).then_some((pid, rgb))
            })
            .collect();
        if !z7.is_empty() {
            levels.insert(7, z7);
            for z in [6u8, 5, 4, 3] {
                let children = levels.get(&(z + 1)).expect("night child level present");
                let mut groups: BTreeMap<TileId, Vec<(u32, u32, &Rgb)>> = BTreeMap::new();
                for (&cid, data) in children {
                    if let Some(p) = cid.parent()
                        && has_dirty_self_or_ancestor(p, dirty_tiles)
                    {
                        groups
                            .entry(p)
                            .or_default()
                            .push((cid.x % 2, cid.y % 2, data));
                    }
                }
                let built: BTreeMap<TileId, Rgb> = groups
                    .into_par_iter()
                    .filter_map(|(pid, kids)| {
                        let mut rgb = Rgb::filled(DEPTH_TILE_PX, [0, 0, 0]);
                        for (qx, qy, child) in kids {
                            rgb.paste(
                                &child.half(),
                                qx * DEPTH_TILE_PX / 2,
                                qy * DEPTH_TILE_PX / 2,
                            );
                        }
                        (!is_black_rgb(&rgb.data)).then_some((pid, rgb))
                    })
                    .collect();
                if built.is_empty() {
                    break;
                }
                levels.insert(z, built);
            }
        }
    }

    let mut to_encode: Vec<(TileId, Rgb)> = Vec::new();
    for &z in &DEPTH_LEVELS {
        if z == WORLD_LEVEL {
            continue;
        }
        if let Some(mut map) = levels.remove(&z) {
            for &tid in dirty_tiles.iter().filter(|t| t.z == z) {
                if let Some(rgb) = map.remove(&tid) {
                    kept_dirty.insert(tid);
                    to_encode.push((tid, rgb));
                }
            }
        }
    }

    let enc_res: Vec<Result<(TileId, u64), String>> = to_encode
        .into_par_iter()
        .map(|(tid, rgb)| {
            let encoded = encode_webp(&rgb, NIGHT_QUALITY)?;
            let sz = write_webp_tile(out_dir, tid, &encoded)?;
            Ok((tid, sz))
        })
        .collect();
    for res in enc_res {
        let (tid, sz) = res?;
        written_map.insert(tid, sz);
    }
    Ok((written_map, kept_dirty))
}

fn build_fg_dirty(
    tiles_dir: &Path,
    cells: &[CellInput],
    sources: &BTreeMap<TileId, Vec<usize>>,
    tones: &LegacyToneMap,
    dirty_tiles: &HashSet<TileId>,
    out_dir: &Path,
) -> Result<(HashMap<TileId, u64>, HashSet<TileId>), String> {
    let cache: CellCache<usize, Rgba> = CellCache::new(LAYER_CACHE_CAP);

    // Group work by `z 7` tile `(px, py)` so each `2x2` `z 8` block shares decoded cells and
    // streams row-band by row-band without holding all 2,332 decoded `fg` cells or `z 8` grids.
    let mut blocks_by_py: BTreeMap<u32, BTreeMap<u32, (bool, Vec<TileId>)>> = BTreeMap::new();
    for &tid in dirty_tiles {
        match tid.z {
            7 => {
                blocks_by_py
                    .entry(tid.y)
                    .or_default()
                    .entry(tid.x)
                    .or_insert_with(|| (false, Vec::new()))
                    .0 = true;
            }
            8 => {
                let p = tid.parent().expect("z 8 parent");
                blocks_by_py
                    .entry(p.y)
                    .or_default()
                    .entry(p.x)
                    .or_insert_with(|| (false, Vec::new()))
                    .1
                    .push(tid);
            }
            _ => {}
        }
    }

    let load_fg = |c: &CellInput| -> Result<Rgba, String> {
        let mut fg = decode_cell_file(c, decode_webp_rgba)?;
        let stitched_path = safe_join(&tiles_dir.join("stitched"), &c.rel)?;
        let tone_spec = tones.get(c.cell);
        let aux = if stitched_path.exists() || tone_spec.is_some() {
            let aux_path = safe_join(&tiles_dir.join("aux"), &c.rel)?;
            if aux_path.exists() {
                let aux_bytes =
                    std::fs::read(&aux_path).map_err(|e| format!("{}: {e}", aux_path.display()))?;
                Some(decode_webp_rgba(&aux_bytes)?)
            } else {
                None
            }
        } else {
            None
        };
        if stitched_path.exists() {
            let stitched_bytes = std::fs::read(&stitched_path)
                .map_err(|e| format!("{}: {e}", stitched_path.display()))?;
            let stitched = decode_webp(&stitched_bytes)?;
            sanitize_fg_cell(&mut fg, &stitched, aux.as_ref());
        }
        if let Some(spec) = tone_spec {
            crate::tone::debullseye_rgba(&mut fg.data, fg.size, spec, aux.as_ref());
        }
        Ok(fg)
    };
    let fg_n = TILE_PX as usize;
    let write_fg_rect = |img: &Rgba,
                         tile_x0: f64,
                         tile_y0: f64,
                         step: f64,
                         core_x0: f64,
                         core_y0: f64,
                         dx0: usize,
                         dx1: usize,
                         dy0: usize,
                         dy1: usize,
                         rgba: &mut Rgba| {
        let sz = img.size as usize;
        if sz == 0 {
            return;
        }
        if img.size == CELL_PX as u32 && (step - 1.0).abs() < 1e-9 {
            let lx0 = (tile_x0 - core_x0).round() as isize + dx0 as isize;
            let ly0 = (tile_y0 - core_y0).round() as isize + dy0 as isize;
            let w = dx1 - dx0;
            let h = dy1 - dy0;
            if lx0 >= 0 && ly0 >= 0 && (lx0 as usize + w) <= sz && (ly0 as usize + h) <= sz {
                let row_bytes = w * 4;
                for dy in dy0..dy1 {
                    let sy = ly0 as usize + (dy - dy0);
                    let sp = (sy * sz + lx0 as usize) * 4;
                    let dp = (dy * fg_n + dx0) * 4;
                    rgba.data[dp..dp + row_bytes].copy_from_slice(&img.data[sp..sp + row_bytes]);
                }
                return;
            }
        }
        let scale = sz as f64 / CELL_PX;
        let max_idx = (sz - 1) as f64;
        for dy in dy0..dy1 {
            let cy = tile_y0 + (dy as f64 + 0.5) * step;
            let ly = ((cy - core_y0) * scale).floor().clamp(0.0, max_idx) as usize;
            let src_row = ly * sz;
            let dst_row = dy * fg_n;
            for dx in dx0..dx1 {
                let cx = tile_x0 + (dx as f64 + 0.5) * step;
                let lx = ((cx - core_x0) * scale).floor().clamp(0.0, max_idx) as usize;
                let sp = (src_row + lx) * 4;
                let dp = (dst_row + dx) * 4;
                rgba.data[dp..dp + 4].copy_from_slice(&img.data[sp..sp + 4]);
            }
        }
    };

    let mut written_map: HashMap<TileId, u64> = HashMap::new();
    let mut kept_dirty: HashSet<TileId> = HashSet::new();

    for (py, row_blocks) in blocks_by_py {
        let jobs: Vec<(u32, bool, Vec<TileId>)> = row_blocks
            .into_iter()
            .map(|(px, (dirty_z7, dirty_z8s))| (px, dirty_z7, dirty_z8s))
            .collect();
        let results: Vec<Result<Vec<(TileId, Option<u64>)>, String>> = jobs
            .into_par_iter()
            .map(|(px, dirty_z7, dirty_z8s)| {
                let p7 = TileId::new(7, px, py);
                let mut block_out = Vec::new();
                let mut z7_img = dirty_z7.then(|| Rgba::filled(TILE_PX, [0, 0, 0, 0]));
                let mut z7_any = false;

                for (cid, qx, qy) in p7.children() {
                    let z8_dirty = dirty_z8s.contains(&cid);
                    if !z8_dirty && !dirty_z7 {
                        continue;
                    }
                    let Some(indices) = sources.get(&cid) else {
                        continue;
                    };
                    let Some(z8_rgba) = sample_z8_tile(
                        cid,
                        indices,
                        cells,
                        &cache,
                        TILE_PX,
                        &load_fg,
                        &|| Rgba::filled(TILE_PX, [0, 0, 0, 0]),
                        &write_fg_rect,
                        &|r| fg_opaque_ok(&r.data).then_some(r),
                    )?
                    else {
                        continue;
                    };
                    if z8_dirty {
                        let enc = encode_webp_rgba(&z8_rgba, FG_QUALITY)?;
                        let sz = write_webp_tile(out_dir, cid, &enc)?;
                        block_out.push((cid, Some(sz)));
                    }
                    if let Some(ref mut parent_rgba) = z7_img {
                        parent_rgba.paste(
                            &z8_rgba.half_premul(),
                            qx * TILE_PX / 2,
                            qy * TILE_PX / 2,
                        );
                        z7_any = true;
                    }
                }

                if let Some(parent_rgba) = z7_img
                    && z7_any
                    && parent_rgba.data.as_chunks::<4>().0.iter().any(|p| p[3] > 8)
                {
                    let enc = encode_webp_rgba(&parent_rgba, FG_QUALITY)?;
                    let sz = write_webp_tile(out_dir, p7, &enc)?;
                    block_out.push((p7, Some(sz)));
                }
                Ok(block_out)
            })
            .collect();

        for res in results {
            for (tid, sz) in res? {
                kept_dirty.insert(tid);
                if let Some(sz) = sz {
                    written_map.insert(tid, sz);
                }
            }
        }
    }

    Ok((written_map, kept_dirty))
}

pub fn build(kind: LayerKind, tiles_dir: &Path, out_dir: &Path) -> Result<LayerSummary, String> {
    let tones = if kind == LayerKind::Fg {
        Some(LegacyToneMap::load(tiles_dir)?)
    } else {
        None
    };
    let cells = load_inputs(kind, tiles_dir, tones.as_ref())?;
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let sources = z8_sources(&cells);

    let mut settings = Fnv::new();
    settings.str(kind.version());
    settings.u64(u64::from(kind.tile_px()));
    let settings = settings.finish();

    // Compute per-tile spatial input hashes bottom-up from z 8 without decoding any WebPs.
    let mut cand_hashes: BTreeMap<TileId, u64> = BTreeMap::new();
    for (&tid, indices) in &sources {
        let mut h = Fnv::new();
        h.u64(settings);
        h.u64(u64::from(WORLD_LEVEL));
        h.u64(u64::from(tid.x));
        h.u64(u64::from(tid.y));
        h.u64(indices.len() as u64);
        for &cidx in indices {
            let c = &cells[cidx];
            h.i64(c.cell.i.into());
            h.i64(c.cell.j.into());
            h.u64(c.input_hash);
        }
        cand_hashes.insert(tid, h.finish());
    }
    for z in (3..WORLD_LEVEL).rev() {
        let children: Vec<(TileId, u64)> = cand_hashes
            .range(TileId::new(z + 1, 0, 0)..TileId::new(z + 2, 0, 0))
            .map(|(&t, &h)| (t, h))
            .collect();
        let mut groups: BTreeMap<TileId, Vec<(u32, u32, u64)>> = BTreeMap::new();
        for (cid, chash) in children {
            if let Some(p) = cid.parent() {
                groups
                    .entry(p)
                    .or_default()
                    .push((cid.x % 2, cid.y % 2, chash));
            }
        }
        for (pid, kids) in groups {
            let mut h = Fnv::new();
            h.u64(settings);
            h.u64(u64::from(z));
            h.u64(u64::from(pid.x));
            h.u64(u64::from(pid.y));
            for (qx, qy, ch) in kids {
                h.u64(u64::from(qx) | (u64::from(qy) << 1));
                h.u64(ch);
            }
            cand_hashes.insert(pid, h.finish());
        }
    }

    let mut row_band_hashers: BTreeMap<(u8, u32), Fnv> = BTreeMap::new();
    let mut layer_candidates: Vec<(TileId, u64)> = Vec::new();
    for &z in kind.levels() {
        for (&tid, &h) in cand_hashes.range(TileId::new(z, 0, 0)..TileId::new(z + 1, 0, 0)) {
            layer_candidates.push((tid, h));
            let rh = row_band_hashers.entry((z, tid.y)).or_default();
            rh.u64(u64::from(tid.x));
            rh.u64(h);
        }
    }
    let row_band_hashes: BTreeMap<(u8, u32), u64> = row_band_hashers
        .into_iter()
        .map(|(k, f)| (k, f.finish()))
        .collect();

    let manifest_path = out_dir.join("manifest.txt");
    let old = read_manifest(&manifest_path);
    let old_empty_bands = read_empty_bands(&manifest_path);

    let mut dirty_tiles: HashSet<TileId> = HashSet::new();
    let mut new_hashes = Hashes::new();
    let mut empty_bands: BTreeMap<(u8, u32), u64> = BTreeMap::new();
    let mut cand_map: HashMap<TileId, u64> = HashMap::with_capacity(layer_candidates.len());

    for (tid, h) in layer_candidates {
        cand_map.insert(tid, h);
        if old.get(&tid) == Some(&h) {
            if out_dir.join(tid.path("webp")).exists() {
                new_hashes.insert(tid, h);
            } else {
                dirty_tiles.insert(tid);
            }
        } else if !old.contains_key(&tid)
            && old_empty_bands.get(&(tid.z, tid.y)) == row_band_hashes.get(&(tid.z, tid.y))
        {
            empty_bands.insert((tid.z, tid.y), row_band_hashes[&(tid.z, tid.y)]);
        } else {
            dirty_tiles.insert(tid);
        }
    }

    let mut written_map: HashMap<TileId, u64> = HashMap::new();
    if !dirty_tiles.is_empty() {
        let (wm, kept_dirty) = match kind {
            LayerKind::Aux => build_aux_dirty(&cells, &sources, &dirty_tiles, out_dir)?,
            LayerKind::Night => build_night_dirty(&cells, &sources, &dirty_tiles, out_dir)?,
            LayerKind::Fg => build_fg_dirty(
                tiles_dir,
                &cells,
                &sources,
                tones.as_ref().expect("fg tones loaded"),
                &dirty_tiles,
                out_dir,
            )?,
        };
        written_map = wm;
        for &tid in &dirty_tiles {
            if kept_dirty.contains(&tid) {
                new_hashes.insert(tid, cand_map[&tid]);
            } else {
                empty_bands.insert((tid.z, tid.y), row_band_hashes[&(tid.z, tid.y)]);
            }
        }
    }

    let _ = std::fs::remove_file(&manifest_path);
    for t in old.keys().filter(|t| !new_hashes.contains_key(t)) {
        let p = out_dir.join(t.path("webp"));
        let _ = std::fs::remove_file(&p);
        if let Some(x_dir) = p.parent().filter(|d| *d != out_dir) {
            let _ = std::fs::remove_dir(x_dir);
            if let Some(z_dir) = x_dir.parent().filter(|d| *d != out_dir) {
                let _ = std::fs::remove_dir(z_dir);
            }
        }
    }

    let tile_px = kind.tile_px();
    let mut reports = Vec::new();
    let (mut total_tiles, mut total_written, mut total_bytes) = (0usize, 0usize, 0u64);
    for &z in kind.levels() {
        let tiles_at_z: Vec<TileId> = new_hashes
            .range(TileId::new(z, 0, 0)..TileId::new(z + 1, 0, 0))
            .map(|(&t, _)| t)
            .collect();
        if tiles_at_z.is_empty() {
            continue;
        }
        let mut rep = LevelReport::default();
        for tid in tiles_at_z {
            rep.tiles += 1;
            if let Some(&sz) = written_map.get(&tid) {
                rep.written += 1;
                rep.bytes += sz;
            } else {
                rep.bytes += std::fs::metadata(out_dir.join(tid.path("webp")))
                    .map(|m| m.len())
                    .unwrap_or(0);
            }
        }
        total_tiles += rep.tiles;
        total_written += rep.written;
        total_bytes += rep.bytes;
        reports.push((z, rep));
    }

    write_layer_manifest(kind, &manifest_path, &new_hashes, &empty_bands)
        .map_err(|e| e.to_string())?;
    let meta = serde_json::json!({
        "layer": kind.name(),
        "tile_px": tile_px,
        "format": kind.format_str(),
        "levels": reports.iter().map(|(z, r)| serde_json::json!({"z": z, "tiles": r.tiles, "bytes": r.bytes})).collect::<Vec<_>>(),
        "tiles": total_tiles,
        "bytes": total_bytes,
    });
    std::fs::write(
        out_dir.join(format!("{}.json", kind.name())),
        serde_json::to_string_pretty(&meta).expect("json"),
    )
    .map_err(|e| e.to_string())?;

    Ok(LayerSummary {
        reports,
        total_tiles,
        total_written,
        total_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::img::encode_webp_lossless;

    fn tmp_dir(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "itaverso-tiler-layers-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn aux_bitfield_halving_preserves_semantic_class_and_vp8l_roundtrips() {
        let root = tmp_dir("aux");
        let tiles = root.join("tiles");
        std::fs::create_dir_all(tiles.join("aux/centro")).unwrap();

        // Cell (0, 0) at 256x256: top half = glass class 6 with window_glass=1, bottom half = terracotta roof class 4.
        let mut cell = Rgba::filled(256, [0, 0, 0, 255]);
        for y in 0..256usize {
            for x in 0..256usize {
                let p = (y * 256 + x) * 4;
                if y < 128 {
                    cell.data[p..p + 4].copy_from_slice(&[140, 110, (6 << 5) | (2 << 2) | 1, 255]);
                } else {
                    cell.data[p..p + 4].copy_from_slice(&[96, 164, (4 << 5) | (5 << 2), 255]);
                }
            }
        }
        std::fs::write(
            tiles.join("aux/centro/x0_y0.webp"),
            encode_webp_rgba_lossless(&cell).unwrap(),
        )
        .unwrap();
        std::fs::write(
            tiles.join("aux/index.json"),
            serde_json::json!({
                "version": "aux-v1",
                "core_px": 256,
                "cells": { "x0_y0": { "i": 0, "j": 0, "area": "centro", "file": "centro/x0_y0.webp" } }
            })
            .to_string(),
        )
        .unwrap();

        let out = root.join("out-aux");
        let sum = build(LayerKind::Aux, &tiles, &out).unwrap();
        assert!(sum.total_tiles > 0);
        assert_eq!(sum.total_written, sum.total_tiles);

        let manifest = std::fs::read_to_string(out.join("manifest.txt")).unwrap();
        assert!(
            !manifest.lines().any(|l| l.starts_with("8 ")),
            "aux pyramid must omit redundant z 8 tiles"
        );
        let z7_tid = manifest
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .find_map(|l| {
                let mut it = l.split_whitespace();
                let z: u8 = it.next()?.parse().ok()?;
                let x: u32 = it.next()?.parse().ok()?;
                let y: u32 = it.next()?.parse().ok()?;
                (z == 7).then_some(TileId::new(z, x, y))
            })
            .expect("at least one z 7 tile");
        let bytes = std::fs::read(out.join(z7_tid.path("webp"))).unwrap();
        assert_eq!(&bytes[12..16], b"VP8L");
        let decoded = decode_webp_rgba(&bytes).unwrap();
        assert_eq!(decoded.size, 256);
        assert!(decoded.data.chunks(4).all(|px| px[3] == 255));
        assert!(
            decoded
                .data
                .chunks(4)
                .any(|px| (px[2] >> 5) == 6 && (px[2] & 1) == 1),
            "class 6 window_glass bit preserved verbatim"
        );

        let rerun = build(LayerKind::Aux, &tiles, &out).unwrap();
        assert_eq!(
            rerun.total_written, 0,
            "second run must skip unchanged aux tiles"
        );

        // Verify foreign class-6 glass does not bleed into winning roof class 4
        let block = [
            Some([100, 100, (4 << 5) | (3 << 2), 255]),
            Some([100, 100, (4 << 5) | (3 << 2), 255]),
            Some([100, 100, (4 << 5) | (3 << 2), 255]),
            Some([120, 120, (6 << 5) | (1 << 2) | 1, 255]),
        ];
        let halved = downsample_aux_half(&block, 2);
        let px = halved[0].expect("halved pixel");
        assert_eq!((px[2] >> 5) & 7, 4);
        assert_eq!(px[2] & 1, 0, "foreign glass bit must not leak onto class 4");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn night_drops_black_tiles_and_fg_uses_premultiplied_levels_7_and_8() {
        let root = tmp_dir("night-fg");
        let tiles = root.join("tiles");
        std::fs::create_dir_all(tiles.join("night/centro")).unwrap();
        std::fs::create_dir_all(tiles.join("fg/centro")).unwrap();

        // Lit cell (0, 0), dark unlit cell (1, 0)
        let lit = Rgb::filled(256, [240, 180, 90]);
        let dark = Rgb::filled(256, [0, 0, 0]);
        std::fs::write(
            tiles.join("night/centro/x0_y0.webp"),
            encode_webp(&lit, 90.0).unwrap(),
        )
        .unwrap();
        std::fs::write(
            tiles.join("night/centro/x1_y0.webp"),
            encode_webp(&dark, 90.0).unwrap(),
        )
        .unwrap();
        std::fs::write(
            tiles.join("night/index.json"),
            serde_json::json!({
                "version": "night-v1",
                "core_px": 256,
                "cells": {
                    "x0_y0": { "i": 0, "j": 0, "area": "centro", "file": "night/centro/x0_y0.webp" },
                    "x1_y0": { "i": 1, "j": 0, "area": "centro", "file": "centro/x1_y0.webp" }
                }
            })
            .to_string(),
        )
        .unwrap();

        let out_night = root.join("out-night");
        let sum_night = build(LayerKind::Night, &tiles, &out_night).unwrap();
        assert!(sum_night.total_tiles > 0);
        // Only x0_y0 is lit: no z8 tile strictly inside x1_y0 should exist
        let x1_only_tile = tiles_touching(8, cell_core_px(Cell::new(1, 0)))
            .0
            .find(|&tx| {
                let x0 = f64::from(tx) * f64::from(TILE_PX) + ORIGIN_PX.0 as f64;
                x0 >= cell_core_px(Cell::new(1, 0)).x0
            });
        if let Some(tx) = x1_only_tile {
            let ty = tiles_touching(8, cell_core_px(Cell::new(1, 0)))
                .1
                .next()
                .unwrap();
            assert!(!out_night.join(TileId::new(8, tx, ty).path("webp")).exists());
        }

        // Foreground cutout cell (0, 0) at 896x896 with centered warm belltower cutout
        let mut fg = Rgba::filled(CELL_PX as u32, [0, 0, 0, 0]);
        for y in 200..700usize {
            for x in 200..700usize {
                let p = (y * CELL_PX as usize + x) * 4;
                fg.data[p..p + 4].copy_from_slice(&[200, 105, 61, 255]);
            }
        }
        std::fs::write(
            tiles.join("fg/centro/x0_y0.webp"),
            encode_webp_rgba_lossless(&fg).unwrap(),
        )
        .unwrap();
        std::fs::write(
            tiles.join("fg/index.json"),
            serde_json::json!({
                "version": "fg-v1",
                "core_px": 896,
                "cells": { "x0_y0": { "i": 0, "j": 0, "area": "centro", "file": "centro/x0_y0.webp" } }
            })
            .to_string(),
        )
        .unwrap();

        let out_fg = root.join("out-fg");
        let sum_fg = build(LayerKind::Fg, &tiles, &out_fg).unwrap();
        let levels: Vec<u8> = sum_fg.reports.iter().map(|(z, _)| *z).collect();
        assert_eq!(levels, vec![7, 8]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn fg_sanitizes_hallucinated_cutout_against_stitched_base() {
        let root = tmp_dir("fg-sanitize");
        let tiles = root.join("tiles");
        std::fs::create_dir_all(tiles.join("fg/centro")).unwrap();
        std::fs::create_dir_all(tiles.join("stitched/centro")).unwrap();
        std::fs::create_dir_all(tiles.join("aux/centro")).unwrap();

        // Cell (-2, 2): ocean stitched base + aux water, with hallucinated terracotta building in fg
        let sea_stitched = Rgb::filled(CELL_PX as u32, [26, 142, 166]);
        let sea_aux = Rgba::filled(256, [128, 128, 1 << 5, 255]);
        let mut fake_fg = Rgba::filled(CELL_PX as u32, [0, 0, 0, 0]);
        for y in 200..650usize {
            for x in 150..550usize {
                let p = (y * CELL_PX as usize + x) * 4;
                fake_fg.data[p..p + 4].copy_from_slice(&[205, 115, 72, 255]);
            }
        }
        std::fs::write(
            tiles.join("stitched/centro/x-2_y2.webp"),
            encode_webp_lossless(&sea_stitched).unwrap(),
        )
        .unwrap();
        std::fs::write(
            tiles.join("aux/centro/x-2_y2.webp"),
            encode_webp_rgba_lossless(&sea_aux).unwrap(),
        )
        .unwrap();
        std::fs::write(
            tiles.join("fg/centro/x-2_y2.webp"),
            encode_webp_rgba_lossless(&fake_fg).unwrap(),
        )
        .unwrap();
        std::fs::write(
            tiles.join("fg/index.json"),
            serde_json::json!({
                "version": "fg-v1",
                "core_px": 896,
                "cells": { "x-2_y2": { "i": -2, "j": 2, "area": "centro", "file": "centro/x-2_y2.webp" } }
            })
            .to_string(),
        )
        .unwrap();

        let out_fake = root.join("out-fake");
        let sum_fake = build(LayerKind::Fg, &tiles, &out_fake).unwrap();
        assert_eq!(sum_fake.total_tiles, 0, "hallucinated sea fg cell dropped");

        // Now add cell (0, 0) whose fg cutout matches its stitched terracotta roof
        let mut roof_stitched = Rgb::filled(CELL_PX as u32, [26, 142, 166]);
        let mut good_fg = Rgba::filled(CELL_PX as u32, [0, 0, 0, 0]);
        for y in 200..650usize {
            for x in 200..650usize {
                let ps = (y * CELL_PX as usize + x) * 3;
                roof_stitched.data[ps..ps + 3].copy_from_slice(&[200, 105, 61]);
                let pf = (y * CELL_PX as usize + x) * 4;
                good_fg.data[pf..pf + 4].copy_from_slice(&[200, 105, 61, 255]);
            }
        }
        std::fs::write(
            tiles.join("stitched/centro/x0_y0.webp"),
            encode_webp_lossless(&roof_stitched).unwrap(),
        )
        .unwrap();
        std::fs::write(
            tiles.join("fg/centro/x0_y0.webp"),
            encode_webp_rgba_lossless(&good_fg).unwrap(),
        )
        .unwrap();
        std::fs::write(
            tiles.join("fg/index.json"),
            serde_json::json!({
                "version": "fg-v1",
                "core_px": 896,
                "cells": {
                    "x-2_y2": { "i": -2, "j": 2, "area": "centro", "file": "centro/x-2_y2.webp" },
                    "x0_y0": { "i": 0, "j": 0, "area": "centro", "file": "centro/x0_y0.webp" }
                }
            })
            .to_string(),
        )
        .unwrap();

        let out_mixed = root.join("out-mixed");
        let sum_mixed = build(LayerKind::Fg, &tiles, &out_mixed).unwrap();
        let levels: Vec<u8> = sum_mixed.reports.iter().map(|(z, _)| *z).collect();
        assert_eq!(levels, vec![7, 8]);
        assert!(sum_mixed.total_tiles > 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn layers_incremental_hashing_skips_unchanged_and_tracks_stitched_deps() {
        let root = tmp_dir("incremental");
        let tiles = root.join("tiles");
        std::fs::create_dir_all(tiles.join("night/centro")).unwrap();
        std::fs::create_dir_all(tiles.join("fg/centro")).unwrap();
        std::fs::create_dir_all(tiles.join("stitched/centro")).unwrap();

        let lit_a = Rgb::filled(256, [240, 180, 90]);
        let lit_b = Rgb::filled(256, [220, 160, 80]);
        let dark = Rgb::filled(256, [0, 0, 0]);
        std::fs::write(
            tiles.join("night/centro/x0_y0.webp"),
            encode_webp(&lit_a, 90.0).unwrap(),
        )
        .unwrap();
        std::fs::write(
            tiles.join("night/centro/x8_y0.webp"),
            encode_webp(&lit_b, 90.0).unwrap(),
        )
        .unwrap();
        std::fs::write(
            tiles.join("night/centro/x0_y-10.webp"),
            encode_webp(&dark, 90.0).unwrap(),
        )
        .unwrap();
        std::fs::write(
            tiles.join("night/index.json"),
            serde_json::json!({
                "version": "night-v1",
                "core_px": 256,
                "cells": {
                    "x0_y0": { "i": 0, "j": 0, "area": "centro", "file": "centro/x0_y0.webp" },
                    "x8_y0": { "i": 8, "j": 0, "area": "centro", "file": "centro/x8_y0.webp" },
                    "x0_y-10": { "i": 0, "j": -10, "area": "centro", "file": "centro/x0_y-10.webp" }
                }
            })
            .to_string(),
        )
        .unwrap();

        let out_night = root.join("out-night");
        let sum1 = build(LayerKind::Night, &tiles, &out_night).unwrap();
        assert_eq!(sum1.total_written, sum1.total_tiles);
        let night_manifest = std::fs::read_to_string(out_night.join("manifest.txt")).unwrap();
        assert!(
            night_manifest.contains("# empty-band "),
            "dark cell row-band must be cached as # empty-band"
        );

        let sum2 = build(LayerKind::Night, &tiles, &out_night).unwrap();
        assert_eq!(
            sum2.total_written, 0,
            "unchanged night build writes 0 tiles"
        );

        // Strictly interior z=8 tile of cell (8, 0) must stay untouched when only cell (0, 0) changes.
        let x8_z8_tid = {
            let (mut xs, mut ys) = tiles_touching(8, cell_core_px(Cell::new(8, 0)));
            let tx = xs.nth(1).unwrap();
            let ty = ys.nth(1).unwrap();
            TileId::new(8, tx, ty)
        };
        let x8_z8_path = out_night.join(x8_z8_tid.path("webp"));
        assert!(x8_z8_path.exists());
        std::fs::write(&x8_z8_path, b"KEEP-NIGHT").unwrap();

        let lit_a2 = Rgb::filled(256, [255, 200, 110]);
        std::fs::write(
            tiles.join("night/centro/x0_y0.webp"),
            encode_webp(&lit_a2, 90.0).unwrap(),
        )
        .unwrap();
        let sum3 = build(LayerKind::Night, &tiles, &out_night).unwrap();
        assert!(sum3.total_written > 0 && sum3.total_written < sum1.total_written);
        assert_eq!(
            std::fs::read(&x8_z8_path).unwrap(),
            b"KEEP-NIGHT",
            "distant untouched night z=8 tile must not be rewritten"
        );

        // Foreground: changing only stitched base without editing fg files must trigger re-sanitize.
        let mut roof_stitched = Rgb::filled(CELL_PX as u32, [26, 142, 166]);
        let mut good_fg = Rgba::filled(CELL_PX as u32, [0, 0, 0, 0]);
        for y in 200..650usize {
            for x in 200..650usize {
                let ps = (y * CELL_PX as usize + x) * 3;
                roof_stitched.data[ps..ps + 3].copy_from_slice(&[200, 105, 61]);
                let pf = (y * CELL_PX as usize + x) * 4;
                good_fg.data[pf..pf + 4].copy_from_slice(&[200, 105, 61, 255]);
            }
        }
        std::fs::write(
            tiles.join("stitched/centro/x0_y0.webp"),
            encode_webp_lossless(&roof_stitched).unwrap(),
        )
        .unwrap();
        std::fs::write(
            tiles.join("stitched/centro/x8_y0.webp"),
            encode_webp_lossless(&roof_stitched).unwrap(),
        )
        .unwrap();
        std::fs::write(
            tiles.join("fg/centro/x0_y0.webp"),
            encode_webp_rgba_lossless(&good_fg).unwrap(),
        )
        .unwrap();
        std::fs::write(
            tiles.join("fg/centro/x8_y0.webp"),
            encode_webp_rgba_lossless(&good_fg).unwrap(),
        )
        .unwrap();
        std::fs::write(
            tiles.join("fg/index.json"),
            serde_json::json!({
                "version": "fg-v1",
                "core_px": 896,
                "cells": {
                    "x0_y0": { "i": 0, "j": 0, "area": "centro", "file": "centro/x0_y0.webp" },
                    "x8_y0": { "i": 8, "j": 0, "area": "centro", "file": "centro/x8_y0.webp" }
                }
            })
            .to_string(),
        )
        .unwrap();

        let out_fg = root.join("out-fg");
        let fg1 = build(LayerKind::Fg, &tiles, &out_fg).unwrap();
        assert!(fg1.total_written > 0);
        let fg2 = build(LayerKind::Fg, &tiles, &out_fg).unwrap();
        assert_eq!(fg2.total_written, 0, "unchanged fg build writes 0 tiles");

        let fg_x8_path = out_fg.join(x8_z8_tid.path("webp"));
        assert!(fg_x8_path.exists());
        std::fs::write(&fg_x8_path, b"KEEP-FG").unwrap();

        // Replace (0, 0) stitched base with sea so (0, 0) fg becomes hallucinated & gets dropped.
        let sea = Rgb::filled(CELL_PX as u32, [26, 142, 166]);
        std::fs::write(
            tiles.join("stitched/centro/x0_y0.webp"),
            encode_webp_lossless(&sea).unwrap(),
        )
        .unwrap();
        let fg3 = build(LayerKind::Fg, &tiles, &out_fg).unwrap();
        assert!(
            fg3.total_tiles < fg1.total_tiles,
            "stitched change must re-sanitize x0_y0 and drop its tiles"
        );
        assert_eq!(
            std::fs::read(&fg_x8_path).unwrap(),
            b"KEEP-FG",
            "distant untouched fg z=8 tile must not be rewritten"
        );

        let _ = std::fs::remove_dir_all(&root);
    }
}
