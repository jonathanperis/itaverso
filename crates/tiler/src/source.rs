//! Input adapter: where the deepest-level pixels come from.
//!
//! Two sources, both read from the `tiles/` folder of the `tiles` branch:
//!
//! * [`StitchedCores`] (preferred, used when `stitched/index.json` exists): the canonical
//!   output of the seam stitcher (#35, `docs/stitched-tiles.md`), one seam-resolved 896 px
//!   core per cell. Cores tile the canvas exactly, so they are just copied into place.
//! * [`CellFrames`] (fallback): the stored 1024 px frames (`<area>/x<i>_y<j>.webp`, listed in
//!   `coverage.json`) stitched with the v0 rule of `pipeline/seams.mjs`: each frame keeps its
//!   896 px core and neighbours are cross-faded over 14 px on each side of the core edge.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use itaverso_shared::grid::{
    CELL_PX, Cell, FEATHER_PX, FRAME_PX, OVERLAP_PX, PxRect, cell_core_px, cell_frame_px,
};
use itaverso_shared::pyramid::{MAX_LEVEL, TILE_PX, TileId, WORLD_LEVEL, tiles_touching};

use crate::hash::Fnv;
use crate::img::Rgb;
use crate::tone::{LegacyToneMap, debullseye_rgb};

/// High-resolution (`0.125 m/px`, `z 9`) core side length in px (`2 * CELL_PX`).
pub const HIRES_CORE_PX: u32 = (CELL_PX as u32) * 2;
const HIRES_VERSION: &str = "hires-v1";

/// Something that can paint deepest-level (z 8) pyramid tiles.
pub trait Source: Sync {
    /// What this source is, for the log.
    fn name(&self) -> String;
    /// z 8 tiles that have any content, sorted.
    fn tiles(&self) -> Vec<TileId>;
    /// A hash of everything that goes into tile `t`: if it is unchanged, the tile is too.
    fn tile_hash(&self, t: TileId) -> u64;
    /// Paint tile `t` (512 x 512 RGB). Pixels with no content get `bg`.
    fn render(&self, t: TileId, bg: [u8; 3]) -> Result<Rgb, String>;
    /// Detail cells with content (for the base layer's feather, `base.rs`).
    fn cells(&self) -> Vec<Cell> {
        Vec::new()
    }
    /// Tiles above z 8 that exist even with no child (the base layer's z 5 tiles, #137).
    fn base_tiles(&self) -> Vec<TileId> {
        Vec::new()
    }
    /// Hash of the base content of a tile above z 8 (0: none).
    fn base_hash(&self, _t: TileId) -> u64 {
        0
    }
    /// The picture under a tile above z 8 before its children are pasted (`None`: `bg`).
    fn render_base(&self, _t: TileId, _bg: [u8; 3]) -> Result<Option<Rgb>, String> {
        Ok(None)
    }
    /// Every detail cell this source paints, with the hash of its input core (atlas, #148).
    fn cell_hashes(&self) -> Vec<(Cell, u64)> {
        Vec::new()
    }
    /// Detail cells that paint some of z 8 tile `t` (atlas, #148).
    fn tile_cells(&self, _t: TileId) -> Vec<Cell> {
        Vec::new()
    }
    /// Base cells (`b<I>_<J>`, `base.rs`) whose cores overlap tile `t`, any level (atlas).
    fn tile_base_cells(&self, _t: TileId) -> Vec<String> {
        Vec::new()
    }
    /// The map rectangle and the base frames that are in the map (#137), for the viewer:
    /// written as comment lines at the top of `manifest.txt` (`build.rs`). `None`: no base.
    fn coverage(&self) -> Option<Coverage> {
        None
    }
    /// Selective `z 9` tiles (`0.125 m/px`, #260) painted independently without overwriting `z 8`.
    fn hires_tiles(&self) -> Vec<TileId> {
        Vec::new()
    }
    /// Content hash for selective `z 9` tile `t`.
    fn hires_tile_hash(&self, _t: TileId) -> u64 {
        0
    }
    /// Paints selective `z 9` tile `t` (`512 x 512` RGB).
    fn render_hires(&self, _t: TileId, _bg: [u8; 3]) -> Result<Rgb, String> {
        Err("hires tiles requested without HiResCores source".into())
    }
    /// Detail cells painted into selective `z 9` tile `t`.
    fn hires_tile_cells(&self, _t: TileId) -> Vec<Cell> {
        Vec::new()
    }
}

/// Map rectangle and base-frame rectangles, in grid cells from the pyramid origin (cell
/// (0, 0) is the cell whose top-left corner is pyramid px (0, 0); half-open `[x0, x1)`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coverage {
    pub rect: [i64; 4],
    pub base: Vec<[i64; 4]>,
}

/// Bump when the stitching rule changes, so every tile is rebuilt.
const STITCH_VERSION: &str = "v0-feather-14";

/// One stylized frame on disk.
#[derive(Debug, Clone)]
pub struct Frame {
    pub cell: Cell,
    pub path: PathBuf,
    pub hash: u64,
}

/// The v0 stitch of per-cell frames.
pub struct CellFrames {
    frames: Vec<Frame>,
    /// z 8 tile → indices into `frames` that paint some of it.
    by_tile: BTreeMap<TileId, Vec<usize>>,
}

/// Statuses whose frame is drawn and goes on the map. `flagged` cells are drawn but wait for
/// a manual QA look (usually a seam score); they are on the stitched previews too.
const DRAWN: [&str; 2] = ["done", "flagged"];

impl CellFrames {
    /// Reads `<tiles_dir>/coverage.json` and hashes every drawn frame it lists.
    pub fn load(tiles_dir: &Path) -> Result<Self, String> {
        let cov_path = tiles_dir.join("coverage.json");
        let text = std::fs::read_to_string(&cov_path)
            .map_err(|e| format!("{}: {e}", cov_path.display()))?;
        let cov: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", cov_path.display()))?;
        let cells = cov["cells"]
            .as_object()
            .ok_or("coverage.json has no `cells` object")?;
        let mut frames = Vec::new();
        for (id, c) in cells {
            let status = c["status"].as_str().unwrap_or("");
            let Some(file) = c["file"].as_str() else {
                continue;
            };
            if !DRAWN.contains(&status) {
                continue;
            }
            let (Some(i), Some(j)) = (c["i"].as_i64(), c["j"].as_i64()) else {
                return Err(format!("cell {id}: no i/j"));
            };
            let path = tiles_dir.join(file);
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let mut h = Fnv::new();
            h.bytes(&bytes);
            frames.push(Frame {
                cell: Cell::new(i as i32, j as i32),
                path,
                hash: h.finish(),
            });
        }
        Ok(Self::from_frames(frames))
    }

    pub fn from_frames(mut frames: Vec<Frame>) -> Self {
        frames.sort_by_key(|f| f.cell);
        let mut by_tile: BTreeMap<TileId, Vec<usize>> = BTreeMap::new();
        for (k, f) in frames.iter().enumerate() {
            let (cx, cy) = tiles_touching(WORLD_LEVEL, painted_rect(f.cell));
            for y in cy {
                for x in cx.clone() {
                    by_tile
                        .entry(TileId::new(WORLD_LEVEL, x, y))
                        .or_default()
                        .push(k);
                }
            }
        }
        Self { frames, by_tile }
    }
}

/// Where a frame has non-zero weight: its core plus the feather on each side.
pub fn painted_rect(c: Cell) -> PxRect {
    let f = cell_frame_px(c);
    let inset = OVERLAP_PX / 2.0 - FEATHER_PX;
    PxRect {
        x0: f.x0 + inset,
        y0: f.y0 + inset,
        x1: f.x1 - inset,
        y1: f.y1 - inset,
    }
}

/// Weight of frame px `u` (0..1024) along one axis: 1 inside the core, a linear ramp over
/// ±14 px around each core edge (so two neighbours sum to 1), 0 further out. Same as
/// `buildMosaic` in `pipeline/seams.mjs`, sampled at pixel centres.
pub fn feather_weight(u: u32) -> f32 {
    let t = f64::from(u) + 0.5;
    let lo = OVERLAP_PX / 2.0 - FEATHER_PX;
    let hi = FRAME_PX - OVERLAP_PX / 2.0 + FEATHER_PX;
    let ramp = 2.0 * FEATHER_PX;
    (((t - lo) / ramp).clamp(0.0, 1.0) * ((hi - t) / ramp).clamp(0.0, 1.0)) as f32
}

impl Source for CellFrames {
    fn cells(&self) -> Vec<Cell> {
        self.frames.iter().map(|f| f.cell).collect()
    }

    fn name(&self) -> String {
        format!("{} frames, v0 feather stitch", self.frames.len())
    }

    fn tiles(&self) -> Vec<TileId> {
        self.by_tile.keys().copied().collect()
    }

    fn tile_hash(&self, t: TileId) -> u64 {
        let mut h = Fnv::new();
        h.str(STITCH_VERSION);
        for &k in self.by_tile.get(&t).map(Vec::as_slice).unwrap_or(&[]) {
            let f = &self.frames[k];
            h.i64(f.cell.i.into());
            h.i64(f.cell.j.into());
            h.u64(f.hash);
        }
        h.finish()
    }

    fn cell_hashes(&self) -> Vec<(Cell, u64)> {
        self.frames.iter().map(|f| (f.cell, f.hash)).collect()
    }

    fn tile_cells(&self, t: TileId) -> Vec<Cell> {
        let ks = self.by_tile.get(&t).map(Vec::as_slice).unwrap_or(&[]);
        ks.iter().map(|&k| self.frames[k].cell).collect()
    }

    fn render(&self, t: TileId, bg: [u8; 3]) -> Result<Rgb, String> {
        let n = TILE_PX as usize;
        let mut acc = vec![0f32; n * n * 3];
        let mut wsum = vec![0f32; n * n];
        let w: Vec<f32> = (0..FRAME_PX as u32).map(feather_weight).collect();
        let tr = t.canvas_rect();
        for &k in self.by_tile.get(&t).map(Vec::as_slice).unwrap_or(&[]) {
            let f = &self.frames[k];
            let px = decode_frame(&f.path)?;
            let fr = cell_frame_px(f.cell);
            // frame px = tile px + (tile origin - frame origin)
            let (dx, dy) = ((tr.x0 - fr.x0) as i64, (tr.y0 - fr.y0) as i64);
            let fw = FRAME_PX as i64;
            for y in 0..n as i64 {
                let v = y + dy;
                if !(0..fw).contains(&v) || w[v as usize] == 0.0 {
                    continue;
                }
                let wv = w[v as usize];
                for x in 0..n as i64 {
                    let u = x + dx;
                    if !(0..fw).contains(&u) {
                        continue;
                    }
                    let wt = w[u as usize] * wv;
                    if wt == 0.0 {
                        continue;
                    }
                    let (o, s) = ((y as usize * n + x as usize), (v * fw + u) as usize * 3);
                    wsum[o] += wt;
                    for c in 0..3 {
                        acc[o * 3 + c] += wt * f32::from(px[s + c]);
                    }
                }
            }
        }
        let mut out = Rgb::filled(TILE_PX, bg);
        for (o, &ws) in wsum.iter().enumerate() {
            for c in 0..3 {
                let a = acc[o * 3 + c];
                // inside: normalise; at the outer edge of the drawn area: fade into the background
                let v = if ws >= 1.0 {
                    a / ws
                } else {
                    a + (1.0 - ws) * f32::from(bg[c])
                };
                out.data[o * 3 + c] = v.round().clamp(0.0, 255.0) as u8;
            }
        }
        Ok(out)
    }
}

/// The seam stitcher's cores (#35): `stitched/index.json` + `stitched/<area>/x<i>_y<j>.webp`.
pub struct StitchedCores {
    version: String,
    frames: Vec<Frame>,
    by_tile: BTreeMap<TileId, Vec<usize>>,
    tones: LegacyToneMap,
}

impl StitchedCores {
    /// `Ok(None)` if `<tiles_dir>/stitched/index.json` does not exist.
    pub fn load(tiles_dir: &Path) -> Result<Option<Self>, String> {
        let dir = tiles_dir.join("stitched");
        let idx_path = dir.join("index.json");
        let Ok(text) = std::fs::read_to_string(&idx_path) else {
            return Ok(None);
        };
        let idx: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", idx_path.display()))?;
        if idx["core_px"].as_f64() != Some(CELL_PX) {
            return Err(format!("{}: core_px is not {CELL_PX}", idx_path.display()));
        }
        let cells = idx["cells"]
            .as_object()
            .ok_or("index.json has no `cells`")?;
        let tones = LegacyToneMap::load(tiles_dir)?;
        let mut frames = Vec::new();
        for (id, c) in cells {
            let (Some(i), Some(j), Some(file)) =
                (c["i"].as_i64(), c["j"].as_i64(), c["file"].as_str())
            else {
                return Err(format!("stitched cell {id}: no i/j/file"));
            };
            let cell = Cell::new(i as i32, j as i32);
            let path = dir.join(file);
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let mut h = Fnv::new();
            h.bytes(&bytes);
            if let Some(spec) = tones.get(cell) {
                h.u64(spec.hash);
            }
            frames.push(Frame {
                cell,
                path,
                hash: h.finish(),
            });
        }
        let version = idx["version"].as_str().unwrap_or("stitch-?").to_string();
        let mut loaded = Self::from_frames(version, frames);
        loaded.tones = tones;
        Ok(Some(loaded))
    }

    pub fn from_frames(version: String, mut frames: Vec<Frame>) -> Self {
        frames.sort_by_key(|f| f.cell);
        let mut by_tile: BTreeMap<TileId, Vec<usize>> = BTreeMap::new();
        for (k, f) in frames.iter().enumerate() {
            let (cx, cy) = tiles_touching(WORLD_LEVEL, cell_core_px(f.cell));
            for y in cy {
                for x in cx.clone() {
                    by_tile
                        .entry(TileId::new(WORLD_LEVEL, x, y))
                        .or_default()
                        .push(k);
                }
            }
        }
        Self {
            version,
            frames,
            by_tile,
            tones: LegacyToneMap::default(),
        }
    }
}

impl Source for StitchedCores {
    fn cells(&self) -> Vec<Cell> {
        self.frames.iter().map(|f| f.cell).collect()
    }

    fn name(&self) -> String {
        format!("{} stitched cores ({})", self.frames.len(), self.version)
    }

    fn tiles(&self) -> Vec<TileId> {
        self.by_tile.keys().copied().collect()
    }

    fn tile_hash(&self, t: TileId) -> u64 {
        let mut h = Fnv::new();
        h.str("cores");
        for &k in self.by_tile.get(&t).map(Vec::as_slice).unwrap_or(&[]) {
            let f = &self.frames[k];
            h.i64(f.cell.i.into());
            h.i64(f.cell.j.into());
            h.u64(f.hash);
        }
        h.finish()
    }

    fn cell_hashes(&self) -> Vec<(Cell, u64)> {
        self.frames.iter().map(|f| (f.cell, f.hash)).collect()
    }

    fn tile_cells(&self, t: TileId) -> Vec<Cell> {
        let ks = self.by_tile.get(&t).map(Vec::as_slice).unwrap_or(&[]);
        ks.iter().map(|&k| self.frames[k].cell).collect()
    }

    fn render(&self, t: TileId, bg: [u8; 3]) -> Result<Rgb, String> {
        let n = TILE_PX as i64;
        let mut out = Rgb::filled(TILE_PX, bg);
        let tr = t.canvas_rect();
        let c = CELL_PX as i64;
        for &k in self.by_tile.get(&t).map(Vec::as_slice).unwrap_or(&[]) {
            let f = &self.frames[k];
            let mut core = decode_square(&f.path, CELL_PX as u32)?;
            if let Some(spec) = self.tones.get(f.cell) {
                let aux = spec.load_aux()?;
                debullseye_rgb(&mut core, CELL_PX as u32, spec, aux.as_ref());
            }
            let cr = cell_core_px(f.cell);
            // core px = tile px + (tile origin - core origin)
            let (dx, dy) = ((tr.x0 - cr.x0) as i64, (tr.y0 - cr.y0) as i64);
            for y in 0..n {
                let v = y + dy;
                if !(0..c).contains(&v) {
                    continue;
                }
                let (x0, x1) = ((-dx).clamp(0, n), (c - dx).clamp(0, n));
                if x0 >= x1 {
                    continue;
                }
                let o = ((y * n + x0) * 3) as usize;
                let s = ((v * c + x0 + dx) * 3) as usize;
                let len = ((x1 - x0) * 3) as usize;
                out.data[o..o + len].copy_from_slice(&core[s..s + len]);
            }
        }
        Ok(out)
    }
}

/// Decodes a 1024 x 1024 frame to RGB.
fn decode_frame(path: &Path) -> Result<Vec<u8>, String> {
    decode_square(path, FRAME_PX as u32)
}

/// Decodes a square WebP of `size` px to RGB.
fn decode_square(path: &Path, size: u32) -> Result<Vec<u8>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let img = crate::img::decode_webp(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    let data = if img.size == size {
        img.data
    } else if img.size > size {
        // Accept an uncropped frame (e.g. `1024` or `2048` with symmetric overlap) by taking
        // the central `size x size` core, matching `docs/grid.md`.
        let margin = ((img.size - size) / 2) as usize;
        let full = img.size as usize;
        let s = size as usize;
        let mut out = Vec::with_capacity(s * s * 3);
        for y in 0..s {
            let row = ((y + margin) * full + margin) * 3;
            out.extend_from_slice(&img.data[row..row + s * 3]);
        }
        out
    } else {
        return Err(format!(
            "{}: {} px wide, expected {size}",
            path.display(),
            img.size
        ));
    };
    Ok(data)
}

/// Selective `0.125 m/px` (`1792 x 1792`) high-resolution cores (`stitched-2k/index.json`, #260).
pub struct HiResCores {
    frames: Vec<Frame>,
    cells: BTreeSet<Cell>,
    by_tile: BTreeMap<TileId, Vec<usize>>,
    tones: LegacyToneMap,
}

impl HiResCores {
    /// `Ok(None)` if `<tiles_dir>/stitched-2k/index.json` does not exist.
    pub fn load(tiles_dir: &Path) -> Result<Option<Self>, String> {
        let dir = tiles_dir.join("stitched-2k");
        let idx_path = dir.join("index.json");
        let Ok(text) = std::fs::read_to_string(&idx_path) else {
            return Ok(None);
        };
        let idx: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", idx_path.display()))?;
        if idx["core_px"].as_f64() != Some(f64::from(HIRES_CORE_PX)) {
            return Err(format!(
                "{}: core_px is not {HIRES_CORE_PX}",
                idx_path.display()
            ));
        }
        let cells = idx["cells"]
            .as_object()
            .ok_or("stitched-2k/index.json has no `cells`")?;
        let tones = LegacyToneMap::load(tiles_dir)?;
        let mut frames = Vec::new();
        for (id, c) in cells {
            let (Some(i), Some(j), Some(file)) =
                (c["i"].as_i64(), c["j"].as_i64(), c["file"].as_str())
            else {
                return Err(format!("hires cell {id}: no i/j/file"));
            };
            let cell = Cell::new(i as i32, j as i32);
            let path = dir.join(file);
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let mut h = Fnv::new();
            h.bytes(&bytes);
            if let Some(spec) = tones.get(cell) {
                h.u64(spec.hash);
            }
            frames.push(Frame {
                cell,
                path,
                hash: h.finish(),
            });
        }
        let mut loaded = Self::from_frames(frames);
        loaded.tones = tones;
        Ok(Some(loaded))
    }

    pub fn from_frames(mut frames: Vec<Frame>) -> Self {
        frames.sort_by_key(|f| f.cell);
        let cells = frames.iter().map(|f| f.cell).collect();
        let mut by_tile: BTreeMap<TileId, Vec<usize>> = BTreeMap::new();
        for (k, f) in frames.iter().enumerate() {
            let (cx, cy) = tiles_touching(MAX_LEVEL, cell_core_px(f.cell));
            for y in cy {
                for x in cx.clone() {
                    by_tile
                        .entry(TileId::new(MAX_LEVEL, x, y))
                        .or_default()
                        .push(k);
                }
            }
        }
        Self {
            frames,
            cells,
            by_tile,
            tones: LegacyToneMap::default(),
        }
    }
}

/// Attaches optional selective `z 9` [`HiResCores`] without altering any `z 0..=8` output (#260).
pub struct WithHiRes {
    pub detail: Box<dyn Source>,
    pub hires: HiResCores,
    detail_tiles: BTreeSet<TileId>,
}

impl WithHiRes {
    pub fn new(detail: Box<dyn Source>, hires: HiResCores) -> Self {
        let detail_tiles = detail.tiles().into_iter().collect();
        Self {
            detail,
            hires,
            detail_tiles,
        }
    }

    fn fully_covered(&self, t: TileId) -> bool {
        let tr = t.canvas_rect();
        let i0 = ((tr.x0 + CELL_PX / 2.0) / CELL_PX).floor() as i32;
        let i1 = ((tr.x1 - 1e-6 + CELL_PX / 2.0) / CELL_PX).floor() as i32;
        let j0 = ((tr.y0 + CELL_PX / 2.0) / CELL_PX).floor() as i32;
        let j1 = ((tr.y1 - 1e-6 + CELL_PX / 2.0) / CELL_PX).floor() as i32;
        (j0..=j1).all(|j| (i0..=i1).all(|i| self.hires.cells.contains(&Cell::new(i, j))))
    }

    fn upsample_parent_quadrant(parent: &Rgb, qx: u32, qy: u32) -> Rgb {
        let n = TILE_PX as usize;
        let h = n / 2;
        let (ox, oy) = (qx as usize * h, qy as usize * h);
        let mut out = Rgb::filled(TILE_PX, [0, 0, 0]);
        let at = |sx: usize, sy: usize, c: usize| -> f32 {
            let (cx, cy) = (sx.min(n - 1), sy.min(n - 1));
            f32::from(parent.data[(cy * n + cx) * 3 + c])
        };
        for y in 0..n {
            let py = oy as f64 + (y as f64 + 0.5) * 0.5 - 0.5;
            let y0 = py.floor().max(0.0) as usize;
            let fy = (py - y0 as f64).max(0.0) as f32;
            for x in 0..n {
                let px = ox as f64 + (x as f64 + 0.5) * 0.5 - 0.5;
                let x0 = px.floor().max(0.0) as usize;
                let fx = (px - x0 as f64).max(0.0) as f32;
                let dst = (y * n + x) * 3;
                for c in 0..3 {
                    let top = at(x0, y0, c) + (at(x0 + 1, y0, c) - at(x0, y0, c)) * fx;
                    let bot = at(x0, y0 + 1, c) + (at(x0 + 1, y0 + 1, c) - at(x0, y0 + 1, c)) * fx;
                    out.data[dst + c] = (top + (bot - top) * fy).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        out
    }
}

impl Source for WithHiRes {
    fn name(&self) -> String {
        format!(
            "{}; {} hi-res 2x cores (z {MAX_LEVEL})",
            self.detail.name(),
            self.hires.frames.len()
        )
    }

    fn tiles(&self) -> Vec<TileId> {
        self.detail.tiles()
    }

    fn tile_hash(&self, t: TileId) -> u64 {
        self.detail.tile_hash(t)
    }

    fn render(&self, t: TileId, bg: [u8; 3]) -> Result<Rgb, String> {
        self.detail.render(t, bg)
    }

    fn cells(&self) -> Vec<Cell> {
        self.detail.cells()
    }

    fn base_tiles(&self) -> Vec<TileId> {
        self.detail.base_tiles()
    }

    fn base_hash(&self, t: TileId) -> u64 {
        self.detail.base_hash(t)
    }

    fn render_base(&self, t: TileId, bg: [u8; 3]) -> Result<Option<Rgb>, String> {
        self.detail.render_base(t, bg)
    }

    fn cell_hashes(&self) -> Vec<(Cell, u64)> {
        self.detail.cell_hashes()
    }

    fn tile_cells(&self, t: TileId) -> Vec<Cell> {
        self.detail.tile_cells(t)
    }

    fn tile_base_cells(&self, t: TileId) -> Vec<String> {
        self.detail.tile_base_cells(t)
    }

    fn coverage(&self) -> Option<Coverage> {
        self.detail.coverage()
    }

    fn hires_tiles(&self) -> Vec<TileId> {
        self.hires.by_tile.keys().copied().collect()
    }

    fn hires_tile_hash(&self, t: TileId) -> u64 {
        let mut h = Fnv::new();
        h.str(HIRES_VERSION);
        for &k in self.hires.by_tile.get(&t).map(Vec::as_slice).unwrap_or(&[]) {
            let f = &self.hires.frames[k];
            h.i64(f.cell.i.into());
            h.i64(f.cell.j.into());
            h.u64(f.hash);
        }
        if !self.fully_covered(t)
            && let Some(parent) = t.parent()
        {
            h.u64(1);
            if self.detail_tiles.contains(&parent) {
                h.u64(self.detail.tile_hash(parent));
            } else {
                h.u64(self.detail.base_hash(parent));
            }
        }
        h.finish()
    }

    fn render_hires(&self, t: TileId, bg: [u8; 3]) -> Result<Rgb, String> {
        let mut out = if !self.fully_covered(t)
            && let Some(parent) = t.parent()
        {
            let parent_img = if self.detail_tiles.contains(&parent) {
                Some(self.detail.render(parent, bg)?)
            } else {
                self.detail.render_base(parent, bg)?
            };
            match parent_img {
                Some(img) => Self::upsample_parent_quadrant(&img, t.x % 2, t.y % 2),
                None => Rgb::filled(TILE_PX, bg),
            }
        } else {
            Rgb::filled(TILE_PX, bg)
        };

        let n = i64::from(TILE_PX);
        let c = i64::from(HIRES_CORE_PX);
        let tr = t.canvas_rect();
        let tx0 = (tr.x0 * 2.0).round() as i64;
        let ty0 = (tr.y0 * 2.0).round() as i64;
        for &k in self.hires.by_tile.get(&t).map(Vec::as_slice).unwrap_or(&[]) {
            let f = &self.hires.frames[k];
            let mut core = decode_square(&f.path, HIRES_CORE_PX)?;
            if let Some(spec) = self.hires.tones.get(f.cell) {
                let aux = spec.load_aux()?;
                debullseye_rgb(&mut core, HIRES_CORE_PX, spec, aux.as_ref());
            }
            let cr = cell_core_px(f.cell);
            let cx0 = (cr.x0 * 2.0).round() as i64;
            let cy0 = (cr.y0 * 2.0).round() as i64;
            let (dx, dy) = (tx0 - cx0, ty0 - cy0);
            for y in 0..n {
                let v = y + dy;
                if !(0..c).contains(&v) {
                    continue;
                }
                let (x0, x1) = ((-dx).clamp(0, n), (c - dx).clamp(0, n));
                if x0 >= x1 {
                    continue;
                }
                let o = ((y * n + x0) * 3) as usize;
                let s = ((v * c + x0 + dx) * 3) as usize;
                let len = ((x1 - x0) * 3) as usize;
                out.data[o..o + len].copy_from_slice(&core[s..s + len]);
            }
        }
        Ok(out)
    }

    fn hires_tile_cells(&self, t: TileId) -> Vec<Cell> {
        let ks = self.hires.by_tile.get(&t).map(Vec::as_slice).unwrap_or(&[]);
        ks.iter().map(|&k| self.hires.frames[k].cell).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feather_is_a_partition_of_unity() {
        // across a shared edge, frame A's px u and frame B's px u - 896 cover the same canvas px
        let c = 896;
        for u in 896..1024 {
            let s = feather_weight(u) + feather_weight(u - c);
            assert!((s - 1.0).abs() < 1e-6, "u {u}: {s}");
        }
        // full weight inside the core and its inner ramp, nothing in the outer 50 px
        assert_eq!(feather_weight(512), 1.0);
        assert_eq!(feather_weight(78), 1.0);
        assert_eq!(feather_weight(49), 0.0);
        assert_eq!(feather_weight(974), 0.0);
        assert!(feather_weight(64) > 0.0 && feather_weight(64) < 1.0);
    }

    #[test]
    fn painted_rect_is_core_plus_feather() {
        let r = painted_rect(Cell::new(0, 0));
        assert_eq!((r.x0, r.y0, r.x1, r.y1), (-462.0, -462.0, 462.0, 462.0));
    }

    #[test]
    fn frames_map_to_tiles() {
        let frames = vec![
            Frame {
                cell: Cell::new(0, 0),
                path: PathBuf::new(),
                hash: 1,
            },
            Frame {
                cell: Cell::new(1, 0),
                path: PathBuf::new(),
                hash: 2,
            },
        ];
        let src = CellFrames::from_frames(frames.clone());
        // seed frame: pyramid px 57 330..58 254 x 15 218..16 142 → columns 111..113, rows 29..31
        let tiles = src.tiles();
        assert!(tiles.contains(&TileId::new(8, 112, 30)));
        assert!(tiles.iter().all(|t| t.z == 8 && (29..=31).contains(&t.y)));
        // a tile shared by both frames changes hash when either frame changes
        let shared = TileId::new(8, 113, 30);
        let h = src.tile_hash(shared);
        let mut f2 = frames;
        f2[1].hash = 3;
        assert_ne!(CellFrames::from_frames(f2).tile_hash(shared), h);
    }

    #[test]
    fn stitched_cores_are_copied_into_place() {
        let dir = std::env::temp_dir().join(format!("itaverso-cores-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut frames = Vec::new();
        for (i, v) in [(0, 40u8), (1, 200u8)] {
            let path = dir.join(format!("x{i}_y0.webp"));
            let img = Rgb::filled(896, [v, v, v]);
            std::fs::write(&path, crate::img::encode_webp(&img, 90.0).unwrap()).unwrap();
            frames.push(Frame {
                cell: Cell::new(i, 0),
                path,
                hash: 0,
            });
        }
        let src = StitchedCores::from_frames("test".into(), frames);
        // z 8 tile (113, 30) spans canvas x 64..576, y -320..192: core 0 ends at x 448
        let t = TileId::new(8, 113, 30);
        assert_eq!(t.canvas_rect().x0, 64.0);
        let img = src.render(t, [1, 2, 3]).unwrap();
        let px = |x: usize, y: usize| img.data[(y * 512 + x) * 3];
        assert!(px(383, 10).abs_diff(40) < 4, "core 0 up to canvas x 447");
        assert!(px(384, 10).abs_diff(200) < 4, "core 1 from canvas x 448");
        // canvas y -448 is the top of row 0: everything in this tile is inside it
        assert!(src.tiles().contains(&t));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
