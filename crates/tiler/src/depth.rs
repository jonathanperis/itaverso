//! Depth pyramid builder (#68): builds content-addressed `256 × 256` lossless WebP depth tiles
//! across coarse city-wide (`z 3`, `z 5`) and high-zoom (`z 6`, `z 7`, `z 8`) levels from derived
//! source elevation rasters (`tiles/depth/index.json`).
//!
//! Pixel encoding (`itaverso_shared::depth`, `A = 255`):
//! - `R, G`: 12-bit quantized surface elevation `z_surface` (`-32..+991.5 m` in `0.25 m` steps; `0` invalid)
//! - `B`: morphologically stripped terrain floor elevation `h_ground` (`-32..+222 m` in `1.0 m` steps; `0` invalid)

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use itaverso_shared::depth::{DEPTH_LEVELS, DEPTH_TILE_PX, cos_tilt, decode_pixel, encode_pixel};
use itaverso_shared::grid::{CELL_PX, Cell, FRAME_PX, METRES_PER_PX, cell_core_px};
use itaverso_shared::pyramid::{
    CANVAS_PX, ORIGIN_PX, TILE_PX, TileId, WORLD_LEVEL, tiles_touching,
};
use rayon::prelude::*;

use crate::build::{Hashes, LevelReport, read_manifest};
use crate::hash::Fnv;
use crate::img::{Rgb, decode_webp, encode_webp_lossless};

const DEPTH_VERSION: &str = "depth-v2";
/// Base depth frames remain `2 m/px` (`8.0` canvas px per texel).
const DEPTH_BASE_SCALE: f64 = 8.0;
/// Morphological opening radius at `z 5` (`4 m/px`): `±8` texels = `±32 m` strips buildings <= 64 m wide.
const GROUND_OPEN_RADIUS: isize = 8;
/// Box smoothing radius applied after morphological opening at `z 5`.
const GROUND_SMOOTH_RADIUS: isize = 3;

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

fn fnv_file(path: &Path) -> Result<(Vec<u8>, u64), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut h = Fnv::new();
    h.bytes(&bytes);
    Ok((bytes, h.finish()))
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

        let mut cells = BTreeMap::new();
        if let Some(obj) = idx["cells"].as_object() {
            for (id, entry) in obj {
                let (Some(i), Some(j), Some(rel)) = (
                    entry["i"].as_i64(),
                    entry["j"].as_i64(),
                    entry["file"].as_str(),
                ) else {
                    return Err(format!("depth index cell {id}: missing i/j/file"));
                };
                let file = tiles_dir.join(rel);
                let (_, hash) = fnv_file(&file)?;
                let cell = Cell::new(i as i32, j as i32);
                cells.insert(cell, CellDepthInput { cell, file, hash });
            }
        }

        let mut base = BTreeMap::new();
        if let Some(obj) = idx["base"].as_object() {
            for (id, entry) in obj {
                let (Some(i), Some(j), Some(rel)) = (
                    entry["i"].as_u64(),
                    entry["j"].as_u64(),
                    entry["file"].as_str(),
                ) else {
                    return Err(format!("depth index base {id}: missing i/j/file"));
                };
                let file = tiles_dir.join(rel);
                let (_, hash) = fnv_file(&file)?;
                base.insert(
                    (i as u32, j as u32),
                    BaseDepthInput {
                        ij: (i as u32, j as u32),
                        file,
                        hash,
                    },
                );
            }
        }

        if cells.is_empty() && base.is_empty() {
            return Err(format!(
                "{}: no detail or base depth frames",
                idx_path.display()
            ));
        }

        Ok(Self {
            cells,
            base,
            base_origin,
            base_core,
        })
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
        for x in 0..h {
            let mut sum = 0.0f32;
            let mut cnt = 0u32;
            for dy in 0..2 {
                for dx in 0..2 {
                    let v = src[(2 * y + dy) * n + (2 * x + dx)];
                    if v.is_finite() {
                        sum += v;
                        cnt += 1;
                    }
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

fn morph_1d_min(src: &[f32], w: usize, h: usize, horiz: bool, radius: isize) -> Vec<f32> {
    let mut dst = vec![f32::NAN; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut best = f32::INFINITY;
            let mut found = false;
            for d in -radius..=radius {
                let (nx, ny) = if horiz {
                    (x as isize + d, y as isize)
                } else {
                    (x as isize, y as isize + d)
                };
                if nx < 0 || ny < 0 || nx >= w as isize || ny >= h as isize {
                    continue;
                }
                let v = src[ny as usize * w + nx as usize];
                if v.is_finite() {
                    best = best.min(v);
                    found = true;
                }
            }
            if found {
                dst[y * w + x] = best;
            }
        }
    }
    dst
}

fn morph_1d_max(src: &[f32], w: usize, h: usize, horiz: bool, radius: isize) -> Vec<f32> {
    let mut dst = vec![f32::NAN; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut best = f32::NEG_INFINITY;
            let mut found = false;
            for d in -radius..=radius {
                let (nx, ny) = if horiz {
                    (x as isize + d, y as isize)
                } else {
                    (x as isize, y as isize + d)
                };
                if nx < 0 || ny < 0 || nx >= w as isize || ny >= h as isize {
                    continue;
                }
                let v = src[ny as usize * w + nx as usize];
                if v.is_finite() {
                    best = best.max(v);
                    found = true;
                }
            }
            if found {
                dst[y * w + x] = best;
            }
        }
    }
    dst
}

fn box_smooth(src: &[f32], w: usize, h: usize, radius: isize) -> Vec<f32> {
    let mut tmp = vec![f32::NAN; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut sum = 0.0f32;
            let mut cnt = 0u32;
            for d in -radius..=radius {
                let nx = x as isize + d;
                if nx < 0 || nx >= w as isize {
                    continue;
                }
                let v = src[y * w + nx as usize];
                if v.is_finite() {
                    sum += v;
                    cnt += 1;
                }
            }
            if cnt > 0 {
                tmp[y * w + x] = sum / cnt as f32;
            }
        }
    }
    let mut dst = vec![f32::NAN; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut sum = 0.0f32;
            let mut cnt = 0u32;
            for d in -radius..=radius {
                let ny = y as isize + d;
                if ny < 0 || ny >= h as isize {
                    continue;
                }
                let v = tmp[ny as usize * w + x];
                if v.is_finite() {
                    sum += v;
                    cnt += 1;
                }
            }
            if cnt > 0 {
                dst[y * w + x] = sum / cnt as f32;
            }
        }
    }
    dst
}

/// Extracts a smooth local terrain ground floor `h_ground` across the `z = 5` `256 px`-tile mosaic
/// (`5936 × 1232` texels at `4 m/px`) via separable grayscale opening (`dilate(erode(z))`).
fn extract_ground_z5(z5_tiles: &BTreeMap<TileId, Vec<f32>>) -> (usize, usize, Vec<f32>) {
    // 1 texel of a 256 px z=5 tile = 16 deepest-level canvas px (`512 * 8 / 256 = 16`).
    let w = CANVAS_PX.0.div_ceil(16) as usize;
    let h = CANVAS_PX.1.div_ceil(16) as usize;
    let mut grid = vec![f32::NAN; w * h];
    let n = DEPTH_TILE_PX as usize;
    for (&tid, data) in z5_tiles {
        let ox = tid.x as usize * n;
        let oy = tid.y as usize * n;
        for y in 0..n {
            let gy = oy + y;
            if gy >= h {
                break;
            }
            for x in 0..n {
                let gx = ox + x;
                if gx >= w {
                    break;
                }
                let v = data[y * n + x];
                if v.is_finite() {
                    grid[gy * w + gx] = v;
                }
            }
        }
    }
    let e1 = morph_1d_min(&grid, w, h, true, GROUND_OPEN_RADIUS);
    let e2 = morph_1d_min(&e1, w, h, false, GROUND_OPEN_RADIUS);
    let d1 = morph_1d_max(&e2, w, h, true, GROUND_OPEN_RADIUS);
    let d2 = morph_1d_max(&d1, w, h, false, GROUND_OPEN_RADIUS);
    let smoothed = box_smooth(&d2, w, h, GROUND_SMOOTH_RADIUS);
    (w, h, smoothed)
}

/// Samples the stripped `z = 5` ground floor at a deepest-level canvas pixel coordinate.
fn sample_ground(
    ground_z5: &[f32],
    gw: usize,
    gh: usize,
    canvas_x: f64,
    canvas_y: f64,
) -> Option<f32> {
    let gx = ((canvas_x - ORIGIN_PX.0 as f64) / 16.0 - 0.5).clamp(0.0, (gw - 1) as f64);
    let gy = ((canvas_y - ORIGIN_PX.1 as f64) / 16.0 - 0.5).clamp(0.0, (gh - 1) as f64);
    let x0 = gx.floor() as usize;
    let y0 = gy.floor() as usize;
    let x1 = (x0 + 1).min(gw - 1);
    let y1 = (y0 + 1).min(gh - 1);
    let fx = (gx - x0 as f64) as f32;
    let fy = (gy - y0 as f64) as f32;
    let corners = [
        (ground_z5[y0 * gw + x0], (1.0 - fx) * (1.0 - fy)),
        (ground_z5[y0 * gw + x1], fx * (1.0 - fy)),
        (ground_z5[y1 * gw + x0], (1.0 - fx) * fy),
        (ground_z5[y1 * gw + x1], fx * fy),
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

fn write_depth_manifest(path: &Path, hashes: &Hashes) -> std::io::Result<()> {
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
    for (t, h) in hashes {
        s.push_str(&format!("{} {} {} {h:016x}\n", t.z, t.x, t.y));
    }
    std::fs::write(path, s)
}

struct OsmBuilding {
    rings: Vec<Vec<[f64; 2]>>,
    h_px: f64,
    h_m: f32,
    bbox: [f64; 4],
    centroid: [f64; 2],
}

fn load_osm_buildings(places_dir: Option<&Path>) -> Result<(u64, Vec<OsmBuilding>), String> {
    let Some(dir) = places_dir else {
        return Ok((0, Vec::new()));
    };
    let c_dir = dir.join("c");
    if !c_dir.is_dir() {
        if !dir.exists() {
            return Err(format!("places dir does not exist: {}", dir.display()));
        }
        return Ok((0, Vec::new()));
    }

    let mut files: Vec<PathBuf> = std::fs::read_dir(&c_dir)
        .map_err(|e| format!("{}: {e}", c_dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    files.sort_by(|a, b| a.file_name().cmp(&b.file_name()));

    let mut hasher = Fnv::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    let cos_t = f64::from(cos_tilt());

    for path in files {
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        hasher.str(name);
        hasher.bytes(&bytes);

        let doc: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        let Some(features) = doc["f"].as_array() else {
            continue;
        };
        for f in features {
            let Some(id) = f["id"].as_str() else {
                continue;
            };
            if !f["b"].is_string() {
                continue;
            }
            let Some(h_px) = f["h"].as_f64() else {
                continue;
            };
            if !h_px.is_finite() || h_px <= 0.0 {
                continue;
            }
            let Some(raw_rings) = f["g"].as_array() else {
                continue;
            };
            if !seen.insert(id.to_owned()) {
                continue;
            }
            let mut rings = Vec::new();
            for raw_ring in raw_rings {
                let Some(pts) = raw_ring.as_array() else {
                    continue;
                };
                let ring: Vec<[f64; 2]> = pts
                    .iter()
                    .filter_map(|pt| {
                        let a = pt.as_array()?;
                        Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?])
                    })
                    .collect();
                if ring.len() >= 3 {
                    rings.push(ring);
                }
            }
            if rings.is_empty() {
                continue;
            }
            let mut min_x = f64::INFINITY;
            let mut min_y = f64::INFINITY;
            let mut max_x = f64::NEG_INFINITY;
            let mut max_y = f64::NEG_INFINITY;
            for r in &rings {
                for &[x, y] in r {
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x);
                    max_y = max_y.max(y);
                }
            }
            let outer = &rings[0];
            let (sx, sy) = outer
                .iter()
                .fold((0.0, 0.0), |acc, p| (acc.0 + p[0], acc.1 + p[1]));
            let inv = 1.0 / outer.len() as f64;
            let h_m = ((h_px * METRES_PER_PX) / cos_t).clamp(0.0, 200.0) as f32;
            out.push(OsmBuilding {
                rings,
                h_px,
                h_m,
                bbox: [min_x, min_y - h_px, max_x, max_y],
                centroid: [sx * inv, sy * inv],
            });
        }
    }

    Ok((hasher.finish(), out))
}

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

fn point_in_rings(px: f64, py: f64, rings: &[Vec<[f64; 2]>]) -> bool {
    let Some(outer) = rings.first() else {
        return false;
    };
    if !point_in_ring(px, py, outer) {
        return false;
    }
    !rings[1..].iter().any(|hole| point_in_ring(px, py, hole))
}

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

fn composite_osm_buildings(
    levels: &mut BTreeMap<u8, BTreeMap<TileId, Vec<f32>>>,
    buildings: &[OsmBuilding],
    ground_z5: &[f32],
    gw: usize,
    gh: usize,
) {
    if buildings.is_empty() || gw == 0 || gh == 0 {
        return;
    }
    let n = DEPTH_TILE_PX as usize;
    for b in buildings {
        let Some(g_base) = sample_ground(
            ground_z5,
            gw,
            gh,
            b.centroid[0] + ORIGIN_PX.0 as f64,
            b.centroid[1] + ORIGIN_PX.1 as f64,
        ) else {
            continue;
        };
        for &z in &DEPTH_LEVELS {
            let Some(map) = levels.get_mut(&z) else {
                continue;
            };
            let tile_span = (u64::from(TILE_PX) << (WORLD_LEVEL - z)) as f64;
            let px_step = tile_span / f64::from(DEPTH_TILE_PX);
            let tx0 = (b.bbox[0] / tile_span).floor().max(0.0) as u32;
            let tx1 = (b.bbox[2] / tile_span).floor().max(0.0) as u32;
            let ty0 = (b.bbox[1] / tile_span).floor().max(0.0) as u32;
            let ty1 = (b.bbox[3] / tile_span).floor().max(0.0) as u32;
            for ty in ty0..=ty1 {
                for tx in tx0..=tx1 {
                    let tid = TileId::new(z, tx, ty);
                    let Some(grid) = map.get_mut(&tid) else {
                        continue;
                    };
                    let tile_x0 = f64::from(tx) * tile_span;
                    let tile_y0 = f64::from(ty) * tile_span;
                    if b.bbox[2] < tile_x0
                        || b.bbox[3] < tile_y0
                        || b.bbox[0] >= tile_x0 + tile_span
                        || b.bbox[1] >= tile_y0 + tile_span
                    {
                        continue;
                    }
                    let dx0 = (((b.bbox[0] - tile_x0) / px_step).floor().max(0.0) as usize).min(n);
                    let dx1 = (((b.bbox[2] - tile_x0) / px_step).ceil().max(0.0) as usize)
                        .min(n.saturating_sub(1));
                    let dy0 = (((b.bbox[1] - tile_y0) / px_step).floor().max(0.0) as usize).min(n);
                    let dy1 = (((b.bbox[3] - tile_y0) / px_step).ceil().max(0.0) as usize)
                        .min(n.saturating_sub(1));
                    if dx0 > dx1 || dy0 > dy1 || dx0 >= n || dy0 >= n {
                        continue;
                    }
                    for dy in dy0..=dy1 {
                        let pyr_y = tile_y0 + (dy as f64 + 0.5) * px_step;
                        for dx in dx0..=dx1 {
                            let slot = dy * n + dx;
                            if !grid[slot].is_finite() {
                                continue;
                            }
                            let pyr_x = tile_x0 + (dx as f64 + 0.5) * px_step;
                            if let Some(u) = building_surface_m(b, g_base, pyr_x, pyr_y) {
                                grid[slot] = grid[slot].max(u);
                            }
                        }
                    }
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
    let (places_hash, buildings) = load_osm_buildings(places_dir)?;
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;

    // Compute exact deterministic hashes up front so unchanged tiles stay untouched.
    let mut settings = Fnv::new();
    settings.str(DEPTH_VERSION);
    settings.u64(u64::from(DEPTH_TILE_PX));
    settings.u64(places_hash);
    let settings = settings.finish();

    // 1. Decode all detail depth frames once and rasterize z 8 tiles (`0.5 m/px`, `256 × 256`).
    let mut z8_sources: BTreeMap<TileId, Vec<usize>> = BTreeMap::new();
    let cell_list: Vec<CellDepthInput> = inp.cells.values().cloned().collect();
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

    let decoded_cells: Vec<Result<Vec<f32>, String>> = cell_list
        .par_iter()
        .map(|c| {
            let (bytes, _) = fnv_file(&c.file)?;
            let img = decode_webp(&bytes)?;
            Ok(decode_elevations(&img))
        })
        .collect();
    let decoded_cells: Vec<Vec<f32>> = decoded_cells.into_iter().collect::<Result<Vec<_>, _>>()?;

    let margin = ((FRAME_PX - CELL_PX) * 0.5) as i64;
    let n = DEPTH_TILE_PX as usize;
    let step = (TILE_PX / DEPTH_TILE_PX) as i64; // 2 canvas px per depth px at z 8

    let z8_tiles: BTreeMap<TileId, Vec<f32>> = z8_sources
        .into_par_iter()
        .filter_map(|(tid, indices)| {
            let tx0 = tid.x as i64 * i64::from(TILE_PX) + ORIGIN_PX.0;
            let ty0 = tid.y as i64 * i64::from(TILE_PX) + ORIGIN_PX.1;
            let mut grid = vec![f32::NAN; n * n];
            let mut any = false;
            for dy in 0..n as i64 {
                for dx in 0..n as i64 {
                    let cx_base = tx0 + dx * step;
                    let cy_base = ty0 + dy * step;
                    let mut sum = 0.0f32;
                    let mut cnt = 0u32;
                    for &cidx in &indices {
                        let c = cell_list[cidx].cell;
                        let core = cell_core_px(c);
                        let fx0 = core.x0 as i64 - margin;
                        let fy0 = core.y0 as i64 - margin;
                        for sy in 0..step {
                            let cy = cy_base + sy;
                            if (cy as f64) < core.y0 || (cy as f64) >= core.y1 {
                                continue;
                            }
                            for sx in 0..step {
                                let cx = cx_base + sx;
                                if (cx as f64) < core.x0 || (cx as f64) >= core.x1 {
                                    continue;
                                }
                                let lx = cx - fx0;
                                let ly = cy - fy0;
                                if lx >= 0
                                    && ly >= 0
                                    && lx < FRAME_PX as i64
                                    && ly < FRAME_PX as i64
                                {
                                    let v = decoded_cells[cidx]
                                        [(ly as usize) * (FRAME_PX as usize) + (lx as usize)];
                                    if v.is_finite() {
                                        sum += v;
                                        cnt += 1;
                                    }
                                }
                            }
                        }
                    }
                    if cnt > 0 {
                        grid[dy as usize * n + dx as usize] = sum / cnt as f32;
                        any = true;
                    }
                }
            }
            any.then_some((tid, grid))
        })
        .collect();

    // 2. Downsample detail pyramid 8 -> 7 -> 6 -> 5.
    let mut levels: BTreeMap<u8, BTreeMap<TileId, Vec<f32>>> = BTreeMap::new();
    if !z8_tiles.is_empty() {
        levels.insert(WORLD_LEVEL, z8_tiles);
        for z in (5..WORLD_LEVEL).rev() {
            let children = levels.get(&(z + 1)).expect("children built");
            let mut groups: BTreeMap<TileId, Vec<(u32, u32, &Vec<f32>)>> = BTreeMap::new();
            for (&cid, data) in children {
                if let Some(p) = cid.parent() {
                    groups
                        .entry(p)
                        .or_default()
                        .push((cid.x % 2, cid.y % 2, data));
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

    // 3. Merge base depth frames (`z 5`, 2 m/px frames) underneath any detail gaps at z 5.
    if !inp.base.is_empty() {
        let base_list: Vec<BaseDepthInput> = inp.base.values().cloned().collect();
        let decoded_base: Vec<Result<Vec<f32>, String>> = base_list
            .par_iter()
            .map(|b| {
                let (bytes, _) = fnv_file(&b.file)?;
                let img = decode_webp(&bytes)?;
                Ok(decode_elevations(&img))
            })
            .collect();
        let decoded_base: Vec<Vec<f32>> =
            decoded_base.into_iter().collect::<Result<Vec<_>, _>>()?;

        let z5_entry = levels.entry(5).or_default();
        let span_base = inp.base_core * DEPTH_BASE_SCALE;
        let z5_span = (u64::from(TILE_PX) << (WORLD_LEVEL - 5)) as f64;
        let base_step_canvas = z5_span / f64::from(DEPTH_TILE_PX); // 16 deepest canvas px
        let base_margin = ((FRAME_PX - CELL_PX) * 0.5) as i64;

        for (bidx, b) in base_list.iter().enumerate() {
            let x0 = inp.base_origin.0 + f64::from(b.ij.0) * span_base;
            let y0 = inp.base_origin.1 + f64::from(b.ij.1) * span_base;
            let rect = itaverso_shared::grid::PxRect {
                x0,
                y0,
                x1: x0 + span_base,
                y1: y0 + span_base,
            };
            let (rx, ry) = tiles_touching(5, rect);
            let frame_x0 = x0 - (base_margin as f64) * DEPTH_BASE_SCALE;
            let frame_y0 = y0 - (base_margin as f64) * DEPTH_BASE_SCALE;
            for ty in ry {
                for tx in rx.clone() {
                    let tid = TileId::new(5, tx, ty);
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
                                        let v = decoded_base[bidx]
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

    // 4. Downsample z 5 -> (z 4 intermediate) -> z 3 coarse city-wide level.
    if let Some(z5) = levels.get(&5) {
        let mut z4_groups: BTreeMap<TileId, Vec<(u32, u32, &Vec<f32>)>> = BTreeMap::new();
        for (&cid, data) in z5 {
            if let Some(p) = cid.parent() {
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

    // 5. Extract continuous stripped ground elevation `h_ground` from the pure z 5 surface
    //    before compositing OSM building prisms so `h_ground` never rises on buildings.
    let (gw, gh, ground_z5) = levels
        .get(&5)
        .map(extract_ground_z5)
        .unwrap_or_else(|| (1, 1, vec![f32::NAN]));

    // 5b. Composite OSM building prisms (roof + walls) from places data over Google terrain.
    composite_osm_buildings(&mut levels, &buildings, &ground_z5, gw, gh);

    // 6. Hash and encode tiles across `DEPTH_LEVELS`, skipping unchanged tiles cleanly.
    let manifest_path = out_dir.join("manifest.txt");
    let old = read_manifest(&manifest_path);
    let mut new_hashes = Hashes::new();
    let mut to_encode: Vec<(TileId, u64, &Vec<f32>)> = Vec::new();
    for &z in &DEPTH_LEVELS {
        let Some(map) = levels.get(&z) else {
            continue;
        };
        for (&tid, grid) in map {
            let mut h = Fnv::new();
            h.u64(settings);
            h.u64(u64::from(z));
            h.u64(u64::from(tid.x));
            h.u64(u64::from(tid.y));
            // Hash decoded heights + nearby inputs so ground-extraction updates trigger clean rebuilds.
            for (idx, &v) in grid.iter().enumerate() {
                let b = if v.is_finite() { v.to_bits() } else { 0 };
                h.u64(((idx as u64) << 32) | u64::from(b));
            }
            for c in inp.cells.values() {
                h.u64(c.hash);
            }
            for b in inp.base.values() {
                h.u64(b.hash);
            }
            let hash = h.finish();
            new_hashes.insert(tid, hash);
            let file = out_dir.join(tid.path("webp"));
            if old.get(&tid) != Some(&hash) || !file.exists() {
                to_encode.push((tid, hash, grid));
            }
        }
    }

    let _ = std::fs::remove_file(&manifest_path);
    for t in old.keys().filter(|t| !new_hashes.contains_key(t)) {
        let _ = std::fs::remove_file(out_dir.join(t.path("webp")));
    }

    let written_results: Vec<Result<(TileId, u64), String>> = to_encode
        .into_par_iter()
        .map(|(tid, _, grid)| {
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
                    let g = sample_ground(&ground_z5, gw, gh, cx, cy)
                        .unwrap_or(v)
                        .min(v);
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

    let mut written_map: HashMap<TileId, u64> = HashMap::new();
    for res in written_results {
        let (tid, len) = res?;
        written_map.insert(tid, len);
    }

    let mut reports = Vec::new();
    let (mut total_tiles, mut total_written, mut total_bytes) = (0usize, 0usize, 0u64);
    for &z in &DEPTH_LEVELS {
        let Some(map) = levels.get(&z) else {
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

    write_depth_manifest(&manifest_path, &new_hashes).map_err(|e| e.to_string())?;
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
}
