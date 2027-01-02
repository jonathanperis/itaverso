//! Seasonal beach life (#67): kiosks, umbrellas, sunbathers, and shoreline walkers.
//!
//! - **Areas** (`data/beach_areas.bin`, built by `pipeline/build_beaches.mjs` from OSM
//!   `natural=beach`, ODbL) and **waterlines** (`tide::shared_shore`, from `data/shore.bin`).
//! - **Deterministic daily scatter:** seeded from the local Itanhaém calendar date (BRT, UTC−3),
//!   so all viewers on the same day see the same umbrellas, kiosks, people, and walker routes.
//! - **Responsive to conditions:** scaled by sun elevation & time of day (empty at night, peak
//!   midday), seasonal demand (`itaverso_shared::season`), live or `?weather=` rain/wind/clouds
//!   (umbrellas only when sunny; rain/wind sharply reduces crowds), and live or `?tide=`
//!   waterline (`tide.rs`). Kiosks open primarily in season and on weekends.
//! - **Budget:** capped at [`MAX_SPRITES`] (1,000) across two compact `Mesh2d` draw calls at
//!   [`BEACH_STATIC_Z`] / [`BEACH_WALKER_Z`] under the sky-ground and day/night layers.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, Mesh2d, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, MeshMaterial2d};
use itaverso_proto::live::{Entity as LiveEntity, Payload};
use itaverso_shared::daylight::{self, BRT_OFFSET_S};
use itaverso_shared::pyramid::{CANVAS_PX, MATRIZ_PYRAMID_PX};
use itaverso_shared::season::{self, Date, SeasonTier};
use itaverso_shared::sun;

use crate::camera::CamState;
use crate::light::Daylight;
use crate::live::LiveStore;
use crate::occlusion::OcclusionState;
use crate::platform::{self, Params};
use crate::sky::SkyLayer;
use crate::tide::{self, ShorePoint, TideLayer};
use crate::tiles::TileSet;
use crate::world::CELL_PX;

/// Embedded OSM `natural=beach` polygons in pyramid px (see `pipeline/build_beaches.mjs`).
const BEACH_AREAS_BIN: &[u8] = include_bytes!("../data/beach_areas.bin");

/// Above tiles (-100) and tide (-80), under sky-ground (-75), light tint (-70), and paper (-60).
const BEACH_STATIC_Z: f32 = -78.0;
const BEACH_WALKER_Z: f32 = -77.9;

/// Hard upper bound on total active beach sprites across all beaches (#67 budget).
pub const MAX_SPRITES: usize = 1_000;
const MAX_KIOSKS: usize = 36;
const MAX_UMBRELLAS: usize = 240;
const MAX_PEOPLE: usize = 640;
const MAX_WALKERS: usize = 84;

const SECONDS_PER_DAY: i64 = 86_400;
const PX_PER_M: f32 = 4.0;
const SHORE_BUCKET_PX: f32 = 256.0;
const SHORE_SEARCH_PX: f32 = 640.0;
const KIOSK_MIN_SPACING_PX: f32 = 120.0;
const UMBRELLA_MIN_SPACING_PX: f32 = 24.0;

// Atlas cells in `beach.png` (4 x 4 grid of 128 px cells; low-tier 64 px).
// 0..2 umbrellas, 3 kiosk/barraca, 4 pavilion, 5 towel sunbather, 6 chair sitter,
// 7..8 shoreline walkers, 9 sandcastle, 10 chair+cooler, 11 beach shower,
// 12 coconut cart, 13 lifeguard stand, 14 chair pair, 15 palm shades.
const UMBRELLA_CELLS: [u8; 8] = [0, 0, 1, 1, 2, 2, 4, 15];
const KIOSK_CELLS: [u8; 6] = [3, 3, 3, 12, 13, 11];
const PERSON_CELLS: [u8; 7] = [5, 5, 6, 6, 9, 10, 14];
const CELL_WALKER_A: u8 = 7;
const CELL_WALKER_B: u8 = 8;

fn is_kiosk_cell(cell: u8) -> bool {
    matches!(cell, 3 | 11 | 12 | 13)
}

fn is_umbrella_cell(cell: u8) -> bool {
    matches!(cell, 0 | 1 | 2 | 4 | 15)
}

#[cfg(test)]
fn is_person_cell(cell: u8) -> bool {
    matches!(cell, 5 | 6 | 9 | 10 | 14)
}

fn static_slot_active(s: &StaticSlot, cond: &Conditions) -> bool {
    if is_kiosk_cell(s.cell) {
        let sh = if s.in_centro {
            cond.centro_kiosk_share
        } else {
            cond.kiosk_share
        };
        s.rank < sh
    } else if is_umbrella_cell(s.cell) {
        s.rank < cond.umbrella_share
    } else {
        let sh = if s.in_centro {
            cond.centro_people_share
        } else {
            cond.people_share
        };
        // If clustered around an umbrella while it's sunny, show mostly when the umbrella is up.
        let umbrella_gate = s
            .parent_umbrella_rank
            .is_none_or(|ur| cond.umbrella_share <= 0.0 || ur < cond.umbrella_share);
        s.rank < sh && umbrella_gate
    }
}

// ---------------------------------------------------------------- material & stats

#[derive(ShaderType, Debug, Clone, Copy, Default, PartialEq)]
pub struct BeachParams {
    /// x: kiosk opacity, y: umbrella opacity, z: person/walker opacity, w: unused.
    pub fade: Vec4,
    /// rgb: linear daylight tint, w: daytime sun factor.
    pub tint: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct BeachMaterial {
    #[uniform(0)]
    pub params: BeachParams,
    #[texture(1)]
    #[sampler(2)]
    pub atlas: Handle<Image>,
    #[texture(3)]
    pub depth: Handle<Image>,
}

impl Material2d for BeachMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/beach.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// Live counts exposed under `?debug=1` (`itaverso.beachDebug()`).
#[derive(Resource, Debug, Clone, Default)]
pub struct BeachStats {
    pub date: String,
    pub crowd_factor: f32,
    pub people_share: f32,
    pub umbrella_share: f32,
    pub kiosk_share: f32,
    pub total: usize,
    pub kiosks: usize,
    pub umbrellas: usize,
    pub people: usize,
    pub walkers: usize,
    pub sonhos: usize,
}

impl BeachStats {
    pub fn json(&self) -> String {
        format!(
            "{{\"date\":\"{}\",\"crowd\":{:.2},\"people_share\":{:.3},\"umbrella_share\":{:.3},\
             \"kiosk_share\":{:.3},\"total\":{},\"kiosks\":{},\"umbrellas\":{},\"people\":{},\
             \"walkers\":{},\"sonhos\":{}}}",
            self.date,
            self.crowd_factor,
            self.people_share,
            self.umbrella_share,
            self.kiosk_share,
            self.total,
            self.kiosks,
            self.umbrellas,
            self.people,
            self.walkers,
            self.sonhos,
        )
    }
}

// ---------------------------------------------------------------- beach areas asset

const BEACH_SLABS: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq)]
struct SlabEdge {
    a: Vec2,
    b: Vec2,
}

#[derive(Clone, Debug, PartialEq)]
struct SlabIndex {
    y_min: f32,
    inv_h: f32,
    ranges: [(u32, u32); BEACH_SLABS],
    edges: Vec<SlabEdge>,
}

impl SlabIndex {
    fn build(ring: &[Vec2]) -> Self {
        let n = ring.len();
        if n < 3 {
            return Self {
                y_min: 0.0,
                inv_h: 0.0,
                ranges: [(0, 0); BEACH_SLABS],
                edges: Vec::new(),
            };
        }
        let mut y_min = f32::INFINITY;
        let mut y_max = f32::NEG_INFINITY;
        for &p in ring {
            y_min = y_min.min(p.y);
            y_max = y_max.max(p.y);
        }
        let span = y_max - y_min;
        let inv_h = if span > 0.0 {
            BEACH_SLABS as f32 / span
        } else {
            0.0
        };
        if !(inv_h > 0.0 && inv_h.is_finite()) {
            return Self {
                y_min: 0.0,
                inv_h: 0.0,
                ranges: [(0, 0); BEACH_SLABS],
                edges: Vec::new(),
            };
        }
        let slab_of = |y: f32| -> usize {
            (((y - y_min) * inv_h).floor() as isize).clamp(0, (BEACH_SLABS - 1) as isize) as usize
        };
        let mut counts = [0u32; BEACH_SLABS];
        let mut raw_edges = Vec::with_capacity(n);
        let mut j = n - 1;
        for i in 0..n {
            let a = ring[i];
            let b = ring[j];
            j = i;
            if a.y == b.y {
                continue;
            }
            let s0 = slab_of(a.y.min(b.y));
            let s1 = slab_of(a.y.max(b.y));
            for c in &mut counts[s0..=s1] {
                *c += 1;
            }
            raw_edges.push((s0, s1, SlabEdge { a, b }));
        }
        let mut ranges = [(0u32, 0u32); BEACH_SLABS];
        let mut cursor = [0u32; BEACH_SLABS];
        let mut total = 0u32;
        for s in 0..BEACH_SLABS {
            let start = total;
            total += counts[s];
            ranges[s] = (start, total);
            cursor[s] = start;
        }
        let mut edges = vec![
            SlabEdge {
                a: Vec2::ZERO,
                b: Vec2::ZERO
            };
            total as usize
        ];
        for (s0, s1, edge) in raw_edges {
            for c in &mut cursor[s0..=s1] {
                edges[*c as usize] = edge;
                *c += 1;
            }
        }
        Self {
            y_min,
            inv_h,
            ranges,
            edges,
        }
    }

    #[inline]
    fn contains(&self, p: Vec2) -> bool {
        if self.edges.is_empty() || self.inv_h <= 0.0 {
            return false;
        }
        let s = (((p.y - self.y_min) * self.inv_h).floor() as isize)
            .clamp(0, (BEACH_SLABS - 1) as isize) as usize;
        let (start, end) = self.ranges[s];
        let mut inside = false;
        for e in &self.edges[start as usize..end as usize] {
            let (a, b) = (e.a, e.b);
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                inside = !inside;
            }
        }
        inside
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BeachArea {
    pub name: String,
    pub min: Vec2,
    pub max: Vec2,
    pub area_px2: f32,
    pub outer: Vec<Vec2>,
    pub holes: Vec<Vec<Vec2>>,
    outer_slabs: SlabIndex,
    hole_slabs: Vec<SlabIndex>,
}

impl BeachArea {
    pub fn is_sonhos(&self) -> bool {
        self.name == "Praia do Sonho" || (self.min.x >= 50_000.0 && self.max.x <= 53_600.0)
    }

    pub fn contains(&self, p: Vec2) -> bool {
        if p.x < self.min.x || p.x > self.max.x || p.y < self.min.y || p.y > self.max.y {
            return false;
        }
        if !self.outer_slabs.contains(p) {
            return false;
        }
        !self.hole_slabs.iter().any(|h| h.contains(p))
    }
}

#[cfg(test)]
fn in_ring(p: Vec2, ring: &[Vec2]) -> bool {
    let mut inside = false;
    let n = ring.len();
    if n < 3 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let a = ring[i];
        let b = ring[j];
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Parses `data/beach_areas.bin`: text header ending in `\n\0`, then polygon records.
pub fn parse_beach_areas(bytes: &[u8]) -> Option<Vec<BeachArea>> {
    let head = bytes.windows(2).position(|w| w == b"\n\0")?;
    if !bytes.starts_with(b"itaverso-beaches 1\n") {
        return None;
    }
    let mut rest = &bytes[head + 2..];
    let u16_at = |r: &mut &[u8]| -> Option<u16> {
        let (a, b) = r.split_first_chunk::<2>()?;
        *r = b;
        Some(u16::from_le_bytes(*a))
    };
    let u32_at = |r: &mut &[u8]| -> Option<u32> {
        let (a, b) = r.split_first_chunk::<4>()?;
        *r = b;
        Some(u32::from_le_bytes(*a))
    };
    let f32_at = |r: &mut &[u8]| -> Option<f32> {
        let (a, b) = r.split_first_chunk::<4>()?;
        *r = b;
        let v = f32::from_le_bytes(*a);
        v.is_finite().then_some(v)
    };
    let ring_at = |r: &mut &[u8], count: usize| -> Option<Vec<Vec2>> {
        let byte_len = count.checked_mul(8)?;
        if r.len() < byte_len {
            return None;
        }
        let mut pts = Vec::with_capacity(count);
        for c in r[..byte_len].as_chunks::<8>().0 {
            let x = f32::from_le_bytes([c[0], c[1], c[2], c[3]]);
            let y = f32::from_le_bytes([c[4], c[5], c[6], c[7]]);
            if !(x.is_finite() && y.is_finite()) {
                return None;
            }
            pts.push(Vec2::new(x, y));
        }
        *r = &r[byte_len..];
        Some(pts)
    };

    let n = u32_at(&mut rest)? as usize;
    let mut out = Vec::with_capacity(n.min(256));
    for _ in 0..n {
        let name_len = usize::from(u16_at(&mut rest)?);
        if rest.len() < name_len {
            return None;
        }
        let name = std::str::from_utf8(&rest[..name_len]).ok()?.to_owned();
        rest = &rest[name_len..];
        let min = Vec2::new(f32_at(&mut rest)?, f32_at(&mut rest)?);
        let max = Vec2::new(f32_at(&mut rest)?, f32_at(&mut rest)?);
        let area_px2 = f32_at(&mut rest)?;
        let m = u32_at(&mut rest)? as usize;
        if m < 3 || area_px2 <= 0.0 || min.x > max.x || min.y > max.y {
            return None;
        }
        let outer = ring_at(&mut rest, m)?;
        let hc = u32_at(&mut rest)? as usize;
        let mut holes = Vec::with_capacity(hc.min(64));
        for _ in 0..hc {
            let hm = u32_at(&mut rest)? as usize;
            if hm < 3 {
                return None;
            }
            holes.push(ring_at(&mut rest, hm)?);
        }
        let outer_slabs = SlabIndex::build(&outer);
        let hole_slabs = holes.iter().map(|h| SlabIndex::build(h)).collect();
        out.push(BeachArea {
            name,
            min,
            max,
            area_px2,
            outer,
            holes,
            outer_slabs,
            hole_slabs,
        });
    }
    rest.is_empty().then_some(out)
}

// ---------------------------------------------------------------- shoreline index

#[derive(Clone, Debug)]
struct ShoreLine {
    pts: Vec<ShorePoint>,
    sand_entry_m: Vec<f32>,
    arc_m: Vec<f32>,
    total_m: f32,
}

#[derive(Clone, Copy)]
struct ShoreCellSample {
    pos: Vec2,
    normal: Vec2,
    sand_entry_m: f32,
}

struct ShoreIndex {
    lines: Vec<ShoreLine>,
    buckets: Vec<Vec<ShoreCellSample>>,
    bucket_count: usize,
}

/// First distance (m) along `pt.normal` where the painted beach polygon (`natural=beach`) begins.
/// Some OSM coastline points lie seaward of the painted wet-sand edge (e.g. Praia dos Sonhos ~50 m);
/// anchoring dry beach & shoreline walkers to `sand_entry_m` keeps them on visible sand until a
/// higher live `?tide=` level moves past it.
fn find_sand_entry_m(pt: ShorePoint, areas: &[BeachArea]) -> f32 {
    if areas.is_empty() || areas.iter().any(|a| a.contains(pt.pos)) {
        return 0.0;
    }
    for step in 1..=90 {
        let dm = step as f32 * 1.5;
        let probe = pt.pos + pt.normal * dm;
        if areas.iter().any(|a| a.contains(probe)) {
            return dm;
        }
    }
    0.0
}

impl ShoreIndex {
    fn from_lines(raw: &[Vec<ShorePoint>], areas: &[BeachArea]) -> Self {
        let bucket_count = (CANVAS_PX.0 as f32 / SHORE_BUCKET_PX).ceil() as usize + 1;
        let mut buckets = vec![Vec::new(); bucket_count];
        let mut lines = Vec::with_capacity(raw.len());
        for pts in raw {
            if pts.len() < 2 {
                continue;
            }
            let mut arc_m = Vec::with_capacity(pts.len());
            let mut sand_entry_m = Vec::with_capacity(pts.len());
            let mut s = 0.0f32;
            arc_m.push(0.0);
            for (i, p) in pts.iter().enumerate() {
                if i > 0 {
                    s += (p.pos - pts[i - 1].pos).length() / PX_PER_M;
                    arc_m.push(s);
                }
                let entry_m = find_sand_entry_m(*p, areas);
                sand_entry_m.push(entry_m);
                let b = ((p.pos.x / SHORE_BUCKET_PX).floor() as isize)
                    .clamp(0, bucket_count as isize - 1) as usize;
                buckets[b].push(ShoreCellSample {
                    pos: p.pos,
                    normal: p.normal,
                    sand_entry_m: entry_m,
                });
            }
            lines.push(ShoreLine {
                pts: pts.clone(),
                sand_entry_m,
                arc_m,
                total_m: s,
            });
        }
        Self {
            lines,
            buckets,
            bucket_count,
        }
    }

    /// Returns `(d_shore_m, d_sand_m)` landward from `shore.bin` and from the painted beach edge.
    fn landward_m(&self, p: Vec2) -> Option<(f32, f32)> {
        let center_b = (p.x / SHORE_BUCKET_PX).floor() as isize;
        let span = (SHORE_SEARCH_PX / SHORE_BUCKET_PX).ceil() as isize;
        let b0 = (center_b - span).max(0) as usize;
        let b1 = (center_b + span).min(self.bucket_count as isize - 1) as usize;
        let mut best_d2 = SHORE_SEARCH_PX * SHORE_SEARCH_PX;
        let mut best: Option<ShoreCellSample> = None;
        for b in b0..=b1 {
            for &s in &self.buckets[b] {
                let d2 = s.pos.distance_squared(p);
                if d2 < best_d2 {
                    best_d2 = d2;
                    best = Some(s);
                }
            }
        }
        best.map(|s| {
            let n2 = s.normal.length_squared().max(1e-6);
            let d_shore = (p - s.pos).dot(s.normal) / n2;
            (d_shore, d_shore - s.sand_entry_m)
        })
    }

    fn sample_line(&self, line_idx: usize, s_m: f32) -> (ShorePoint, f32) {
        let line = &self.lines[line_idx];
        let s = s_m.clamp(0.0, line.total_m);
        let idx = line
            .arc_m
            .partition_point(|&v| v < s)
            .saturating_sub(1)
            .min(line.pts.len() - 2);
        let s0 = line.arc_m[idx];
        let s1 = line.arc_m[idx + 1];
        let t = if s1 > s0 {
            ((s - s0) / (s1 - s0)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let a = line.pts[idx];
        let b = line.pts[idx + 1];
        let e0 = line.sand_entry_m[idx];
        let e1 = line.sand_entry_m[idx + 1];
        (
            ShorePoint {
                pos: a.pos.lerp(b.pos, t),
                normal: a.normal.lerp(b.normal, t),
                clamp_m: a.clamp_m + (b.clamp_m - a.clamp_m) * t,
                end: a.end + (b.end - a.end) * t,
            },
            e0 + (e1 - e0) * t,
        )
    }
}

// ---------------------------------------------------------------- deterministic RNG

struct Rng(u64);

impl Rng {
    fn from_seed(seed: u64) -> Self {
        let mut z = seed ^ 0x9E37_79B9_7F4A_7C15;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        Self((z ^ (z >> 31)) | 1)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn next_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next_f32()
    }
}

// ---------------------------------------------------------------- weather & crowd model

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeatherInput {
    pub rain_mm_h: f32,
    pub wind_ms: f32,
    pub cloud_frac: f32,
    pub temp_c: Option<f32>,
}

impl Default for WeatherInput {
    fn default() -> Self {
        Self {
            rain_mm_h: 0.0,
            wind_ms: 0.0,
            cloud_frac: 0.0,
            temp_c: None,
        }
    }
}

impl WeatherInput {
    pub fn from_sources(sky: &SkyLayer, weather: Option<&LiveEntity>) -> Self {
        let (cloud_pct, temp_c) = match weather.and_then(|e| e.payload.as_ref()) {
            Some(Payload::Weather(w)) => (
                w.cloud_cover_pct.filter(|v| v.is_finite()),
                w.temperature_c.filter(|v| v.is_finite()),
            ),
            _ => (None, None),
        };
        let mask_cover = sky
            .sky
            .mask
            .as_ref()
            .filter(|m| !m.texels.is_empty())
            .map(|m| m.mean_cover);
        let cloud_frac = cloud_pct
            .map(|p| (p / 100.0).clamp(0.0, 1.0))
            .or(mask_cover)
            .unwrap_or(0.0);
        Self {
            rain_mm_h: sky.sky.rain_mm_h.max(0.0),
            wind_ms: sky.sky.wind_ms.max(0.0),
            cloud_frac,
            temp_c,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Conditions {
    pub date: Date,
    pub crowd_factor: f32,
    pub centro_crowd_factor: f32,
    pub people_share: f32,
    pub centro_people_share: f32,
    pub umbrella_share: f32,
    pub kiosk_share: f32,
    pub centro_kiosk_share: f32,
    pub walker_share: f32,
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn local_hour_brt(unix_s: f64) -> f32 {
    if !unix_s.is_finite() {
        return 12.0;
    }
    let local_s = (unix_s.floor() as i64 + BRT_OFFSET_S).rem_euclid(SECONDS_PER_DAY);
    local_s as f32 / 3600.0
}

fn diurnal_beach_curve(hour: f32) -> f32 {
    if hour < 6.0 {
        smoothstep(5.2, 6.0, hour) * 0.12
    } else if hour < 11.0 {
        0.12 + 0.88 * smoothstep(6.0, 11.0, hour)
    } else if hour <= 15.0 {
        1.0
    } else {
        1.0 - smoothstep(15.0, 18.8, hour)
    }
}

fn diurnal_walker_curve(hour: f32) -> f32 {
    if hour < 6.0 {
        smoothstep(5.0, 6.0, hour) * 0.35
    } else if hour < 9.5 {
        0.35 + 0.65 * smoothstep(6.0, 9.5, hour)
    } else if hour <= 16.5 {
        1.0
    } else {
        1.0 - smoothstep(16.5, 19.0, hour)
    }
}

fn season_share_from_factor(factor: f32) -> f32 {
    // Normalizes 1.0 (off-season weekday) -> 0.28, 2.0 (Jan weekend) -> 0.92, 2.6 (peak) -> 1.00.
    (0.28 + (factor - 1.0) * 0.64).clamp(0.25, 1.0)
}

fn kiosk_tier_share(tier: SeasonTier) -> f32 {
    match tier {
        SeasonTier::Weekday => 0.0,
        SeasonTier::Weekend => 0.55,
        SeasonTier::High => 0.80,
        SeasonTier::LongWeekend | SeasonTier::SantAnaCentro | SeasonTier::Peak => 1.0,
    }
}

impl Conditions {
    pub fn evaluate(unix_s: f64, elevation_deg: f64, weather: WeatherInput) -> Self {
        let date = Date::from_unix_s(unix_s).unwrap_or_else(|| Date::new(2026, 1, 1));
        let crowd = season::crowd_factor_on(date, false);
        let centro_crowd = season::crowd_factor_on(date, true);
        let tier = season::season_tier_on(date, false);
        let centro_tier = season::season_tier_on(date, true);

        let elev = elevation_deg as f32;
        let hour = local_hour_brt(unix_s);
        // Empty at night / deep twilight.
        let sun_ramp = if elev <= -1.0 {
            0.0
        } else {
            smoothstep(-1.0, 10.0, elev)
        };
        let time_people = sun_ramp * diurnal_beach_curve(hour);
        let time_walkers = sun_ramp * diurnal_walker_curve(hour);

        let rain = weather.rain_mm_h;
        let wind = weather.wind_ms;
        let rain_people = if rain < 0.1 {
            1.0
        } else {
            (0.08 * (-0.45 * (rain - 0.1)).exp()).max(0.015)
        };
        let rain_walkers = if rain < 0.1 {
            1.0
        } else {
            (0.14 * (-0.4 * (rain - 0.1)).exp()).max(0.03)
        };
        let wind_people = 1.0 - 0.65 * smoothstep(5.0, 15.0, wind);
        let cloud_people = 1.0 - 0.30 * smoothstep(0.4, 0.95, weather.cloud_frac);
        let temp_people = weather
            .temp_c
            .map_or(1.0, |t| 0.45 + 0.55 * smoothstep(14.0, 24.0, t));
        let weather_people = rain_people * wind_people * cloud_people * temp_people;

        let people_share =
            (time_people * season_share_from_factor(crowd) * weather_people).clamp(0.0, 1.0);
        let centro_people_share =
            (time_people * season_share_from_factor(centro_crowd) * weather_people).clamp(0.0, 1.0);

        // Umbrellas only when sunny, dry, and not too windy.
        let sunny_umbrella =
            if rain >= 0.1 || elev < 4.0 || weather.cloud_frac >= 0.75 || wind >= 9.5 {
                0.0
            } else {
                smoothstep(4.0, 14.0, elev)
                    * smoothstep(0.75, 0.35, weather.cloud_frac)
                    * smoothstep(9.5, 5.5, wind)
            };
        let umbrella_share = (people_share * sunny_umbrella).clamp(0.0, 1.0);

        // Kiosks open primarily in season and on weekends, during dry daytime.
        let kiosk_env = if rain >= 0.25 {
            0.0
        } else {
            sun_ramp * smoothstep(14.0, 8.0, wind)
        };
        let kiosk_share = (kiosk_tier_share(tier) * kiosk_env).clamp(0.0, 1.0);
        let centro_kiosk_share = (kiosk_tier_share(centro_tier) * kiosk_env).clamp(0.0, 1.0);

        let walker_share = (time_walkers
            * season_share_from_factor(crowd)
            * rain_walkers
            * (1.0 - 0.50 * smoothstep(6.0, 16.0, wind))
            * temp_people)
            .clamp(0.0, 1.0);

        Self {
            date,
            crowd_factor: crowd,
            centro_crowd_factor: centro_crowd,
            people_share,
            centro_people_share,
            umbrella_share,
            kiosk_share,
            centro_kiosk_share,
            walker_share,
        }
    }
}

// ---------------------------------------------------------------- daily deterministic scatter

#[derive(Clone, Copy, Debug)]
struct StaticSlot {
    pos: Vec2, // pyramid px
    half: Vec2,
    cell: u8,
    kind_tag: f32, // 0.0 kiosk, 0.5 umbrella, 1.0 person/towel
    rgb: [f32; 3],
    flip_x: bool,
    rank: f32,
    parent_umbrella_rank: Option<f32>,
    d_shore_m: f32,
    in_centro: bool,
    is_sonhos: bool,
}

#[derive(Clone, Copy, Debug)]
struct WalkerSlot {
    line_idx: usize,
    s_center_m: f32,
    half_span_m: f32,
    speed_ms: f32,
    phase_s: f32,
    offset_m: f32,
    size_px: f32,
    rgb: [f32; 3],
    rank: f32,
    is_sonhos: bool,
}

struct DailyPlan {
    date: Date,
    statics: Vec<StaticSlot>,
    walkers: Vec<WalkerSlot>,
}

const PERSON_TINTS: [[f32; 3]; 6] = [
    [0.98, 0.96, 0.92],
    [0.95, 0.72, 0.62],
    [0.68, 0.85, 0.96],
    [0.97, 0.88, 0.58],
    [0.66, 0.88, 0.82],
    [0.84, 0.78, 0.92],
];

fn in_drawn_cell(set: &TileSet, p: Vec2) -> bool {
    let cx = (p.x / CELL_PX).floor() as i32;
    let cy = (p.y / CELL_PX).floor() as i32;
    set.cell_drawn(cx, cy)
}

/// Spatial popularity boost so urban beaches (Sonhos, Centro, Cibratel) feel naturally vibrant
/// while remote coastal stretches stay lighter within the 1,000-sprite cap.
fn hub_weight(area: &BeachArea) -> f32 {
    if area.is_sonhos() {
        2.8
    } else if area.name == "Praia Cibratel" {
        2.2
    } else if area.min.x <= 57_000.0 && area.max.x >= 90_000.0 {
        // Centro -> Suarão -> Bopiranga strip
        2.8
    } else if area.area_px2 > 150_000.0 {
        0.45
    } else {
        0.25
    }
}

/// Preferential acceptance along long continuous beaches so downtown / urban segments are livelier.
fn along_beach_keep(x: f32, rng: &mut Rng) -> bool {
    let boost = if (50_300.0..=63_000.0).contains(&x) || (32_000.0..=46_300.0).contains(&x) {
        1.0
    } else if (71_000.0..=78_000.0).contains(&x) {
        0.78
    } else {
        0.42
    };
    rng.next_f32() <= boost
}

fn allocate_counts(areas: &[BeachArea], total: usize) -> Vec<usize> {
    if areas.is_empty() || total == 0 {
        return vec![0; areas.len()];
    }
    let weights: Vec<f32> = areas.iter().map(hub_weight).collect();
    let sum: f32 = weights.iter().sum::<f32>().max(1e-6);
    let mut counts: Vec<usize> = weights
        .iter()
        .map(|w| ((w / sum) * total as f32).floor() as usize)
        .collect();
    let used: usize = counts.iter().sum();
    for i in 0..(total.saturating_sub(used)) {
        counts[i % areas.len()] += 1;
    }
    counts
}

impl DailyPlan {
    fn build(date: Date, areas: &[BeachArea], shore: &ShoreIndex, set: &TileSet) -> Self {
        let mut rng = Rng::from_seed(date.days_since_epoch() as u64 ^ 0x0042_4541_4348_3637);
        let (ox, oy) = (MATRIZ_PYRAMID_PX.0, MATRIZ_PYRAMID_PX.1);
        let mut statics = Vec::with_capacity(MAX_KIOSKS + MAX_UMBRELLAS + MAX_PEOPLE);

        let kiosk_quotas = allocate_counts(areas, MAX_KIOSKS);
        let umbrella_quotas = allocate_counts(areas, MAX_UMBRELLAS);
        let people_quotas = allocate_counts(areas, MAX_PEOPLE);

        for (bi, area) in areas.iter().enumerate() {
            let is_sonhos = area.is_sonhos();
            let mut kiosks_here = Vec::new();
            let mut umbrellas_here = Vec::new();

            // 1. Kiosks along the landward promenade edge of the beach polygon.
            let target_k = kiosk_quotas[bi];
            for _ in 0..(target_k * 80) {
                if kiosks_here.len() >= target_k {
                    break;
                }
                let p = Vec2::new(
                    rng.range(area.min.x, area.max.x),
                    rng.range(area.min.y, area.max.y),
                );
                if !in_drawn_cell(set, p) || !area.contains(p) {
                    continue;
                }
                if !is_sonhos && !along_beach_keep(p.x, &mut rng) {
                    continue;
                }
                // Landward edge probe: sand seaward (+y), promenade/road just behind (-y).
                if !area.contains(p + Vec2::new(0.0, 14.0))
                    || area.contains(p + Vec2::new(0.0, -26.0))
                {
                    continue;
                }
                let (d_shore, d_sand) = shore.landward_m(p).unwrap_or((20.0, 20.0));
                if d_sand < 5.5 {
                    continue;
                }
                if kiosks_here.iter().any(|q: &Vec2| {
                    q.distance_squared(p) < KIOSK_MIN_SPACING_PX * KIOSK_MIN_SPACING_PX
                }) {
                    continue;
                }
                kiosks_here.push(p);
                let cell = KIOSK_CELLS[(rng.next_u64() as usize) % KIOSK_CELLS.len()];
                let half = Vec2::splat(match cell {
                    3 => 17.5,
                    11 => 11.0,
                    _ => 13.5,
                });
                statics.push(StaticSlot {
                    pos: p,
                    half,
                    cell,
                    kind_tag: 0.0,
                    rgb: [1.0; 3],
                    flip_x: rng.next_f32() < 0.5,
                    rank: rng.next_f32(),
                    parent_umbrella_rank: None,
                    d_shore_m: d_shore,
                    in_centro: season::is_centro_px(f64::from(p.x) - ox, f64::from(p.y) - oy),
                    is_sonhos,
                });
            }

            // 2. Umbrellas scattered across dry sand.
            let target_u = umbrella_quotas[bi];
            for _ in 0..(target_u * 60) {
                if umbrellas_here.len() >= target_u {
                    break;
                }
                let p = Vec2::new(
                    rng.range(area.min.x, area.max.x),
                    rng.range(area.min.y, area.max.y),
                );
                if !in_drawn_cell(set, p) || !area.contains(p) {
                    continue;
                }
                if !is_sonhos && !along_beach_keep(p.x, &mut rng) {
                    continue;
                }
                let (d_shore, d_sand) = shore.landward_m(p).unwrap_or((14.0, 14.0));
                if d_sand < 3.5 {
                    continue;
                }
                if umbrellas_here.iter().any(|&(q, _): &(Vec2, f32)| {
                    q.distance_squared(p) < UMBRELLA_MIN_SPACING_PX * UMBRELLA_MIN_SPACING_PX
                }) {
                    continue;
                }
                let rank = rng.next_f32();
                let cell = UMBRELLA_CELLS[(rng.next_u64() as usize) % UMBRELLA_CELLS.len()];
                let radius = if matches!(cell, 4 | 15) {
                    rng.range(11.5, 14.0)
                } else {
                    rng.range(9.5, 12.2)
                };
                umbrellas_here.push((p, rank));
                statics.push(StaticSlot {
                    pos: p,
                    half: Vec2::splat(radius),
                    cell,
                    kind_tag: 0.5,
                    rgb: [1.0; 3],
                    flip_x: rng.next_f32() < 0.5,
                    rank,
                    parent_umbrella_rank: None,
                    d_shore_m: d_shore,
                    in_centro: season::is_centro_px(f64::from(p.x) - ox, f64::from(p.y) - oy),
                    is_sonhos,
                });
            }

            // 3. Beachgoers & towels: ~65% clustered around umbrellas, ~35% scattered independently.
            let target_p = people_quotas[bi];
            let mut spawned_p = 0;
            for _ in 0..(target_p * 50) {
                if spawned_p >= target_p {
                    break;
                }
                let (p, parent_rank) = if !umbrellas_here.is_empty() && rng.next_f32() < 0.65 {
                    let u_idx = (rng.next_u64() as usize) % umbrellas_here.len();
                    let (uc, ur) = umbrellas_here[u_idx];
                    let ang = rng.range(0.0, std::f32::consts::TAU);
                    let dist = rng.range(8.5, 20.0);
                    (uc + Vec2::new(ang.cos(), ang.sin() * 0.72) * dist, Some(ur))
                } else {
                    let cand = Vec2::new(
                        rng.range(area.min.x, area.max.x),
                        rng.range(area.min.y, area.max.y),
                    );
                    if !is_sonhos && !along_beach_keep(cand.x, &mut rng) {
                        continue;
                    }
                    (cand, None)
                };
                if !in_drawn_cell(set, p) || !area.contains(p) {
                    continue;
                }
                let (d_shore, d_sand) = shore.landward_m(p).unwrap_or((10.0, 10.0));
                if d_sand < 1.8 {
                    continue;
                }
                let cell = PERSON_CELLS[(rng.next_u64() as usize) % PERSON_CELLS.len()];
                let half = if matches!(cell, 5 | 10 | 14) {
                    Vec2::splat(rng.range(7.5, 9.2))
                } else {
                    Vec2::splat(rng.range(5.5, 6.8))
                };
                let rgb = if cell == 6 {
                    PERSON_TINTS[(rng.next_u64() as usize) % PERSON_TINTS.len()]
                } else {
                    [1.0; 3]
                };
                let rank = match parent_rank {
                    Some(pr) => (pr * 0.7 + rng.next_f32() * 0.3).clamp(0.0, 1.0),
                    None => rng.next_f32(),
                };
                spawned_p += 1;
                statics.push(StaticSlot {
                    pos: p,
                    half,
                    cell,
                    kind_tag: 1.0,
                    rgb,
                    flip_x: rng.next_f32() < 0.5,
                    rank,
                    parent_umbrella_rank: parent_rank,
                    d_shore_m: d_shore,
                    in_centro: season::is_centro_px(f64::from(p.x) - ox, f64::from(p.y) - oy),
                    is_sonhos,
                });
            }
        }

        // 4. Shoreline walkers along `shore.bin` runs inside drawn cells.
        let mut walkers: Vec<WalkerSlot> = Vec::with_capacity(MAX_WALKERS);
        let eligible_lines: Vec<usize> = shore
            .lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.total_m >= 80.0 && l.pts.iter().any(|p| in_drawn_cell(set, p.pos)))
            .map(|(idx, _)| idx)
            .collect();
        if !eligible_lines.is_empty() {
            let line_weights: Vec<f32> = eligible_lines
                .iter()
                .map(|&li| {
                    let l = &shore.lines[li];
                    let x0 = l.pts[0].pos.x;
                    let x1 = l.pts[l.pts.len() - 1].pos.x;
                    if x0 >= 50_000.0 && x1 <= 53_600.0 {
                        2.4 // Praia dos Sonhos shoreline
                    } else {
                        (l.total_m / 1000.0).sqrt().clamp(0.6, 3.2)
                    }
                })
                .collect();
            let w_sum: f32 = line_weights.iter().sum::<f32>().max(1e-6);
            for (k, &li) in eligible_lines.iter().enumerate() {
                let target_w = (((line_weights[k] / w_sum) * MAX_WALKERS as f32).round() as usize)
                    .min(MAX_WALKERS.saturating_sub(walkers.len()));
                let line = &shore.lines[li];
                let x0 = line.pts[0].pos.x;
                let x1 = line.pts[line.pts.len() - 1].pos.x;
                let is_sonhos = x0 >= 50_000.0 && x1 <= 53_600.0;
                for _ in 0..(target_w * 20) {
                    if walkers.len() >= MAX_WALKERS {
                        break;
                    }
                    if walkers.iter().filter(|w| w.line_idx == li).count() >= target_w {
                        break;
                    }
                    let s_center_m = rng.range(10.0, (line.total_m - 10.0).max(11.0));
                    let (pt, _) = shore.sample_line(li, s_center_m);
                    if !in_drawn_cell(set, pt.pos) {
                        continue;
                    }
                    walkers.push(WalkerSlot {
                        line_idx: li,
                        s_center_m,
                        half_span_m: rng.range(45.0, 180.0).min(line.total_m * 0.45),
                        speed_ms: rng.range(1.1, 1.6),
                        phase_s: rng.range(0.0, 600.0),
                        offset_m: rng.range(0.8, 3.0),
                        size_px: rng.range(6.2, 7.6),
                        rgb: PERSON_TINTS[(rng.next_u64() as usize) % PERSON_TINTS.len()],
                        rank: rng.next_f32(),
                        is_sonhos,
                    });
                }
            }
        }

        Self {
            date,
            statics,
            walkers,
        }
    }
}

// ---------------------------------------------------------------- mesh building & resource

#[derive(Resource)]
pub struct BeachLayer {
    initialized: bool,
    areas: Vec<BeachArea>,
    shore: Option<ShoreIndex>,
    beach_bounds: Option<Rect>,
    material: Handle<BeachMaterial>,
    static_entity: Entity,
    walker_entity: Entity,
    static_mesh: Handle<Mesh>,
    walker_mesh: Handle<Mesh>,
    plan: Option<DailyPlan>,
    last_cond_key: Option<(u64, u64, WeatherInput)>,
    cached_cond: Option<Conditions>,
    last_static_key: Option<(Date, u16, u16, u16, i16)>,
    last_walker_empty: bool,
    last_walker_frozen: Option<(Date, u16, i16)>,
    static_sonhos: usize,
    last_fade: BeachParams,
    atlas_loaded: bool,
    w_pos: Vec<[f32; 3]>,
    w_uv: Vec<[f32; 2]>,
    w_col: Vec<[f32; 4]>,
}

fn empty_mesh() -> Mesh {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, Vec::<[f32; 3]>::new());
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, Vec::<[f32; 2]>::new());
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, Vec::<[f32; 4]>::new());
    mesh.insert_indices(Indices::U32(Vec::new()));
    mesh
}

fn pack_beach_alpha(kind_tag: f32, corner_y: f32, foot_y: f32) -> f32 {
    let base = if kind_tag < 0.25 {
        0.0
    } else if kind_tag < 0.75 {
        0.35
    } else {
        0.70
    };
    let above = itaverso_shared::depth::sprite_above_ground_m(corner_y, foot_y).clamp(0.0, 25.0);
    base + above * 0.01
}

fn push_sprite_quad_verts(
    pos: &mut Vec<[f32; 3]>,
    uv: &mut Vec<[f32; 2]>,
    col: &mut Vec<[f32; 4]>,
    world: Vec2,
    half: Vec2,
    cell: u8,
    flip_x: bool,
    color: [f32; 4],
) {
    let tag_u = 4.0 * f32::from(cell);
    let (u0, u1) = if flip_x {
        (tag_u + 1.0, tag_u)
    } else {
        (tag_u, tag_u + 1.0)
    };
    let y_bot = world.y - half.y;
    let y_top = world.y + half.y;
    let a_bot = pack_beach_alpha(color[3], y_bot, world.y);
    let a_top = pack_beach_alpha(color[3], y_top, world.y);
    pos.extend_from_slice(&[
        [world.x - half.x, y_bot, 0.0],
        [world.x + half.x, y_bot, 0.0],
        [world.x + half.x, y_top, 0.0],
        [world.x - half.x, y_top, 0.0],
    ]);
    uv.extend_from_slice(&[[u0, 1.0], [u1, 1.0], [u1, 0.0], [u0, 0.0]]);
    col.extend_from_slice(&[
        [color[0], color[1], color[2], a_bot],
        [color[0], color[1], color[2], a_bot],
        [color[0], color[1], color[2], a_top],
        [color[0], color[1], color[2], a_top],
    ]);
}

fn write_mesh_in_place(mesh: &mut Mesh, pos: &[[f32; 3]], uv: &[[f32; 2]], col: &[[f32; 4]]) {
    if let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        p.clear();
        p.extend_from_slice(pos);
    }
    if let Some(VertexAttributeValues::Float32x2(u)) = mesh.attribute_mut(Mesh::ATTRIBUTE_UV_0) {
        u.clear();
        u.extend_from_slice(uv);
    }
    if let Some(VertexAttributeValues::Float32x4(c)) = mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR) {
        c.clear();
        c.extend_from_slice(col);
    }
    let quads = pos.len() / 4;
    let want_idx = quads * 6;
    if mesh.indices().map(|i| i.len()) != Some(want_idx) {
        if let Some(Indices::U32(idx)) = mesh.indices_mut() {
            idx.clear();
            idx.reserve(want_idx);
            for q in 0..quads as u32 {
                let b = q * 4;
                idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
            }
        } else {
            let mut idx = Vec::with_capacity(want_idx);
            for q in 0..quads as u32 {
                let b = q * 4;
                idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
            }
            mesh.insert_indices(Indices::U32(idx));
        }
    }
}

fn compute_beach_bounds(areas: &[BeachArea], shore: &ShoreIndex) -> Option<Rect> {
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for a in areas {
        min_x = min_x.min(a.min.x);
        max_x = max_x.max(a.max.x);
        min_y = min_y.min(-a.max.y);
        max_y = max_y.max(-a.min.y);
    }
    for l in &shore.lines {
        for p in &l.pts {
            min_x = min_x.min(p.pos.x);
            max_x = max_x.max(p.pos.x);
            min_y = min_y.min(-p.pos.y);
            max_y = max_y.max(-p.pos.y);
        }
    }
    if min_x.is_finite() && min_y.is_finite() {
        Some(Rect::new(min_x, min_y, max_x, max_y).inflate(128.0))
    } else {
        None
    }
}

fn rects_overlap(a: Rect, b: Rect) -> bool {
    a.min.x < b.max.x && b.min.x < a.max.x && a.min.y < b.max.y && b.min.y < a.max.y
}

pub fn fade_for_scale(scale: f32) -> BeachParams {
    BeachParams {
        fade: Vec4::new(
            1.0 - smoothstep(14.0, 22.0, scale),
            1.0 - smoothstep(11.0, 18.0, scale),
            1.0 - smoothstep(7.5, 13.5, scale),
            0.0,
        ),
        tint: Vec4::ONE,
    }
}

pub fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    occlusion: Res<OcclusionState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<BeachMaterial>>,
) {
    let material = materials.add(BeachMaterial {
        params: BeachParams {
            fade: Vec4::ONE,
            tint: Vec4::ONE,
        },
        atlas: images.add(crate::platform::blank_transparent_image()),
        depth: occlusion.target.clone(),
    });
    let static_mesh = meshes.add(empty_mesh());
    let walker_mesh = meshes.add(empty_mesh());
    let spawn_layer = |commands: &mut Commands, mesh: &Handle<Mesh>, z: f32| {
        commands
            .spawn((
                Mesh2d(mesh.clone()),
                MeshMaterial2d(material.clone()),
                Transform::from_xyz(0.0, 0.0, z),
                NoFrustumCulling,
                Visibility::Hidden,
            ))
            .id()
    };
    let static_entity = spawn_layer(&mut commands, &static_mesh, BEACH_STATIC_Z);
    let walker_entity = spawn_layer(&mut commands, &walker_mesh, BEACH_WALKER_Z);
    commands.insert_resource(BeachLayer {
        initialized: false,
        areas: Vec::new(),
        shore: None,
        beach_bounds: None,
        material,
        static_entity,
        walker_entity,
        static_mesh,
        walker_mesh,
        plan: None,
        last_cond_key: None,
        cached_cond: None,
        last_static_key: None,
        last_walker_empty: true,
        last_walker_frozen: None,
        static_sonhos: 0,
        last_fade: BeachParams {
            fade: Vec4::ONE,
            tint: Vec4::ONE,
        },
        atlas_loaded: false,
        w_pos: Vec::new(),
        w_uv: Vec::new(),
        w_col: Vec::new(),
    });
    commands.init_resource::<BeachStats>();
}

#[allow(clippy::too_many_arguments)]
pub fn update(
    time: Res<Time<Real>>,
    params: Res<Params>,
    tiles: Res<crate::tiles::TileCache>,
    assets: Res<AssetServer>,
    cam: Res<CamState>,
    set: Res<TileSet>,
    light: Res<Daylight>,
    store: Res<LiveStore>,
    sky: Res<SkyLayer>,
    tide: Res<TideLayer>,
    occlusion: Res<OcclusionState>,
    mut layer: ResMut<BeachLayer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<BeachMaterial>>,
    mut stats: ResMut<BeachStats>,
    mut q: Query<&mut Visibility>,
) {
    // Keep BeachMaterial.depth in sync even before first_full_sent so old targets aren't retained.
    if !tiles.first_full_sent {
        if materials
            .get(&layer.material)
            .is_some_and(|mat| mat.depth != occlusion.target)
            && let Some(mut mat) = materials.get_mut(&layer.material)
        {
            mat.depth = occlusion.target.clone();
        }
        return;
    }

    let layer = &mut *layer;
    if !layer.initialized {
        let areas = parse_beach_areas(BEACH_AREAS_BIN).unwrap_or_default();
        let shore = ShoreIndex::from_lines(tide::shared_shore(), &areas);
        layer.beach_bounds = compute_beach_bounds(&areas, &shore);
        layer.areas = areas;
        layer.shore = Some(shore);
        layer.initialized = true;
    }

    if !layer.atlas_loaded
        && let Some(mut mat) = materials.get_mut(&layer.material)
    {
        crate::platform::load_tiered_atlas(
            &assets,
            params.tier,
            true,
            &mut layer.atlas_loaded,
            "beach.png",
            "beach_low.png",
            &mut mat.atlas,
        );
    }

    let mut fade = fade_for_scale(cam.scale);
    fade.tint = Vec3::from(light.tint).extend(light.sun_factor);
    let depth_changed = materials
        .get(&layer.material)
        .is_some_and(|mat| mat.depth != occlusion.target);
    if (fade != layer.last_fade || depth_changed)
        && let Some(mut mat) = materials.get_mut(&layer.material)
    {
        if fade != layer.last_fade {
            mat.params = fade;
            layer.last_fade = fade;
        }
        if mat.depth != occlusion.target {
            mat.depth = occlusion.target.clone();
        }
    }

    let unix_s = if light.unix_s != 0.0 {
        light.unix_s
    } else {
        params
            .time
            .unwrap_or_else(|| crate::live::now_ms() / 1000.0)
    };
    let elev_deg = if light.unix_s != 0.0 {
        light.elevation_deg
    } else {
        sun::position(unix_s, daylight::TOWN.0, daylight::TOWN.1).elevation_deg
    };
    let weather = WeatherInput::from_sources(&sky, store.weather.as_ref());
    let cond_key = (unix_s.to_bits(), elev_deg.to_bits(), weather);
    let cond = if layer.last_cond_key == Some(cond_key)
        && let Some(cached) = layer.cached_cond
    {
        cached
    } else {
        let evaluated = Conditions::evaluate(unix_s, elev_deg, weather);
        layer.last_cond_key = Some(cond_key);
        layer.cached_cond = Some(evaluated);
        evaluated
    };

    let Some(shore) = layer.shore.as_ref() else {
        return;
    };
    if layer.plan.as_ref().is_none_or(|p| p.date != cond.date) {
        layer.plan = Some(DailyPlan::build(cond.date, &layer.areas, shore, &set));
        layer.last_static_key = None;
        layer.last_walker_frozen = None;
    }

    let tide_edge_m = tide
        .target
        .map_or(0.0, |_| tide::edge_m(tide.level).clamp(-12.0, 40.0));
    let tide_key = tide_edge_m.round() as i16;
    let quant = |v: f32| (v * 100.0).round() as u16;
    let static_key = (
        cond.date,
        quant(cond.people_share),
        quant(cond.umbrella_share),
        quant(cond.kiosk_share),
        tide_key,
    );

    let Some(plan) = layer.plan.as_ref() else {
        return;
    };

    if layer.last_static_key != Some(static_key) {
        layer.last_static_key = Some(static_key);
        let (mut kiosks, mut umbrellas, mut people, mut sonhos) = (0usize, 0usize, 0usize, 0usize);
        let mut pos = Vec::new();
        let mut uv = Vec::new();
        let mut col = Vec::new();

        for s in &plan.statics {
            if s.d_shore_m < tide_edge_m + 2.5 {
                continue;
            }
            if !static_slot_active(s, &cond) {
                continue;
            }
            if is_kiosk_cell(s.cell) {
                kiosks += 1;
            } else if is_umbrella_cell(s.cell) {
                umbrellas += 1;
            } else {
                people += 1;
            }
            if s.is_sonhos {
                sonhos += 1;
            }
            let world = Vec2::new(s.pos.x, -s.pos.y);
            push_sprite_quad_verts(
                &mut pos,
                &mut uv,
                &mut col,
                world,
                s.half,
                s.cell,
                s.flip_x,
                [s.rgb[0], s.rgb[1], s.rgb[2], s.kind_tag],
            );
        }
        if let Some(mut m) = meshes.get_mut(&layer.static_mesh) {
            write_mesh_in_place(&mut m, &pos, &uv, &col);
        }
        layer.static_sonhos = sonhos;
        stats.date = format!(
            "{:04}-{:02}-{:02}",
            cond.date.year, cond.date.month, cond.date.day
        );
        stats.crowd_factor = cond.crowd_factor;
        stats.people_share = cond.people_share;
        stats.umbrella_share = cond.umbrella_share;
        stats.kiosk_share = cond.kiosk_share;
        stats.kiosks = kiosks;
        stats.umbrellas = umbrellas;
        stats.people = people;
    }

    let beach_in_view = layer
        .beach_bounds
        .is_some_and(|b| rects_overlap(b, cam.view_rect().inflate(64.0 * cam.scale)));

    // Update shoreline walkers along the moving waterline (skipped when zoomed out or off-beach).
    let reduced = platform::reduced_motion();
    let walker_q = quant(cond.walker_share);
    let frozen_key = (cond.date, walker_q, tide_key);
    let walkers_visible = fade.fade.z > 0.01 && beach_in_view;
    let skip_walkers = !walkers_visible
        || (cond.walker_share <= 0.0 && layer.last_walker_empty)
        || (reduced && layer.last_walker_frozen == Some(frozen_key));

    if !skip_walkers {
        let sim_t = if reduced {
            0.0
        } else {
            time.elapsed_secs_f64() as f32
        };
        let mut walkers_drawn = 0usize;
        let mut walkers_sonhos = 0usize;
        layer.w_pos.clear();
        layer.w_uv.clear();
        layer.w_col.clear();
        let static_total = stats.kiosks + stats.umbrellas + stats.people;
        if cond.walker_share > 0.0 {
            for w in &plan.walkers {
                if w.rank >= cond.walker_share {
                    continue;
                }
                if static_total + walkers_drawn >= MAX_SPRITES {
                    break;
                }
                let line = &shore.lines[w.line_idx];
                let s_min = (w.s_center_m - w.half_span_m).max(4.0);
                let s_max = (w.s_center_m + w.half_span_m).min((line.total_m - 4.0).max(4.0));
                let span = (s_max - s_min).max(1.0);
                let dist = (sim_t * w.speed_ms + w.phase_s).rem_euclid(2.0 * span);
                let (s_m, dir) = if dist <= span {
                    (s_min + dist, 1.0f32)
                } else {
                    (s_max - (dist - span), -1.0f32)
                };
                let (pt, sand_entry_m) = shore.sample_line(w.line_idx, s_m);
                if !in_drawn_cell(&set, pt.pos) {
                    continue;
                }
                let tide_m = if tide.target.is_some() {
                    tide_edge_m.clamp(-12.0, pt.clamp_m)
                } else {
                    0.0
                };
                let land_m = (sand_entry_m.max(tide_m) + w.offset_m)
                    .min((sand_entry_m + 18.0).max(pt.clamp_m));
                let pyr = pt.pos + pt.normal * land_m;
                let stride = if reduced || ((sim_t * 2.4 + w.phase_s) as i32) & 1 == 0 {
                    CELL_WALKER_A
                } else {
                    CELL_WALKER_B
                };
                let flip_x = dir * (line.pts[line.pts.len() - 1].pos.x - line.pts[0].pos.x) < 0.0;
                walkers_drawn += 1;
                if w.is_sonhos {
                    walkers_sonhos += 1;
                }
                push_sprite_quad_verts(
                    &mut layer.w_pos,
                    &mut layer.w_uv,
                    &mut layer.w_col,
                    Vec2::new(pyr.x, -pyr.y),
                    Vec2::splat(w.size_px),
                    stride,
                    flip_x,
                    [w.rgb[0], w.rgb[1], w.rgb[2], 1.0],
                );
            }
        }
        if let Some(mut m) = meshes.get_mut(&layer.walker_mesh) {
            write_mesh_in_place(&mut m, &layer.w_pos, &layer.w_uv, &layer.w_col);
        }
        layer.last_walker_empty = walkers_drawn == 0;
        layer.last_walker_frozen = reduced.then_some(frozen_key);
        stats.walkers = walkers_drawn;
        stats.sonhos = layer.static_sonhos + walkers_sonhos;
    }
    stats.total = stats.kiosks + stats.umbrellas + stats.people + stats.walkers;

    let static_on =
        beach_in_view && stats.kiosks + stats.umbrellas + stats.people > 0 && fade.fade.x > 0.01;
    let walker_on = walkers_visible && stats.walkers > 0;
    for (e, on) in [
        (layer.static_entity, static_on),
        (layer.walker_entity, walker_on),
    ] {
        let v = if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if let Ok(mut vis) = q.get_mut(e)
            && *vis != v
        {
            *vis = v;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use itaverso_shared::pyramid::CANVAS_PX;

    fn brt_unix(y: i32, m: u8, d: u8, hh: i64, mm: i64) -> f64 {
        let days = sun::days_from_civil(y, u32::from(m), u32::from(d));
        (days * SECONDS_PER_DAY + hh * 3_600 + mm * 60 - BRT_OFFSET_S) as f64
    }

    fn full_tileset() -> TileSet {
        // z 0 tile + `# rect` spanning the full 106 x 22 map with base cover everywhere
        TileSet::parse("# rect 0 0 106 22\n# base 0 0 106 22\n0 0 0 test\n")
    }

    fn eval_counts(
        unix_s: f64,
        weather: WeatherInput,
        set: &TileSet,
    ) -> (usize, usize, usize, usize, usize) {
        let areas = parse_beach_areas(BEACH_AREAS_BIN).expect("beach_areas.bin parses");
        let shore = ShoreIndex::from_lines(tide::shared_shore(), &areas);
        let elev = sun::position(unix_s, daylight::TOWN.0, daylight::TOWN.1).elevation_deg;
        let cond = Conditions::evaluate(unix_s, elev, weather);
        let plan = DailyPlan::build(cond.date, &areas, &shore, set);
        let (mut kiosks, mut umbrellas, mut people, mut sonhos) = (0usize, 0usize, 0usize, 0usize);
        for s in &plan.statics {
            if !static_slot_active(s, &cond) {
                continue;
            }
            if is_kiosk_cell(s.cell) {
                kiosks += 1;
            } else if is_umbrella_cell(s.cell) {
                umbrellas += 1;
            } else {
                people += 1;
            }
            if s.is_sonhos {
                sonhos += 1;
            }
        }
        let mut walkers = 0usize;
        for w in &plan.walkers {
            if w.rank < cond.walker_share && kiosks + umbrellas + people + walkers < MAX_SPRITES {
                walkers += 1;
                if w.is_sonhos {
                    sonhos += 1;
                }
            }
        }
        (kiosks, umbrellas, people, walkers, sonhos)
    }

    #[test]
    fn beach_areas_asset_is_small_and_valid() {
        assert!(
            BEACH_AREAS_BIN.len() < 30_000,
            "{} B",
            BEACH_AREAS_BIN.len()
        );
        let head = BEACH_AREAS_BIN
            .split(|&b| b == 0)
            .next()
            .unwrap_or_default();
        assert!(
            String::from_utf8_lossy(head).contains("OpenStreetMap contributors, ODbL"),
            "ODbL credit missing"
        );
        let areas = parse_beach_areas(BEACH_AREAS_BIN).expect("beach_areas.bin parses");
        assert!(areas.len() >= 6, "{} areas", areas.len());
        assert!(
            areas.iter().any(BeachArea::is_sonhos),
            "Praia do Sonho missing"
        );
        assert!(
            areas.iter().any(|a| a.name == "Praia Cibratel"),
            "Praia Cibratel missing"
        );
        let (w, h) = (CANVAS_PX.0 as f32, CANVAS_PX.1 as f32);
        for a in &areas {
            assert!(a.outer.len() >= 3 && a.area_px2 > 0.0);
            assert!(a.min.x >= 0.0 && a.max.x <= w && a.min.y >= 0.0 && a.max.y <= h);
            for p in &a.outer {
                assert!((-0.1..=w + 0.1).contains(&p.x) && (-0.1..=h + 0.1).contains(&p.y));
            }
        }
    }

    #[test]
    fn bad_beach_assets_are_rejected() {
        assert!(parse_beach_areas(b"").is_none());
        assert!(parse_beach_areas(b"nope\n\0").is_none());
        let mut b = b"itaverso-beaches 1\n\0".to_vec();
        b.extend(1u32.to_le_bytes()); // count 1, truncated immediately
        assert!(parse_beach_areas(&b).is_none());
    }

    #[test]
    fn same_date_produces_identical_scatter() {
        let areas = parse_beach_areas(BEACH_AREAS_BIN).unwrap();
        let shore = ShoreIndex::from_lines(tide::shared_shore(), &areas);
        let set = full_tileset();
        let d = Date::new(2027, 1, 16);
        let a = DailyPlan::build(d, &areas, &shore, &set);
        let b = DailyPlan::build(d, &areas, &shore, &set);
        assert_eq!(a.statics.len(), b.statics.len());
        assert_eq!(a.walkers.len(), b.walkers.len());
        for (sa, sb) in a.statics.iter().zip(&b.statics) {
            assert_eq!(sa.pos, sb.pos);
            assert_eq!(sa.cell, sb.cell);
            assert_eq!(sa.rank, sb.rank);
        }
        let c = DailyPlan::build(Date::new(2027, 1, 17), &areas, &shore, &set);
        assert_ne!(a.statics[0].pos, c.statics[0].pos);
    }

    #[test]
    fn acceptance_jan_sunny_saturday_vs_june_rainy_tuesday() {
        let set = full_tileset();
        let jan_sat = brt_unix(2027, 1, 16, 12, 0);
        let (jk, ju, jp, jw, jsonhos) = eval_counts(jan_sat, WeatherInput::default(), &set);
        let jtotal = jk + ju + jp + jw;
        assert!(jk >= 10, "Jan Sat kiosks {jk}");
        assert!(ju >= 100, "Jan Sat umbrellas {ju}");
        assert!(jp >= 300, "Jan Sat people {jp}");
        assert!(jw >= 20, "Jan Sat walkers {jw}");
        assert!(
            jsonhos >= 100,
            "Praia dos Sonhos crowded on sunny Jan Sat ({jsonhos})"
        );
        assert!(jtotal <= MAX_SPRITES, "exceeds MAX_SPRITES: {jtotal}");

        let june_tue = brt_unix(2027, 6, 15, 12, 0);
        let rainy = WeatherInput {
            rain_mm_h: 4.0,
            wind_ms: 7.0,
            cloud_frac: 0.85,
            temp_c: Some(18.0),
        };
        let (rk, ru, rp, rw, rsonhos) = eval_counts(june_tue, rainy, &set);
        let rtotal = rk + ru + rp + rw;
        assert_eq!(rk, 0, "no kiosks on rainy June Tuesday");
        assert_eq!(ru, 0, "no umbrellas in rain");
        assert!(
            rtotal <= 25,
            "almost nobody across all beaches in rain ({rtotal})"
        );
        assert!(
            rsonhos <= 5,
            "almost nobody on Praia dos Sonhos in rain ({rsonhos})"
        );
        assert!(
            jsonhos > rsonhos * 20,
            "Jan Sat ({jsonhos}) >> June rainy Tue ({rsonhos})"
        );
    }

    #[test]
    fn night_is_empty_and_peak_stays_within_budget() {
        let set = full_tileset();
        let night = brt_unix(2027, 1, 16, 22, 0);
        let (nk, nu, np, nw, _) = eval_counts(night, WeatherInput::default(), &set);
        assert_eq!(nk + nu + np + nw, 0, "beaches must be empty at night");

        // Carnaval peak sunny midday
        let peak = brt_unix(2027, 2, 9, 12, 30);
        let (pk, pu, pp, pw, _) = eval_counts(peak, WeatherInput::default(), &set);
        assert!(pk + pu + pp + pw <= MAX_SPRITES);
        assert!(pk + pu + pp + pw >= 800);
    }

    #[test]
    fn kiosks_open_in_season_and_weekends_only_and_umbrellas_require_sun() {
        let may_tue = brt_unix(2027, 5, 11, 12, 0);
        let may_sat = brt_unix(2027, 5, 15, 12, 0);
        let jan_tue = brt_unix(2027, 1, 12, 12, 0);
        let sunny = WeatherInput::default();
        let c_may_tue = Conditions::evaluate(may_tue, 45.0, sunny);
        let c_may_sat = Conditions::evaluate(may_sat, 45.0, sunny);
        let c_jan_tue = Conditions::evaluate(jan_tue, 85.0, sunny);
        assert_eq!(
            c_may_tue.kiosk_share, 0.0,
            "off-season weekday kiosks closed"
        );
        assert!(c_may_sat.kiosk_share > 0.4, "weekend kiosks open");
        assert!(c_jan_tue.kiosk_share > 0.6, "summer season kiosks open");

        let cloudy = WeatherInput {
            cloud_frac: 0.9,
            ..sunny
        };
        let windy = WeatherInput {
            wind_ms: 11.0,
            ..sunny
        };
        assert_eq!(
            Conditions::evaluate(jan_tue, 85.0, cloudy).umbrella_share,
            0.0
        );
        assert_eq!(
            Conditions::evaluate(jan_tue, 85.0, windy).umbrella_share,
            0.0
        );
        assert!(Conditions::evaluate(jan_tue, 85.0, sunny).umbrella_share > 0.5);
    }

    #[test]
    fn undrawn_cells_receive_zero_sprites() {
        // Only cell (0, 0) drawn (inland Matriz, no beach) -> 0 sprites
        let inland_only = TileSet::parse("# rect 0 0 106 22\n# base 64 17 65 18\n0 0 0 test\n");
        let jan_sat = brt_unix(2027, 1, 16, 12, 0);
        let (k, u, p, w, _) = eval_counts(jan_sat, WeatherInput::default(), &inland_only);
        assert_eq!(k + u + p + w, 0);
    }

    #[test]
    fn beach_atlas_partition_covers_all_16_cells() {
        for cell in 0..16u8 {
            let k = is_kiosk_cell(cell);
            let u = is_umbrella_cell(cell);
            let p = is_person_cell(cell);
            let w = cell == CELL_WALKER_A || cell == CELL_WALKER_B;
            let count = usize::from(k) + usize::from(u) + usize::from(p) + usize::from(w);
            assert_eq!(count, 1, "cell {cell} must belong to exactly one category");
        }
        assert!(KIOSK_CELLS.iter().all(|&c| is_kiosk_cell(c)));
        assert!(UMBRELLA_CELLS.iter().all(|&c| is_umbrella_cell(c)));
        assert!(PERSON_CELLS.iter().all(|&c| is_person_cell(c)));
    }

    #[test]
    fn slab_index_contains_matches_full_ring_scan() {
        let areas = parse_beach_areas(BEACH_AREAS_BIN).expect("beach_areas.bin parses");
        let mut rng = Rng::from_seed(0xBEEF_CAFE_1234_5678);
        for area in &areas {
            let brute = |p: Vec2| -> bool {
                if p.x < area.min.x || p.x > area.max.x || p.y < area.min.y || p.y > area.max.y {
                    return false;
                }
                in_ring(p, &area.outer) && !area.holes.iter().any(|h| in_ring(p, h))
            };
            // Random points inside and slightly outside bbox, plus vertices and midpoints
            for _ in 0..500 {
                let p = Vec2::new(
                    rng.range(area.min.x - 10.0, area.max.x + 10.0),
                    rng.range(area.min.y - 10.0, area.max.y + 10.0),
                );
                assert_eq!(
                    area.contains(p),
                    brute(p),
                    "mismatch at {p:?} in {}",
                    area.name
                );
            }
            for w in area.outer.windows(2) {
                let mid = (w[0] + w[1]) * 0.5;
                for d in [
                    Vec2::ZERO,
                    Vec2::new(0.0, 0.01),
                    Vec2::new(0.0, -0.01),
                    Vec2::new(0.5, 0.0),
                ] {
                    let p = mid + d;
                    assert_eq!(
                        area.contains(p),
                        brute(p),
                        "edge mismatch at {p:?} in {}",
                        area.name
                    );
                }
            }
        }
    }
}
