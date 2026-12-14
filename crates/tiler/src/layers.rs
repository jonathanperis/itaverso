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

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use itaverso_shared::depth::{DEPTH_LEVELS, DEPTH_TILE_PX};
use itaverso_shared::grid::{CELL_PX, Cell, cell_core_px};
use itaverso_shared::pyramid::{ORIGIN_PX, TILE_PX, TileId, WORLD_LEVEL, tiles_touching};
use rayon::prelude::*;

use crate::build::{Hashes, LevelReport, read_manifest};
use crate::hash::Fnv;
use crate::img::{
    Rgb, Rgba, decode_webp, decode_webp_rgba, encode_webp, encode_webp_rgba,
    encode_webp_rgba_lossless,
};

const AUX_LEVELS: [u8; 4] = [3, 5, 6, 7];
const FG_LEVELS: [u8; 2] = [7, 8];
const NIGHT_QUALITY: f32 = 85.0;
const FG_QUALITY: f32 = 90.0;
const FG_MIN_OPAQUE_SHARE_NUM: usize = 1;
const FG_MIN_OPAQUE_SHARE_DEN: usize = 500; // 0.2% of 512x512 = 524 px
const AUX_EMPTY_PX: [u8; 4] = [128, 128, 4 << 2, 255];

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
            Self::Aux => "aux-pyr-v1",
            Self::Night => "night-pyr-v1",
            Self::Fg => "fg-pyr-v3",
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
}

fn load_inputs(kind: LayerKind, tiles_dir: &Path) -> Result<Vec<CellInput>, String> {
    let src_root = tiles_dir.join(kind.name());
    let idx_path = src_root.join("index.json");
    let text =
        std::fs::read_to_string(&idx_path).map_err(|e| format!("{}: {e}", idx_path.display()))?;
    let idx: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", idx_path.display()))?;

    let mut cells = BTreeMap::new();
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
            let file = src_root.join(&rel);
            let cell = Cell::new(i as i32, j as i32);
            cells.insert(cell, CellInput { cell, rel, file });
        }
    }
    Ok(cells.into_values().collect())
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

/// Groups level `(z + 1)` tiles by parent at level `z`.
fn group_by_parent<T>(children: &BTreeMap<TileId, T>) -> BTreeMap<TileId, Vec<(u32, u32, &T)>> {
    let mut groups: BTreeMap<TileId, Vec<(u32, u32, &T)>> = BTreeMap::new();
    for (&cid, data) in children {
        if let Some(p) = cid.parent() {
            groups
                .entry(p)
                .or_default()
                .push((cid.x % 2, cid.y % 2, data));
        }
    }
    groups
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

fn nearest_cell_xy(cx: f64, cy: f64, core_x0: f64, core_y0: f64, sz: usize) -> (usize, usize) {
    let lx = (((cx - core_x0) / CELL_PX) * sz as f64)
        .floor()
        .clamp(0.0, (sz - 1) as f64) as usize;
    let ly = (((cy - core_y0) / CELL_PX) * sz as f64)
        .floor()
        .clamp(0.0, (sz - 1) as f64) as usize;
    (lx, ly)
}

fn decode_cell_file<T>(
    c: &CellInput,
    decode: impl Fn(&[u8]) -> Result<T, String>,
) -> Result<T, String> {
    let bytes = std::fs::read(&c.file).map_err(|e| format!("{}: {e}", c.file.display()))?;
    decode(&bytes)
}

#[allow(clippy::too_many_arguments)]
fn sample_z8<T, G>(
    cells: &[CellInput],
    sources: &BTreeMap<TileId, Vec<usize>>,
    tile_px: u32,
    load: impl Fn(&CellInput) -> Result<T, String> + Sync + Send,
    init: impl Fn() -> G + Sync,
    write_px: impl Fn(&T, f64, f64, f64, f64, &mut G, usize) + Sync,
    keep: impl Fn(G) -> Option<G> + Sync,
) -> Result<BTreeMap<TileId, G>, String>
where
    T: Send + Sync,
    G: Send,
{
    let decoded: Vec<T> = cells.par_iter().map(load).collect::<Result<Vec<_>, _>>()?;
    let n = tile_px as usize;
    let step = f64::from(TILE_PX / tile_px);
    Ok(sources
        .par_iter()
        .filter_map(|(&tid, indices)| {
            let tile_x0 = f64::from(tid.x) * f64::from(TILE_PX) + ORIGIN_PX.0 as f64;
            let tile_y0 = f64::from(tid.y) * f64::from(TILE_PX) + ORIGIN_PX.1 as f64;
            let mut grid = init();
            for dy in 0..n {
                let cy = tile_y0 + (dy as f64 + 0.5) * step;
                for dx in 0..n {
                    let cx = tile_x0 + (dx as f64 + 0.5) * step;
                    for &cidx in indices {
                        let core = cell_core_px(cells[cidx].cell);
                        if cx >= core.x0 && cx < core.x1 && cy >= core.y0 && cy < core.y1 {
                            write_px(
                                &decoded[cidx],
                                cx,
                                cy,
                                core.x0,
                                core.y0,
                                &mut grid,
                                dy * n + dx,
                            );
                            break;
                        }
                    }
                }
            }
            keep(grid).map(|g| (tid, g))
        })
        .collect())
}

fn build_aux(
    cells: &[CellInput],
    sources: &BTreeMap<TileId, Vec<usize>>,
) -> Result<BTreeMap<u8, BTreeMap<TileId, Vec<u8>>>, String> {
    let n = DEPTH_TILE_PX as usize;
    let z8_opt = sample_z8(
        cells,
        sources,
        DEPTH_TILE_PX,
        |c| decode_cell_file(c, decode_webp_rgba),
        || vec![None; n * n],
        |img, cx, cy, x0, y0, grid, slot| {
            let sz = img.size as usize;
            let (lx, ly) = nearest_cell_xy(cx, cy, x0, y0, sz);
            let p = (ly * sz + lx) * 4;
            grid[slot] = Some([
                img.data[p] & 0xfe,
                img.data[p + 1] & 0xfe,
                img.data[p + 2],
                255,
            ]);
        },
        |grid| grid.iter().any(Option::is_some).then_some(grid),
    )?;

    let mut grids: BTreeMap<u8, BTreeMap<TileId, Vec<Option<[u8; 4]>>>> = BTreeMap::new();
    if !z8_opt.is_empty() {
        grids.insert(WORLD_LEVEL, z8_opt);
        for z in [7u8, 6, 5, 4, 3] {
            let children = grids.get(&(z + 1)).expect("aux child level present");
            let built: BTreeMap<TileId, Vec<Option<[u8; 4]>>> = group_by_parent(children)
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

    let mut out = BTreeMap::new();
    for &z in &AUX_LEVELS {
        let Some(lvl) = grids.get(&z) else {
            continue;
        };
        let mut raw_map = BTreeMap::new();
        for (&tid, grid) in lvl {
            let mut rgba = Vec::with_capacity(n * n * 4);
            for slot in grid {
                rgba.extend_from_slice(&slot.unwrap_or(AUX_EMPTY_PX));
            }
            raw_map.insert(tid, rgba);
        }
        out.insert(z, raw_map);
    }
    Ok(out)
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

fn build_night(
    cells: &[CellInput],
    sources: &BTreeMap<TileId, Vec<usize>>,
) -> Result<BTreeMap<u8, BTreeMap<TileId, Vec<u8>>>, String> {
    let z8 = sample_z8(
        cells,
        sources,
        DEPTH_TILE_PX,
        |c| decode_cell_file(c, decode_webp),
        || Rgb::filled(DEPTH_TILE_PX, [0, 0, 0]),
        |img, cx, cy, x0, y0, rgb, slot| {
            let fx = ((cx - x0) / CELL_PX) * img.size as f64 - 0.5;
            let fy = ((cy - y0) / CELL_PX) * img.size as f64 - 0.5;
            let p = slot * 3;
            rgb.data[p..p + 3].copy_from_slice(&sample_bilinear_rgb(img, fx, fy));
        },
        |rgb| (!is_black_rgb(&rgb.data)).then_some(rgb),
    )?;

    let mut levels: BTreeMap<u8, BTreeMap<TileId, Rgb>> = BTreeMap::new();
    if !z8.is_empty() {
        levels.insert(WORLD_LEVEL, z8);
        for z in [7u8, 6, 5, 4, 3] {
            let children = levels.get(&(z + 1)).expect("night child level present");
            let built: BTreeMap<TileId, Rgb> = group_by_parent(children)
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

    let mut out = BTreeMap::new();
    for &z in &DEPTH_LEVELS {
        if let Some(lvl) = levels.remove(&z) {
            out.insert(
                z,
                lvl.into_iter().map(|(tid, rgb)| (tid, rgb.data)).collect(),
            );
        }
    }
    Ok(out)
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

fn is_aux_interior_water(aux: &Rgba, x: usize, y: usize, sz: usize) -> bool {
    let a_sz = aux.size as usize;
    if a_sz == 0 {
        return false;
    }
    let ax = ((x * a_sz) / sz).min(a_sz - 1);
    let ay = ((y * a_sz) / sz).min(a_sz - 1);
    let cls_at = |tx: usize, ty: usize| -> u8 { (aux.data[(ty * a_sz + tx) * 4 + 2] >> 5) & 0x07 };
    cls_at(ax, ay) == 1
        && cls_at(ax.saturating_sub(1), ay) == 1
        && cls_at((ax + 1).min(a_sz - 1), ay) == 1
        && cls_at(ax, ay.saturating_sub(1)) == 1
        && cls_at(ax, (ay + 1).min(a_sz - 1)) == 1
}

/// Clears hallucinated `fg/` pixels that diverge from the canonical stitched RGB core (#280).
fn sanitize_fg_cell(fg: &mut Rgba, stitched: &Rgb, aux: Option<&Rgba>) {
    let sz = fg.size as usize;
    let s_sz = stitched.size as usize;
    if sz == 0 || s_sz == 0 {
        return;
    }

    let n = sz * sz;
    let mut divergent = vec![false; n];
    let mut cell_opaque = 0usize;
    let mut cell_divergent = 0usize;

    for y in 0..sz {
        for x in 0..sz {
            let p = y * sz + x;
            let q = p * 4;
            let alpha = fg.data[q + 3];
            if alpha < FG_ALPHA_CHECK {
                continue;
            }

            let fr = i32::from(fg.data[q]);
            let fgreen = i32::from(fg.data[q + 1]);
            let fb = i32::from(fg.data[q + 2]);
            let thresh3 = if aux.is_some_and(|a| is_aux_interior_water(a, x, y, sz)) {
                FG_MAX_WATER_RGB_DIFF * 3
            } else {
                FG_MAX_RGB_DIFF * 3
            };

            let mut matched = false;
            'offsets: for dy in FG_OFFSETS {
                let fy = (y as isize + dy).clamp(0, sz as isize - 1) as usize;
                let sy = ((fy * s_sz) / sz).min(s_sz - 1);
                for dx in FG_OFFSETS {
                    let fx = (x as isize + dx).clamp(0, sz as isize - 1) as usize;
                    let sx = ((fx * s_sz) / sz).min(s_sz - 1);
                    let sk = (sy * s_sz + sx) * 3;
                    let diff3 = (fr - i32::from(stitched.data[sk])).abs()
                        + (fgreen - i32::from(stitched.data[sk + 1])).abs()
                        + (fb - i32::from(stitched.data[sk + 2])).abs();
                    if diff3 <= thresh3 {
                        matched = true;
                        break 'offsets;
                    }
                }
            }

            if !matched {
                divergent[p] = true;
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

    for by in (0..sz).step_by(FG_BLOCK_PX) {
        let y_end = (by + FG_BLOCK_PX).min(sz);
        for bx in (0..sz).step_by(FG_BLOCK_PX) {
            let x_end = (bx + FG_BLOCK_PX).min(sz);
            let mut blk_opaque = 0usize;
            let mut blk_divergent = 0usize;
            for y in by..y_end {
                for x in bx..x_end {
                    let p = y * sz + x;
                    if fg.data[p * 4 + 3] < FG_ALPHA_CHECK {
                        continue;
                    }
                    blk_opaque += 1;
                    if divergent[p] {
                        blk_divergent += 1;
                    }
                }
            }
            if blk_opaque >= FG_BLOCK_MIN_OPAQUE
                && blk_divergent * FG_BLOCK_MAX_DIVERGENT_DEN
                    > blk_opaque * FG_BLOCK_MAX_DIVERGENT_NUM
            {
                for y in by..y_end {
                    for x in bx..x_end {
                        let q = (y * sz + x) * 4;
                        fg.data[q..q + 4].fill(0);
                    }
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

fn build_fg(
    tiles_dir: &Path,
    cells: &[CellInput],
    sources: &BTreeMap<TileId, Vec<usize>>,
) -> Result<BTreeMap<u8, BTreeMap<TileId, Vec<u8>>>, String> {
    let tones = crate::tone::LegacyToneMap::load(tiles_dir)?;
    let z8 = sample_z8(
        cells,
        sources,
        TILE_PX,
        |c| {
            let mut fg = decode_cell_file(c, decode_webp_rgba)?;
            let stitched_path = tiles_dir.join("stitched").join(&c.rel);
            let tone_spec = tones.get(c.cell);
            let aux = if stitched_path.exists() || tone_spec.is_some() {
                let aux_path = tiles_dir.join("aux").join(&c.rel);
                if aux_path.exists() {
                    let aux_bytes = std::fs::read(&aux_path)
                        .map_err(|e| format!("{}: {e}", aux_path.display()))?;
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
        },
        || Rgba::filled(TILE_PX, [0, 0, 0, 0]),
        |img, cx, cy, x0, y0, rgba, slot| {
            let sz = img.size as usize;
            let (lx, ly) = nearest_cell_xy(cx, cy, x0, y0, sz);
            let sp = (ly * sz + lx) * 4;
            let dp = slot * 4;
            rgba.data[dp..dp + 4].copy_from_slice(&img.data[sp..sp + 4]);
        },
        |rgba| fg_opaque_ok(&rgba.data).then_some(rgba),
    )?;

    let mut out = BTreeMap::new();
    if !z8.is_empty() {
        let z7: BTreeMap<TileId, Vec<u8>> = group_by_parent(&z8)
            .into_par_iter()
            .filter_map(|(pid, kids)| {
                let mut rgba = Rgba::filled(TILE_PX, [0, 0, 0, 0]);
                for (qx, qy, child) in kids {
                    rgba.paste(&child.half_premul(), qx * TILE_PX / 2, qy * TILE_PX / 2);
                }
                rgba.data
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|p| p[3] > 8)
                    .then_some((pid, rgba.data))
            })
            .collect();
        out.insert(
            WORLD_LEVEL,
            z8.into_iter().map(|(tid, rgba)| (tid, rgba.data)).collect(),
        );
        if !z7.is_empty() {
            out.insert(7, z7);
        }
    }
    Ok(out)
}

fn write_layer_manifest(kind: LayerKind, path: &Path, hashes: &Hashes) -> std::io::Result<()> {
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
    for (t, h) in hashes {
        s.push_str(&format!("{} {} {} {h:016x}\n", t.z, t.x, t.y));
    }
    std::fs::write(path, s)
}

pub fn build(kind: LayerKind, tiles_dir: &Path, out_dir: &Path) -> Result<LayerSummary, String> {
    let cells = load_inputs(kind, tiles_dir)?;
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let sources = z8_sources(&cells);

    let tiles_by_level = match kind {
        LayerKind::Aux => build_aux(&cells, &sources)?,
        LayerKind::Night => build_night(&cells, &sources)?,
        LayerKind::Fg => build_fg(tiles_dir, &cells, &sources)?,
    };

    let mut settings = Fnv::new();
    settings.str(kind.version());
    settings.u64(u64::from(kind.tile_px()));
    let settings = settings.finish();

    let manifest_path = out_dir.join("manifest.txt");
    let old = read_manifest(&manifest_path);
    let mut new_hashes = Hashes::new();
    let mut to_encode: Vec<(TileId, &Vec<u8>)> = Vec::new();
    for &z in kind.levels() {
        let Some(map) = tiles_by_level.get(&z) else {
            continue;
        };
        for (&tid, buf) in map {
            let mut h = Fnv::new();
            h.u64(settings);
            h.u64(u64::from(z));
            h.u64(u64::from(tid.x));
            h.u64(u64::from(tid.y));
            h.bytes(buf);
            let hash = h.finish();
            new_hashes.insert(tid, hash);
            let file = out_dir.join(tid.path("webp"));
            if old.get(&tid) != Some(&hash) || !file.exists() {
                to_encode.push((tid, buf));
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
    let written_results: Vec<Result<(TileId, u64), String>> = to_encode
        .into_par_iter()
        .map(|(tid, buf)| {
            let encoded = match kind {
                LayerKind::Aux => encode_webp_rgba_lossless(&Rgba {
                    size: tile_px,
                    data: buf.clone(),
                })?,
                LayerKind::Night => encode_webp(
                    &Rgb {
                        size: tile_px,
                        data: buf.clone(),
                    },
                    NIGHT_QUALITY,
                )?,
                LayerKind::Fg => encode_webp_rgba(
                    &Rgba {
                        size: tile_px,
                        data: buf.clone(),
                    },
                    FG_QUALITY,
                )?,
            };
            let out_file = out_dir.join(tid.path("webp"));
            if let Some(dir) = out_file.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            std::fs::write(&out_file, &encoded).map_err(|e| e.to_string())?;
            Ok((tid, encoded.len() as u64))
        })
        .collect();

    let mut written_map: HashMap<TileId, u64> = HashMap::new();
    for res in written_results {
        let (tid, len) = res?;
        written_map.insert(tid, len);
    }

    let mut reports = Vec::new();
    let (mut total_tiles, mut total_written, mut total_bytes) = (0usize, 0usize, 0u64);
    for &z in kind.levels() {
        let Some(map) = tiles_by_level.get(&z) else {
            continue;
        };
        let mut rep = LevelReport::default();
        for tid in map.keys() {
            rep.tiles += 1;
            if let Some(&sz) = written_map.get(tid) {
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

    write_layer_manifest(kind, &manifest_path, &new_hashes).map_err(|e| e.to_string())?;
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
}
