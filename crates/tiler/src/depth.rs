//! Depth pyramid builder (#68): builds content-addressed `256 × 256` lossless WebP depth tiles
//! across coarse city-wide (`z 3`, `z 5`) and high-zoom (`z 6`, `z 7`, `z 8`) levels from derived
//! source elevation rasters (`tiles/depth/index.json`).
//!
//! Pixel encoding (`itaverso_shared::depth`, `A = 255`):
//! - `R, G`: 12-bit quantized surface elevation `z_surface` (`-32..+991.5 m` in `0.25 m` steps; `0` invalid)
//! - `B`: morphologically stripped terrain floor elevation `h_ground` (`-32..+222 m` in `1.0 m` steps; `0` invalid)

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use itaverso_shared::depth::{DEPTH_LEVELS, DEPTH_TILE_PX, cos_tilt, decode_pixel, encode_pixel};
use itaverso_shared::grid::{CELL_PX, Cell, FRAME_PX, METRES_PER_PX, PxRect, cell_core_px};
use itaverso_shared::pyramid::{
    CANVAS_PX, ORIGIN_PX, TILE_PX, TileId, WORLD_LEVEL, level_tiles, tiles_touching,
};
use rayon::prelude::*;

use crate::build::{Hashes, LevelReport, read_manifest};
use crate::hash::Fnv;
use crate::img::{Rgb, decode_webp, encode_webp_lossless};
use crate::source::{CellCache, safe_join};

const DEPTH_VERSION: &str = "depth-v3";
const DEPTH_CELL_CACHE_CAP: usize = 128;
const MAX_DENSE_CELL_GRID: u64 = 1_000_000;
const MAX_BLDG_H_PX: f64 = 10_000.0;
/// Base depth frames remain `2 m/px` (`8.0` canvas px per texel).
const DEPTH_BASE_SCALE: f64 = 8.0;
/// Morphological opening radius at `z 5` (`4 m/px`): `±8` texels = `±32 m` strips buildings <= 64 m wide.
const GROUND_OPEN_RADIUS: isize = 8;
/// Box smoothing radius applied after morphological opening at `z 5`.
const GROUND_SMOOTH_RADIUS: isize = 3;
/// Total morphological + smoothing + bilinear halo in `z 5` texels (`2 * 8 + 3 = 19`), plus
/// 2 texels margin in canvas px (`21 * 16 = 336` px) for spatial input hashing.
const GROUND_HALO_TEXELS: usize = (2 * GROUND_OPEN_RADIUS + GROUND_SMOOTH_RADIUS) as usize;
const GROUND_HALO_CANVAS_PX: f64 = ((GROUND_HALO_TEXELS + 2) * 16) as f64;
const STRIP_COLS: usize = 64;

#[derive(Clone)]
struct CellDepthInput {
    cell: Cell,
    file: PathBuf,
    hash: u64,
}

#[derive(Clone)]
struct BaseDepthInput {
    ij: (u32, u32),
    file: PathBuf,
    hash: u64,
}

struct DepthInputs {
    cells: BTreeMap<Cell, CellDepthInput>,
    base: BTreeMap<(u32, u32), BaseDepthInput>,
    base_origin: (f64, f64),
    base_core: f64,
}

pub struct DepthSummary {
    pub reports: Vec<(u8, LevelReport)>,
    pub total_tiles: usize,
    pub total_written: usize,
    pub total_bytes: u64,
}

fn fnv_file_hash(path: &Path) -> Result<u64, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut h = Fnv::new();
    h.bytes(&bytes);
    Ok(h.finish())
}

impl DepthInputs {
    fn load(tiles_dir: &Path) -> Result<Self, String> {
        let idx_path = tiles_dir.join("depth").join("index.json");
        let text = std::fs::read_to_string(&idx_path)
            .map_err(|e| format!("{}: {e}", idx_path.display()))?;
        let idx: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", idx_path.display()))?;

        let base_origin = match idx["base_origin_canvas_px"].as_array() {
            Some(a) if a.len() == 2 => (
                a[0].as_f64().unwrap_or(ORIGIN_PX.0 as f64),
                a[1].as_f64().unwrap_or(ORIGIN_PX.1 as f64),
            ),
            _ => (ORIGIN_PX.0 as f64, ORIGIN_PX.1 as f64),
        };
        let base_core = idx["core_px"].as_f64().unwrap_or(CELL_PX);

        let mut raw_cells = Vec::new();
        if let Some(obj) = idx["cells"].as_object() {
            for (id, entry) in obj {
                let (Some(i), Some(j), Some(rel)) = (
                    entry["i"].as_i64(),
                    entry["j"].as_i64(),
                    entry["file"].as_str(),
                ) else {
                    return Err(format!("depth index cell {id}: missing i/j/file"));
                };
                raw_cells.push((Cell::new(i as i32, j as i32), safe_join(tiles_dir, rel)?));
            }
        }

        let mut raw_base = Vec::new();
        if let Some(obj) = idx["base"].as_object() {
            for (id, entry) in obj {
                let (Some(i), Some(j), Some(rel)) = (
                    entry["i"].as_u64(),
                    entry["j"].as_u64(),
                    entry["file"].as_str(),
                ) else {
                    return Err(format!("depth index base {id}: missing i/j/file"));
                };
                let (Ok(i), Ok(j)) = (u32::try_from(i), u32::try_from(j)) else {
                    return Err(format!("depth index base {id}: i/j out of u32 range"));
                };
                raw_base.push(((i, j), safe_join(tiles_dir, rel)?));
            }
        }

        if raw_cells.is_empty() && raw_base.is_empty() {
            return Err(format!(
                "{}: no detail or base depth frames",
                idx_path.display()
            ));
        }

        let hashed_cells: Vec<Result<CellDepthInput, String>> = raw_cells
            .into_par_iter()
            .map(|(cell, file)| {
                let hash = fnv_file_hash(&file)?;
                Ok(CellDepthInput { cell, file, hash })
            })
            .collect();
        let mut cells = BTreeMap::new();
        for res in hashed_cells {
            let item = res?;
            cells.insert(item.cell, item);
        }

        let hashed_base: Vec<Result<BaseDepthInput, String>> = raw_base
            .into_par_iter()
            .map(|(ij, file)| {
                let hash = fnv_file_hash(&file)?;
                Ok(BaseDepthInput { ij, file, hash })
            })
            .collect();
        let mut base = BTreeMap::new();
        for res in hashed_base {
            let item = res?;
            base.insert(item.ij, item);
        }

        Ok(Self {
            cells,
            base,
            base_origin,
            base_core,
        })
    }

    fn base_rect(&self, ij: (u32, u32)) -> PxRect {
        let span = self.base_core * DEPTH_BASE_SCALE;
        let x0 = self.base_origin.0 + f64::from(ij.0) * span;
        let y0 = self.base_origin.1 + f64::from(ij.1) * span;
        PxRect {
            x0,
            y0,
            x1: x0 + span,
            y1: y0 + span,
        }
    }
}

/// Decodes an RGB source frame (`z_surface`, valid if `B != 0`) into row-major metres (`NaN` = invalid).
fn decode_elevations(img: &Rgb) -> Vec<f32> {
    img.data
        .as_chunks::<3>()
        .0
        .iter()
        .map(|px| decode_pixel(*px).0.unwrap_or(f32::NAN))
        .collect()
}

/// Halves a `DEPTH_TILE_PX` square elevation grid `2:1` over finite samples.
fn downsample_tile(src: &[f32]) -> Vec<f32> {
    let n = DEPTH_TILE_PX as usize;
    let h = n / 2;
    let mut out = vec![f32::NAN; h * h];
    for y in 0..h {
        let r0 = &src[2 * y * n..(2 * y + 1) * n];
        let r1 = &src[(2 * y + 1) * n..(2 * y + 2) * n];
        for x in 0..h {
            let mut sum = 0.0f32;
            let mut cnt = 0u32;
            for v in [r0[2 * x], r0[2 * x + 1], r1[2 * x], r1[2 * x + 1]] {
                if v.is_finite() {
                    sum += v;
                    cnt += 1;
                }
            }
            if cnt > 0 {
                out[y * h + x] = sum / cnt as f32;
            }
        }
    }
    out
}

/// Copies a child's `DEPTH_TILE_PX / 2` grid into quadrant `(qx, qy)` of a `DEPTH_TILE_PX` parent.
fn paste_quadrant(dst: &mut [f32], child_half: &[f32], qx: u32, qy: u32) {
    let n = DEPTH_TILE_PX as usize;
    let h = n / 2;
    let ox = qx as usize * h;
    let oy = qy as usize * h;
    for y in 0..h {
        let dst_row = &mut dst[(oy + y) * n + ox..(oy + y) * n + ox + h];
        let src_row = &child_half[y * h..(y + 1) * h];
        dst_row.copy_from_slice(src_row);
    }
}

#[derive(Clone, Copy)]
enum MorphOp {
    Min,
    Max,
}

impl MorphOp {
    #[inline]
    fn identity(self) -> f32 {
        match self {
            Self::Min => f32::INFINITY,
            Self::Max => f32::NEG_INFINITY,
        }
    }

    #[inline]
    fn combine(self, a: f32, b: f32) -> f32 {
        match self {
            Self::Min => a.min(b),
            Self::Max => a.max(b),
        }
    }
}

/// O(1)/px van Herk-Gil-Werman 1D morphological filter along a single 1D slice.
fn van_herk_line(
    src: &[f32],
    dst: &mut [f32],
    radius: usize,
    op: MorphOp,
    padded: &mut Vec<f32>,
    prefix: &mut Vec<f32>,
    suffix: &mut Vec<f32>,
) {
    let n = src.len();
    if n == 0 {
        return;
    }
    let k = 2 * radius + 1;
    let id = op.identity();
    let m = (n + 2 * radius).div_ceil(k) * k;
    padded.resize(m, id);
    padded.fill(id);
    for (i, &v) in src.iter().enumerate() {
        padded[radius + i] = if v.is_finite() { v } else { id };
    }
    prefix.resize(m, id);
    suffix.resize(m, id);

    for b_start in (0..m).step_by(k) {
        let mut p = id;
        for t in 0..k {
            p = op.combine(p, padded[b_start + t]);
            prefix[b_start + t] = p;
        }
        let mut s = id;
        for t in (0..k).rev() {
            s = op.combine(s, padded[b_start + t]);
            suffix[b_start + t] = s;
        }
    }

    for (i, out) in dst.iter_mut().enumerate() {
        let v = op.combine(suffix[i], prefix[i + k - 1]);
        *out = if v.is_finite() { v } else { f32::NAN };
    }
}

fn morph_horiz_van_herk(src: &[f32], w: usize, h: usize, radius: usize, op: MorphOp) -> Vec<f32> {
    let mut dst = vec![f32::NAN; w * h];
    dst.par_chunks_mut(w).enumerate().for_each_init(
        || (Vec::new(), Vec::new(), Vec::new()),
        |(padded, prefix, suffix), (y, dst_row)| {
            let src_row = &src[y * w..(y + 1) * w];
            van_herk_line(src_row, dst_row, radius, op, padded, prefix, suffix);
        },
    );
    dst
}

fn morph_vert_van_herk(src: &[f32], w: usize, h: usize, radius: usize, op: MorphOp) -> Vec<f32> {
    let mut dst = vec![f32::NAN; w * h];
    if w == 0 || h == 0 {
        return dst;
    }
    let k = 2 * radius + 1;
    let id = op.identity();
    let m = (h + 2 * radius).div_ceil(k) * k;
    let strip_starts: Vec<usize> = (0..w).step_by(STRIP_COLS).collect();
    let strip_results: Vec<(usize, usize, Vec<f32>)> = strip_starts
        .into_par_iter()
        .map(|x0| {
            let sw = (w - x0).min(STRIP_COLS);
            let mut padded = vec![id; m * sw];
            for y in 0..h {
                let s_row = &src[y * w + x0..y * w + x0 + sw];
                let d_row = &mut padded[(radius + y) * sw..(radius + y + 1) * sw];
                for c in 0..sw {
                    let v = s_row[c];
                    d_row[c] = if v.is_finite() { v } else { id };
                }
            }
            let mut prefix = vec![id; m * sw];
            let mut suffix = vec![id; m * sw];
            for b_start in (0..m).step_by(k) {
                prefix[b_start * sw..(b_start + 1) * sw]
                    .copy_from_slice(&padded[b_start * sw..(b_start + 1) * sw]);
                for t in 1..k {
                    let prev_off = (b_start + t - 1) * sw;
                    let cur_off = (b_start + t) * sw;
                    for c in 0..sw {
                        prefix[cur_off + c] = op.combine(prefix[prev_off + c], padded[cur_off + c]);
                    }
                }
                let end = b_start + k - 1;
                suffix[end * sw..(end + 1) * sw].copy_from_slice(&padded[end * sw..(end + 1) * sw]);
                for t in (0..k - 1).rev() {
                    let next_off = (b_start + t + 1) * sw;
                    let cur_off = (b_start + t) * sw;
                    for c in 0..sw {
                        suffix[cur_off + c] = op.combine(suffix[next_off + c], padded[cur_off + c]);
                    }
                }
            }
            let mut out = vec![f32::NAN; h * sw];
            for y in 0..h {
                let s_off = y * sw;
                let p_off = (y + k - 1) * sw;
                let o_off = y * sw;
                for c in 0..sw {
                    let v = op.combine(suffix[s_off + c], prefix[p_off + c]);
                    out[o_off + c] = if v.is_finite() { v } else { f32::NAN };
                }
            }
            (x0, sw, out)
        })
        .collect();

    for (x0, sw, strip) in strip_results {
        for y in 0..h {
            dst[y * w + x0..y * w + x0 + sw].copy_from_slice(&strip[y * sw..(y + 1) * sw]);
        }
    }
    dst
}

fn box_smooth(src: &[f32], w: usize, h: usize, radius: usize) -> Vec<f32> {
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let mut tmp = vec![f32::NAN; w * h];
    tmp.par_chunks_mut(w).enumerate().for_each_init(
        || (Vec::<f64>::new(), Vec::<u32>::new()),
        |(psum, pcnt), (y, tmp_row)| {
            let src_row = &src[y * w..(y + 1) * w];
            psum.resize(w + 1, 0.0);
            pcnt.resize(w + 1, 0);
            psum[0] = 0.0;
            pcnt[0] = 0;
            for x in 0..w {
                let v = src_row[x];
                if v.is_finite() {
                    psum[x + 1] = psum[x] + f64::from(v);
                    pcnt[x + 1] = pcnt[x] + 1;
                } else {
                    psum[x + 1] = psum[x];
                    pcnt[x + 1] = pcnt[x];
                }
            }
            for (x, slot) in tmp_row.iter_mut().enumerate() {
                let lo = x.saturating_sub(radius);
                let hi = (x + radius + 1).min(w);
                let cnt = pcnt[hi] - pcnt[lo];
                if cnt > 0 {
                    *slot = ((psum[hi] - psum[lo]) / f64::from(cnt)) as f32;
                }
            }
        },
    );

    let mut dst = vec![f32::NAN; w * h];
    let strip_starts: Vec<usize> = (0..w).step_by(STRIP_COLS).collect();
    let strip_results: Vec<(usize, usize, Vec<f32>)> = strip_starts
        .into_par_iter()
        .map(|x0| {
            let sw = (w - x0).min(STRIP_COLS);
            let mut psum = vec![0.0f64; (h + 1) * sw];
            let mut pcnt = vec![0u32; (h + 1) * sw];
            for y in 0..h {
                let t_row = &tmp[y * w + x0..y * w + x0 + sw];
                let prev = y * sw;
                let cur = (y + 1) * sw;
                for c in 0..sw {
                    let v = t_row[c];
                    if v.is_finite() {
                        psum[cur + c] = psum[prev + c] + f64::from(v);
                        pcnt[cur + c] = pcnt[prev + c] + 1;
                    } else {
                        psum[cur + c] = psum[prev + c];
                        pcnt[cur + c] = pcnt[prev + c];
                    }
                }
            }
            let mut out = vec![f32::NAN; h * sw];
            for y in 0..h {
                let lo = y.saturating_sub(radius) * sw;
                let hi = (y + radius + 1).min(h) * sw;
                let o_off = y * sw;
                for c in 0..sw {
                    let cnt = pcnt[hi + c] - pcnt[lo + c];
                    if cnt > 0 {
                        out[o_off + c] = ((psum[hi + c] - psum[lo + c]) / f64::from(cnt)) as f32;
                    }
                }
            }
            (x0, sw, out)
        })
        .collect();

    for (x0, sw, strip) in strip_results {
        for y in 0..h {
            dst[y * w + x0..y * w + x0 + sw].copy_from_slice(&strip[y * sw..(y + 1) * sw]);
        }
    }
    dst
}

struct GroundGrid {
    ox: usize,
    oy: usize,
    bw: usize,
    bh: usize,
    full_w: usize,
    full_h: usize,
    data: Vec<f32>,
}

impl GroundGrid {
    fn empty() -> Self {
        Self {
            ox: 0,
            oy: 0,
            bw: 0,
            bh: 0,
            full_w: 1,
            full_h: 1,
            data: Vec::new(),
        }
    }

    #[inline]
    fn at(&self, gx: usize, gy: usize) -> f32 {
        if gx >= self.ox && gx < self.ox + self.bw && gy >= self.oy && gy < self.oy + self.bh {
            self.data[(gy - self.oy) * self.bw + (gx - self.ox)]
        } else {
            f32::NAN
        }
    }

    fn sample(&self, canvas_x: f64, canvas_y: f64) -> Option<f32> {
        if self.bw == 0 || self.bh == 0 {
            return None;
        }
        let gx =
            ((canvas_x - ORIGIN_PX.0 as f64) / 16.0 - 0.5).clamp(0.0, (self.full_w - 1) as f64);
        let gy =
            ((canvas_y - ORIGIN_PX.1 as f64) / 16.0 - 0.5).clamp(0.0, (self.full_h - 1) as f64);
        let x0 = gx.floor() as usize;
        let y0 = gy.floor() as usize;
        let x1 = (x0 + 1).min(self.full_w - 1);
        let y1 = (y0 + 1).min(self.full_h - 1);
        let fx = (gx - x0 as f64) as f32;
        let fy = (gy - y0 as f64) as f32;
        let corners = [
            (self.at(x0, y0), (1.0 - fx) * (1.0 - fy)),
            (self.at(x1, y0), fx * (1.0 - fy)),
            (self.at(x0, y1), (1.0 - fx) * fy),
            (self.at(x1, y1), fx * fy),
        ];
        let mut sum = 0.0f32;
        let mut w_sum = 0.0f32;
        for (v, wt) in corners {
            if v.is_finite() {
                sum += v * wt;
                w_sum += wt;
            }
        }
        (w_sum > 0.0).then(|| sum / w_sum)
    }
}

/// Extracts a smooth local terrain ground floor `h_ground` across the active `z = 5` `256 px`-tile
/// bounding box via separable grayscale opening (`dilate(erode(z))`) using van Herk O(1)/px filters.
fn extract_ground_z5(z5_tiles: &BTreeMap<TileId, Vec<f32>>) -> GroundGrid {
    // 1 texel of a 256 px z=5 tile = 16 deepest-level canvas px (`512 * 8 / 256 = 16`).
    let full_w = CANVAS_PX.0.div_ceil(16) as usize;
    let full_h = CANVAS_PX.1.div_ceil(16) as usize;
    let n = DEPTH_TILE_PX as usize;

    let mut min_gx = usize::MAX;
    let mut min_gy = usize::MAX;
    let mut max_gx = 0usize;
    let mut max_gy = 0usize;
    let mut any = false;
    for (&tid, data) in z5_tiles {
        let ox = tid.x as usize * n;
        let oy = tid.y as usize * n;
        if ox >= full_w || oy >= full_h {
            continue;
        }
        let max_y = n.min(full_h - oy);
        let max_x = n.min(full_w - ox);
        for y in 0..max_y {
            let row = &data[y * n..y * n + max_x];
            for (x, &v) in row.iter().enumerate() {
                if v.is_finite() {
                    min_gx = min_gx.min(ox + x);
                    max_gx = max_gx.max(ox + x);
                    min_gy = min_gy.min(oy + y);
                    max_gy = max_gy.max(oy + y);
                    any = true;
                }
            }
        }
    }
    if !any {
        return GroundGrid::empty();
    }

    let ox = min_gx.saturating_sub(GROUND_HALO_TEXELS);
    let oy = min_gy.saturating_sub(GROUND_HALO_TEXELS);
    let ex = (max_gx + 1 + GROUND_HALO_TEXELS).min(full_w);
    let ey = (max_gy + 1 + GROUND_HALO_TEXELS).min(full_h);
    let bw = ex - ox;
    let bh = ey - oy;

    let mut grid = vec![f32::NAN; bw * bh];
    for (&tid, data) in z5_tiles {
        let tox = tid.x as usize * n;
        let toy = tid.y as usize * n;
        if tox + n <= ox || tox >= ex || toy + n <= oy || toy >= ey {
            continue;
        }
        let y0 = oy.saturating_sub(toy);
        let y1 = n.min(ey - toy);
        let x0 = ox.saturating_sub(tox);
        let x1 = n.min(ex - tox);
        for y in y0..y1 {
            let gy = toy + y - oy;
            for x in x0..x1 {
                let v = data[y * n + x];
                if v.is_finite() {
                    grid[gy * bw + (tox + x - ox)] = v;
                }
            }
        }
    }

    let r_open = GROUND_OPEN_RADIUS as usize;
    let r_smooth = GROUND_SMOOTH_RADIUS as usize;
    let e1 = morph_horiz_van_herk(&grid, bw, bh, r_open, MorphOp::Min);
    drop(grid);
    let e2 = morph_vert_van_herk(&e1, bw, bh, r_open, MorphOp::Min);
    drop(e1);
    let d1 = morph_horiz_van_herk(&e2, bw, bh, r_open, MorphOp::Max);
    drop(e2);
    let d2 = morph_vert_van_herk(&d1, bw, bh, r_open, MorphOp::Max);
    drop(d1);
    let smoothed = box_smooth(&d2, bw, bh, r_smooth);
    drop(d2);
    GroundGrid {
        ox,
        oy,
        bw,
        bh,
        full_w,
        full_h,
        data: smoothed,
    }
}

fn write_depth_manifest(
    path: &Path,
    hashes: &Hashes,
    empty_bands: &BTreeMap<(u8, u32), u64>,
) -> std::io::Result<()> {
    let mut s = format!(
        "# z x y input-hash; depth pyramid ({DEPTH_TILE_PX} px lossless WebP, #68)\n\
         # depth-tile-px {DEPTH_TILE_PX}\n\
         # levels {}\n",
        DEPTH_LEVELS
            .iter()
            .map(u8::to_string)
            .collect::<Vec<_>>()
            .join(" ")
    );
    for (&(z, ry), &h) in empty_bands {
        s.push_str(&format!("# empty-band {z} {ry} {h:016x}\n"));
    }
    for (t, h) in hashes {
        s.push_str(&format!("{} {} {} {h:016x}\n", t.z, t.x, t.y));
    }
    std::fs::write(path, s)
}

pub(crate) fn read_empty_bands(path: &Path) -> BTreeMap<(u8, u32), u64> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return BTreeMap::new();
    };
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("# empty-band ") else {
            continue;
        };
        let mut it = rest.split_whitespace();
        let (Some(z), Some(ry), Some(h)) = (
            it.next().and_then(|v| v.parse::<u8>().ok()),
            it.next().and_then(|v| v.parse::<u32>().ok()),
            it.next().and_then(|v| u64::from_str_radix(v, 16).ok()),
        ) else {
            continue;
        };
        out.insert((z, ry), h);
    }
    out
}

#[derive(Clone)]
struct OsmBuilding {
    id: String,
    rings: Vec<Vec<[f64; 2]>>,
    h_px: f64,
    h_m: f32,
    bbox: [f64; 4],
    ring_y_range: [f64; 2],
    centroid: [f64; 2],
    hash: u64,
}

/// Zero-DOM streaming JSON scanner for `places/c/*.json` (`{"f": [...]}`), extracting only the
/// building fields needed for depth compositing without allocating `serde_json::Value` trees.
struct JsonScanner<'a> {
    b: &'a [u8],
    pos: usize,
}

impl<'a> JsonScanner<'a> {
    fn new(b: &'a [u8]) -> Self {
        Self { b, pos: 0 }
    }

    #[inline]
    fn skip_ws(&mut self) {
        while self.pos < self.b.len() && matches!(self.b[self.pos], b' ' | b'\t' | b'\n' | b'\r') {
            self.pos += 1;
        }
    }

    #[inline]
    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.b.get(self.pos).copied()
    }

    #[inline]
    fn expect(&mut self, ch: u8) -> Result<(), String> {
        self.skip_ws();
        if self.b.get(self.pos) == Some(&ch) {
            self.pos += 1;
            Ok(())
        } else {
            Err(format!("expected '{}' at byte {}", ch as char, self.pos))
        }
    }

    fn skip_string(&mut self) -> Result<(), String> {
        self.expect(b'"')?;
        while self.pos < self.b.len() {
            match self.b[self.pos] {
                b'"' => {
                    self.pos += 1;
                    return Ok(());
                }
                b'\\' => {
                    self.pos += 2;
                }
                c if c < 0x20 => return Err(format!("control char in string at {}", self.pos)),
                _ => {
                    self.pos += 1;
                }
            }
        }
        Err("unterminated string".into())
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let start = self.pos;
        let mut has_escape = false;
        while self.pos < self.b.len() {
            match self.b[self.pos] {
                b'"' => {
                    let slice = &self.b[start..self.pos];
                    self.pos += 1;
                    if !has_escape {
                        return std::str::from_utf8(slice)
                            .map(str::to_owned)
                            .map_err(|e| format!("utf8: {e}"));
                    }
                    return unescape_json_str(slice);
                }
                b'\\' => {
                    has_escape = true;
                    self.pos += 2;
                }
                c if c < 0x20 => return Err(format!("control char in string at {}", self.pos)),
                _ => {
                    self.pos += 1;
                }
            }
        }
        Err("unterminated string".into())
    }

    fn parse_f64(&mut self) -> Result<f64, String> {
        self.skip_ws();
        let start = self.pos;
        if self.b.get(self.pos) == Some(&b'-') {
            self.pos += 1;
        }
        let int_start = self.pos;
        match self.b.get(self.pos) {
            Some(b'0') => {
                self.pos += 1;
            }
            Some(b'1'..=b'9') => {
                while self.pos < self.b.len() && self.b[self.pos].is_ascii_digit() {
                    self.pos += 1;
                }
            }
            _ => return Err(format!("invalid number at byte {}", self.pos)),
        }
        let mut is_float = false;
        if self.b.get(self.pos) == Some(&b'.') {
            is_float = true;
            self.pos += 1;
            let frac_start = self.pos;
            while self.pos < self.b.len() && self.b[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
            if self.pos == frac_start {
                return Err(format!("invalid fraction at byte {}", self.pos));
            }
        }
        if matches!(self.b.get(self.pos), Some(b'e' | b'E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.b.get(self.pos), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            let exp_start = self.pos;
            while self.pos < self.b.len() && self.b[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
            if self.pos == exp_start {
                return Err(format!("invalid exponent at byte {}", self.pos));
            }
        }
        let raw = &self.b[start..self.pos];
        if !is_float && self.pos - int_start <= 15 {
            let neg = raw[0] == b'-';
            let digits = if neg { &raw[1..] } else { raw };
            let mut acc = 0i64;
            for &d in digits {
                acc = acc * 10 + i64::from(d - b'0');
            }
            return Ok(if neg { -(acc as f64) } else { acc as f64 });
        }
        let s = std::str::from_utf8(raw).map_err(|e| format!("utf8: {e}"))?;
        s.parse::<f64>().map_err(|e| format!("bad float {s}: {e}"))
    }

    fn skip_literal(&mut self, lit: &[u8]) -> Result<(), String> {
        self.skip_ws();
        if self.b.get(self.pos..self.pos + lit.len()) == Some(lit) {
            self.pos += lit.len();
            Ok(())
        } else {
            Err(format!("invalid literal at byte {}", self.pos))
        }
    }

    fn skip_value(&mut self) -> Result<(), String> {
        let Some(first) = self.peek() else {
            return Err("unexpected EOF".into());
        };
        if !matches!(first, b'{' | b'[') {
            return match first {
                b'"' => self.skip_string(),
                b't' => self.skip_literal(b"true"),
                b'f' => self.skip_literal(b"false"),
                b'n' => self.skip_literal(b"null"),
                b'-' | b'0'..=b'9' => {
                    let _ = self.parse_f64()?;
                    Ok(())
                }
                c => Err(format!("unexpected byte '{}' at {}", c as char, self.pos)),
            };
        }
        enum Container {
            Obj { first: bool },
            Arr { first: bool },
        }
        let mut stack = vec![match first {
            b'{' => {
                self.pos += 1;
                Container::Obj { first: true }
            }
            _ => {
                self.pos += 1;
                Container::Arr { first: true }
            }
        }];
        while let Some(top) = stack.last_mut() {
            let (is_obj, first) = match top {
                Container::Obj { first } => (true, first),
                Container::Arr { first } => (false, first),
            };
            let close = if is_obj { b'}' } else { b']' };
            let ch = self.peek().ok_or("unexpected EOF")?;
            if ch == close {
                self.pos += 1;
                stack.pop();
                continue;
            }
            if !*first {
                self.expect(b',')?;
            }
            *first = false;
            if is_obj {
                self.skip_string()?;
                self.expect(b':')?;
            }
            let vch = self.peek().ok_or("unexpected EOF")?;
            match vch {
                b'{' => {
                    self.pos += 1;
                    stack.push(Container::Obj { first: true });
                }
                b'[' => {
                    self.pos += 1;
                    stack.push(Container::Arr { first: true });
                }
                b'"' => self.skip_string()?,
                b't' => self.skip_literal(b"true")?,
                b'f' => self.skip_literal(b"false")?,
                b'n' => self.skip_literal(b"null")?,
                b'-' | b'0'..=b'9' => {
                    let _ = self.parse_f64()?;
                }
                c => return Err(format!("unexpected byte '{}' at {}", c as char, self.pos)),
            }
        }
        Ok(())
    }

    fn parse_rings(&mut self) -> Result<Option<Vec<Vec<[f64; 2]>>>, String> {
        if self.peek() != Some(b'[') {
            self.skip_value()?;
            return Ok(None);
        }
        self.pos += 1;
        let mut rings = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Some(rings));
        }
        loop {
            if self.peek() == Some(b'[') {
                self.pos += 1;
                let mut ring = Vec::new();
                if self.peek() != Some(b']') {
                    loop {
                        if self.peek() == Some(b'[') {
                            self.pos += 1;
                            let mut coords = Vec::with_capacity(2);
                            if self.peek() != Some(b']') {
                                loop {
                                    if matches!(self.peek(), Some(b'-' | b'0'..=b'9')) {
                                        coords.push(Some(self.parse_f64()?));
                                    } else {
                                        self.skip_value()?;
                                        coords.push(None);
                                    }
                                    match self.peek() {
                                        Some(b',') => self.pos += 1,
                                        Some(b']') => {
                                            self.pos += 1;
                                            break;
                                        }
                                        _ => {
                                            return Err(format!(
                                                "expected ',' or ']' in point at {}",
                                                self.pos
                                            ));
                                        }
                                    }
                                }
                            } else {
                                self.pos += 1;
                            }
                            if let (Some(Some(x)), Some(Some(y))) =
                                (coords.first().copied(), coords.get(1).copied())
                            {
                                if !x.is_finite() || !y.is_finite() {
                                    return Err("non-finite coordinate in ring".into());
                                }
                                ring.push([x, y]);
                            }
                        } else {
                            self.skip_value()?;
                        }
                        match self.peek() {
                            Some(b',') => self.pos += 1,
                            Some(b']') => {
                                self.pos += 1;
                                break;
                            }
                            _ => {
                                return Err(format!("expected ',' or ']' in ring at {}", self.pos));
                            }
                        }
                    }
                } else {
                    self.pos += 1;
                }
                if ring.len() >= 3 {
                    rings.push(ring);
                }
            } else {
                self.skip_value()?;
            }
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(format!("expected ',' or ']' in rings at {}", self.pos)),
            }
        }
        Ok(Some(rings))
    }
}

fn unescape_json_str(raw: &[u8]) -> Result<String, String> {
    let mut out = String::with_capacity(raw.len());
    let mut i = 0usize;
    let hex4 = |s: &[u8]| -> Result<u16, String> {
        let txt = std::str::from_utf8(s).map_err(|e| format!("utf8: {e}"))?;
        u16::from_str_radix(txt, 16).map_err(|e| format!("bad unicode escape {txt}: {e}"))
    };
    while i < raw.len() {
        let b = raw[i];
        if b != b'\\' {
            let s = std::str::from_utf8(&raw[i..i + 1]).or_else(|_| {
                let mut end = (i + 2).min(raw.len());
                while end < raw.len() && std::str::from_utf8(&raw[i..end]).is_err() && end - i < 4 {
                    end += 1;
                }
                std::str::from_utf8(&raw[i..end])
            });
            match s {
                Ok(ch) => {
                    out.push_str(ch);
                    i += ch.len();
                    continue;
                }
                Err(e) => return Err(format!("utf8: {e}")),
            }
        }
        i += 1;
        if i >= raw.len() {
            return Err("dangling escape".into());
        }
        match raw[i] {
            b'"' => out.push('"'),
            b'\\' => out.push('\\'),
            b'/' => out.push('/'),
            b'b' => out.push('\x08'),
            b'f' => out.push('\x0c'),
            b'n' => out.push('\n'),
            b'r' => out.push('\r'),
            b't' => out.push('\t'),
            b'u' => {
                if i + 4 >= raw.len() {
                    return Err("short unicode escape".into());
                }
                let u1 = hex4(&raw[i + 1..i + 5])?;
                i += 4;
                if (0xD800..=0xDBFF).contains(&u1) {
                    if raw.get(i + 1..i + 3) == Some(b"\\u") && i + 6 < raw.len() {
                        let u2 = hex4(&raw[i + 3..i + 7])?;
                        if (0xDC00..=0xDFFF).contains(&u2) {
                            let cp = 0x10000
                                + (((u32::from(u1) - 0xD800) << 10) | (u32::from(u2) - 0xDC00));
                            out.push(char::from_u32(cp).ok_or("invalid surrogate pair")?);
                            i += 6;
                        } else {
                            return Err("invalid low surrogate".into());
                        }
                    } else {
                        return Err("unpaired high surrogate".into());
                    }
                } else {
                    out.push(char::from_u32(u32::from(u1)).ok_or("invalid codepoint")?);
                }
            }
            c => return Err(format!("invalid escape '\\{}'", c as char)),
        }
        i += 1;
    }
    Ok(out)
}

fn parse_places_buildings(bytes: &[u8]) -> Result<Vec<OsmBuilding>, String> {
    let mut sc = JsonScanner::new(bytes);
    sc.expect(b'{')?;
    let mut out = Vec::new();
    let cos_t = f64::from(cos_tilt());

    if sc.peek() == Some(b'}') {
        sc.pos += 1;
        sc.skip_ws();
        return if sc.pos == bytes.len() {
            Ok(out)
        } else {
            Err("trailing bytes after top-level JSON".into())
        };
    }

    loop {
        let key = sc.parse_string()?;
        sc.expect(b':')?;
        if key == "f" {
            if sc.peek() == Some(b'[') {
                sc.pos += 1;
                if sc.peek() != Some(b']') {
                    loop {
                        if sc.peek() == Some(b'{') {
                            sc.pos += 1;
                            let mut id: Option<String> = None;
                            let mut has_b = false;
                            let mut reject = false;
                            let mut h_px: Option<f64> = None;
                            let mut rings: Option<Vec<Vec<[f64; 2]>>> = None;

                            if sc.peek() != Some(b'}') {
                                loop {
                                    let fk = sc.parse_string()?;
                                    sc.expect(b':')?;
                                    match fk.as_str() {
                                        "id" => {
                                            if sc.peek() == Some(b'"') {
                                                id = Some(sc.parse_string()?);
                                            } else {
                                                sc.skip_value()?;
                                                reject = true;
                                            }
                                        }
                                        "b" => {
                                            if sc.peek() == Some(b'"') {
                                                sc.skip_string()?;
                                                has_b = true;
                                            } else {
                                                sc.skip_value()?;
                                                reject = true;
                                            }
                                        }
                                        "h" => {
                                            if matches!(sc.peek(), Some(b'-' | b'0'..=b'9')) {
                                                let v = sc.parse_f64()?;
                                                if v.is_finite() && v > 0.0 {
                                                    h_px = Some(v.min(MAX_BLDG_H_PX));
                                                } else {
                                                    reject = true;
                                                }
                                            } else {
                                                sc.skip_value()?;
                                                reject = true;
                                            }
                                        }
                                        "g" if !reject => {
                                            rings = sc.parse_rings()?;
                                        }
                                        _ => sc.skip_value()?,
                                    }
                                    match sc.peek() {
                                        Some(b',') => sc.pos += 1,
                                        Some(b'}') => {
                                            sc.pos += 1;
                                            break;
                                        }
                                        _ => {
                                            return Err(format!(
                                                "expected ',' or '}}' in feature at {}",
                                                sc.pos
                                            ));
                                        }
                                    }
                                }
                            } else {
                                sc.pos += 1;
                            }

                            if !reject
                                && has_b
                                && let (Some(id), Some(h_px), Some(rings)) = (id, h_px, rings)
                                && !rings.is_empty()
                            {
                                let mut min_x = f64::INFINITY;
                                let mut min_y = f64::INFINITY;
                                let mut max_x = f64::NEG_INFINITY;
                                let mut max_y = f64::NEG_INFINITY;
                                let mut bh = Fnv::new();
                                bh.str(&id);
                                bh.u64(h_px.to_bits());
                                bh.u64(rings.len() as u64);
                                let mut all_finite = true;
                                for r in &rings {
                                    bh.u64(r.len() as u64);
                                    for &[x, y] in r {
                                        if !x.is_finite() || !y.is_finite() {
                                            all_finite = false;
                                            break;
                                        }
                                        min_x = min_x.min(x);
                                        min_y = min_y.min(y);
                                        max_x = max_x.max(x);
                                        max_y = max_y.max(y);
                                        bh.u64(x.to_bits());
                                        bh.u64(y.to_bits());
                                    }
                                    if !all_finite {
                                        break;
                                    }
                                }
                                if !all_finite {
                                    continue;
                                }
                                let outer = &rings[0];
                                let (sx, sy) = outer
                                    .iter()
                                    .fold((0.0, 0.0), |acc, p| (acc.0 + p[0], acc.1 + p[1]));
                                let inv = 1.0 / outer.len() as f64;
                                let h_m = ((h_px * METRES_PER_PX) / cos_t).clamp(0.0, 200.0) as f32;
                                out.push(OsmBuilding {
                                    id,
                                    rings,
                                    h_px,
                                    h_m,
                                    bbox: [min_x, min_y - h_px, max_x, max_y],
                                    ring_y_range: [min_y, max_y],
                                    centroid: [sx * inv, sy * inv],
                                    hash: bh.finish(),
                                });
                            }
                        } else {
                            sc.skip_value()?;
                        }
                        match sc.peek() {
                            Some(b',') => sc.pos += 1,
                            Some(b']') => {
                                sc.pos += 1;
                                break;
                            }
                            _ => {
                                return Err(format!(
                                    "expected ',' or ']' in 'f' array at {}",
                                    sc.pos
                                ));
                            }
                        }
                    }
                } else {
                    sc.pos += 1;
                }
            } else {
                sc.skip_value()?;
            }
        } else {
            sc.skip_value()?;
        }
        match sc.peek() {
            Some(b',') => sc.pos += 1,
            Some(b'}') => {
                sc.pos += 1;
                break;
            }
            _ => return Err(format!("expected ',' or '}}' at {}", sc.pos)),
        }
    }
    sc.skip_ws();
    if sc.pos != bytes.len() {
        return Err(format!("trailing content at byte {}", sc.pos));
    }
    Ok(out)
}

fn load_osm_buildings(places_dir: Option<&Path>) -> Result<Vec<OsmBuilding>, String> {
    let Some(dir) = places_dir else {
        return Ok(Vec::new());
    };
    let c_dir = dir.join("c");
    if !c_dir.is_dir() {
        if !dir.exists() {
            return Err(format!("places dir does not exist: {}", dir.display()));
        }
        return Ok(Vec::new());
    }

    let mut files: Vec<PathBuf> = std::fs::read_dir(&c_dir)
        .map_err(|e| format!("{}: {e}", c_dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    files.sort_by(|a, b| a.file_name().cmp(&b.file_name()));

    let per_file: Vec<Result<Vec<OsmBuilding>, String>> = files
        .par_iter()
        .map(|path| {
            let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
            parse_places_buildings(&bytes).map_err(|e| format!("{}: {e}", path.display()))
        })
        .collect();

    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for res in per_file {
        for b in res? {
            if seen.insert(b.id.clone()) {
                out.push(b);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
fn point_in_ring(px: f64, py: f64, ring: &[[f64; 2]]) -> bool {
    let n = ring.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = (ring[i][0], ring[i][1]);
        let (xj, yj) = (ring[j][0], ring[j][1]);
        if ((yi > py) != (yj > py)) && (px < (xj - xi) * (py - yi) / (yj - yi) + xi) {
            inside = !inside;
        }
        j = i;
    }
    inside
}

#[cfg(test)]
fn point_in_rings(px: f64, py: f64, rings: &[Vec<[f64; 2]>]) -> bool {
    let Some(outer) = rings.first() else {
        return false;
    };
    if !point_in_ring(px, py, outer) {
        return false;
    }
    !rings[1..].iter().any(|hole| point_in_ring(px, py, hole))
}

#[cfg(test)]
fn building_surface_m(b: &OsmBuilding, g_base: f32, px: f64, py: f64) -> Option<f32> {
    if px < b.bbox[0] || py < b.bbox[1] || px > b.bbox[2] || py > b.bbox[3] {
        return None;
    }
    if point_in_rings(px, py + b.h_px, &b.rings) {
        return Some(g_base + b.h_m);
    }
    let cos_t = f64::from(cos_tilt());
    let mut best: Option<f32> = None;
    for ring in &b.rings {
        let len = ring.len();
        for i in 0..len {
            let [x0, y0] = ring[i];
            let [x1, y1] = ring[(i + 1) % len];
            let dx = x1 - x0;
            if dx.abs() < 1e-6 {
                continue;
            }
            let (lo, hi) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
            if px < lo || px > hi {
                continue;
            }
            let t = ((px - x0) / dx).clamp(0.0, 1.0);
            let y_base = y0 + t * (y1 - y0);
            if py >= y_base - b.h_px && py <= y_base {
                let z_rel = ((y_base - py) * METRES_PER_PX / cos_t) as f32;
                let z = g_base + z_rel.clamp(0.0, b.h_m);
                best = Some(best.map_or(z, |cur| cur.max(z)));
            }
        }
    }
    best
}

fn collect_ring_crossings(py: f64, ring: &[[f64; 2]], xs: &mut Vec<f64>) {
    xs.clear();
    let n = ring.len();
    if n < 3 {
        return;
    }
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = (ring[i][0], ring[i][1]);
        let (xj, yj) = (ring[j][0], ring[j][1]);
        if (yi > py) != (yj > py) {
            xs.push((xj - xi) * (py - yi) / (yj - yi) + xi);
        }
        j = i;
    }
    xs.sort_by(f64::total_cmp);
}

#[inline]
fn dx_span_half_open(
    xc0: f64,
    xc1: f64,
    tile_x0: f64,
    px_step: f64,
    dx0: usize,
    dx1: usize,
) -> (usize, usize) {
    // Pixels with `xc0 <= pyr_x < xc1`, where `pyr_x = tile_x0 + (dx + 0.5) * px_step`.
    let mut s = ((xc0 - tile_x0) / px_step - 0.5)
        .ceil()
        .clamp(dx0 as f64, (dx1 + 1) as f64) as usize;
    while s > dx0 && tile_x0 + ((s - 1) as f64 + 0.5) * px_step >= xc0 {
        s -= 1;
    }
    while s <= dx1 && tile_x0 + (s as f64 + 0.5) * px_step < xc0 {
        s += 1;
    }
    let mut e = ((xc1 - tile_x0) / px_step - 0.5)
        .ceil()
        .clamp(dx0 as f64, (dx1 + 1) as f64) as usize;
    while e > s && tile_x0 + ((e - 1) as f64 + 0.5) * px_step >= xc1 {
        e -= 1;
    }
    while e <= dx1 && tile_x0 + (e as f64 + 0.5) * px_step < xc1 {
        e += 1;
    }
    (s, e)
}

#[inline]
fn span_closed(
    lo: f64,
    hi: f64,
    origin: f64,
    step: f64,
    idx0: usize,
    idx1: usize,
) -> (usize, usize) {
    // Pixels with `lo <= coord <= hi`, where `coord = origin + (idx + 0.5) * step`.
    let mut s = ((lo - origin) / step - 0.5)
        .ceil()
        .clamp(idx0 as f64, (idx1 + 1) as f64) as usize;
    while s > idx0 && origin + ((s - 1) as f64 + 0.5) * step >= lo {
        s -= 1;
    }
    while s <= idx1 && origin + (s as f64 + 0.5) * step < lo {
        s += 1;
    }
    let e = ((hi - origin) / step - 0.5)
        .floor()
        .clamp(-1.0, idx1 as f64) as isize
        + 1;
    let mut eu = e.max(s as isize) as usize;
    while eu > s && origin + ((eu - 1) as f64 + 0.5) * step > hi {
        eu -= 1;
    }
    while eu <= idx1 && origin + (eu as f64 + 0.5) * step <= hi {
        eu += 1;
    }
    (s, eu)
}

fn rasterize_building_tile(
    grid: &mut [f32],
    tid: TileId,
    tile_span: f64,
    px_step: f64,
    b: &OsmBuilding,
    g_base: f32,
    cos_t: f64,
    outer_xs: &mut Vec<f64>,
    hole_xs: &mut Vec<f64>,
    inside_row: &mut Vec<bool>,
) {
    let n = DEPTH_TILE_PX as usize;
    let tile_x0 = f64::from(tid.x) * tile_span;
    let tile_y0 = f64::from(tid.y) * tile_span;
    if b.bbox[2] < tile_x0
        || b.bbox[3] < tile_y0
        || b.bbox[0] >= tile_x0 + tile_span
        || b.bbox[1] >= tile_y0 + tile_span
    {
        return;
    }
    let dx0 = (((b.bbox[0] - tile_x0) / px_step).floor().max(0.0) as usize).min(n);
    let dx1 = (((b.bbox[2] - tile_x0) / px_step).ceil().max(0.0) as usize).min(n.saturating_sub(1));
    let dy0 = (((b.bbox[1] - tile_y0) / px_step).floor().max(0.0) as usize).min(n);
    let dy1 = (((b.bbox[3] - tile_y0) / px_step).ceil().max(0.0) as usize).min(n.saturating_sub(1));
    if dx0 > dx1 || dy0 > dy1 || dx0 >= n || dy0 >= n {
        return;
    }

    // 1. Scanline roof rasterization.
    let roof_m = g_base + b.h_m;
    let has_holes = b.rings.len() > 1;
    let row_w = dx1 - dx0 + 1;
    if has_holes {
        inside_row.resize(row_w, false);
    }
    for dy in dy0..=dy1 {
        let pyr_y = tile_y0 + (dy as f64 + 0.5) * px_step;
        let py_ring = pyr_y + b.h_px;
        if py_ring < b.ring_y_range[0] || py_ring > b.ring_y_range[1] {
            continue;
        }
        collect_ring_crossings(py_ring, &b.rings[0], outer_xs);
        if outer_xs.len() < 2 {
            continue;
        }
        if !has_holes {
            for pair in outer_xs.as_chunks::<2>().0 {
                let (s, e) = dx_span_half_open(pair[0], pair[1], tile_x0, px_step, dx0, dx1);
                let row = &mut grid[dy * n..dy * n + n];
                for v in &mut row[s..e] {
                    if v.is_finite() {
                        *v = v.max(roof_m);
                    }
                }
            }
        } else {
            inside_row.fill(false);
            for pair in outer_xs.as_chunks::<2>().0 {
                let (s, e) = dx_span_half_open(pair[0], pair[1], tile_x0, px_step, dx0, dx1);
                for slot in &mut inside_row[s - dx0..e - dx0] {
                    *slot = !*slot;
                }
            }
            for hole in &b.rings[1..] {
                collect_ring_crossings(py_ring, hole, hole_xs);
                for pair in hole_xs.as_chunks::<2>().0 {
                    let (s, e) = dx_span_half_open(pair[0], pair[1], tile_x0, px_step, dx0, dx1);
                    inside_row[s - dx0..e - dx0].fill(false);
                }
            }
            let row = &mut grid[dy * n..dy * n + n];
            for (offset, &is_in) in inside_row.iter().enumerate() {
                if is_in {
                    let v = &mut row[dx0 + offset];
                    if v.is_finite() {
                        *v = v.max(roof_m);
                    }
                }
            }
        }
    }

    // 2. Edge-column wall rasterization.
    for ring in &b.rings {
        let len = ring.len();
        for i in 0..len {
            let [x0, y0] = ring[i];
            let [x1, y1] = ring[(i + 1) % len];
            let dx_edge = x1 - x0;
            if dx_edge.abs() < 1e-6 {
                continue;
            }
            let (lo, hi) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
            let (cx0, cx1) = span_closed(lo, hi, tile_x0, px_step, dx0, dx1);
            for dx in cx0..cx1 {
                let pyr_x = tile_x0 + (dx as f64 + 0.5) * px_step;
                let t = ((pyr_x - x0) / dx_edge).clamp(0.0, 1.0);
                let y_base = y0 + t * (y1 - y0);
                let (ry0, ry1) = span_closed(y_base - b.h_px, y_base, tile_y0, px_step, dy0, dy1);
                for dy in ry0..ry1 {
                    let slot = dy * n + dx;
                    if !grid[slot].is_finite() {
                        continue;
                    }
                    let pyr_y = tile_y0 + (dy as f64 + 0.5) * px_step;
                    let z_rel = ((y_base - pyr_y) * METRES_PER_PX / cos_t) as f32;
                    let z = g_base + z_rel.clamp(0.0, b.h_m);
                    grid[slot] = grid[slot].max(z);
                }
            }
        }
    }
}

fn composite_osm_buildings(
    levels: &mut BTreeMap<u8, BTreeMap<TileId, Vec<f32>>>,
    buildings: &[OsmBuilding],
    ground_z5: &GroundGrid,
    tile_bins: &HashMap<TileId, Vec<usize>>,
) {
    if buildings.is_empty() || ground_z5.bw == 0 || ground_z5.bh == 0 {
        return;
    }
    let g_bases: Vec<Option<f32>> = buildings
        .par_iter()
        .map(|b| {
            ground_z5.sample(
                b.centroid[0] + ORIGIN_PX.0 as f64,
                b.centroid[1] + ORIGIN_PX.1 as f64,
            )
        })
        .collect();
    let cos_t = f64::from(cos_tilt());

    for &z in &DEPTH_LEVELS {
        let Some(map) = levels.get_mut(&z) else {
            continue;
        };
        let tile_span = (u64::from(TILE_PX) << (WORLD_LEVEL - z)) as f64;
        let px_step = tile_span / f64::from(DEPTH_TILE_PX);
        let jobs: Vec<(TileId, &mut Vec<f32>, &[usize])> = map
            .iter_mut()
            .filter_map(|(&tid, grid)| {
                let bins = tile_bins.get(&tid)?;
                (!bins.is_empty()).then_some((tid, grid, bins.as_slice()))
            })
            .collect();

        jobs.into_par_iter().for_each_init(
            || (Vec::new(), Vec::new(), Vec::new()),
            |(outer_xs, hole_xs, inside_row), (tid, grid, bins)| {
                for &bi in bins {
                    let Some(g_base) = g_bases[bi] else {
                        continue;
                    };
                    rasterize_building_tile(
                        grid,
                        tid,
                        tile_span,
                        px_step,
                        &buildings[bi],
                        g_base,
                        cos_t,
                        outer_xs,
                        hole_xs,
                        inside_row,
                    );
                }
            },
        );
    }
}

fn grow_rect(r: PxRect, by: f64) -> PxRect {
    PxRect {
        x0: r.x0 - by,
        y0: r.y0 - by,
        x1: r.x1 + by,
        y1: r.y1 + by,
    }
}

#[inline]
fn rects_overlap(a: PxRect, b: PxRect) -> bool {
    a.x0 < b.x1 && a.x1 > b.x0 && a.y0 < b.y1 && a.y1 > b.y0
}

enum CellGridStorage {
    Empty,
    Dense { w: usize, slots: Vec<Option<usize>> },
    Sparse(HashMap<Cell, usize>),
}

struct CellGrid {
    i0: i32,
    i1: i32,
    j0: i32,
    j1: i32,
    storage: CellGridStorage,
}

impl CellGrid {
    fn new(cells: &[CellDepthInput]) -> Self {
        if cells.is_empty() {
            return Self {
                i0: 0,
                i1: -1,
                j0: 0,
                j1: -1,
                storage: CellGridStorage::Empty,
            };
        }
        let (mut i0, mut i1, mut j0, mut j1) = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
        for c in cells {
            i0 = i0.min(c.cell.i);
            i1 = i1.max(c.cell.i);
            j0 = j0.min(c.cell.j);
            j1 = j1.max(c.cell.j);
        }
        let w_u64 = i1
            .checked_sub(i0)
            .and_then(|d| u64::try_from(d).ok())
            .and_then(|d| d.checked_add(1));
        let h_u64 = j1
            .checked_sub(j0)
            .and_then(|d| u64::try_from(d).ok())
            .and_then(|d| d.checked_add(1));
        let dense_len = w_u64
            .zip(h_u64)
            .and_then(|(w, h)| w.checked_mul(h))
            .filter(|&n| n <= MAX_DENSE_CELL_GRID);
        let storage = if let Some(total) = dense_len {
            let w = w_u64.expect("w") as usize;
            let mut slots = vec![None; total as usize];
            for (idx, c) in cells.iter().enumerate() {
                let x = (i64::from(c.cell.i) - i64::from(i0)) as usize;
                let y = (i64::from(c.cell.j) - i64::from(j0)) as usize;
                slots[y * w + x] = Some(idx);
            }
            CellGridStorage::Dense { w, slots }
        } else {
            let mut map = HashMap::with_capacity(cells.len());
            for (idx, c) in cells.iter().enumerate() {
                map.insert(c.cell, idx);
            }
            CellGridStorage::Sparse(map)
        };
        Self {
            i0,
            i1,
            j0,
            j1,
            storage,
        }
    }

    fn overlapping(&self, r: PxRect, out: &mut Vec<usize>) {
        out.clear();
        let ci0 = (((r.x0 + CELL_PX / 2.0) / CELL_PX).floor() as i32).max(self.i0);
        let ci1 = (((r.x1 + CELL_PX / 2.0) / CELL_PX).ceil() as i32).min(self.i1);
        let cj0 = (((r.y0 + CELL_PX / 2.0) / CELL_PX).floor() as i32).max(self.j0);
        let cj1 = (((r.y1 + CELL_PX / 2.0) / CELL_PX).ceil() as i32).min(self.j1);
        if ci0 > ci1 || cj0 > cj1 {
            return;
        }
        match &self.storage {
            CellGridStorage::Empty => {}
            CellGridStorage::Dense { w, slots } => {
                for i in ci0..=ci1 {
                    let x = (i64::from(i) - i64::from(self.i0)) as usize;
                    for j in cj0..=cj1 {
                        let y = (i64::from(j) - i64::from(self.j0)) as usize;
                        if let Some(idx) = slots[y * *w + x] {
                            let cr = cell_core_px(Cell::new(i, j));
                            if rects_overlap(cr, r) {
                                out.push(idx);
                            }
                        }
                    }
                }
            }
            CellGridStorage::Sparse(map) => {
                let area = (i64::from(ci1) - i64::from(ci0) + 1)
                    .saturating_mul(i64::from(cj1) - i64::from(cj0) + 1);
                if area <= map.len() as i64 {
                    for i in ci0..=ci1 {
                        for j in cj0..=cj1 {
                            let cell = Cell::new(i, j);
                            if let Some(&idx) = map.get(&cell)
                                && rects_overlap(cell_core_px(cell), r)
                            {
                                out.push(idx);
                            }
                        }
                    }
                } else {
                    for (&cell, &idx) in map {
                        if cell.i >= ci0
                            && cell.i <= ci1
                            && cell.j >= cj0
                            && cell.j <= cj1
                            && rects_overlap(cell_core_px(cell), r)
                        {
                            out.push(idx);
                        }
                    }
                    out.sort_unstable();
                }
            }
        }
    }
}

/// Builds the incremental `256 × 256` lossless WebP depth pyramid into `out_dir`.
pub fn build(
    tiles_dir: &Path,
    out_dir: &Path,
    places_dir: Option<&Path>,
) -> Result<DepthSummary, String> {
    let inp = DepthInputs::load(tiles_dir)?;
    let buildings = load_osm_buildings(places_dir)?;
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;

    let mut settings = Fnv::new();
    settings.str(DEPTH_VERSION);
    settings.u64(u64::from(DEPTH_TILE_PX));
    let settings = settings.finish();

    let cell_list: Vec<CellDepthInput> = inp.cells.values().cloned().collect();
    let base_list: Vec<BaseDepthInput> = inp.base.values().cloned().collect();
    let cell_grid = CellGrid::new(&cell_list);
    let base_rects: Vec<PxRect> = base_list.iter().map(|b| inp.base_rect(b.ij)).collect();

    // Enumerate candidate tiles per level without decoding any WebPs.
    let mut z8_sources: BTreeMap<TileId, Vec<usize>> = BTreeMap::new();
    for (idx, c) in cell_list.iter().enumerate() {
        let (rx, ry) = tiles_touching(WORLD_LEVEL, cell_core_px(c.cell));
        for y in ry {
            for x in rx.clone() {
                z8_sources
                    .entry(TileId::new(WORLD_LEVEL, x, y))
                    .or_default()
                    .push(idx);
            }
        }
    }

    let mut level_candidates: BTreeMap<u8, BTreeSet<TileId>> = BTreeMap::new();
    level_candidates.insert(WORLD_LEVEL, z8_sources.keys().copied().collect());
    for z in (5..WORLD_LEVEL).rev() {
        let mut set = BTreeSet::new();
        for &cid in &level_candidates[&(z + 1)] {
            if let Some(p) = cid.parent() {
                set.insert(p);
            }
        }
        level_candidates.insert(z, set);
    }
    if !base_list.is_empty() {
        let z5 = level_candidates.entry(5).or_default();
        for &r in &base_rects {
            let (rx, ry) = tiles_touching(5, r);
            for y in ry {
                for x in rx.clone() {
                    z5.insert(TileId::new(5, x, y));
                }
            }
        }
    }
    if let Some(z5) = level_candidates.get(&5) {
        let mut z3 = BTreeSet::new();
        for &tid in z5 {
            if let Some(p) = tid.parent().and_then(|q| q.parent()) {
                z3.insert(p);
            }
        }
        if !z3.is_empty() {
            level_candidates.insert(3, z3);
        }
    }

    // Spatially bin buildings onto candidate tiles across DEPTH_LEVELS.
    let mut bldg_bins: HashMap<TileId, Vec<usize>> = HashMap::new();
    for (bi, b) in buildings.iter().enumerate() {
        for &z in &DEPTH_LEVELS {
            let Some(cands) = level_candidates.get(&z) else {
                continue;
            };
            let (cols, rows) = level_tiles(z);
            if cols == 0 || rows == 0 || b.bbox[2] < 0.0 || b.bbox[3] < 0.0 {
                continue;
            }
            let tile_span = (u64::from(TILE_PX) << (WORLD_LEVEL - z)) as f64;
            let max_tx = cols - 1;
            let max_ty = rows - 1;
            let tx0_f = (b.bbox[0] / tile_span).floor();
            let tx1_f = (b.bbox[2] / tile_span).floor();
            let ty0_f = (b.bbox[1] / tile_span).floor();
            let ty1_f = (b.bbox[3] / tile_span).floor();
            if tx0_f > f64::from(max_tx) || ty0_f > f64::from(max_ty) || tx1_f < 0.0 || ty1_f < 0.0
            {
                continue;
            }
            let tx0 = tx0_f.clamp(0.0, f64::from(max_tx)) as u32;
            let tx1 = tx1_f.clamp(0.0, f64::from(max_tx)) as u32;
            let ty0 = ty0_f.clamp(0.0, f64::from(max_ty)) as u32;
            let ty1 = ty1_f.clamp(0.0, f64::from(max_ty)) as u32;
            for ty in ty0..=ty1 {
                for tx in tx0..=tx1 {
                    let tid = TileId::new(z, tx, ty);
                    if cands.contains(&tid) {
                        let tile_x0 = f64::from(tx) * tile_span;
                        let tile_y0 = f64::from(ty) * tile_span;
                        if b.bbox[2] >= tile_x0
                            && b.bbox[3] >= tile_y0
                            && b.bbox[0] < tile_x0 + tile_span
                            && b.bbox[1] < tile_y0 + tile_span
                        {
                            bldg_bins.entry(tid).or_default().push(bi);
                        }
                    }
                }
            }
        }
    }

    // Compute per-tile spatial input hashes + ground-influence rects in parallel.
    let all_candidates: Vec<TileId> = DEPTH_LEVELS
        .iter()
        .filter_map(|z| level_candidates.get(z))
        .flat_map(|s| s.iter().copied())
        .collect();

    let tile_ground_rect = |tid: TileId| -> PxRect {
        let mut r = tid.canvas_rect();
        if let Some(bins) = bldg_bins.get(&tid) {
            for &bi in bins {
                let cx = buildings[bi].centroid[0] + ORIGIN_PX.0 as f64;
                let cy = buildings[bi].centroid[1] + ORIGIN_PX.1 as f64;
                r.x0 = r.x0.min(cx);
                r.y0 = r.y0.min(cy);
                r.x1 = r.x1.max(cx);
                r.y1 = r.y1.max(cy);
            }
        }
        grow_rect(r, GROUND_HALO_CANVAS_PX)
    };

    let candidate_hashes: Vec<(TileId, u64, PxRect)> = all_candidates
        .par_iter()
        .map_init(Vec::new, |scratch, &tid| {
            let tr = tid.canvas_rect();
            let gr = tile_ground_rect(tid);
            let mut h = Fnv::new();
            h.u64(settings);
            h.u64(u64::from(tid.z));
            h.u64(u64::from(tid.x));
            h.u64(u64::from(tid.y));

            // Direct surface detail cells touching `tid`.
            cell_grid.overlapping(tr, scratch);
            h.u64(scratch.len() as u64);
            for &cidx in scratch.iter() {
                let c = &cell_list[cidx];
                h.i64(c.cell.i.into());
                h.i64(c.cell.j.into());
                h.u64(c.hash);
            }

            // Direct surface base cells touching `tid` (merged at z <= 5).
            if tid.z <= 5 && !base_list.is_empty() {
                h.u64(inp.base_origin.0.to_bits());
                h.u64(inp.base_origin.1.to_bits());
                h.u64(inp.base_core.to_bits());
                for (bidx, &br) in base_rects.iter().enumerate() {
                    if rects_overlap(br, tr) {
                        let b = &base_list[bidx];
                        h.u64(u64::from(b.ij.0) << 32 | u64::from(b.ij.1));
                        h.u64(b.hash);
                    }
                }
            }

            // Spatial ground-extract halo inputs (`z 5` opening + smoothing + bilinear margin).
            cell_grid.overlapping(gr, scratch);
            h.u64(0x6772_6f75_6e64_0001);
            h.u64(scratch.len() as u64);
            for &cidx in scratch.iter() {
                let c = &cell_list[cidx];
                h.i64(c.cell.i.into());
                h.i64(c.cell.j.into());
                h.u64(c.hash);
            }
            for (bidx, &br) in base_rects.iter().enumerate() {
                if rects_overlap(br, gr) {
                    let b = &base_list[bidx];
                    h.u64(u64::from(b.ij.0) << 32 | u64::from(b.ij.1));
                    h.u64(b.hash);
                }
            }

            // Spatial bucket of OSM buildings touching `tid`.
            if let Some(bins) = bldg_bins.get(&tid) {
                h.u64(0x626c_6467_0001);
                h.u64(bins.len() as u64);
                for &bi in bins {
                    h.u64(buildings[bi].hash);
                }
            }

            (tid, h.finish(), gr)
        })
        .collect();

    let mut cand_hash_map: HashMap<TileId, u64> = HashMap::with_capacity(candidate_hashes.len());
    let mut cand_ground_rect: HashMap<TileId, PxRect> =
        HashMap::with_capacity(candidate_hashes.len());
    let mut row_band_hashers: BTreeMap<(u8, u32), Fnv> = BTreeMap::new();
    for &(tid, h, gr) in &candidate_hashes {
        cand_hash_map.insert(tid, h);
        cand_ground_rect.insert(tid, gr);
        let rh = row_band_hashers.entry((tid.z, tid.y)).or_default();
        rh.u64(u64::from(tid.x));
        rh.u64(h);
    }
    let row_band_hashes: BTreeMap<(u8, u32), u64> = row_band_hashers
        .into_iter()
        .map(|(k, f)| (k, f.finish()))
        .collect();

    let manifest_path = out_dir.join("manifest.txt");
    let old = read_manifest(&manifest_path);
    let old_empty_bands = read_empty_bands(&manifest_path);

    let mut clean_tiles: HashSet<TileId> = HashSet::new();
    let mut dirty_tiles: HashSet<TileId> = HashSet::new();
    let mut known_empty_tiles: HashSet<TileId> = HashSet::new();

    for &(tid, h, _) in &candidate_hashes {
        if old.get(&tid) == Some(&h) {
            if out_dir.join(tid.path("webp")).exists() {
                clean_tiles.insert(tid);
            } else {
                dirty_tiles.insert(tid);
            }
        } else if !old.contains_key(&tid)
            && old_empty_bands.get(&(tid.z, tid.y)) == row_band_hashes.get(&(tid.z, tid.y))
        {
            known_empty_tiles.insert(tid);
        } else {
            dirty_tiles.insert(tid);
        }
    }

    let n = DEPTH_TILE_PX as usize;
    let mut written_map: HashMap<TileId, u64> = HashMap::new();
    let mut new_hashes = Hashes::new();
    let mut empty_bands: BTreeMap<(u8, u32), u64> = BTreeMap::new();

    for &tid in &clean_tiles {
        new_hashes.insert(tid, cand_hash_map[&tid]);
    }
    for &tid in &known_empty_tiles {
        empty_bands.insert((tid.z, tid.y), row_band_hashes[&(tid.z, tid.y)]);
    }

    if !dirty_tiles.is_empty() {
        // Compute the minimal active subset of `z 5` and `z 8` tiles required by `dirty_tiles`.
        let mut active_z5: HashSet<TileId> = HashSet::new();
        for &tid in &dirty_tiles {
            let gr = cand_ground_rect[&tid];
            let (rx, ry) = tiles_touching(5, gr);
            for y in ry {
                for x in rx.clone() {
                    let z5t = TileId::new(5, x, y);
                    if level_candidates.get(&5).is_some_and(|s| s.contains(&z5t)) {
                        active_z5.insert(z5t);
                    }
                }
            }
            if tid.z == 5 {
                active_z5.insert(tid);
            } else if tid.z == 3
                && let Some(z5_cands) = level_candidates.get(&5)
            {
                for &z5t in z5_cands {
                    if z5t.parent().and_then(|q| q.parent()) == Some(tid) {
                        active_z5.insert(z5t);
                    }
                }
            }
        }

        let mut active_z8: HashSet<TileId> = HashSet::new();
        for &tid in &dirty_tiles {
            if tid.z == WORLD_LEVEL {
                active_z8.insert(tid);
            }
        }
        for &z8t in z8_sources.keys() {
            let p7 = z8t.parent();
            let p6 = p7.and_then(|q| q.parent());
            let p5 = p6.and_then(|q| q.parent());
            let needed = active_z8.contains(&z8t)
                || p7.is_some_and(|t| dirty_tiles.contains(&t))
                || p6.is_some_and(|t| dirty_tiles.contains(&t))
                || p5.is_some_and(|t| active_z5.contains(&t));
            if needed {
                active_z8.insert(z8t);
            }
        }

        // Bounded decoded-cell cache (cap 128 = ~512 MiB) so full builds never hold all 2,332
        // decoded f32 grids (~9.3 GiB) simultaneously.
        let cell_cache: CellCache<usize, Vec<f32>> = CellCache::new(DEPTH_CELL_CACHE_CAP);

        let mut active_z8_vec: Vec<(TileId, &Vec<usize>)> = active_z8
            .iter()
            .filter_map(|tid| z8_sources.get(tid).map(|idxs| (*tid, idxs)))
            .collect();
        // Sort row-major by (y, x) so row-band chunks hit the 128-cell LRU cache cleanly.
        active_z8_vec.sort_unstable_by_key(|(tid, _)| (tid.y, tid.x));
        let margin = ((FRAME_PX - CELL_PX) * 0.5) as i64;
        let step = (TILE_PX / DEPTH_TILE_PX) as i64; // 2 canvas px per depth px at z 8
        let fw = FRAME_PX as usize;

        let mut z8_tiles: BTreeMap<TileId, Vec<f32>> = BTreeMap::new();
        for chunk in active_z8_vec.chunks(256) {
            let chunk_res: Vec<Result<Option<(TileId, Vec<f32>)>, String>> = chunk
                .par_iter()
                .map(|&(tid, indices)| {
                    let tx0 = i64::from(tid.x) * i64::from(TILE_PX) + ORIGIN_PX.0;
                    let ty0 = i64::from(tid.y) * i64::from(TILE_PX) + ORIGIN_PX.1;
                    let mut grid = vec![f32::NAN; n * n];
                    let mut any = false;
                    for &cidx in indices {
                        let c = cell_list[cidx].cell;
                        let core = cell_core_px(c);
                        let cx0 = core.x0 as i64;
                        let cx1 = core.x1 as i64;
                        let cy0 = core.y0 as i64;
                        let cy1 = core.y1 as i64;
                        let dx0 = ((cx0 - tx0).div_euclid(step)).clamp(0, n as i64) as usize;
                        let dx1 = ((cx1 - tx0).div_euclid(step)).clamp(0, n as i64) as usize;
                        let dy0 = ((cy0 - ty0).div_euclid(step)).clamp(0, n as i64) as usize;
                        let dy1 = ((cy1 - ty0).div_euclid(step)).clamp(0, n as i64) as usize;
                        if dx0 >= dx1 || dy0 >= dy1 {
                            continue;
                        }
                        let cell_data = cell_cache.get_or_load(cidx, || {
                            let path = &cell_list[cidx].file;
                            let bytes = std::fs::read(path)
                                .map_err(|e| format!("{}: {e}", path.display()))?;
                            let img = decode_webp(&bytes)
                                .map_err(|e| format!("{}: {e}", path.display()))?;
                            if img.size != FRAME_PX as u32 {
                                return Err(format!(
                                    "{}: depth frame {}x{}, expected {}",
                                    path.display(),
                                    img.size,
                                    img.size,
                                    FRAME_PX
                                ));
                            }
                            Ok(decode_elevations(&img))
                        })?;
                        let fx0 = cx0 - margin;
                        let fy0 = cy0 - margin;
                        let lx_start = (tx0 + dx0 as i64 * step - fx0) as usize;
                        for dy in dy0..dy1 {
                            let ly = (ty0 + dy as i64 * step - fy0) as usize;
                            let row0 = &cell_data[ly * fw..(ly + 1) * fw];
                            let row1 = &cell_data[(ly + 1) * fw..(ly + 2) * fw];
                            let dst_row = &mut grid[dy * n..(dy + 1) * n];
                            let mut lx = lx_start;
                            for slot in &mut dst_row[dx0..dx1] {
                                let v00 = row0[lx];
                                let v01 = row0[lx + 1];
                                let v10 = row1[lx];
                                let v11 = row1[lx + 1];
                                let f00 = v00.is_finite();
                                let f01 = v01.is_finite();
                                let f10 = v10.is_finite();
                                let f11 = v11.is_finite();
                                let cnt = u32::from(f00)
                                    + u32::from(f01)
                                    + u32::from(f10)
                                    + u32::from(f11);
                                if cnt > 0 {
                                    let sum = if f00 { v00 } else { 0.0 }
                                        + if f01 { v01 } else { 0.0 }
                                        + if f10 { v10 } else { 0.0 }
                                        + if f11 { v11 } else { 0.0 };
                                    *slot = sum / cnt as f32;
                                    any = true;
                                }
                                lx += step as usize;
                            }
                        }
                    }
                    Ok(any.then_some((tid, grid)))
                })
                .collect();
            for res in chunk_res {
                if let Some((tid, grid)) = res? {
                    z8_tiles.insert(tid, grid);
                }
            }
        }

        // Downsample active detail pyramid 8 -> 7 -> 6 -> 5.
        let mut levels: BTreeMap<u8, BTreeMap<TileId, Vec<f32>>> = BTreeMap::new();
        if !z8_tiles.is_empty() {
            levels.insert(WORLD_LEVEL, z8_tiles);
            for z in (5..WORLD_LEVEL).rev() {
                let children = levels.get(&(z + 1)).expect("children built");
                let mut groups: BTreeMap<TileId, Vec<(u32, u32, &Vec<f32>)>> = BTreeMap::new();
                for (&cid, data) in children {
                    if let Some(p) = cid.parent() {
                        let keep = match z {
                            7 | 6 => {
                                dirty_tiles.contains(&p)
                                    || p.parent().is_some_and(|gp| {
                                        (z == 7 && dirty_tiles.contains(&gp))
                                            || (z == 6 && active_z5.contains(&gp))
                                            || (z == 7
                                                && gp
                                                    .parent()
                                                    .is_some_and(|ggp| active_z5.contains(&ggp)))
                                    })
                            }
                            5 => active_z5.contains(&p),
                            _ => false,
                        };
                        if keep {
                            groups
                                .entry(p)
                                .or_default()
                                .push((cid.x % 2, cid.y % 2, data));
                        }
                    }
                }
                let built: BTreeMap<TileId, Vec<f32>> = groups
                    .into_par_iter()
                    .filter_map(|(pid, kids)| {
                        let mut grid = vec![f32::NAN; n * n];
                        for (qx, qy, cdata) in kids {
                            let half = downsample_tile(cdata);
                            paste_quadrant(&mut grid, &half, qx, qy);
                        }
                        grid.iter().any(|v| v.is_finite()).then_some((pid, grid))
                    })
                    .collect();
                if !built.is_empty() {
                    levels.insert(z, built);
                }
            }
        }

        // Merge ONLY needed base depth frames at z 5.
        if !base_list.is_empty() && !active_z5.is_empty() {
            let needed_base: Vec<usize> = base_rects
                .iter()
                .enumerate()
                .filter_map(|(bidx, &rect)| {
                    let (rx, ry) = tiles_touching(5, rect);
                    let touches_active = ry.into_iter().any(|y| {
                        rx.clone()
                            .any(|x| active_z5.contains(&TileId::new(5, x, y)))
                    });
                    touches_active.then_some(bidx)
                })
                .collect();

            if !needed_base.is_empty() {
                let decoded_base_res: Vec<Result<(usize, Vec<f32>), String>> = needed_base
                    .into_par_iter()
                    .map(|bidx| {
                        let path = &base_list[bidx].file;
                        let bytes =
                            std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
                        let img =
                            decode_webp(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
                        if img.size != FRAME_PX as u32 {
                            return Err(format!(
                                "{}: base depth frame {}x{}, expected {}",
                                path.display(),
                                img.size,
                                img.size,
                                FRAME_PX
                            ));
                        }
                        Ok((bidx, decode_elevations(&img)))
                    })
                    .collect();
                let z5_entry = levels.entry(5).or_default();
                let span_base = inp.base_core * DEPTH_BASE_SCALE;
                let z5_span = (u64::from(TILE_PX) << (WORLD_LEVEL - 5)) as f64;
                let base_step_canvas = z5_span / f64::from(DEPTH_TILE_PX);
                let base_margin = ((FRAME_PX - CELL_PX) * 0.5) as i64;

                for res in decoded_base_res {
                    let (bidx, base_elev) = res?;
                    let b = &base_list[bidx];
                    let x0 = inp.base_origin.0 + f64::from(b.ij.0) * span_base;
                    let y0 = inp.base_origin.1 + f64::from(b.ij.1) * span_base;
                    let rect = base_rects[bidx];
                    let (rx, ry) = tiles_touching(5, rect);
                    let frame_x0 = x0 - (base_margin as f64) * DEPTH_BASE_SCALE;
                    let frame_y0 = y0 - (base_margin as f64) * DEPTH_BASE_SCALE;
                    for ty in ry {
                        for tx in rx.clone() {
                            let tid = TileId::new(5, tx, ty);
                            if !active_z5.contains(&tid) {
                                continue;
                            }
                            let tile_x0 = f64::from(tx) * z5_span + ORIGIN_PX.0 as f64;
                            let tile_y0 = f64::from(ty) * z5_span + ORIGIN_PX.1 as f64;
                            let grid = z5_entry.entry(tid).or_insert_with(|| vec![f32::NAN; n * n]);
                            for dy in 0..n {
                                let cy = tile_y0 + (dy as f64 + 0.5) * base_step_canvas;
                                if cy < rect.y0 || cy >= rect.y1 {
                                    continue;
                                }
                                let by = ((cy - frame_y0) / DEPTH_BASE_SCALE).floor() as isize;
                                for dx in 0..n {
                                    let slot = dy * n + dx;
                                    if grid[slot].is_finite() {
                                        continue;
                                    }
                                    let cx = tile_x0 + (dx as f64 + 0.5) * base_step_canvas;
                                    if cx < rect.x0 || cx >= rect.x1 {
                                        continue;
                                    }
                                    let bx = ((cx - frame_x0) / DEPTH_BASE_SCALE).floor() as isize;
                                    let mut sum = 0.0f32;
                                    let mut cnt = 0u32;
                                    for oy in 0..2 {
                                        for ox in 0..2 {
                                            let px = bx + ox;
                                            let py = by + oy;
                                            if px >= 0
                                                && py >= 0
                                                && px < FRAME_PX as isize
                                                && py < FRAME_PX as isize
                                            {
                                                let v = base_elev
                                                    [py as usize * FRAME_PX as usize + px as usize];
                                                if v.is_finite() {
                                                    sum += v;
                                                    cnt += 1;
                                                }
                                            }
                                        }
                                    }
                                    if cnt > 0 {
                                        grid[slot] = sum / cnt as f32;
                                    }
                                }
                            }
                        }
                    }
                }
                z5_entry.retain(|_, g| g.iter().any(|v| v.is_finite()));
            }
        }

        // Downsample z 5 -> (z 4 intermediate) -> z 3 ONLY for dirty z 3 tiles.
        let dirty_z3: HashSet<TileId> = dirty_tiles.iter().copied().filter(|t| t.z == 3).collect();
        if !dirty_z3.is_empty()
            && let Some(z5) = levels.get(&5)
        {
            let mut z4_groups: BTreeMap<TileId, Vec<(u32, u32, &Vec<f32>)>> = BTreeMap::new();
            for (&cid, data) in z5 {
                if let Some(p) = cid.parent()
                    && p.parent().is_some_and(|gp| dirty_z3.contains(&gp))
                {
                    z4_groups
                        .entry(p)
                        .or_default()
                        .push((cid.x % 2, cid.y % 2, data));
                }
            }
            let z4: BTreeMap<TileId, Vec<f32>> = z4_groups
                .into_par_iter()
                .filter_map(|(pid, kids)| {
                    let mut grid = vec![f32::NAN; n * n];
                    for (qx, qy, cdata) in kids {
                        paste_quadrant(&mut grid, &downsample_tile(cdata), qx, qy);
                    }
                    grid.iter().any(|v| v.is_finite()).then_some((pid, grid))
                })
                .collect();
            let mut z3_groups: BTreeMap<TileId, Vec<(u32, u32, &Vec<f32>)>> = BTreeMap::new();
            for (&cid, data) in &z4 {
                if let Some(p) = cid.parent() {
                    z3_groups
                        .entry(p)
                        .or_default()
                        .push((cid.x % 2, cid.y % 2, data));
                }
            }
            let z3: BTreeMap<TileId, Vec<f32>> = z3_groups
                .into_par_iter()
                .filter_map(|(pid, kids)| {
                    let mut grid = vec![f32::NAN; n * n];
                    for (qx, qy, cdata) in kids {
                        paste_quadrant(&mut grid, &downsample_tile(cdata), qx, qy);
                    }
                    grid.iter().any(|v| v.is_finite()).then_some((pid, grid))
                })
                .collect();
            if !z3.is_empty() {
                levels.insert(3, z3);
            }
        }

        // Extract continuous stripped ground elevation `h_ground` from the pure z 5 surface
        // before compositing OSM building prisms so `h_ground` never rises on buildings.
        let ground_z5 = levels
            .get(&5)
            .map(extract_ground_z5)
            .unwrap_or_else(GroundGrid::empty);

        // Drop non-dirty tiles before compositing buildings & encoding.
        for map in levels.values_mut() {
            map.retain(|tid, _| dirty_tiles.contains(tid));
        }

        // Composite OSM building prisms onto dirty tiles only.
        composite_osm_buildings(&mut levels, &buildings, &ground_z5, &bldg_bins);

        let mut to_encode: Vec<(TileId, &Vec<f32>)> = Vec::new();
        for &z in &DEPTH_LEVELS {
            if let Some(map) = levels.get(&z) {
                for (&tid, grid) in map {
                    to_encode.push((tid, grid));
                }
            }
        }

        // Any dirty candidate tile that turned out to have zero finite pixels is recorded in
        // `empty_bands` rather than `new_hashes`.
        for &tid in &dirty_tiles {
            let kept = levels.get(&tid.z).is_some_and(|map| map.contains_key(&tid));
            if kept {
                new_hashes.insert(tid, cand_hash_map[&tid]);
            } else {
                empty_bands.insert((tid.z, tid.y), row_band_hashes[&(tid.z, tid.y)]);
            }
        }

        let written_results: Vec<Result<(TileId, u64), String>> = to_encode
            .into_par_iter()
            .map(|(tid, grid)| {
                let tile_span = tid.span_px() as f64;
                let px_step = tile_span / f64::from(DEPTH_TILE_PX);
                let x0 = f64::from(tid.x) * tile_span + ORIGIN_PX.0 as f64;
                let y0 = f64::from(tid.y) * tile_span + ORIGIN_PX.1 as f64;
                let mut rgb = Rgb::filled(DEPTH_TILE_PX, [0, 0, 0]);
                for dy in 0..n {
                    let cy = y0 + (dy as f64 + 0.5) * px_step;
                    for dx in 0..n {
                        let v = grid[dy * n + dx];
                        if !v.is_finite() {
                            continue;
                        }
                        let cx = x0 + (dx as f64 + 0.5) * px_step;
                        let g = ground_z5.sample(cx, cy).unwrap_or(v).min(v);
                        let enc = encode_pixel(Some(v), Some(g));
                        let p = (dy * n + dx) * 3;
                        rgb.data[p..p + 3].copy_from_slice(&enc);
                    }
                }
                let encoded = encode_webp_lossless(&rgb)?;
                let out_file = out_dir.join(tid.path("webp"));
                if let Some(dir) = out_file.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                }
                std::fs::write(&out_file, &encoded).map_err(|e| e.to_string())?;
                Ok((tid, encoded.len() as u64))
            })
            .collect();

        for res in written_results {
            let (tid, len) = res?;
            written_map.insert(tid, len);
        }
    }

    let _ = std::fs::remove_file(&manifest_path);
    for t in old.keys().filter(|t| !new_hashes.contains_key(t)) {
        let _ = std::fs::remove_file(out_dir.join(t.path("webp")));
    }

    let mut reports = Vec::new();
    let (mut total_tiles, mut total_written, mut total_bytes) = (0usize, 0usize, 0u64);
    for &z in &DEPTH_LEVELS {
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

    write_depth_manifest(&manifest_path, &new_hashes, &empty_bands).map_err(|e| e.to_string())?;
    let summary_json = serde_json::json!({
        "tile_px": DEPTH_TILE_PX,
        "format": "webp-lossless",
        "levels": reports.iter().map(|(z, r)| serde_json::json!({"z": z, "tiles": r.tiles, "bytes": r.bytes})).collect::<Vec<_>>(),
        "tiles": total_tiles,
        "bytes": total_bytes,
    });
    std::fs::write(
        out_dir.join("depth.json"),
        serde_json::to_string_pretty(&summary_json).expect("json"),
    )
    .map_err(|e| e.to_string())?;

    Ok(DepthSummary {
        reports,
        total_tiles,
        total_written,
        total_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use itaverso_shared::depth::{is_occluded, sprite_above_ground_m};

    fn tmp_dir(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "itaverso-tiler-depth-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn builds_depth_pyramid_around_synthetic_matriz_and_extracts_ground() {
        let root = tmp_dir("matriz");
        let tiles = root.join("tiles");
        let depth_dir = tiles.join("depth");
        std::fs::create_dir_all(depth_dir.join("centro")).unwrap();

        // Synthetic cell (0, 0) centred on Igreja Matriz:
        // flat street/plaza at z = 2.0 m, plus a 15 m tall Matriz building block in the center
        // (`core x in [388..508], y in [418..478]` -> ~30 x 15 m footprint).
        let mut frame = Rgb::filled(FRAME_PX as u32, [0, 0, 0]);
        let margin = ((FRAME_PX - CELL_PX) * 0.5) as usize;
        for y in 0..FRAME_PX as usize {
            for x in 0..FRAME_PX as usize {
                let cx = x as isize - margin as isize;
                let cy = y as isize - margin as isize;
                let in_matriz = (388..=508).contains(&cx) && (418..=478).contains(&cy);
                let u = if in_matriz { 17.0 } else { 2.0 };
                let px = encode_pixel(Some(u), None);
                let k = (y * FRAME_PX as usize + x) * 3;
                frame.data[k..k + 3].copy_from_slice(&px);
            }
        }
        let encoded = encode_webp_lossless(&frame).unwrap();
        std::fs::write(depth_dir.join("centro/x0_y0.webp"), encoded).unwrap();

        let idx = serde_json::json!({
            "encoding": "rgba8-lossless-z12-g8",
            "tile_px": 1024,
            "core_px": 896,
            "z_min_m": -32.0,
            "z_step_m": 0.25,
            "cells": {
                "x0_y0": { "i": 0, "j": 0, "area": "centro", "file": "depth/centro/x0_y0.webp" }
            },
            "base": {}
        });
        std::fs::write(
            depth_dir.join("index.json"),
            serde_json::to_string_pretty(&idx).unwrap(),
        )
        .unwrap();

        let out = root.join("depth-out");
        let sum = build(&tiles, &out, None).unwrap();
        assert!(sum.total_tiles >= 5);
        assert!(out.join("manifest.txt").exists());
        let man = std::fs::read_to_string(out.join("manifest.txt")).unwrap();
        assert!(man.contains("# depth-tile-px 256"));
        assert!(man.contains("3 "));
        assert!(man.contains("5 "));
        assert!(man.contains("7 "));
        assert!(man.contains("8 "));

        // Verify Iglesia Matriz center tile at z 8 (`ORIGIN` = (57792, 15680) -> x = 112, y = 30).
        let matriz_tid = TileId::new(8, 57_792 / 512, 15_680 / 512);
        let bytes = std::fs::read(out.join(matriz_tid.path("webp"))).unwrap();
        // Compressed size for 256x256 lossless depth tile must stay very small (< 10 KB here).
        assert!(bytes.len() < 10_000, "tile bytes={}", bytes.len());
        let decoded = decode_webp(&bytes).unwrap();
        assert_eq!(decoded.size, DEPTH_TILE_PX);

        // Local pixel of Matriz center inside tile (112, 30):
        let lx = ((57_792 % 512) / 2) as usize;
        let ly = ((15_680 % 512) / 2) as usize;
        let mp = (ly * DEPTH_TILE_PX as usize + lx) * 3;
        let (surf, ground) =
            decode_pixel([decoded.data[mp], decoded.data[mp + 1], decoded.data[mp + 2]]);
        assert!(surf.unwrap() > 14.0, "Matriz roof surface={surf:?}");
        assert!(ground.unwrap() <= 3.5, "stripped ground={ground:?}");
        assert!(is_occluded(
            surf.unwrap(),
            ground.unwrap(),
            sprite_above_ground_m(4.0, 0.0)
        ));

        // Street pixel 160 px (40 m) away inside same tile has ground == surface -> visible.
        let sx = (lx + 60).min(255);
        let sy = (ly + 40).min(255);
        let sp = (sy * DEPTH_TILE_PX as usize + sx) * 3;
        let (ss, sg) = decode_pixel([decoded.data[sp], decoded.data[sp + 1], decoded.data[sp + 2]]);
        assert!(!is_occluded(
            ss.unwrap(),
            sg.unwrap(),
            sprite_above_ground_m(4.0, 0.0)
        ));

        // Second incremental build rewrites 0 tiles.
        let sum2 = build(&tiles, &out, None).unwrap();
        assert_eq!(sum2.total_written, 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn composites_osm_buildings_onto_flat_google_terrain_at_every_zoom() {
        let root = tmp_dir("osm-hybrid");
        let tiles = root.join("tiles");
        let depth_dir = tiles.join("depth");
        let places = root.join("places");
        std::fs::create_dir_all(depth_dir.join("centro")).unwrap();
        std::fs::create_dir_all(places.join("c")).unwrap();

        // Flat 3.0 m Google terrain on x0_y0 (mimicking Google's coarse urban surface in Centro).
        let px = encode_pixel(Some(3.0), None);
        let mut frame = Rgb::filled(FRAME_PX as u32, [0, 0, 0]);
        for p in frame.data.as_chunks_mut::<3>().0 {
            p.copy_from_slice(&px);
        }
        let encoded = encode_webp_lossless(&frame).unwrap();
        std::fs::write(depth_dir.join("centro/x0_y0.webp"), encoded).unwrap();

        let idx = serde_json::json!({
            "encoding": "rgba8-lossless-z12-g8",
            "tile_px": 1024,
            "core_px": 896,
            "z_min_m": -32.0,
            "z_step_m": 0.25,
            "cells": {
                "x0_y0": { "i": 0, "j": 0, "area": "centro", "file": "depth/centro/x0_y0.webp" }
            },
            "base": {}
        });
        std::fs::write(
            depth_dir.join("index.json"),
            serde_json::to_string_pretty(&idx).unwrap(),
        )
        .unwrap();

        let region_28_7 = serde_json::json!({
            "f": [
                {
                    "id": "w444654386",
                    "b": "church",
                    "h": 28,
                    "g": [[[57720, 15650], [57865, 15650], [57865, 15711], [57720, 15711]]]
                },
                {
                    "id": "w_park",
                    "t": "leisure=park",
                    "h": 50,
                    "g": [[[57600, 15720], [57700, 15720], [57700, 15800], [57600, 15800]]]
                }
            ]
        });
        let region_28_8 = serde_json::json!({
            "f": [
                {
                    "id": "w444654386",
                    "b": "church",
                    "h": 28,
                    "g": [[[57720, 15650], [57865, 15650], [57865, 15711], [57720, 15711]]]
                }
            ]
        });
        std::fs::write(
            places.join("c/28_7.json"),
            serde_json::to_string(&region_28_7).unwrap(),
        )
        .unwrap();
        std::fs::write(
            places.join("c/28_8.json"),
            serde_json::to_string(&region_28_8).unwrap(),
        )
        .unwrap();

        let out = root.join("depth-out");
        let sum = build(&tiles, &out, Some(&places)).unwrap();
        assert!(sum.total_written >= 5);

        let sample_at = |z: u8, pyr_x: u32, pyr_y: u32| -> (f32, f32) {
            let span = TILE_PX << (WORLD_LEVEL - z);
            let tid = TileId::new(z, pyr_x / span, pyr_y / span);
            let bytes = std::fs::read(out.join(tid.path("webp"))).unwrap();
            let decoded = decode_webp(&bytes).unwrap();
            let lx = (((pyr_x % span) * DEPTH_TILE_PX) / span) as usize;
            let ly = (((pyr_y % span) * DEPTH_TILE_PX) / span) as usize;
            let p = (ly * DEPTH_TILE_PX as usize + lx) * 3;
            let (s, g) = decode_pixel([decoded.data[p], decoded.data[p + 1], decoded.data[p + 2]]);
            (s.unwrap(), g.unwrap())
        };

        // Behind Matriz roof at z 8, z 7, z 6, and z 5: occluded with ground still <= 3.5 m.
        for z in [8u8, 7, 6, 5] {
            let (surf, ground) = sample_at(z, 57_792, 15_645);
            assert!(surf >= 12.0, "z={z} roof surf={surf}");
            assert!(ground <= 3.5, "z={z} ground={ground}");
            assert!(
                is_occluded(surf, ground, sprite_above_ground_m(4.0, 0.0)),
                "z={z} expected occluded (surf={surf}, ground={ground})"
            );

            // Open Praça in front of Matriz stays visible.
            let (ps, pg) = sample_at(z, 57_792, 15_740);
            assert!(ps <= 3.5, "z={z} plaza surf={ps}");
            assert!(pg >= 2.5, "z={z} plaza ground={pg}");
            assert!(
                !is_occluded(ps, pg, sprite_above_ground_m(4.0, 0.0)),
                "z={z} expected plaza visible"
            );
        }

        // Front wall of Matriz at z 8 ramps smoothly between ground and roof height.
        let (ws, wg) = sample_at(8, 57_792, 15_695);
        assert!((7.0..=11.0).contains(&ws), "wall surf={ws}");
        assert!(is_occluded(ws, wg, sprite_above_ground_m(4.0, 0.0)));

        // Open area without `"b"` tag was ignored even though it had `h`.
        let (ns, _) = sample_at(8, 57_650, 15_750);
        assert!(ns <= 3.5, "non-building area surf={ns}");

        // Incremental build with unchanged places writes 0 tiles.
        let sum2 = build(&tiles, &out, Some(&places)).unwrap();
        assert_eq!(sum2.total_written, 0);

        // Changing h in places triggers clean rebuild of affected tiles.
        let region_updated = serde_json::json!({
            "f": [
                {
                    "id": "w444654386",
                    "b": "church",
                    "h": 42,
                    "g": [[[57720, 15650], [57865, 15650], [57865, 15711], [57720, 15711]]]
                }
            ]
        });
        std::fs::write(
            places.join("c/28_7.json"),
            serde_json::to_string(&region_updated).unwrap(),
        )
        .unwrap();
        let sum3 = build(&tiles, &out, Some(&places)).unwrap();
        assert!(sum3.total_written > 0);
        let (tall_surf, _) = sample_at(8, 57_792, 15_645);
        assert!(tall_surf >= 17.0, "updated roof surf={tall_surf}");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn van_herk_extract_ground_z5_matches_naive_reference() {
        let empty = extract_ground_z5(&BTreeMap::new());
        assert!(empty.at(0, 0).is_nan());
        assert!(empty.sample(0.0, 0.0).is_none());

        let n = DEPTH_TILE_PX as usize;
        let mut z5_tiles = BTreeMap::new();
        for ty in 1..=2u32 {
            for tx in 1..=2u32 {
                let mut tile = vec![f32::NAN; n * n];
                let ox = tx as usize * n;
                let oy = ty as usize * n;
                for y in 0..n {
                    for x in 0..n {
                        let gx = ox + x;
                        let gy = oy + y;
                        // Leave an interior hole and a border gap as NaN.
                        if (360..372).contains(&gx) && (350..362).contains(&gy) {
                            continue;
                        }
                        if tx == 1 && ty == 1 && x < 24 && y < 24 {
                            continue;
                        }
                        let mut z = 2.5
                            + 0.8 * ((gx as f32) * 0.03).sin()
                            + 0.6 * ((gy as f32) * 0.04).cos();
                        // Narrow building blocks (< 2*GROUND_OPEN_RADIUS+1 = 17 texels).
                        if (310..324).contains(&gx) && (300..314).contains(&gy) {
                            z += 22.0;
                        }
                        // Wide plateau (> 2*GROUND_OPEN_RADIUS+1).
                        if (450..520).contains(&gx) && (450..520).contains(&gy) {
                            z += 12.0;
                        }
                        tile[y * n + x] = z;
                    }
                }
                z5_tiles.insert(TileId::new(5, tx, ty), tile);
            }
        }

        let got = extract_ground_z5(&z5_tiles);
        assert!(got.bw > 512 && got.bh > 512);

        // Build identical dense input over the active bbox and run naive O(R) reference filters.
        let mut src = vec![f32::NAN; got.bw * got.bh];
        for (&tid, data) in &z5_tiles {
            let tox = tid.x as usize * n;
            let toy = tid.y as usize * n;
            for y in 0..n {
                for x in 0..n {
                    let gx = tox + x;
                    let gy = toy + y;
                    if gx >= got.ox && gx < got.ox + got.bw && gy >= got.oy && gy < got.oy + got.bh
                    {
                        src[(gy - got.oy) * got.bw + (gx - got.ox)] = data[y * n + x];
                    }
                }
            }
        }

        let naive_morph = |buf: &[f32], radius: usize, is_min: bool| -> Vec<f32> {
            let mut htmp = vec![f32::NAN; got.bw * got.bh];
            for y in 0..got.bh {
                for x in 0..got.bw {
                    let lo = x.saturating_sub(radius);
                    let hi = (x + radius).min(got.bw - 1);
                    let mut acc: Option<f32> = None;
                    for k in lo..=hi {
                        let v = buf[y * got.bw + k];
                        if v.is_finite() {
                            acc = Some(match acc {
                                None => v,
                                Some(cur) => {
                                    if is_min {
                                        cur.min(v)
                                    } else {
                                        cur.max(v)
                                    }
                                }
                            });
                        }
                    }
                    if let Some(v) = acc {
                        htmp[y * got.bw + x] = v;
                    }
                }
            }
            let mut out = vec![f32::NAN; got.bw * got.bh];
            for y in 0..got.bh {
                let lo = y.saturating_sub(radius);
                let hi = (y + radius).min(got.bh - 1);
                for x in 0..got.bw {
                    let mut acc: Option<f32> = None;
                    for ky in lo..=hi {
                        let v = htmp[ky * got.bw + x];
                        if v.is_finite() {
                            acc = Some(match acc {
                                None => v,
                                Some(cur) => {
                                    if is_min {
                                        cur.min(v)
                                    } else {
                                        cur.max(v)
                                    }
                                }
                            });
                        }
                    }
                    if let Some(v) = acc {
                        out[y * got.bw + x] = v;
                    }
                }
            }
            out
        };

        let r_open = GROUND_OPEN_RADIUS as usize;
        let r_smooth = GROUND_SMOOTH_RADIUS as usize;
        let eroded = naive_morph(&src, r_open, true);
        let opened = naive_morph(&eroded, r_open, false);

        let mut stmp = vec![f32::NAN; got.bw * got.bh];
        for y in 0..got.bh {
            for x in 0..got.bw {
                let lo = x.saturating_sub(r_smooth);
                let hi = (x + r_smooth).min(got.bw - 1);
                let (mut sum, mut cnt) = (0.0f64, 0u32);
                for k in lo..=hi {
                    let v = opened[y * got.bw + k];
                    if v.is_finite() {
                        sum += f64::from(v);
                        cnt += 1;
                    }
                }
                if cnt > 0 {
                    stmp[y * got.bw + x] = (sum / f64::from(cnt)) as f32;
                }
            }
        }
        let mut expected = vec![f32::NAN; got.bw * got.bh];
        for y in 0..got.bh {
            let lo = y.saturating_sub(r_smooth);
            let hi = (y + r_smooth).min(got.bh - 1);
            for x in 0..got.bw {
                let (mut sum, mut cnt) = (0.0f64, 0u32);
                for ky in lo..=hi {
                    let v = stmp[ky * got.bw + x];
                    if v.is_finite() {
                        sum += f64::from(v);
                        cnt += 1;
                    }
                }
                if cnt > 0 {
                    expected[y * got.bw + x] = (sum / f64::from(cnt)) as f32;
                }
            }
        }

        let mut max_diff = 0.0f32;
        for gy in got.oy..got.oy + got.bh {
            for gx in got.ox..got.ox + got.bw {
                let g = got.at(gx, gy);
                let e = expected[(gy - got.oy) * got.bw + (gx - got.ox)];
                assert_eq!(
                    g.is_finite(),
                    e.is_finite(),
                    "finite mismatch at ({gx},{gy})"
                );
                if g.is_finite() {
                    max_diff = max_diff.max((g - e).abs());
                }
            }
        }
        assert!(max_diff < 1e-4, "van Herk vs naive max diff={max_diff}");
        // Narrow building stripped; wide plateau retained; outside bbox returns NaN.
        assert!(got.at(315, 305) < 5.0);
        assert!(got.at(485, 485) > 10.0);
        assert!(got.at(0, 0).is_nan());
    }

    #[test]
    fn scanline_building_rasterization_matches_point_wise_reference() {
        let json = serde_json::json!({
            "f": [
                {
                    "id": "w-concave-hole",
                    "b": "yes",
                    "h": 24,
                    "g": [
                        [[57440.3, 15520.3], [57620.7, 15535.1], [57625.3, 15640.7], [57545.1, 15645.3], [57540.9, 15595.7], [57445.1, 15600.3]],
                        [[57560.3, 15555.3], [57605.7, 15560.1], [57602.3, 15608.7], [57558.1, 15605.3]]
                    ]
                },
                {
                    "id": "w-edge-clip",
                    "b": "house",
                    "h": 14,
                    "g": [
                        [[57310.3, 15410.3], [57388.7, 15425.1], [57365.3, 15495.7]]
                    ]
                }
            ]
        })
        .to_string();
        let buildings = parse_places_buildings(json.as_bytes()).unwrap();
        assert_eq!(buildings.len(), 2);

        let tid = TileId::new(8, 112, 30);
        let tile_span = f64::from(TILE_PX);
        let px_step = tile_span / f64::from(DEPTH_TILE_PX);
        let n = DEPTH_TILE_PX as usize;
        let g_base = 2.5f32;
        let cos_t = f64::from(cos_tilt());

        let mut got = vec![g_base; n * n];
        let mut expected = vec![g_base; n * n];
        got[0] = f32::NAN;
        expected[0] = f32::NAN;

        let (mut outer_xs, mut hole_xs, mut inside_row) = (Vec::new(), Vec::new(), Vec::new());
        for b in &buildings {
            rasterize_building_tile(
                &mut got,
                tid,
                tile_span,
                px_step,
                b,
                g_base,
                cos_t,
                &mut outer_xs,
                &mut hole_xs,
                &mut inside_row,
            );
        }

        let tile_x0 = f64::from(tid.x) * tile_span;
        let tile_y0 = f64::from(tid.y) * tile_span;
        for dy in 0..n {
            let pyr_y = tile_y0 + (dy as f64 + 0.5) * px_step;
            for dx in 0..n {
                let idx = dy * n + dx;
                if !expected[idx].is_finite() {
                    continue;
                }
                let pyr_x = tile_x0 + (dx as f64 + 0.5) * px_step;
                for b in &buildings {
                    if let Some(surf) = building_surface_m(b, g_base, pyr_x, pyr_y) {
                        expected[idx] = expected[idx].max(surf);
                    }
                }
            }
        }

        let mut max_diff = 0.0f32;
        for (i, (&g, &e)) in got.iter().zip(&expected).enumerate() {
            assert_eq!(g.is_finite(), e.is_finite(), "finite mismatch at px {i}");
            if g.is_finite() {
                max_diff = max_diff.max((g - e).abs());
            }
        }
        assert!(
            max_diff < 1e-4,
            "scanline vs point-wise max diff={max_diff}"
        );
    }

    #[test]
    fn streaming_json_scanner_and_incremental_depth_build() {
        // Test reversed key order, nested unknown objects/arrays, escaped/surrogate strings, filtering.
        let valid = br#"{
            "meta": {"unused": [1, true, false, null, "esc\"\\\uD83D\uDE00"]},
            "f": [
                {
                    "tags": {"name": "Capela \"Sul\" \u0041"},
                    "g": [[[57720, 15650], [57865, 15650], [57865, 15711], [57720, 15711]]],
                    "h": 24,
                    "b": "church",
                    "id": "w1"
                },
                {
                    "id": "w-skip-no-b",
                    "h": 15,
                    "g": [[[57720, 15650], [57865, 15650], [57865, 15711]]]
                },
                {
                    "id": "w-skip-zero-h",
                    "b": "yes",
                    "h": 0,
                    "g": [[[57720, 15650], [57865, 15650], [57865, 15711]]]
                }
            ]
        }"#;
        let parsed = parse_places_buildings(valid).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].id, "w1");
        assert!((parsed[0].h_px - 24.0).abs() < 1e-9);
        assert!(parse_places_buildings(br#"{"f":[]"#).is_err());
        assert!(parse_places_buildings(br#"{"f":[]} trailing"#).is_err());

        // Incremental depth build: changing cell (0, 0) or its building must leave distant cell (10, 0) untouched.
        let root = tmp_dir("incremental");
        let tiles = root.join("tiles");
        let depth_dir = tiles.join("depth");
        let places = root.join("places");
        std::fs::create_dir_all(depth_dir.join("centro")).unwrap();
        std::fs::create_dir_all(places.join("c")).unwrap();

        let flat = Rgb::filled(FRAME_PX as u32, encode_pixel(Some(2.0), Some(2.0)));
        let flat_webp = encode_webp_lossless(&flat).unwrap();
        std::fs::write(depth_dir.join("centro/x0_y0.webp"), &flat_webp).unwrap();
        std::fs::write(depth_dir.join("centro/x10_y0.webp"), &flat_webp).unwrap();
        std::fs::write(
            depth_dir.join("index.json"),
            serde_json::json!({
                "version": "depth-v3",
                "base_origin_canvas_px": [0, 0],
                "base_core_px": 256,
                "cells": {
                    "x0_y0": { "i": 0, "j": 0, "area": "centro", "file": "depth/centro/x0_y0.webp" },
                    "x10_y0": { "i": 10, "j": 0, "area": "centro", "file": "depth/centro/x10_y0.webp" }
                },
                "base_tiles": {}
            })
            .to_string(),
        )
        .unwrap();

        let write_places = |h0: u32, h1: u32| {
            std::fs::write(
                places.join("c/a.json"),
                serde_json::json!({
                    "f": [{
                        "id": "w_near",
                        "b": "church",
                        "h": h0,
                        "g": [[[57720, 15650], [57865, 15650], [57865, 15711], [57720, 15711]]]
                    }]
                })
                .to_string(),
            )
            .unwrap();
            std::fs::write(
                places.join("c/b.json"),
                serde_json::json!({
                    "f": [{
                        "id": "w_far",
                        "b": "yes",
                        "h": h1,
                        "g": [[[66650, 15650], [66780, 15650], [66780, 15711], [66650, 15711]]]
                    }]
                })
                .to_string(),
            )
            .unwrap();
        };
        write_places(24, 18);

        let out = root.join("depth-out");
        let sum1 = build(&tiles, &out, Some(&places)).unwrap();
        assert!(sum1.total_tiles >= 5);
        assert_eq!(sum1.total_written, sum1.total_tiles);

        let sum2 = build(&tiles, &out, Some(&places)).unwrap();
        assert_eq!(
            sum2.total_written, 0,
            "no-op depth build must write 0 tiles"
        );

        let x10_z8_tid = {
            let (mut xs, mut ys) = tiles_touching(8, cell_core_px(Cell::new(10, 0)));
            let tx = xs.nth(1).unwrap();
            let ty = ys.nth(1).unwrap();
            TileId::new(8, tx, ty)
        };
        let x10_z8_path = out.join(x10_z8_tid.path("webp"));
        assert!(x10_z8_path.exists());
        std::fs::write(&x10_z8_path, b"KEEP-DEPTH").unwrap();

        // Update only building near (0, 0); distant z=8 tile under (10, 0) must remain untouched.
        write_places(36, 18);
        let sum3 = build(&tiles, &out, Some(&places)).unwrap();
        assert!(sum3.total_written > 0 && sum3.total_written < sum1.total_tiles);
        assert_eq!(std::fs::read(&x10_z8_path).unwrap(), b"KEEP-DEPTH");

        // Update only depth frame for (0, 0); distant z=8 tile under (10, 0) stays untouched.
        let taller_flat = Rgb::filled(FRAME_PX as u32, encode_pixel(Some(3.5), Some(3.5)));
        std::fs::write(
            depth_dir.join("centro/x0_y0.webp"),
            encode_webp_lossless(&taller_flat).unwrap(),
        )
        .unwrap();
        let sum4 = build(&tiles, &out, Some(&places)).unwrap();
        assert!(sum4.total_written > 0 && sum4.total_written < sum1.total_tiles);
        assert_eq!(std::fs::read(&x10_z8_path).unwrap(), b"KEEP-DEPTH");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn adversarial_depth_guards_handle_sparse_grid_huge_h_nonfinite_and_bad_size() {
        // 1. Sparse CellGrid fallback when coordinate span exceeds 1_000_000 slots.
        let sparse_cells = vec![
            CellDepthInput {
                cell: Cell::new(-1_000_000, -1_000_000),
                file: PathBuf::new(),
                hash: 1,
            },
            CellDepthInput {
                cell: Cell::new(1_000_000, 1_000_000),
                file: PathBuf::new(),
                hash: 2,
            },
        ];
        let grid = CellGrid::new(&sparse_cells);
        assert!(matches!(grid.storage, CellGridStorage::Sparse(_)));
        let mut hits = Vec::new();
        grid.overlapping(cell_core_px(Cell::new(1_000_000, 1_000_000)), &mut hits);
        assert_eq!(hits, vec![1]);

        // 2. Non-finite coordinates rejected; huge h_px clamped to MAX_BLDG_H_PX.
        let non_finite =
            br#"{"f":[{"id":"w1","b":"yes","h":20,"g":[[[1e500,0],[10,0],[10,10]]]}]}"#;
        assert!(parse_places_buildings(non_finite).is_err());
        let huge_h = br#"{"f":[{"id":"w2","b":"yes","h":999999999,"g":[[[57720,15650],[57865,15650],[57865,15711]]]}]}"#;
        let parsed = parse_places_buildings(huge_h).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].h_px, MAX_BLDG_H_PX);

        // 3. Mismatched WebP depth frame dimensions return Err instead of panicking.
        let root = tmp_dir("bad-size");
        let tiles = root.join("tiles");
        let depth_dir = tiles.join("depth");
        std::fs::create_dir_all(depth_dir.join("centro")).unwrap();
        let small = Rgb::filled(64, encode_pixel(Some(2.0), Some(2.0)));
        std::fs::write(
            depth_dir.join("centro/x0_y0.webp"),
            encode_webp_lossless(&small).unwrap(),
        )
        .unwrap();
        std::fs::write(
            depth_dir.join("index.json"),
            serde_json::json!({
                "cells": { "x0_y0": { "i": 0, "j": 0, "file": "depth/centro/x0_y0.webp" } },
                "base": {}
            })
            .to_string(),
        )
        .unwrap();
        let err = build(&tiles, &root.join("out"), None).err().unwrap();
        assert!(err.contains("expected 1024"), "unexpected error: {err}");
        let _ = std::fs::remove_dir_all(&root);
    }
}
