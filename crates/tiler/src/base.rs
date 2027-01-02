//! Low-zoom base layer under the whole coverage rectangle (#137, #260).
//!
//! Upgraded base layers write one 1792 px core per *base cell* (`8 × 8` detail cells, `1 m/px`,
//! [`BASE_LEVEL`] = `6`, [`BASE_SCALE`] = `4.0`) to `stitched/base/` and legacy `z 5` base layers
//! (`896 px`, `2 m/px`) continue to load cleanly via `stitched/index.json` (`metres_per_px`,
//! `core_px`).
//!
//! [`WithBase`] wraps the detail [`Source`]:
//!
//! * every z 8 tile with detail starts from the base, upsampled bilinearly, and the detail
//!   cores are pasted over it; where a drawn cell meets an undrawn one that the base covers,
//!   the detail fades into the base over [`FEATHER_PX`] canvas px (inside the drawn cell);
//! * levels z 5 and up exist over the whole rectangle ([`Source::base_tiles`]); z 6 and z 7
//!   only where detail exists, with the base under any quadrant that has no child;
//! * tile hashes include the base cores a tile samples and the drawn cells near it.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use itaverso_shared::grid::{CELL_PX, Cell, PxRect, cell_core_px};
use itaverso_shared::pyramid::{ORIGIN_PX, TILE_PX, TileId, WORLD_LEVEL, tiles_touching};

use rayon::prelude::*;

use crate::hash::Fnv;
use crate::img::Rgb;
use crate::source::{CellCache, Coverage, Source, safe_join};

/// Canvas px per base px (`1 m/px` = `z 6` since #260).
pub const BASE_SCALE: f64 = 4.0;
/// The level whose pixels are base pixels; levels at and above it are written everywhere.
pub const BASE_LEVEL: u8 = 6;
/// Upgraded z6 base core width (`2 * CELL_PX`).
pub const BASE_CORE_PX: u32 = (CELL_PX as u32) * 2;
/// Legacy `2 m/px` base scale kept in `BaseLayer::load` until all `z 6` cores are stitched.
const LEGACY_BASE_SCALE: f64 = 8.0;
const LEGACY_BASE_LEVEL: u8 = 5;
/// Width of the detail → base fade, canvas px (48 m; 48 px at z 6, 24 px at z 5).
pub const FEATHER_PX: f64 = 192.0;
const VERSION: &str = "base-v2";
const BASE_CACHE_CAP: usize = 32;
const MAX_DENSE_BASE_GRID: u64 = 16_384;

/// The stitched base cores.
pub struct BaseLayer {
    /// Canvas px of the top-left corner of base cell (0, 0).
    origin: (f64, f64),
    /// Canvas px per base texel (`4.0` for `z 6`, `8.0` for legacy `z 5`).
    scale: f64,
    /// Level whose pixels match base texels (`6` or legacy `5`).
    base_level: u8,
    /// Base cell side, base px (`1792` for `z 6`, `896` for legacy `z 5`).
    core: u32,
    /// (I, J) → (core file, content hash)
    cores: BTreeMap<(u32, u32), (PathBuf, u64)>,
    /// Canvas px rectangle of the coverage (the base cells' union may reach past it).
    rect: PxRect,
    cache: CellCache<(u32, u32), Vec<u8>>,
}

impl BaseLayer {
    /// Reads the `base` entry of `<tiles_dir>/stitched/index.json`; `Ok(None)` if there is none.
    pub fn load(tiles_dir: &Path) -> Result<Option<Self>, String> {
        let dir = tiles_dir.join("stitched");
        let idx_path = dir.join("index.json");
        let Ok(text) = std::fs::read_to_string(&idx_path) else {
            return Ok(None);
        };
        let idx: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", idx_path.display()))?;
        let b = &idx["base"];
        if b.is_null() {
            return Ok(None);
        }
        let num = |v: &serde_json::Value, what: &str| {
            v.as_f64()
                .ok_or_else(|| format!("index.json base: no {what}"))
        };
        let mpp = num(&b["metres_per_px"], "metres_per_px")?;
        let core_px = num(&b["core_px"], "core_px")?;
        let (scale, base_level, core) = if (mpp - 1.0).abs() < 1e-6
            && (core_px - f64::from(BASE_CORE_PX)).abs() < 1e-6
        {
            (BASE_SCALE, BASE_LEVEL, BASE_CORE_PX)
        } else if (mpp - 2.0).abs() < 1e-6 && (core_px - CELL_PX).abs() < 1e-6 {
            (LEGACY_BASE_SCALE, LEGACY_BASE_LEVEL, CELL_PX as u32)
        } else {
            return Err(format!(
                "index.json base: expected (1 m/px, {BASE_CORE_PX} px) or (2 m/px, {CELL_PX} px) cores, got ({mpp} m/px, {core_px} px)"
            ));
        };
        let origin = (
            num(&b["origin_canvas_px"][0], "origin")?,
            num(&b["origin_canvas_px"][1], "origin")?,
        );
        let ri = &b["rect_cells"];
        let cells_rect = |k: &str, n: usize| num(&ri[k][n], "rect_cells");
        let half = CELL_PX / 2.0;
        let rect = PxRect {
            x0: cells_rect("i", 0)? * CELL_PX - half,
            y0: cells_rect("j", 0)? * CELL_PX - half,
            x1: cells_rect("i", 1)? * CELL_PX + half,
            y1: cells_rect("j", 1)? * CELL_PX + half,
        };
        let mut raw_entries = Vec::new();
        for (id, c) in b["cells"].as_object().ok_or("index.json base: no cells")? {
            let (Some(i), Some(j), Some(file)) =
                (c["I"].as_u64(), c["J"].as_u64(), c["file"].as_str())
            else {
                return Err(format!("base cell {id}: no I/J/file"));
            };
            let (Ok(i), Ok(j)) = (u32::try_from(i), u32::try_from(j)) else {
                return Err(format!("base cell {id}: I/J out of u32 range"));
            };
            // Only frames that passed their checks (status "done") go into the map. A flagged
            // base frame can invent coastline inland (#137: sea beaches drawn over forest), and
            // a hole in the base just shows paper, which is better than a wrong place.
            if c["status"].as_str() != Some("done") {
                continue;
            }
            raw_entries.push(((i, j), safe_join(&dir, file)?));
        }
        let hashed: Vec<Result<((u32, u32), (PathBuf, u64)), String>> = raw_entries
            .into_par_iter()
            .map(|(ij, path)| {
                let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                let mut h = Fnv::new();
                h.bytes(&bytes);
                Ok((ij, (path, h.finish())))
            })
            .collect();
        let mut cores = BTreeMap::new();
        for entry in hashed {
            let (ij, val) = entry?;
            cores.insert(ij, val);
        }
        Ok(Some(Self::with_spec(
            origin, rect, cores, scale, base_level, core,
        )))
    }

    #[cfg(test)]
    pub fn new(
        origin: (f64, f64),
        rect: PxRect,
        cores: BTreeMap<(u32, u32), (PathBuf, u64)>,
    ) -> Self {
        Self::with_spec(origin, rect, cores, BASE_SCALE, BASE_LEVEL, BASE_CORE_PX)
    }

    pub fn with_spec(
        origin: (f64, f64),
        rect: PxRect,
        cores: BTreeMap<(u32, u32), (PathBuf, u64)>,
        scale: f64,
        base_level: u8,
        core: u32,
    ) -> Self {
        Self {
            origin,
            scale,
            base_level,
            core,
            cores,
            rect,
            cache: CellCache::new(BASE_CACHE_CAP),
        }
    }

    pub fn len(&self) -> usize {
        self.cores.len()
    }

    /// The rectangle and the base cells in the map, in cells from the pyramid origin (see
    /// [`Coverage`]); each base cell clipped to the rectangle.
    pub fn coverage(&self) -> Coverage {
        let (ox, oy) = (ORIGIN_PX.0 as f64, ORIGIN_PX.1 as f64);
        let cells = |r: PxRect| {
            [
                ((r.x0 - ox) / CELL_PX).round() as i64,
                ((r.y0 - oy) / CELL_PX).round() as i64,
                ((r.x1 - ox) / CELL_PX).round() as i64,
                ((r.y1 - oy) / CELL_PX).round() as i64,
            ]
        };
        let rect = cells(self.rect);
        let base = self
            .cores
            .keys()
            .map(|&k| {
                let c = cells(self.cell_rect(k));
                [
                    c[0].max(rect[0]),
                    c[1].max(rect[1]),
                    c[2].min(rect[2]),
                    c[3].min(rect[3]),
                ]
            })
            .filter(|c| c[0] < c[2] && c[1] < c[3])
            .collect();
        Coverage { rect, base }
    }

    /// Canvas px span of one base cell.
    fn span(&self) -> f64 {
        f64::from(self.core) * self.scale
    }

    /// Canvas rectangle of base cell (I, J).
    fn cell_rect(&self, (i, j): (u32, u32)) -> PxRect {
        let s = self.span();
        let (x0, y0) = (
            self.origin.0 + f64::from(i) * s,
            self.origin.1 + f64::from(j) * s,
        );
        PxRect {
            x0,
            y0,
            x1: x0 + s,
            y1: y0 + s,
        }
    }

    /// Does the base have a picture at canvas px (x, y)?
    pub fn covers(&self, x: f64, y: f64) -> bool {
        if x < self.rect.x0 || y < self.rect.y0 || x >= self.rect.x1 || y >= self.rect.y1 {
            return false;
        }
        let s = self.span();
        let (u, v) = ((x - self.origin.0) / s, (y - self.origin.1) / s);
        u >= 0.0 && v >= 0.0 && self.cores.contains_key(&(u as u32, v as u32))
    }

    /// Base cells whose cores overlap a canvas rectangle.
    fn cells_touching(&self, r: PxRect) -> Vec<(u32, u32)> {
        let s = self.span();
        if r.x1 <= self.origin.0 || r.y1 <= self.origin.1 || r.x1 <= r.x0 || r.y1 <= r.y0 {
            return Vec::new();
        }
        let i0 = ((r.x0 - self.origin.0) / s).floor().max(0.0) as u32;
        let i1 = ((r.x1 - self.origin.0) / s).ceil().max(0.0) as u32;
        let j0 = ((r.y0 - self.origin.1) / s).floor().max(0.0) as u32;
        let j1 = ((r.y1 - self.origin.1) / s).ceil().max(0.0) as u32;
        let wi0 = i0.saturating_sub(1);
        let wj0 = j0.saturating_sub(1);
        let area = u64::from(i1 - wi0 + 1) * u64::from(j1 - wj0 + 1);
        if area <= 64 {
            let mut out = Vec::new();
            for i in wi0..=i1 {
                for j in wj0..=j1 {
                    let k = (i, j);
                    if self.cores.contains_key(&k) {
                        let c = self.cell_rect(k);
                        if c.x0 < r.x1 && c.x1 > r.x0 && c.y0 < r.y1 && c.y1 > r.y0 {
                            out.push(k);
                        }
                    }
                }
            }
            out
        } else {
            self.cores
                .keys()
                .copied()
                .filter(|&k| {
                    let c = self.cell_rect(k);
                    c.x0 < r.x1 && c.x1 > r.x0 && c.y0 < r.y1 && c.y1 > r.y0
                })
                .collect()
        }
    }

    /// Hash of the base content a tile samples (its cores, the bilinear margin included).
    pub fn hash(&self, t: TileId) -> u64 {
        let mut h = Fnv::new();
        h.str(VERSION);
        h.u64(u64::from(self.base_level));
        let r = grow(t.canvas_rect(), self.scale);
        for k in self.cells_touching(r) {
            h.u64(u64::from(k.0) << 32 | u64::from(k.1));
            h.u64(self.cores[&k].1);
        }
        h.finish()
    }

    /// Base-level tiles inside the rectangle that have base content.
    pub fn tiles(&self) -> Vec<TileId> {
        let mut out = BTreeSet::new();
        for &k in self.cores.keys() {
            let c = self.cell_rect(k);
            let r = PxRect {
                x0: c.x0.max(self.rect.x0),
                y0: c.y0.max(self.rect.y0),
                x1: c.x1.min(self.rect.x1),
                y1: c.y1.min(self.rect.y1),
            };
            if r.x1 <= r.x0 || r.y1 <= r.y0 {
                continue;
            }
            let (cx, cy) = tiles_touching(self.base_level, r);
            for y in cy {
                for x in cx.clone() {
                    out.insert(TileId::new(self.base_level, x, y));
                }
            }
        }
        out.into_iter().collect()
    }

    fn decoded(&self, k: (u32, u32)) -> Result<Arc<Vec<u8>>, String> {
        self.cache.get_or_load(k, || {
            let path = &self.cores[&k].0;
            let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
            let img =
                crate::img::decode_webp(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
            if img.size != self.core {
                return Err(format!("{}: not {} px", path.display(), self.core));
            }
            Ok(img.data)
        })
    }

    /// Tile `t` (`z >= base_level`) from the base, bilinear, `bg` outside the rectangle or where
    /// there is no base. `None` for `z < base_level` (those levels are built from their children)
    /// or when the tile has no base at all.
    pub fn render(&self, t: TileId, bg: [u8; 3]) -> Result<Option<Rgb>, String> {
        if t.z < self.base_level {
            return Ok(None);
        }
        let tr = t.canvas_rect();
        if tr.x1 <= self.rect.x0
            || tr.x0 >= self.rect.x1
            || tr.y1 <= self.rect.y0
            || tr.y0 >= self.rect.y1
        {
            return Ok(None);
        }
        let keys = self.cells_touching(grow(tr, self.scale));
        if keys.is_empty() {
            return Ok(None);
        }
        let (mut min_i, mut max_i, mut min_j, mut max_j) = (u32::MAX, 0u32, u32::MAX, 0u32);
        for &(i, j) in &keys {
            min_i = min_i.min(i);
            max_i = max_i.max(i);
            min_j = min_j.min(j);
            max_j = max_j.max(j);
        }
        let ni_u64 = u64::from(max_i - min_i) + 1;
        let nj_u64 = u64::from(max_j - min_j) + 1;
        let use_dense = ni_u64
            .checked_mul(nj_u64)
            .is_some_and(|area| area <= MAX_DENSE_BASE_GRID);
        let ni = if use_dense { ni_u64 as usize } else { 0 };
        let mut dense_grid: Vec<Option<Arc<Vec<u8>>>> = if use_dense {
            vec![None; (ni_u64 * nj_u64) as usize]
        } else {
            Vec::new()
        };
        let mut sparse_grid: HashMap<(u32, u32), Arc<Vec<u8>>> = if use_dense {
            HashMap::new()
        } else {
            HashMap::with_capacity(keys.len())
        };
        for k in keys {
            let dec = self.decoded(k)?;
            if use_dense {
                let slot = (k.1 - min_j) as usize * ni + (k.0 - min_i) as usize;
                dense_grid[slot] = Some(dec);
            } else {
                sparse_grid.insert(k, dec);
            }
        }
        let core_at = |ci: u32, cj: u32| -> Option<&[u8]> {
            if ci < min_i || ci > max_i || cj < min_j || cj > max_j {
                return None;
            }
            if use_dense {
                dense_grid[(cj - min_j) as usize * ni + (ci - min_i) as usize]
                    .as_deref()
                    .map(Vec::as_slice)
            } else {
                sparse_grid.get(&(ci, cj)).map(|v| v.as_slice())
            }
        };

        let n = TILE_PX as usize;
        let step = (tr.x1 - tr.x0) / n as f64; // canvas px per tile px
        let core = i64::from(self.core);
        let core_u = self.core as usize;
        let s = self.span();
        // base px (global over all base cells) of a canvas px; texel centres at +0.5
        let texel = |gx: i64, gy: i64| -> Option<[f32; 3]> {
            if gx < 0 || gy < 0 {
                return None;
            }
            let d = core_at((gx / core) as u32, (gy / core) as u32)?;
            let o = (((gy % core) * core + gx % core) * 3) as usize;
            Some([f32::from(d[o]), f32::from(d[o + 1]), f32::from(d[o + 2])])
        };

        // Precompute horizontal column spans grouped by base cell `ci` within `self.rect` & `origin.0`.
        let mut x_spans: Vec<(u32, usize, usize)> = Vec::with_capacity(4);
        let mut x = 0usize;
        while x < n {
            let cx = tr.x0 + (x as f64 + 0.5) * step;
            if cx < self.rect.x0 || cx >= self.rect.x1 || cx < self.origin.0 {
                x += 1;
                continue;
            }
            let ci = ((cx - self.origin.0) / s) as u32;
            let start = x;
            x += 1;
            while x < n {
                let cx2 = tr.x0 + (x as f64 + 0.5) * step;
                if cx2 < self.rect.x0
                    || cx2 >= self.rect.x1
                    || cx2 < self.origin.0
                    || ((cx2 - self.origin.0) / s) as u32 != ci
                {
                    break;
                }
                x += 1;
            }
            x_spans.push((ci, start, x));
        }
        if x_spans.is_empty() {
            return Ok(None);
        }

        let mut out = Rgb::filled(TILE_PX, bg);
        let mut any = false;
        for y in 0..n {
            let cy = tr.y0 + (y as f64 + 0.5) * step;
            if cy < self.rect.y0 || cy >= self.rect.y1 || cy < self.origin.1 {
                continue;
            }
            let cj = ((cy - self.origin.1) / s) as u32;
            if cj < min_j || cj > max_j {
                continue;
            }
            let v = (cy - self.origin.1) / self.scale - 0.5;
            let v0 = v.floor() as i64;
            let fy = (v - v0 as f64) as f32;
            let v_interior = v0 >= 0 && (v0 / core) as u32 == cj && ((v0 + 1) / core) as u32 == cj;

            for &(ci, x0, x1) in &x_spans {
                let Some(d_here) = core_at(ci, cj) else {
                    continue;
                };
                if v_interior {
                    let ry0 = (v0 % core) as usize;
                    let row0 = &d_here[ry0 * core_u * 3..(ry0 + 1) * core_u * 3];
                    let row1 = &d_here[(ry0 + 1) * core_u * 3..(ry0 + 2) * core_u * 3];
                    for x in x0..x1 {
                        let cx = tr.x0 + (x as f64 + 0.5) * step;
                        let u = (cx - self.origin.0) / self.scale - 0.5;
                        let u0 = u.floor() as i64;
                        let fx = (u - u0 as f64) as f32;
                        let o = (y * n + x) * 3;
                        if u0 >= 0 && (u0 / core) as u32 == ci && ((u0 + 1) / core) as u32 == ci {
                            let lx = (u0 % core) as usize * 3;
                            for c in 0..3 {
                                let c00 = f32::from(row0[lx + c]);
                                let c10 = f32::from(row0[lx + 3 + c]);
                                let c01 = f32::from(row1[lx + c]);
                                let c11 = f32::from(row1[lx + 3 + c]);
                                let top = c00 + (c10 - c00) * fx;
                                let bot = c01 + (c11 - c01) * fx;
                                out.data[o + c] =
                                    (top + (bot - top) * fy).round().clamp(0.0, 255.0) as u8;
                            }
                            any = true;
                        } else {
                            let here = texel(u0.max(0), v0.max(0))
                                .or_else(|| texel(u.round() as i64, v.round() as i64));
                            let Some(c00) = here else { continue };
                            let c10 = texel(u0 + 1, v0).unwrap_or(c00);
                            let c01 = texel(u0, v0 + 1).unwrap_or(c00);
                            let c11 = texel(u0 + 1, v0 + 1).unwrap_or(c10);
                            for c in 0..3 {
                                let top = c00[c] + (c10[c] - c00[c]) * fx;
                                let bot = c01[c] + (c11[c] - c01[c]) * fx;
                                out.data[o + c] =
                                    (top + (bot - top) * fy).round().clamp(0.0, 255.0) as u8;
                            }
                            any = true;
                        }
                    }
                } else {
                    for x in x0..x1 {
                        let cx = tr.x0 + (x as f64 + 0.5) * step;
                        let u = (cx - self.origin.0) / self.scale - 0.5;
                        let u0 = u.floor() as i64;
                        let fx = (u - u0 as f64) as f32;
                        // clamp to the nearest existing texel at the edges of the base
                        let here = texel(u0.max(0), v0.max(0))
                            .or_else(|| texel(u.round() as i64, v.round() as i64));
                        let Some(c00) = here else { continue };
                        let c10 = texel(u0 + 1, v0).unwrap_or(c00);
                        let c01 = texel(u0, v0 + 1).unwrap_or(c00);
                        let c11 = texel(u0 + 1, v0 + 1).unwrap_or(c10);
                        let o = (y * n + x) * 3;
                        for c in 0..3 {
                            let top = c00[c] + (c10[c] - c00[c]) * fx;
                            let bot = c01[c] + (c11[c] - c01[c]) * fx;
                            out.data[o + c] =
                                (top + (bot - top) * fy).round().clamp(0.0, 255.0) as u8;
                        }
                        any = true;
                    }
                }
            }
        }
        Ok(any.then_some(out))
    }
}

fn grow(r: PxRect, by: f64) -> PxRect {
    PxRect {
        x0: r.x0 - by,
        y0: r.y0 - by,
        x1: r.x1 + by,
        y1: r.y1 + by,
    }
}

/// Distance (canvas px) from (x, y) to a rectangle; 0 inside.
#[cfg(test)]
fn dist_to_rect(x: f64, y: f64, r: PxRect) -> f64 {
    let dx = (r.x0 - x).max(0.0).max(x - r.x1);
    let dy = (r.y0 - y).max(0.0).max(y - r.y1);
    dx.hypot(dy)
}

/// Detail over base.
pub struct WithBase {
    pub detail: Box<dyn Source>,
    pub base: BaseLayer,
    drawn: BTreeSet<Cell>,
    fade_masks: HashMap<Cell, u16>,
}

fn compute_fade_mask(drawn: &BTreeSet<Cell>, base: &BaseLayer, c: Cell) -> u16 {
    let mut m = 0u16;
    let mut k = 0;
    for dj in -1..=1 {
        for di in -1..=1 {
            let nb = Cell::new(c.i + di, c.j + dj);
            if !(di == 0 && dj == 0) && !drawn.contains(&nb) {
                let r = cell_core_px(nb);
                if base.covers((r.x0 + r.x1) / 2.0, (r.y0 + r.y1) / 2.0) {
                    m |= 1 << k;
                }
            }
            k += 1;
        }
    }
    m
}

/// Active undrawn base-covered neighbour rectangles for cell `c`, given its `fade_mask`.
fn fade_rects(c: Cell, mask: u16) -> ([PxRect; 8], usize) {
    let mut rects = [PxRect {
        x0: 0.0,
        y0: 0.0,
        x1: 0.0,
        y1: 0.0,
    }; 8];
    let mut count = 0usize;
    let mut k = 0u16;
    for dj in -1..=1 {
        for di in -1..=1 {
            if (mask & (1 << k)) != 0 {
                rects[count] = cell_core_px(Cell::new(c.i + di, c.j + dj));
                count += 1;
            }
            k += 1;
        }
    }
    (rects, count)
}

fn axis_cell_spans(start_px: f64, step: f64, n: usize) -> Vec<(i32, usize, usize)> {
    let cell_at = |idx: usize| -> i32 {
        let p = start_px + (idx as f64 + 0.5) * step;
        ((p + CELL_PX / 2.0) / CELL_PX).floor() as i32
    };
    let mut spans = Vec::with_capacity(2);
    if n == 0 {
        return spans;
    }
    let first = cell_at(0);
    let last = cell_at(n - 1);
    if first == last {
        spans.push((first, 0, n));
        return spans;
    }
    if last == first + 1 {
        // Binary search the single cell transition across `0..n`.
        let mut lo = 0usize;
        let mut hi = n;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if cell_at(mid) == first {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        spans.push((first, 0, lo));
        spans.push((last, lo, n));
        return spans;
    }
    let mut cur = first;
    let mut s = 0usize;
    for idx in 1..n {
        let c = cell_at(idx);
        if c != cur {
            spans.push((cur, s, idx));
            cur = c;
            s = idx;
        }
    }
    spans.push((cur, s, n));
    spans
}

impl WithBase {
    pub fn new(detail: Box<dyn Source>, base: BaseLayer) -> Self {
        let drawn: BTreeSet<Cell> = detail.cells().into_iter().collect();
        let mut fade_masks = HashMap::with_capacity(drawn.len());
        for &c in &drawn {
            fade_masks.insert(c, compute_fade_mask(&drawn, &base, c));
        }
        Self {
            detail,
            base,
            drawn,
            fade_masks,
        }
    }

    /// Weight of the detail at canvas px (x, y) of drawn cell `c`: 1 inside, falling to 0 at
    /// the edge of an undrawn neighbour the base covers (smoothstep over [`FEATHER_PX`]).
    #[cfg(test)]
    fn detail_weight(&self, c: Cell, x: f64, y: f64) -> f32 {
        let mask = self.fade_mask(c);
        let (rects, count) = fade_rects(c, mask);
        let mut d = f64::INFINITY;
        for r in &rects[..count] {
            d = d.min(dist_to_rect(x, y, *r));
        }
        let t = (d / FEATHER_PX).clamp(0.0, 1.0) as f32;
        t * t * (3.0 - 2.0 * t)
    }

    /// Bit k set when the k-th undrawn neighbour of `c` (row-major over the 3 x 3 block) is one
    /// the base covers: exactly what [`Self::detail_weight`] reads, so it goes into the tile hash.
    fn fade_mask(&self, c: Cell) -> u16 {
        self.fade_masks
            .get(&c)
            .copied()
            .unwrap_or_else(|| compute_fade_mask(&self.drawn, &self.base, c))
    }

    /// Drawn cells within the feather of a tile (they decide its blend weights).
    fn cells_near(&self, t: TileId) -> Vec<Cell> {
        let r = grow(t.canvas_rect(), CELL_PX + FEATHER_PX);
        let (i0, i1) = (
            ((r.x0 + CELL_PX / 2.0) / CELL_PX).floor() as i32,
            ((r.x1 + CELL_PX / 2.0) / CELL_PX).ceil() as i32,
        );
        let (j0, j1) = (
            ((r.y0 + CELL_PX / 2.0) / CELL_PX).floor() as i32,
            ((r.y1 + CELL_PX / 2.0) / CELL_PX).ceil() as i32,
        );
        self.drawn
            .range(Cell::new(i0, i32::MIN)..=Cell::new(i1, i32::MAX))
            .filter(|c| (j0..=j1).contains(&c.j))
            .copied()
            .collect()
    }
}

impl Source for WithBase {
    fn name(&self) -> String {
        format!(
            "{} over a base layer of {} cores ({VERSION}, feather {FEATHER_PX} px)",
            self.detail.name(),
            self.base.len()
        )
    }

    fn tiles(&self) -> Vec<TileId> {
        self.detail.tiles()
    }

    fn tile_hash(&self, t: TileId) -> u64 {
        let mut h = Fnv::new();
        h.str(VERSION);
        h.u64(self.detail.tile_hash(t));
        h.u64(self.base.hash(t));
        for c in self.cells_near(t) {
            h.i64(c.i.into());
            h.i64(c.j.into());
            // the feather also depends on which undrawn neighbours the base covers, and such a
            // neighbour can sit in the next base cell, outside `base.hash(t)`
            h.u64(self.fade_mask(c).into());
        }
        h.finish()
    }

    fn render(&self, t: TileId, bg: [u8; 3]) -> Result<Rgb, String> {
        let n = TILE_PX as usize;
        let tr = t.canvas_rect();
        let step = (tr.x1 - tr.x0) / n as f64;
        let x_spans = axis_cell_spans(tr.x0, step, n);
        let y_spans = axis_cell_spans(tr.y0, step, n);

        let mut all_interior = true;
        let mut any_drawn = false;
        // Hoist touching-cell lookup & fade_mask outside the pixel loop.
        let mut cell_info: Vec<Option<u16>> = Vec::with_capacity(x_spans.len() * y_spans.len());
        for &(cj, _, _) in &y_spans {
            for &(ci, _, _) in &x_spans {
                match self.fade_masks.get(&Cell::new(ci, cj)) {
                    Some(&mask) => {
                        any_drawn = true;
                        if mask != 0 {
                            all_interior = false;
                        }
                        cell_info.push(Some(mask));
                    }
                    None => {
                        all_interior = false;
                        cell_info.push(None);
                    }
                }
            }
        }

        if all_interior {
            return self.detail.render(t, bg);
        }
        if !any_drawn {
            return match self.base.render(t, bg)? {
                Some(out) => Ok(out),
                None => self.detail.render(t, bg),
            };
        }

        let detail = self.detail.render(t, bg)?;
        let Some(mut out) = self.base.render(t, bg)? else {
            return Ok(detail);
        };
        let x_len = x_spans.len();
        for (yj, &(cj, y0, y1)) in y_spans.iter().enumerate() {
            for (xi, &(ci, x0, x1)) in x_spans.iter().enumerate() {
                let Some(mask) = cell_info[yj * x_len + xi] else {
                    continue;
                };
                if mask == 0 {
                    let row_len = (x1 - x0) * 3;
                    for y in y0..y1 {
                        let o = (y * n + x0) * 3;
                        out.data[o..o + row_len].copy_from_slice(&detail.data[o..o + row_len]);
                    }
                    continue;
                }
                let (rects, count) = fade_rects(Cell::new(ci, cj), mask);
                for y in y0..y1 {
                    let cy = tr.y0 + (y as f64 + 0.5) * step;
                    for x in x0..x1 {
                        let cx = tr.x0 + (x as f64 + 0.5) * step;
                        let mut d = f64::INFINITY;
                        for r in &rects[..count] {
                            let dx = (r.x0 - cx).max(0.0).max(cx - r.x1);
                            let dy = (r.y0 - cy).max(0.0).max(cy - r.y1);
                            if dx < FEATHER_PX && dy < FEATHER_PX {
                                d = d.min(dx.hypot(dy));
                            }
                        }
                        let o = (y * n + x) * 3;
                        if d >= FEATHER_PX {
                            out.data[o..o + 3].copy_from_slice(&detail.data[o..o + 3]);
                        } else {
                            let tt = (d / FEATHER_PX) as f32;
                            let w = tt * tt * (3.0 - 2.0 * tt);
                            for k in 0..3 {
                                let (b, dpx) =
                                    (f32::from(out.data[o + k]), f32::from(detail.data[o + k]));
                                out.data[o + k] = (b + (dpx - b) * w).round() as u8;
                            }
                        }
                    }
                }
            }
        }
        Ok(out)
    }

    fn cells(&self) -> Vec<Cell> {
        self.drawn.iter().copied().collect()
    }

    fn cell_hashes(&self) -> Vec<(Cell, u64)> {
        self.detail.cell_hashes()
    }

    fn tile_cells(&self, t: TileId) -> Vec<Cell> {
        self.detail.tile_cells(t)
    }

    fn tile_base_cells(&self, t: TileId) -> Vec<String> {
        self.base
            .cells_touching(t.canvas_rect())
            .into_iter()
            .map(|(i, j)| format!("b{i}_{j}"))
            .collect()
    }

    fn base_tiles(&self) -> Vec<TileId> {
        self.base.tiles()
    }

    fn base_hash(&self, t: TileId) -> u64 {
        if t.z < self.base.base_level || t.z >= WORLD_LEVEL {
            return 0;
        }
        self.base.hash(t)
    }

    fn render_base(&self, t: TileId, bg: [u8; 3]) -> Result<Option<Rgb>, String> {
        if t.z >= WORLD_LEVEL {
            return Ok(None);
        }
        self.base.render(t, bg)
    }

    fn coverage(&self) -> Option<Coverage> {
        Some(self.base.coverage())
    }

    fn hires_tiles(&self) -> Vec<TileId> {
        self.detail.hires_tiles()
    }

    fn hires_tile_hash(&self, t: TileId) -> u64 {
        self.detail.hires_tile_hash(t)
    }

    fn render_hires(&self, t: TileId, bg: [u8; 3]) -> Result<Rgb, String> {
        self.detail.render_hires(t, bg)
    }

    fn hires_tile_cells(&self, t: TileId) -> Vec<Cell> {
        self.detail.hires_tile_cells(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::{Options, build};
    use crate::source::{Frame, StitchedCores};

    /// A synthetic z6 (1 m/px, 1792 px) base: 2 x 1 base cells of flat colour (left 60, right 180)
    /// whose origin is the pyramid origin.
    fn synthetic(dir: &Path) -> BaseLayer {
        std::fs::create_dir_all(dir).unwrap();
        let mut cores = BTreeMap::new();
        for (i, v) in [(0u32, 60u8), (1, 180)] {
            let path = dir.join(format!("b{i}_0.webp"));
            std::fs::write(
                &path,
                crate::img::encode_webp(&Rgb::filled(BASE_CORE_PX, [v, v, v]), 95.0).unwrap(),
            )
            .unwrap();
            cores.insert((i, 0), (path, u64::from(v)));
        }
        let (ox, oy) = (-57_792.0, -15_680.0);
        let rect = PxRect {
            x0: ox,
            y0: oy,
            x1: ox + 2.0 * 7168.0,
            y1: oy + 7168.0,
        };
        BaseLayer::new((ox, oy), rect, cores)
    }

    #[test]
    fn base_alone_is_upsampled_and_bounded() {
        let dir = std::env::temp_dir().join(format!("itaverso-base-a-{}", std::process::id()));
        let b = synthetic(&dir);
        // z 6 tile (0, 0) is base px 0..512 of base cell (0, 0): flat 60
        let t = b.render(TileId::new(6, 0, 0), [1, 2, 3]).unwrap().unwrap();
        assert!(t.data[(100 * 512 + 100) * 3].abs_diff(60) <= 3);
        // z 6 tiles cover both base cells: 1792 * 2 / 512 = 7 columns, 1792 / 512 -> 4 rows (28 tiles)
        assert_eq!(b.tiles().len(), 28);
        // the boundary between base cells is blended over one base px only (bilinear)
        let t8 = TileId::new(8, 13, 0); // canvas x 6656..7168: right edge at canvas x 7168
        let img = b.render(t8, [0, 0, 0]).unwrap().unwrap();
        let px = |x: usize| img.data[(10 * 512 + x) * 3];
        assert!(px(0).abs_diff(60) <= 3, "left of the boundary: {}", px(0));
        assert!(
            (58..=182).contains(&px(511)),
            "at the boundary: {}",
            px(511)
        );
        // outside the rectangle: background
        assert!(
            b.render(TileId::new(6, 20, 0), [1, 2, 3])
                .unwrap()
                .is_none()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_z5_base_still_loads_and_renders() {
        let dir = std::env::temp_dir().join(format!("itaverso-base-legacy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("stitched/base")).unwrap();
        std::fs::write(
            dir.join("stitched/base/b0_0.webp"),
            crate::img::encode_webp(&Rgb::filled(896, [90, 90, 90]), 95.0).unwrap(),
        )
        .unwrap();
        let idx = serde_json::json!({
            "cells": {},
            "base": {
                "metres_per_px": 2.0,
                "core_px": 896,
                "origin_canvas_px": [-57792.0, -15680.0],
                "rect_cells": {"i": [-64, -57], "j": [-17, -10]},
                "cells": {"b0_0": {"I": 0, "J": 0, "file": "base/b0_0.webp", "status": "done"}}
            }
        });
        std::fs::write(dir.join("stitched/index.json"), idx.to_string()).unwrap();
        let loaded = BaseLayer::load(&dir).unwrap().unwrap();
        assert_eq!(loaded.base_level, 5);
        assert_eq!(loaded.scale, 8.0);
        assert_eq!(loaded.tiles().len(), 4);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn coverage_is_in_cells_from_the_pyramid_origin() {
        let dir = std::env::temp_dir().join(format!("itaverso-base-cov-{}", std::process::id()));
        let b = synthetic(&dir);
        // the synthetic rectangle is 16 x 8 cells from the origin; base cells 0 and 1
        assert_eq!(
            b.coverage(),
            Coverage {
                rect: [0, 0, 16, 8],
                base: vec![[0, 0, 8, 8], [8, 0, 16, 8]],
            }
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tile_hash_inputs_include_base_cover_of_neighbours_in_the_next_base_cell() {
        // detail cell (-57, -15) is the last column of base cell (0, 0); its right neighbour
        // (-56, -15) lies in base cell (1, 0). Whether that base cell exists changes the feather,
        // so it must change what the tile hash reads (Bugbot on #144).
        let dir = std::env::temp_dir().join(format!("itaverso-base-c-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("x-57_y-15.webp");
        std::fs::write(
            &path,
            crate::img::encode_webp(&Rgb::filled(896, [240, 240, 240]), 95.0).unwrap(),
        )
        .unwrap();
        let frame = || Frame {
            cell: Cell::new(-57, -15),
            path: path.clone(),
            hash: 7,
        };
        let both = synthetic(&dir.join("both"));
        let mut only_left = synthetic(&dir.join("left"));
        only_left.cores.remove(&(1, 0));
        let a = WithBase::new(
            Box::new(StitchedCores::from_frames("t".into(), vec![frame()])),
            both,
        );
        let b = WithBase::new(
            Box::new(StitchedCores::from_frames("t".into(), vec![frame()])),
            only_left,
        );
        let c = Cell::new(-57, -15);
        assert_ne!(a.fade_mask(c), b.fade_mask(c));
        // the right-hand neighbour is bit 5 (row-major over the 3 x 3 block)
        assert_eq!(a.fade_mask(c) & (1 << 5), 1 << 5);
        assert_eq!(b.fade_mask(c) & (1 << 5), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn detail_is_pasted_over_base_with_a_soft_edge_and_levels_reach_z5() {
        let dir = std::env::temp_dir().join(format!("itaverso-base-b-{}", std::process::id()));
        let base = synthetic(&dir.join("base"));
        // one detail cell at (-62, -15), flat 240, inside base cell (0, 0)
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("x-62_y-15.webp");
        std::fs::write(
            &path,
            crate::img::encode_webp(&Rgb::filled(896, [240, 240, 240]), 95.0).unwrap(),
        )
        .unwrap();
        let detail = StitchedCores::from_frames(
            "test".into(),
            vec![Frame {
                cell: Cell::new(-62, -15),
                path,
                hash: 7,
            }],
        );
        let src = WithBase::new(Box::new(detail), base);
        // inside the cell, far from its edges: detail; at its edge: base; in between: a ramp
        let core = cell_core_px(Cell::new(-62, -15));
        let t = src
            .tiles()
            .into_iter()
            .find(|t| {
                let r = t.canvas_rect();
                r.x0 <= core.x0 + 448.0
                    && r.x1 > core.x0 + 448.0
                    && r.y0 <= core.y0 + 448.0
                    && r.y1 > core.y0 + 448.0
            })
            .unwrap();
        let img = src.render(t, [0, 0, 0]).unwrap();
        let r = t.canvas_rect();
        let at = |cx: f64, cy: f64| {
            let (x, y) = ((cx - r.x0) as usize, (cy - r.y0) as usize);
            img.data[(y * 512 + x) * 3]
        };
        let (mx, my) = (core.x0 + 448.0, core.y0 + 448.0);
        assert!(at(mx, my).abs_diff(240) <= 4, "centre: detail");
        // the cell edge and the ramp lie in this tile's row only if it reaches them; sample
        // the weight function directly for the ramp
        let c = Cell::new(-62, -15);
        assert_eq!(src.detail_weight(c, mx, my), 1.0);
        assert!(src.detail_weight(c, core.x0 + 0.5, my) < 0.01, "edge: base");
        let mid = src.detail_weight(c, core.x0 + FEATHER_PX / 2.0, my);
        assert!(mid > 0.3 && mid < 0.7, "ramp {mid}");

        // build: z 8..7 only around the detail; z 6 and up over the whole base
        let out = dir.join("pyr");
        let rep = build(
            &src,
            &Options {
                out: out.clone(),
                quality: 90.0,
                ..Options::default()
            },
        )
        .unwrap();
        assert_eq!(rep[6].tiles, 28, "z 6 everywhere in the rectangle");
        // the manifest tells the viewer the rectangle and the base cover, as comment lines
        // that the tile readers skip
        let man = std::fs::read_to_string(out.join("manifest.txt")).unwrap();
        assert!(man.contains("\n# rect 0 0 16 8\n# base 0 0 8 8\n# base 8 0 16 8\n"));
        let n: usize = rep.iter().map(|r| r.tiles).sum();
        assert_eq!(
            crate::build::read_manifest(&out.join("manifest.txt")).len(),
            n
        );
        assert!(rep[8].tiles <= 9 && rep[7].tiles <= 4);
        // a z 6 tile with no detail below it is the plain base (right base cell: 180)
        let z6 = crate::img::decode_webp(&std::fs::read(out.join("6/6/0.webp")).unwrap()).unwrap();
        assert!(z6.data[(100 * 512 + 100) * 3].abs_diff(180) <= 4);
        // z 7 parent of the detail: base where no child exists
        let p7 = TileId::new(8, t.x, t.y).parent().unwrap();
        let z7 =
            crate::img::decode_webp(&std::fs::read(out.join(p7.path("webp"))).unwrap()).unwrap();
        let dark = z7.data.chunks(3).filter(|p| p[0].abs_diff(60) <= 6).count();
        assert!(dark > 0, "base under the detail's parent");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn atlas_hashes_match_the_build_with_a_base_layer() {
        let dir = std::env::temp_dir().join(format!("itaverso-base-atlas-{}", std::process::id()));
        let base = synthetic(&dir.join("base"));
        let detail = StitchedCores::from_frames(
            "test".into(),
            vec![Frame {
                cell: Cell::new(-62, -15),
                path: PathBuf::new(),
                hash: 7,
            }],
        );
        let src = WithBase::new(Box::new(detail), base);
        let opt = Options {
            out: PathBuf::new(),
            quality: 70.0,
            ..Default::default()
        };
        let inp = crate::atlas::Inputs {
            coverage: serde_json::json!({"cells": {}}),
            cells: None,
            runs: Vec::new(),
            ledger: Vec::new(),
            stitched: None,
            audit: None,
            photo_audit: None,
        };
        let a = crate::atlas::build(&inp, &src, &opt).unwrap();
        let hashes = crate::build::hash_pyramid(&src, &opt);
        let tiles = a.layer("tiles");
        // base-only z 6 tiles are in the atlas too, with their base cells and no detail cells
        assert_eq!(tiles.rows.len(), hashes.len());
        assert!(hashes.keys().filter(|t| t.z == BASE_LEVEL).count() == 28);
        use crate::gpkg::Val;
        let mut base_only = 0;
        for r in &tiles.rows {
            let (Val::Int(z), Val::Int(x), Val::Int(y), Val::Text(h)) =
                (&r.vals[0], &r.vals[1], &r.vals[2], &r.vals[3])
            else {
                panic!("{:?}", r.vals);
            };
            let t = TileId::new(*z as u8, *x as u32, *y as u32);
            assert_eq!(h, &format!("{:016x}", hashes[&t]));
            assert!(
                matches!(r.vals[7], Val::Text(_)),
                "every tile samples a base core"
            );
            base_only += usize::from(r.vals[6] == Val::Null);
        }
        assert!(base_only >= 7, "z 5 tiles away from the detail cell");
        // the detail cell is in the cells layer through the stitched index only when listed
        assert_eq!(a.layer("cells").rows.len(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn with_base_fast_path_and_base_layer_slice_indexing_match_naive_reference() {
        use crate::source::{Frame, StitchedCores};

        let dir = std::env::temp_dir().join(format!("itaverso-base-fast-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        // Build a 2x1 base with non-flat gradient cores so bilinear slice indexing is tested thoroughly.
        let mut base_cores = BTreeMap::new();
        for i in 0..2u32 {
            let path = dir.join(format!("b{i}_0.webp"));
            let mut img = Rgb::filled(BASE_CORE_PX, [0, 0, 0]);
            for y in 0..BASE_CORE_PX as usize {
                for x in 0..BASE_CORE_PX as usize {
                    let o = (y * BASE_CORE_PX as usize + x) * 3;
                    img.data[o] = ((x + i as usize * 53) % 256) as u8;
                    img.data[o + 1] = ((y * 3 + i as usize * 17) % 256) as u8;
                    img.data[o + 2] = ((x ^ y) % 256) as u8;
                }
            }
            std::fs::write(&path, crate::img::encode_webp(&img, 100.0).unwrap()).unwrap();
            base_cores.insert((i, 0), (path, u64::from(i + 1)));
        }
        let (ox, oy) = (-57_792.0, -15_680.0);
        let rect = PxRect {
            x0: ox,
            y0: oy,
            x1: ox + 2.0 * 7168.0,
            y1: oy + 7168.0,
        };
        let base = BaseLayer::new((ox, oy), rect, base_cores);

        // Verify BaseLayer::render matches naive pixel-by-pixel covers() + texel() on interior,
        // edge-clamped (0, 0), and cross-cell boundary tiles.
        let naive_base_render = |b: &BaseLayer, t: TileId, bg: [u8; 3]| -> Option<Rgb> {
            let tr = t.canvas_rect();
            let keys = b.cells_touching(grow(tr, b.scale));
            if keys.is_empty() {
                return None;
            }
            let mut cores = HashMap::new();
            for k in keys {
                cores.insert(k, b.decoded(k).unwrap());
            }
            let n = TILE_PX as usize;
            let step = (tr.x1 - tr.x0) / n as f64;
            let core = i64::from(b.core);
            let texel = |gx: i64, gy: i64| -> Option<[f32; 3]> {
                if gx < 0 || gy < 0 {
                    return None;
                }
                let k = ((gx / core) as u32, (gy / core) as u32);
                let d = cores.get(&k)?;
                let o = (((gy % core) * core + gx % core) * 3) as usize;
                Some([f32::from(d[o]), f32::from(d[o + 1]), f32::from(d[o + 2])])
            };
            let mut out = Rgb::filled(TILE_PX, bg);
            let mut any = false;
            for y in 0..n {
                let cy = tr.y0 + (y as f64 + 0.5) * step;
                for x in 0..n {
                    let cx = tr.x0 + (x as f64 + 0.5) * step;
                    if !b.covers(cx, cy) {
                        continue;
                    }
                    let u = (cx - b.origin.0) / b.scale - 0.5;
                    let v = (cy - b.origin.1) / b.scale - 0.5;
                    let (u0, v0) = (u.floor() as i64, v.floor() as i64);
                    let (fx, fy) = ((u - u0 as f64) as f32, (v - v0 as f64) as f32);
                    let here = texel(u0.max(0), v0.max(0))
                        .or_else(|| texel(u.round() as i64, v.round() as i64));
                    let Some(c00) = here else { continue };
                    let c10 = texel(u0 + 1, v0).unwrap_or(c00);
                    let c01 = texel(u0, v0 + 1).unwrap_or(c00);
                    let c11 = texel(u0 + 1, v0 + 1).unwrap_or(c10);
                    let o = (y * n + x) * 3;
                    for c in 0..3 {
                        let top = c00[c] + (c10[c] - c00[c]) * fx;
                        let bot = c01[c] + (c11[c] - c01[c]) * fx;
                        out.data[o + c] = (top + (bot - top) * fy).round().clamp(0.0, 255.0) as u8;
                    }
                    any = true;
                }
            }
            any.then_some(out)
        };

        for tid in [
            TileId::new(8, 0, 0),
            TileId::new(8, 13, 0),
            TileId::new(8, 14, 1),
            TileId::new(6, 0, 0),
        ] {
            let got = base.render(tid, [1, 2, 3]).unwrap();
            let want = naive_base_render(&base, tid, [1, 2, 3]);
            assert_eq!(got, want, "BaseLayer bit-exact parity at {tid:?}");
        }

        // Create a 3x3 block of detail cells so centre cell (-62, -14) has fade_mask == 0.
        let mut frames = Vec::new();
        for j in -15..=-13 {
            for i in -63..=-61 {
                let path = dir.join(format!("c_{i}_{j}.webp"));
                let v = ((i + 70) * 7 + (j + 20) * 11) as u8;
                std::fs::write(
                    &path,
                    crate::img::encode_webp(&Rgb::filled(896, [v, v.wrapping_add(30), 200]), 95.0)
                        .unwrap(),
                )
                .unwrap();
                frames.push(Frame {
                    cell: Cell::new(i, j),
                    path,
                    hash: (i * 100 + j) as u64,
                });
            }
        }
        let detail = StitchedCores::from_frames("test".into(), frames);
        let src = WithBase::new(Box::new(detail), base);
        let centre = Cell::new(-62, -14);
        assert_eq!(src.fade_mask(centre), 0);

        // Find a z8 tile completely inside centre cell (-62, -14): it must take the interior
        // fast path and match detail.render bit-for-bit without needing base.render.
        let cr = cell_core_px(centre);
        let interior_tile = src
            .tiles()
            .into_iter()
            .find(|t| {
                let tr = t.canvas_rect();
                tr.x0 >= cr.x0 && tr.x1 <= cr.x1 && tr.y0 >= cr.y0 && tr.y1 <= cr.y1
            })
            .expect("interior z8 tile");
        assert_eq!(
            src.render(interior_tile, [9, 9, 9]).unwrap(),
            src.detail.render(interior_tile, [9, 9, 9]).unwrap()
        );

        // Also check a boundary tile (mixed drawn/undrawn + non-zero fade_mask) matches naive blend.
        let boundary_tile = src
            .tiles()
            .into_iter()
            .find(|t| {
                let tr = t.canvas_rect();
                tr.x0 < cr.x0 - CELL_PX && tr.x1 > cr.x0 - CELL_PX
            })
            .expect("boundary z8 tile");
        let got_b = src.render(boundary_tile, [9, 9, 9]).unwrap();
        let detail_b = src.detail.render(boundary_tile, [9, 9, 9]).unwrap();
        let mut want_b = src.base.render(boundary_tile, [9, 9, 9]).unwrap().unwrap();
        let tr = boundary_tile.canvas_rect();
        let n = TILE_PX as usize;
        let step = (tr.x1 - tr.x0) / n as f64;
        for y in 0..n {
            let cy = tr.y0 + (y as f64 + 0.5) * step;
            for x in 0..n {
                let cx = tr.x0 + (x as f64 + 0.5) * step;
                let c = Cell::new(
                    ((cx + CELL_PX / 2.0) / CELL_PX).floor() as i32,
                    ((cy + CELL_PX / 2.0) / CELL_PX).floor() as i32,
                );
                if !src.drawn.contains(&c) {
                    continue;
                }
                let w = src.detail_weight(c, cx, cy);
                let o = (y * n + x) * 3;
                for k in 0..3 {
                    let (b, d) = (
                        f32::from(want_b.data[o + k]),
                        f32::from(detail_b.data[o + k]),
                    );
                    want_b.data[o + c_idx(k)] = (b + (d - b) * w).round() as u8;
                }
            }
        }
        assert_eq!(got_b, want_b, "boundary tile bit-exact parity");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn c_idx(k: usize) -> usize {
        k
    }
}
