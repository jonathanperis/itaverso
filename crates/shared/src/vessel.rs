//! How the viewer draws and filters live vessels (#57): AIS ship-type sprite groups,
//! stationary status (`at anchor` / `moored`), and the OSM land/water mask (`water.bin`).

/// AIS navigational status codes (ITU-R M.1371 table 45) that are stationary.
pub const NAV_AT_ANCHOR: u8 = 1;
pub const NAV_MOORED: u8 = 5;

/// Whether `nav_status` represents a stationary vessel (at anchor or moored): no drift motion
/// and no wake.
pub fn is_stationary(nav_status: u8) -> bool {
    matches!(nav_status, NAV_AT_ANCHOR | NAV_MOORED)
}

/// The 7 sprite groups, in atlas order (`ships.png` cell `i` is `ALL[i]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    /// AIS 30.
    Fishing,
    /// AIS 36–37.
    Sailing,
    /// AIS 31–32, 50–59.
    Tug,
    /// AIS 60–69.
    Passenger,
    /// AIS 70–79.
    Cargo,
    /// AIS 80–89.
    Tanker,
    /// Any other or unknown AIS ship type.
    Other,
}

impl Group {
    pub const ALL: [Group; 7] = [
        Group::Fishing,
        Group::Sailing,
        Group::Tug,
        Group::Passenger,
        Group::Cargo,
        Group::Tanker,
        Group::Other,
    ];

    /// The cell in the ship atlas (`ships.png`).
    pub fn cell(self) -> usize {
        self as usize
    }

    /// The key the shell's panel uses for the group's label (`places.js`).
    pub fn key(self) -> &'static str {
        match self {
            Group::Fishing => "fishing",
            Group::Sailing => "sailing",
            Group::Tug => "tug",
            Group::Passenger => "passenger",
            Group::Cargo => "cargo",
            Group::Tanker => "tanker",
            Group::Other => "other",
        }
    }

    /// Relative sprite length (`1.0` = base size): commercial cargo ships and tankers draw
    /// larger than fishing boats and sailboats so the vessel type reads at a glance.
    pub fn size(self) -> f32 {
        match self {
            Group::Fishing => 0.85,
            Group::Sailing => 0.80,
            Group::Tug => 0.85,
            Group::Passenger => 1.15,
            Group::Cargo => 1.30,
            Group::Tanker => 1.35,
            Group::Other => 0.85,
        }
    }
}

/// Maps an ITU-R M.1371 AIS ship type code (0–99+) to its sprite group.
pub fn group_of(ship_type: u8) -> Group {
    match ship_type {
        30 => Group::Fishing,
        36..=37 => Group::Sailing,
        31..=32 | 50..=59 => Group::Tug,
        60..=69 => Group::Passenger,
        70..=79 => Group::Cargo,
        80..=89 => Group::Tanker,
        _ => Group::Other,
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Poly {
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
    pts: Vec<[f32; 2]>,
}

impl Poly {
    fn from_pts(pts: Vec<[f32; 2]>) -> Self {
        let (mut min_x, mut max_x) = (f32::INFINITY, f32::NEG_INFINITY);
        let (mut min_y, mut max_y) = (f32::INFINITY, f32::NEG_INFINITY);
        for &[x, y] in &pts {
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
        Self {
            min_x,
            max_x,
            min_y,
            max_y,
            pts,
        }
    }
}

/// OSM land/water mask (`data/water.bin`, built by `pipeline/build_water.mjs`) in deepest-level
/// canvas px (`docs/grid.md`). Matches `pipeline/osmwater.mjs`: seaward of the mainland coastline
/// (excluding closed island rings) or inside OSM river/estuary polygons.
#[derive(Clone, Debug, Default)]
pub struct WaterMask {
    coast_min_x: f32,
    coast_max_x: f32,
    coast: Vec<Poly>,
    river: Vec<Poly>,
}

fn read_u32(r: &mut &[u8]) -> Option<u32> {
    let (a, b) = r.split_first_chunk::<4>()?;
    *r = b;
    Some(u32::from_le_bytes(*a))
}

fn read_polys(r: &mut &[u8], min_pts: usize) -> Option<Vec<Poly>> {
    let n = read_u32(r)? as usize;
    let mut out = Vec::with_capacity(n.min(1024));
    for _ in 0..n {
        let m = read_u32(r)? as usize;
        let byte_len = m.checked_mul(8)?;
        if m < min_pts || r.len() < byte_len {
            return None;
        }
        let mut pts = Vec::with_capacity(m);
        for c in r[..byte_len].as_chunks::<8>().0 {
            let x = f32::from_le_bytes([c[0], c[1], c[2], c[3]]);
            let y = f32::from_le_bytes([c[4], c[5], c[6], c[7]]);
            if !x.is_finite() || !y.is_finite() {
                return None;
            }
            pts.push([x, y]);
        }
        *r = &r[byte_len..];
        out.push(Poly::from_pts(pts));
    }
    Some(out)
}

/// Parses `data/water.bin` (`itaverso-water 1` header ending in `\n\0`). Returns `None` if malformed.
pub fn parse_water(bytes: &[u8]) -> Option<WaterMask> {
    let head = bytes.windows(2).position(|w| w == b"\n\0")?;
    if !bytes.starts_with(b"itaverso-water 1\n") {
        return None;
    }
    let mut rest = &bytes[head + 2..];
    let coast = read_polys(&mut rest, 2)?;
    let river = read_polys(&mut rest, 4)?;
    if !rest.is_empty() {
        return None;
    }
    let coast_min_x = coast.iter().map(|p| p.min_x).fold(f32::INFINITY, f32::min);
    let coast_max_x = coast
        .iter()
        .map(|p| p.max_x)
        .fold(f32::NEG_INFINITY, f32::max);
    Some(WaterMask {
        coast_min_x,
        coast_max_x,
        coast,
        river,
    })
}

impl WaterMask {
    /// Whether canvas point `(x, y)` lies on OSM sea or river/estuary water (not land or islands).
    pub fn is_water(&self, x: f32, y: f32) -> bool {
        if !x.is_finite() || !y.is_finite() {
            return false;
        }
        self.is_sea(x, y) || self.is_river(x, y)
    }

    fn is_sea(&self, x: f32, y: f32) -> bool {
        if self.coast.is_empty() || x < self.coast_min_x || x > self.coast_max_x {
            return false;
        }
        // Start from open sea below the map; each coastline crossing below `y` flips parity.
        let mut sea = true;
        for c in &self.coast {
            if x < c.min_x || x > c.max_x || y > c.max_y {
                continue;
            }
            for w in c.pts.windows(2) {
                let ([ax, ay], [bx, by]) = (w[0], w[1]);
                if (ax > x) != (bx > x) {
                    let yc = ay + (x - ax) * (by - ay) / (bx - ax);
                    if yc > y {
                        sea = !sea;
                    }
                }
            }
        }
        sea
    }

    fn is_river(&self, x: f32, y: f32) -> bool {
        let mut inside = false;
        for r in &self.river {
            if x < r.min_x || x > r.max_x || y < r.min_y || y > r.max_y {
                continue;
            }
            for w in r.pts.windows(2) {
                let ([ax, ay], [bx, by]) = (w[0], w[1]);
                if (ay > y) != (by > y) && x < ax + (y - ay) * (bx - ax) / (by - ay) {
                    inside = !inside;
                }
            }
        }
        inside
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{LonLat, lonlat_to_px};

    const WATER_BIN: &[u8] = include_bytes!("../../viewer/data/water.bin");

    #[test]
    fn ais_ship_types_map_to_all_seven_groups() {
        assert_eq!(group_of(30), Group::Fishing);
        assert_eq!(group_of(36), Group::Sailing);
        assert_eq!(group_of(37), Group::Sailing);
        for t in [31, 32, 50, 52, 55, 59] {
            assert_eq!(group_of(t), Group::Tug, "tug/service {t}");
        }
        for t in 60..=69 {
            assert_eq!(group_of(t), Group::Passenger, "passenger {t}");
        }
        for t in 70..=79 {
            assert_eq!(group_of(t), Group::Cargo, "cargo {t}");
        }
        for t in 80..=89 {
            assert_eq!(group_of(t), Group::Tanker, "tanker {t}");
        }
        for t in [0, 1, 29, 33, 35, 38, 40, 49, 90, 99, 255] {
            assert_eq!(group_of(t), Group::Other, "other {t}");
        }
        for (i, g) in Group::ALL.iter().enumerate() {
            assert_eq!(g.cell(), i);
        }
    }

    #[test]
    fn stationary_nav_status_matches_anchor_and_moored() {
        assert!(is_stationary(1));
        assert!(is_stationary(5));
        for s in [0, 2, 3, 4, 6, 7, 8, 15] {
            assert!(!is_stationary(s), "status {s} should not be stationary");
        }
    }

    #[test]
    fn water_mask_distinguishes_sea_river_land_and_islands() {
        assert!(WATER_BIN.len() < 20_000, "{} B", WATER_BIN.len());
        let head = WATER_BIN.split(|&b| b == 0).next().unwrap_or_default();
        assert!(
            String::from_utf8_lossy(head).contains("OpenStreetMap contributors, ODbL"),
            "ODbL credit in the header"
        );
        let mask = parse_water(WATER_BIN).expect("water.bin parses");
        // Igreja Matriz (land)
        assert!(!mask.is_water(0.0, 0.0));
        // Inland airfield (SDIM)
        let (ax, ay) = lonlat_to_px(LonLat::new(-46.7906, -24.1597, 0.0));
        assert!(!mask.is_water(ax as f32, ay as f32));
        // Ilha das Cabras (island off Praia dos Sonhos, x ~ -3880, y ~ 2450)
        assert!(!mask.is_water(-3880.0, 2450.0));
        // Off the Matriz at sea (demo fishing & anchored)
        let (fx, fy) = lonlat_to_px(LonLat::new(-46.78233, -24.19316, 0.0));
        assert!(mask.is_water(fx as f32, fy as f32));
        let (sx, sy) = lonlat_to_px(LonLat::new(-46.80347, -24.20472, 0.0));
        assert!(mask.is_water(sx as f32, sy as f32));
        // Rio Itanhaém estuary (inside ring 2)
        assert!(mask.is_water(-2800.0, -4500.0));
        // Far out of bounds & NaN
        assert!(!mask.is_water(-500_000.0, 3000.0));
        assert!(!mask.is_water(f32::NAN, 0.0));
    }

    #[test]
    fn bad_water_assets_are_rejected() {
        assert!(parse_water(b"").is_none());
        assert!(parse_water(b"nope\n\0").is_none());
        let mut b = b"itaverso-water 1\nx\n\0".to_vec();
        b.extend(1u32.to_le_bytes()); // 1 coast poly
        b.extend(2u32.to_le_bytes()); // 2 points
        b.extend([0u8; 8]); // truncated point
        assert!(parse_water(&b).is_none());
        b.extend([0u8; 8]);
        b.extend(0u32.to_le_bytes()); // 0 river rings
        assert!(parse_water(&b).is_some());
        b.push(0); // trailing junk
        assert!(parse_water(&b).is_none());
    }

    #[test]
    fn overflow_point_counts_are_rejected_without_allocating() {
        for bad_m in [0x2000_0000u32, 0x4000_0000u32, u32::MAX / 8 + 1, u32::MAX] {
            let mut b = b"itaverso-water 1\nx\n\0".to_vec();
            b.extend(1u32.to_le_bytes()); // 1 coast poly
            b.extend(bad_m.to_le_bytes()); // overflows m * 8 on 32-bit wasm32
            b.extend([0u8; 16]);
            assert!(parse_water(&b).is_none(), "m={bad_m:#x}");
        }
    }
}
