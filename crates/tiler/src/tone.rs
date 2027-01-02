//! Legacy `toneMatch` center-bullseye inversion (#282).
//!
//! Prior to `tone-v2`, `pipeline/seams.mjs` faded each neighbour's tone correction to zero at
//! `d = 512 px` (the exact centre of every `1024 × 1024` frame) and filled the remaining
//! `(1 - wsum)` weight with raw uncorrected pixels. On surrounded dark NB3 forest cells with
//! brighter Grok neighbours (`+32..+59` Green on all four sides), that baked a dark circular
//! bullseye into every stored frame, propagating into `stitched/`, `stitched-2k/`, and `fg/`.
//!
//! Because `tiles/coverage.json` stores the exact per-neighbour `(di, dj, gain, offset)` array
//! used for each cell, we invert the `wsum < 1` radial decay and replace it with the median
//! side-neighbour correction while leaving `wsum >= 1` edge/overlap pixels bit-identical and
//! keeping `aux` water pixels (OSM-composited after `toneMatch`) untouched.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use itaverso_shared::grid::Cell;
use rayon::prelude::*;

use crate::hash::Fnv;
use crate::img::{Rgba, decode_webp_rgba};
use crate::source::safe_join;

const FRAME_W: f32 = 1024.0;
const CORE_OFFSET: f32 = 64.0;
const CORE_SPAN: f32 = 896.0;
const FULL_PX: f32 = 128.0;
const ZERO_PX: f32 = 512.0;
const MIN_SIDES: usize = 3;
const MIN_DELTA_AT_96: f32 = 6.0;
const DE_BULLSEYE_VERSION: &str = "debullseye-v1";

#[derive(Clone, Copy, Debug)]
struct ToneEntry {
    di: i8,
    dj: i8,
    gain: [f32; 3],
    offset: [f32; 3],
}

#[derive(Clone, Debug)]
pub struct LegacyToneSpec {
    entries: Vec<ToneEntry>,
    center_gain: [f32; 3],
    center_offset: [f32; 3],
    aux_path: Option<PathBuf>,
    pub hash: u64,
}

impl LegacyToneSpec {
    pub fn load_aux(&self) -> Result<Option<Rgba>, String> {
        let Some(ref path) = self.aux_path else {
            return Ok(None);
        };
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        decode_webp_rgba(&bytes).map(Some)
    }
}

#[derive(Clone, Debug, Default)]
pub struct LegacyToneMap {
    cells: BTreeMap<Cell, LegacyToneSpec>,
}

fn median_f32(vals: &mut [f32]) -> f32 {
    vals.sort_by(f32::total_cmp);
    let m = vals.len() / 2;
    if vals.len().is_multiple_of(2) {
        0.5 * (vals[m - 1] + vals[m])
    } else {
        vals[m]
    }
}

fn parse_triple(val: &serde_json::Value) -> Option<[f32; 3]> {
    let arr = val.as_array()?;
    if arr.len() != 3 {
        return None;
    }
    Some([
        arr[0].as_f64()? as f32,
        arr[1].as_f64()? as f32,
        arr[2].as_f64()? as f32,
    ])
}

impl LegacyToneMap {
    /// Reads `<tiles_dir>/coverage.json` and builds de-bullseye specs for surrounded legacy cells.
    /// Returns an empty map if `coverage.json` does not exist (e.g. isolated unit test fixtures).
    pub fn load(tiles_dir: &Path) -> Result<Self, String> {
        let cov_path = tiles_dir.join("coverage.json");
        let text = match std::fs::read_to_string(&cov_path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(format!("{}: {e}", cov_path.display())),
        };
        let cov: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", cov_path.display()))?;
        let Some(cells_obj) = cov["cells"].as_object() else {
            return Ok(Self::default());
        };

        struct RawLegacyCell {
            cell: Cell,
            entries: Vec<ToneEntry>,
            center_gain: [f32; 3],
            center_offset: [f32; 3],
            aux_candidate: Option<PathBuf>,
        }

        let mut candidates = Vec::new();
        for c in cells_obj.values() {
            if c["model"]
                .as_str()
                .is_some_and(|m| m.starts_with("procedural-sea"))
            {
                continue;
            }
            if c["tone_version"].as_str() == Some("tone-v2") {
                continue;
            }
            let (Some(i), Some(j), Some(tone_arr)) =
                (c["i"].as_i64(), c["j"].as_i64(), c["tone"].as_array())
            else {
                continue;
            };
            let mut entries = Vec::with_capacity(tone_arr.len());
            for item in tone_arr {
                let (Some(di), Some(dj), Some(gain), Some(offset)) = (
                    item["di"].as_i64(),
                    item["dj"].as_i64(),
                    parse_triple(&item["gain"]),
                    parse_triple(&item["offset"]),
                ) else {
                    continue;
                };
                entries.push(ToneEntry {
                    di: di as i8,
                    dj: dj as i8,
                    gain,
                    offset,
                });
            }
            let sides: Vec<&ToneEntry> =
                entries.iter().filter(|e| e.di == 0 || e.dj == 0).collect();
            if sides.len() < MIN_SIDES {
                continue;
            }
            let mut center_gain = [1.0f32; 3];
            let mut center_offset = [0.0f32; 3];
            let mut max_delta = 0.0f32;
            for ch in 0..3 {
                let mut gs: Vec<f32> = sides.iter().map(|s| s.gain[ch]).collect();
                let mut os: Vec<f32> = sides.iter().map(|s| s.offset[ch]).collect();
                let cg = median_f32(&mut gs).clamp(0.6, 1.6);
                let co = median_f32(&mut os);
                center_gain[ch] = cg;
                center_offset[ch] = co;
                max_delta = max_delta.max(((cg * 96.0 + co) - 96.0).abs());
            }
            if max_delta < MIN_DELTA_AT_96 {
                continue;
            }
            let aux_candidate = match c["file"].as_str() {
                Some(rel) => Some(safe_join(&tiles_dir.join("aux"), rel)?),
                None => None,
            };
            candidates.push(RawLegacyCell {
                cell: Cell::new(i as i32, j as i32),
                entries,
                center_gain,
                center_offset,
                aux_candidate,
            });
        }

        let built: Vec<Result<(Cell, LegacyToneSpec), String>> = candidates
            .into_par_iter()
            .map(|item| {
                let aux_path = item.aux_candidate.filter(|p| p.exists());
                let mut h = Fnv::new();
                h.str(DE_BULLSEYE_VERSION);
                for e in &item.entries {
                    h.i64(i64::from(e.di));
                    h.i64(i64::from(e.dj));
                    for ch in 0..3 {
                        h.u64(u64::from(e.gain[ch].to_bits()));
                        h.u64(u64::from(e.offset[ch].to_bits()));
                    }
                }
                if let Some(ref ap) = aux_path {
                    let bytes = std::fs::read(ap).map_err(|e| format!("{}: {e}", ap.display()))?;
                    h.u64(1);
                    h.bytes(&bytes);
                }
                Ok((
                    item.cell,
                    LegacyToneSpec {
                        entries: item.entries,
                        center_gain: item.center_gain,
                        center_offset: item.center_offset,
                        aux_path,
                        hash: h.finish(),
                    },
                ))
            })
            .collect();

        let mut cells = BTreeMap::new();
        for res in built {
            let (cell, spec) = res?;
            cells.insert(cell, spec);
        }
        Ok(Self { cells })
    }

    pub fn get(&self, cell: Cell) -> Option<&LegacyToneSpec> {
        self.cells.get(&cell)
    }
}

const FALL_LUT_STEPS: usize = 1536; // 384 px * 4 (0.25 px step: exact at 896 and 1792 px)
static FALL_LUT: OnceLock<Box<[f32; FALL_LUT_STEPS + 1]>> = OnceLock::new();

fn fall_legacy_exact(d: f32) -> f32 {
    if d <= FULL_PX {
        1.0
    } else if d >= ZERO_PX {
        0.0
    } else {
        0.5 * (1.0 + (std::f32::consts::PI * (d - FULL_PX) / (ZERO_PX - FULL_PX)).cos())
    }
}

fn fall_lut() -> &'static [f32; FALL_LUT_STEPS + 1] {
    FALL_LUT.get_or_init(|| {
        let mut table = vec![0.0f32; FALL_LUT_STEPS + 1];
        for (i, slot) in table.iter_mut().enumerate() {
            let x = FULL_PX + (i as f32) * 0.25;
            *slot = fall_legacy_exact(x);
        }
        table.into_boxed_slice().try_into().expect("lut len")
    })
}

#[inline]
fn fall_legacy_lut(d: f32, lut: &[f32; FALL_LUT_STEPS + 1]) -> f32 {
    if d <= FULL_PX {
        return 1.0;
    }
    if d >= ZERO_PX {
        return 0.0;
    }
    let pos = (d - FULL_PX) * 4.0;
    let i = (pos as usize).min(FALL_LUT_STEPS - 1);
    let frac = pos - i as f32;
    if frac == 0.0 {
        lut[i]
    } else {
        lut[i] + (lut[i + 1] - lut[i]) * frac
    }
}

#[cfg(test)]
fn fall_legacy(d: f32) -> f32 {
    fall_legacy_lut(d, fall_lut())
}

#[inline]
fn land_weight_ax(aux: &Rgba, ax: usize, ay: usize, ay_m2: usize, ay_p2: usize) -> f32 {
    let a_sz = aux.size as usize;
    let not_water = |tx: usize, ty: usize| -> f32 {
        let cls = (aux.data[(ty * a_sz + tx) * 4 + 2] >> 5) & 0x07;
        if cls == 1 { 0.0 } else { 1.0 }
    };
    let s = not_water(ax, ay)
        + not_water(ax.saturating_sub(2), ay)
        + not_water((ax + 2).min(a_sz - 1), ay)
        + not_water(ax, ay_m2)
        + not_water(ax, ay_p2);
    s * 0.2
}

fn debullseye_pixels(
    data: &mut [u8],
    stride: usize,
    size: u32,
    spec: &LegacyToneSpec,
    aux: Option<&Rgba>,
) {
    let sz = size as usize;
    if sz == 0 || data.len() < sz * sz * stride {
        return;
    }
    let lut = fall_lut();
    let scale = CORE_SPAN / size as f32;
    let a_sz = aux.map_or(0, |a| a.size as usize);

    let mut v_sides = Vec::with_capacity(2);
    let mut h_sides = Vec::with_capacity(2);
    let mut corners = Vec::with_capacity(4);
    for &e in &spec.entries {
        if e.di == 0 && e.dj != 0 {
            v_sides.push(e);
        } else if e.dj == 0 && e.di != 0 {
            h_sides.push(e);
        } else if e.di != 0 && e.dj != 0 {
            corners.push(e);
        }
    }

    // Precompute per-column horizontal side weights, gains/offsets, fx, and aux x LUT.
    let mut col_w = vec![0.0f32; sz];
    let mut col_g = vec![[0.0f32; 3]; sz];
    let mut col_o = vec![[0.0f32; 3]; sz];
    let mut col_fx = vec![0.0f32; sz];
    for x in 0..sz {
        let fx = CORE_OFFSET + (x as f32 + 0.5) * scale;
        col_fx[x] = fx;
        let mut ws = 0.0f32;
        let mut gs = [0.0f32; 3];
        let mut os = [0.0f32; 3];
        for e in &h_sides {
            let dx = if e.di < 0 { fx } else { FRAME_W - 1.0 - fx };
            let w = fall_legacy_lut(dx, lut);
            if w == 0.0 {
                continue;
            }
            ws += w;
            if ws >= 1.0 {
                break;
            }
            for ch in 0..3 {
                gs[ch] += w * e.gain[ch];
                os[ch] += w * e.offset[ch];
            }
        }
        col_w[x] = ws;
        col_g[x] = gs;
        col_o[x] = os;
    }

    let ax_lut: Vec<usize> = if a_sz > 0 {
        (0..sz).map(|x| ((x * a_sz) / sz).min(a_sz - 1)).collect()
    } else {
        Vec::new()
    };
    let mut corner_dy = Vec::with_capacity(corners.len());

    for y in 0..sz {
        let fy = CORE_OFFSET + (y as f32 + 0.5) * scale;
        let mut row_w = 0.0f32;
        let mut row_g = [0.0f32; 3];
        let mut row_o = [0.0f32; 3];
        for e in &v_sides {
            let dy = if e.dj < 0 { fy } else { FRAME_W - 1.0 - fy };
            let w = fall_legacy_lut(dy, lut);
            if w == 0.0 {
                continue;
            }
            row_w += w;
            if row_w >= 1.0 {
                break;
            }
            for ch in 0..3 {
                row_g[ch] += w * e.gain[ch];
                row_o[ch] += w * e.offset[ch];
            }
        }
        // O(1) skip for entire row when vertical side weight already saturates >= 1.0.
        if row_w >= 1.0 {
            continue;
        }

        corner_dy.clear();
        for e in &corners {
            corner_dy.push(if e.dj < 0 { fy } else { FRAME_W - 1.0 - fy });
        }
        let (ay, ay_m2, ay_p2) = if a_sz > 0 {
            let ay = ((y * a_sz) / sz).min(a_sz - 1);
            (ay, ay.saturating_sub(2), (ay + 2).min(a_sz - 1))
        } else {
            (0, 0, 0)
        };
        let row_off = y * sz;
        for x in 0..sz {
            let cw = col_w[x];
            let mut wsum = row_w + cw;
            if wsum >= 1.0 {
                continue;
            }
            let p = (row_off + x) * stride;
            if stride == 4 && data[p + 3] == 0 {
                continue;
            }
            let mut gsum = [
                row_g[0] + col_g[x][0],
                row_g[1] + col_g[x][1],
                row_g[2] + col_g[x][2],
            ];
            let mut osum = [
                row_o[0] + col_o[x][0],
                row_o[1] + col_o[x][1],
                row_o[2] + col_o[x][2],
            ];
            if !corners.is_empty() {
                let fx = col_fx[x];
                for (e, &dy) in corners.iter().zip(&corner_dy) {
                    let dx = if e.di < 0 { fx } else { FRAME_W - 1.0 - fx };
                    let w = fall_legacy_lut(dx.max(dy), lut);
                    if w == 0.0 {
                        continue;
                    }
                    wsum += w;
                    if wsum >= 1.0 {
                        break;
                    }
                    for ch in 0..3 {
                        gsum[ch] += w * e.gain[ch];
                        osum[ch] += w * e.offset[ch];
                    }
                }
                if wsum >= 1.0 {
                    continue;
                }
            }
            let lw = if a_sz > 0 {
                land_weight_ax(aux.expect("aux"), ax_lut[x], ay, ay_m2, ay_p2)
            } else {
                1.0
            };
            if lw <= 0.0 {
                continue;
            }
            let rem = 1.0 - wsum;
            for ch in 0..3 {
                let a_old = (gsum[ch] + rem).max(0.25);
                let b_old = osum[ch];
                let a_new = gsum[ch] + rem * spec.center_gain[ch];
                let b_new = osum[ch] + rem * spec.center_offset[ch];
                let v_stored = f32::from(data[p + ch]);
                let v_raw = ((v_stored - b_old) / a_old).clamp(0.0, 255.0);
                let v_clean = (a_new * v_raw + b_new).clamp(0.0, 255.0);
                let v_out = v_stored + lw * (v_clean - v_stored);
                data[p + ch] = v_out.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// Removes a legacy `toneMatch` center bullseye from a square RGB core (`896` or `1792` px).
pub fn debullseye_rgb(data: &mut [u8], size: u32, spec: &LegacyToneSpec, aux: Option<&Rgba>) {
    debullseye_pixels(data, 3, size, spec, aux);
}

/// Removes a legacy `toneMatch` center bullseye from a square straight-RGBA `fg/` core.
pub fn debullseye_rgba(data: &mut [u8], size: u32, spec: &LegacyToneSpec, aux: Option<&Rgba>) {
    debullseye_pixels(data, 4, size, spec, aux);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::img::encode_webp_rgba_lossless;

    fn four_side_spec(gain: [f32; 3], offset: [f32; 3]) -> LegacyToneSpec {
        let entries = [(-1, 0), (1, 0), (0, -1), (0, 1)]
            .into_iter()
            .map(|(di, dj)| ToneEntry {
                di,
                dj,
                gain,
                offset,
            })
            .collect();
        LegacyToneSpec {
            entries,
            center_gain: gain,
            center_offset: offset,
            aux_path: None,
            hash: 1,
        }
    }

    fn simulate_legacy_core(size: u32, raw_rgb: [u8; 3], spec: &LegacyToneSpec) -> Vec<u8> {
        let sz = size as usize;
        let scale = CORE_SPAN / size as f32;
        let mut out = vec![0u8; sz * sz * 3];
        for y in 0..sz {
            let fy = CORE_OFFSET + (y as f32 + 0.5) * scale;
            for x in 0..sz {
                let fx = CORE_OFFSET + (x as f32 + 0.5) * scale;
                let mut wsum = 0.0f32;
                let mut acc = [0.0f32; 3];
                for e in &spec.entries {
                    let dx = if e.di < 0 {
                        fx
                    } else if e.di > 0 {
                        FRAME_W - 1.0 - fx
                    } else {
                        -1.0
                    };
                    let dy = if e.dj < 0 {
                        fy
                    } else if e.dj > 0 {
                        FRAME_W - 1.0 - fy
                    } else {
                        -1.0
                    };
                    let w = fall_legacy(dx.max(dy));
                    if w == 0.0 {
                        continue;
                    }
                    wsum += w;
                    for ch in 0..3 {
                        acc[ch] += w * (e.gain[ch] * f32::from(raw_rgb[ch]) + e.offset[ch]);
                    }
                }
                let p = (y * sz + x) * 3;
                for ch in 0..3 {
                    let v = if wsum == 0.0 {
                        f32::from(raw_rgb[ch])
                    } else if wsum >= 1.0 {
                        acc[ch] / wsum
                    } else {
                        acc[ch] + (1.0 - wsum) * f32::from(raw_rgb[ch])
                    };
                    out[p + ch] = v.round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        out
    }

    #[test]
    fn debullseye_recovers_uniform_forest_at_896_and_1792_and_preserves_edges() {
        let spec = four_side_spec([1.2, 1.25, 1.0], [-4.0, 36.0, 2.0]);
        let raw = [51u8, 75, 52];
        // Expected bright edge green: 1.25 * 75 + 36 = 129.75 -> 130
        for size in [896u32, 1792u32] {
            let before = simulate_legacy_core(size, raw, &spec);
            let sz = size as usize;
            let center_p = ((sz / 2) * sz + (sz / 2)) * 3;
            let edge_p = ((sz / 2) * sz + 4) * 3;
            assert!(
                before[center_p + 1] <= 77 && before[edge_p + 1] >= 129,
                "legacy core has dark center bullseye (size {size}): center={} edge={}",
                before[center_p + 1],
                before[edge_p + 1]
            );

            let mut after = before.clone();
            debullseye_rgb(&mut after, size, &spec, None);
            assert_eq!(
                &after[edge_p..edge_p + 3],
                &before[edge_p..edge_p + 3],
                "wsum>=1 edge pixels must remain bit-identical"
            );
            assert!(
                after[center_p + 1].abs_diff(130) <= 2,
                "center green recovered to ~130 (got {} at size {size})",
                after[center_p + 1]
            );
        }
    }

    #[test]
    fn debullseye_protects_aux_water_and_handles_rgba_alpha() {
        let spec = four_side_spec([1.2, 1.25, 1.0], [-4.0, 36.0, 2.0]);
        let raw = [51u8, 75, 52];
        let before = simulate_legacy_core(896, raw, &spec);
        let aux_water = Rgba::filled(256, [128, 128, 1 << 5, 255]);
        let mut after_water = before.clone();
        debullseye_rgb(&mut after_water, 896, &spec, Some(&aux_water));
        assert_eq!(after_water, before, "water pixels must remain untouched");

        let mut rgba = vec![0u8; 896 * 896 * 4];
        for p in 0..(896 * 896) {
            rgba[p * 4..p * 4 + 3].copy_from_slice(&before[p * 3..p * 3 + 3]);
            rgba[p * 4 + 3] = if p % 2 == 0 { 255 } else { 0 };
        }
        let aux_forest = Rgba::filled(256, [128, 128, 3 << 5, 255]);
        debullseye_rgba(&mut rgba, 896, &spec, Some(&aux_forest));
        let cp_opaque = (448 * 896 + 448) * 4;
        let cp_transp = (448 * 896 + 449) * 4;
        assert!(rgba[cp_opaque + 1].abs_diff(130) <= 2);
        assert_eq!(rgba[cp_opaque + 3], 255);
        assert_eq!(rgba[cp_transp + 3], 0);
        assert_eq!(rgba[cp_transp + 1], before[(448 * 896 + 449) * 3 + 1]);
    }

    #[test]
    fn load_skips_tone_v2_and_procedural_sea_and_hashes_aux() {
        let root = std::env::temp_dir().join(format!("itaverso-tone-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("aux/sonhos-boca")).unwrap();
        let aux = Rgba::filled(256, [128, 128, 3 << 5, 255]);
        std::fs::write(
            root.join("aux/sonhos-boca/x-6_y-2.webp"),
            encode_webp_rgba_lossless(&aux).unwrap(),
        )
        .unwrap();
        let sides = serde_json::json!([
            { "di": -1, "dj": 0, "gain": [1.2, 1.3, 1.0], "offset": [-4.0, 35.0, 0.0] },
            { "di":  1, "dj": 0, "gain": [1.2, 1.3, 1.0], "offset": [-4.0, 35.0, 0.0] },
            { "di":  0, "dj": -1, "gain": [1.2, 1.3, 1.0], "offset": [-4.0, 35.0, 0.0] },
            { "di":  0, "dj":  1, "gain": [1.2, 1.3, 1.0], "offset": [-4.0, 35.0, 0.0] }
        ]);
        std::fs::write(
            root.join("coverage.json"),
            serde_json::json!({
                "cells": {
                    "x-6_y-2": { "i": -6, "j": -2, "file": "sonhos-boca/x-6_y-2.webp", "model": "gemini-nano-banana-3", "tone": sides },
                    "x-5_y-2": { "i": -5, "j": -2, "file": "sonhos-boca/x-5_y-2.webp", "model": "gemini-nano-banana-3", "tone_version": "tone-v2", "tone": sides },
                    "x0_y2": { "i": 0, "j": 2, "file": "centro/x0_y2.webp", "model": "procedural-sea-v1", "tone": sides }
                }
            })
            .to_string(),
        )
        .unwrap();

        let map = LegacyToneMap::load(&root).unwrap();
        let spec = map.get(Cell::new(-6, -2)).expect("legacy cell loaded");
        assert!(spec.aux_path.is_some());
        assert!(spec.load_aux().unwrap().is_some());
        assert!(map.get(Cell::new(-5, -2)).is_none(), "tone-v2 skipped");
        assert!(map.get(Cell::new(0, 2)).is_none(), "procedural-sea skipped");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn fall_legacy_lut_matches_exact_cosine() {
        // Exact match at 0.25 px steps (used by both 896 and 1792 px cores).
        for q in 0..=2400 {
            let d = q as f32 * 0.25;
            assert_eq!(
                fall_legacy(d),
                fall_legacy_exact(d),
                "quarter-px step d={d}"
            );
        }
        // Arbitrary fractional positions match within 1e-6.
        for s in 0..=6000 {
            let d = s as f32 * 0.1;
            let err = (fall_legacy(d) - fall_legacy_exact(d)).abs();
            assert!(err < 1e-6, "d={d} err={err}");
        }
    }
}
