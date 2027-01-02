//! Clouds ingestor (#54): a coarse cloud / fog mask over the map box from GOES-East (GOES-19)
//! imagery served by NASA GIBS (survey #23, `docs/research/clouds-gibs.md`). Free, no key.
//!
//! Every [`INTERVAL`], for each of two layers ([`Layer::Band13`], the main source, and
//! [`Layer::GeoColor`], a low-cloud / fog hint):
//!
//! 1. one WMTS `DescribeDomains` call lists the image times of the last [`LOOKBACK`];
//! 2. at most one WMS `GetMap` crop of the box ([`COLS`] × [`ROWS`] px, 0.5–5 KB) is fetched, at an
//!    explicit `TIME`: the newest listed time that is newer than the image held, was already
//!    listed one cycle earlier (WMS serves a time some minutes after WMTS lists it; until then
//!    it answers an 88-byte transparent PNG; right after start, [`FIRST_SETTLE`] older than the
//!    newest), and did not come back empty in the last [`EMPTY_RETRY_AFTER`]. GIBS' `default` time is never used: it is not monotonic.
//!
//! So at most 2 × 144 crops a day. An empty or failed crop keeps the previous image; the mask is
//! dropped only once its image is older than [`KEEP_FOR`]. The mask rides on the global `Weather`
//! entity ([`crate::weather::Sky`]), blended there with Open-Meteo's temperature (the clear-sky
//! reference for the infrared) and visibility (fog that a 1–2 km pixel misses).
//!
//! Credit (About sheet, with the cloud layer #60): "Nuvens: NASA GIBS / NOAA GOES-19 (GeoColor:
//! NOAA/NESDIS/STAR)".

mod palette_ir;

use std::{
    collections::{BTreeSet, HashMap},
    fmt::Write as _,
    future::Future,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::Duration,
};

use itaverso_proto::live::{CloudMask, LonLatBox};
use itaverso_shared::{daylight, sun};
use tokio::sync::watch;
use tracing::{debug, warn};

use crate::{
    feed::{Feed, Feeds, read_body_capped, truncate_error},
    weather::Sky,
};

pub const GIBS: &str = "https://gibs.earthdata.nasa.gov";

/// Maximum HTTP response body size accepted from GIBS (XML or PNG crop, 512 KiB).
pub const MAX_BODY_BYTES: usize = 512 * 1024;
/// Maximum total timestamps accepted in one `DescribeDomains` answer.
pub const MAX_DOMAIN_TIMES: usize = 2048;
/// Maximum decoded PNG pixel count (`512 × 512`) to block decompression bombs.
pub const MAX_PNG_PIXELS: usize = 512 * 512;
/// Maximum memory allocated by the PNG decoder (`2 MiB`).
pub const MAX_PNG_DECODER_BYTES: usize = 2 * 1024 * 1024;

/// The map box (degrees): the same box as the base map.
pub const WEST: f64 = -47.10;
pub const SOUTH: f64 = -24.35;
pub const EAST: f64 = -46.55;
pub const NORTH: f64 = -23.95;
/// Mask grid: about 1.1 km × 1.1 km cells (GeoColor's native 1 km; Band 13's 2 km pixels are
/// repeated).
pub const COLS: u16 = 50;
pub const ROWS: u16 = 40;

/// GOES-East scans the full disk every 10 min.
pub const INTERVAL: Duration = Duration::from_secs(10 * 60);
/// How far back `DescribeDomains` looks.
pub const LOOKBACK: Duration = Duration::from_secs(3 * 3600);
/// A time that came back empty is not asked for again before this.
pub const EMPTY_RETRY_AFTER: Duration = Duration::from_secs(20 * 60);
/// The mask is dropped once its Band 13 image is older than this.
pub const KEEP_FOR: Duration = Duration::from_secs(3 * 3600);
/// GeoColor is only blended in when its image is at most this far from the Band 13 one.
pub const GEOCOLOR_MAX_SKEW: Duration = Duration::from_secs(2 * 3600);
/// On the first cycle, the newest time at least this much older than the newest listed one is
/// asked for (GIBS lists images in pairs, 20 min apart).
pub const FIRST_SETTLE: Duration = Duration::from_secs(20 * 60);
pub const TIMEOUT: Duration = Duration::from_secs(30);

/// Clear-sky reference for the infrared when Open-Meteo has no temperature, °C.
pub const DEFAULT_SURFACE_C: f32 = 22.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Layer {
    /// Clean infrared, 10.3 µm, 2 km: cloud-top temperature, day and night.
    Band13,
    /// True colour by day; by night low liquid clouds / fog in light blue. 1 km.
    GeoColor,
}

impl Layer {
    pub const ALL: [Self; 2] = [Self::Band13, Self::GeoColor];

    pub fn id(self) -> &'static str {
        match self {
            Self::Band13 => "GOES-East_ABI_Band13_Clean_Infrared",
            Self::GeoColor => "GOES-East_ABI_GeoColor",
        }
    }

    /// The EPSG:4326 tile matrix set, for `DescribeDomains`.
    fn matrix_set(self) -> &'static str {
        match self {
            Self::Band13 => "2km",
            Self::GeoColor => "1km",
        }
    }

    /// Feed name in `/metrics` (`itaverso_feed_*{feed=…}`).
    pub fn feed_name(self) -> &'static str {
        match self {
            Self::Band13 => "gibs_band13",
            Self::GeoColor => "gibs_geocolor",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Band13 => "band13",
            Self::GeoColor => "geocolor",
        }
    }
}

// ---------------------------------------------------------------------------------------------
// URLs and times
// ---------------------------------------------------------------------------------------------

/// `YYYY-MM-DDTHH:MM:SSZ` for Unix ms (whole seconds).
pub fn iso(ms: u64) -> String {
    let s = (ms / 1000) as i64;
    let (days, rem) = (s.div_euclid(86_400), s.rem_euclid(86_400));
    // civil_from_days (H. Hinnant), the inverse of sun::days_from_civil
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem / 60 % 60,
        rem % 60
    )
}

fn parse_iso(s: &str) -> Option<u64> {
    let s = s.trim();
    // A bare date (a daily layer) is midnight UTC.
    let full = if s.len() == 10 {
        format!("{s}T00:00:00Z")
    } else {
        s.to_owned()
    };
    // parse_time reads a time without an offset as Itanhaém's; GIBS always says Z.
    if !full.ends_with('Z') {
        return None;
    }
    let secs = daylight::parse_time(&full)?;
    (secs >= 0.0).then(|| (secs * 1000.0).round() as u64)
}

/// `PT10M`, `PT1H`, `PT30S`, `P1D` → ms.
fn parse_period(s: &str) -> Option<u64> {
    let (n, unit) = if let Some(t) = s.strip_prefix("PT") {
        let unit = t.chars().last()?;
        (t.strip_suffix(unit)?.parse::<u64>().ok()?, unit)
    } else {
        let t = s.strip_prefix('P')?.strip_suffix('D')?;
        (t.parse::<u64>().ok()?, 'D')
    };
    let unit_ms = match unit {
        'S' => 1000,
        'M' => 60_000,
        'H' => 3_600_000,
        'D' => 86_400_000,
        _ => return None,
    };
    n.checked_mul(unit_ms).filter(|&p| p > 0)
}

/// The WMTS `DescribeDomains` call: image times of `layer` between `start_ms` and `end_ms`.
pub fn describe_domains_url(layer: Layer, start_ms: u64, end_ms: u64) -> String {
    format!(
        "{GIBS}/wmts/epsg4326/best/wmts.cgi?SERVICE=WMTS&REQUEST=DescribeDomains&VERSION=1.0.0\
         &LAYER={}&TILEMATRIXSET={}&TIME={}/{}",
        layer.id(),
        layer.matrix_set(),
        iso(start_ms),
        iso(end_ms)
    )
}

/// The WMS `GetMap` crop of the map box at an explicit image time.
pub fn getmap_url(layer: Layer, time_ms: u64) -> String {
    // WMS 1.3.0 with EPSG:4326 takes the box as lat,lon.
    format!(
        "{GIBS}/wms/epsg4326/best/wms.cgi?SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS={}\
         &STYLES=&CRS=EPSG:4326&BBOX={SOUTH},{WEST},{NORTH},{EAST}&WIDTH={COLS}&HEIGHT={ROWS}\
         &FORMAT=image/png&TIME={}",
        layer.id(),
        iso(time_ms)
    )
}

/// The image times (Unix ms, ascending) in a `DescribeDomains` answer. The domain is a comma
/// list of `start/end/period` ranges and single times.
pub fn parse_domains(xml: &str) -> Result<Vec<u64>, String> {
    let domain = xml
        .split_once("<Domain>")
        .and_then(|(_, rest)| rest.split_once("</Domain>"))
        .map(|(d, _)| d.trim())
        .ok_or_else(|| {
            if xml.contains("ExceptionReport") || xml.contains("ServiceException") {
                format!(
                    "GIBS exception: {}",
                    xml.chars().take(200).collect::<String>()
                )
            } else {
                "DescribeDomains answer has no <Domain>".to_owned()
            }
        })?;
    let mut out = BTreeSet::new();
    for part in domain.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let bits: Vec<_> = part.split('/').collect();
        let bad = || format!("bad time domain item {part:?}");
        match bits.as_slice() {
            [t] => {
                let ts = parse_iso(t).ok_or_else(bad)?;
                if !out.contains(&ts) && out.len() >= MAX_DOMAIN_TIMES {
                    return Err(format!(
                        "too many time domain entries (> {MAX_DOMAIN_TIMES})"
                    ));
                }
                out.insert(ts);
            }
            [a, b, p] => {
                let (a, b, p) = (
                    parse_iso(a).ok_or_else(bad)?,
                    parse_iso(b).ok_or_else(bad)?,
                    parse_period(p).ok_or_else(bad)?,
                );
                if b < a {
                    return Err(bad());
                }
                let steps = (b - a) / p;
                // 3 h at 10 min is 19 times; refuse anything absurd across ranges as well.
                if steps > MAX_DOMAIN_TIMES as u64 {
                    return Err(format!(
                        "too many time domain entries (> {MAX_DOMAIN_TIMES})"
                    ));
                }
                for i in 0..=steps {
                    let ts = a + i * p;
                    if !out.contains(&ts) && out.len() >= MAX_DOMAIN_TIMES {
                        return Err(format!(
                            "too many time domain entries (> {MAX_DOMAIN_TIMES})"
                        ));
                    }
                    out.insert(ts);
                }
            }
            _ => return Err(bad()),
        }
    }
    Ok(out.into_iter().collect())
}

// ---------------------------------------------------------------------------------------------
// Pixels
// ---------------------------------------------------------------------------------------------

/// A decoded image, RGBA8, row-major.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

impl Image {
    pub fn pixel(&self, x: usize, y: usize) -> [u8; 4] {
        let i = (y * self.width + x) * 4;
        [
            self.rgba[i],
            self.rgba[i + 1],
            self.rgba[i + 2],
            self.rgba[i + 3],
        ]
    }

    /// No pixel is opaque: what GIBS sends for a time it does not serve (yet).
    pub fn is_empty(&self) -> bool {
        self.rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 0)
    }

    /// The colour under each mask cell's centre (row-major, north first), `None` where the image
    /// is transparent or `to_px` falls outside it. `to_px` maps (lon, lat) to image px.
    pub fn cells(&self, to_px: impl Fn(f64, f64) -> (f64, f64)) -> Vec<Option<[u8; 3]>> {
        let mut out = Vec::with_capacity(usize::from(COLS) * usize::from(ROWS));
        for row in 0..ROWS {
            for col in 0..COLS {
                let (lon, lat) = cell_centre(col, row);
                let (x, y) = to_px(lon, lat);
                let inside =
                    x >= 0.0 && y >= 0.0 && (x as usize) < self.width && (y as usize) < self.height;
                out.push(
                    inside
                        .then(|| self.pixel(x as usize, y as usize))
                        .and_then(|[r, g, b, a]| (a > 0).then_some([r, g, b])),
                );
            }
        }
        out
    }

    /// The cells of a WMS crop of exactly the map box (any size).
    pub fn crop_cells(&self) -> Vec<Option<[u8; 3]>> {
        let (w, h) = (self.width as f64, self.height as f64);
        self.cells(|lon, lat| {
            (
                (lon - WEST) / (EAST - WEST) * w,
                (NORTH - lat) / (NORTH - SOUTH) * h,
            )
        })
    }
}

/// Decodes a PNG (any colour type or depth) to RGBA8, capping dimensions to [`MAX_PNG_PIXELS`]
/// and decoder memory to [`MAX_PNG_DECODER_BYTES`].
pub fn decode_png(bytes: &[u8]) -> Result<Image, String> {
    let limits = png::Limits {
        bytes: MAX_PNG_DECODER_BYTES,
    };
    let mut dec = png::Decoder::new_with_limits(std::io::Cursor::new(bytes), limits);
    dec.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = dec.read_info().map_err(|e| format!("not a PNG: {e}"))?;
    let (width, height) = (reader.info().width as usize, reader.info().height as usize);
    let pixels = width
        .checked_mul(height)
        .ok_or_else(|| format!("PNG size {width}×{height}"))?;
    if width == 0 || height == 0 || pixels > MAX_PNG_PIXELS {
        return Err(format!("PNG size {width}×{height}"));
    }
    let expected_rgba = pixels
        .checked_mul(4)
        .ok_or_else(|| format!("PNG size {width}×{height}"))?;
    let out_size = reader
        .output_buffer_size()
        .filter(|&sz| sz <= MAX_PNG_DECODER_BYTES)
        .ok_or("PNG too large")?;
    let mut buf = vec![0; out_size];
    let frame = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("bad PNG: {e}"))?;
    buf.truncate(frame.buffer_size());
    let rgba = match frame.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[r, g, b]| [r, g, b, 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => buf
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[g, a]| [g, g, g, a])
            .collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err("indexed PNG not expanded".into()),
    };
    if rgba.len() != expected_rgba {
        return Err("PNG buffer size mismatch".into());
    }
    Ok(Image {
        width,
        height,
        rgba,
    })
}

/// Lon/lat of a mask cell's centre.
pub fn cell_centre(col: u16, row: u16) -> (f64, f64) {
    (
        WEST + (f64::from(col) + 0.5) / f64::from(COLS) * (EAST - WEST),
        NORTH - (f64::from(row) + 0.5) / f64::from(ROWS) * (NORTH - SOUTH),
    )
}

const LUT_SIDE: usize = 32;
const LUT_SHIFT: u8 = 3;
const LUT_CUBE_SIZE: i32 = 1 << LUT_SHIFT;

struct IrLut {
    /// Exact temperature (°C) for every greyscale `[v, v, v]` pixel (`v in 0..=255`).
    grey: [f32; 256],
    /// Precomputed temperature (°C) for each entry of `IR_PALETTE`.
    palette_c: [f32; palette_ir::IR_PALETTE.len()],
    /// Per `32×32×32` cube (`8×8×8` RGB box): `< 237` is the unique winning palette index for the
    /// entire cube; `>= 237` indexes `ranges[tag - 237]` in `candidates`.
    cells: Box<[u16; LUT_SIDE * LUT_SIDE * LUT_SIDE]>,
    ranges: Vec<(u32, u16)>,
    candidates: Vec<u8>,
}

static IR_LUT: OnceLock<IrLut> = OnceLock::new();

#[inline]
fn rgb_dist_sq(a: [u8; 3], b: [u8; 3]) -> u32 {
    let dr = i32::from(a[0]) - i32::from(b[0]);
    let dg = i32::from(a[1]) - i32::from(b[1]);
    let db = i32::from(a[2]) - i32::from(b[2]);
    (dr * dr + dg * dg + db * db) as u32
}

fn nearest_palette_idx(rgb: [u8; 3]) -> usize {
    palette_ir::IR_PALETTE
        .iter()
        .enumerate()
        .min_by_key(|(_, (c, _))| rgb_dist_sq(*c, rgb))
        .expect("the palette is not empty")
        .0
}

fn ref_warm_grey(v: u8) -> Option<f32> {
    let ramp = || {
        palette_ir::IR_PALETTE
            .iter()
            .filter(|(c, t)| c[0] == c[1] && c[1] == c[2] && *t > -500)
            .map(|(c, t)| (c[0], f32::from(*t) / 10.0))
    };
    let below = ramp().filter(|(g, _)| *g <= v).max_by_key(|(g, _)| *g)?;
    let above = ramp().filter(|(g, _)| *g >= v).min_by_key(|(g, _)| *g)?;
    if below.0 == above.0 {
        return Some(below.1);
    }
    let f = f32::from(v - below.0) / f32::from(above.0 - below.0);
    Some(below.1 + (above.1 - below.1) * f)
}

#[cfg(test)]
pub(crate) fn ref_ir_celsius(rgb: [u8; 3]) -> f32 {
    if rgb[0] == rgb[1]
        && rgb[1] == rgb[2]
        && let Some(t) = ref_warm_grey(rgb[0])
    {
        return t;
    }
    let idx = nearest_palette_idx(rgb);
    f32::from(palette_ir::IR_PALETTE[idx].1) / 10.0
}

impl IrLut {
    fn build() -> Self {
        let n = palette_ir::IR_PALETTE.len();
        let mut palette_c = [0.0f32; palette_ir::IR_PALETTE.len()];
        for (i, (_, tenths)) in palette_ir::IR_PALETTE.iter().enumerate() {
            palette_c[i] = f32::from(*tenths) / 10.0;
        }
        let mut grey = [0.0f32; 256];
        for (v, slot) in grey.iter_mut().enumerate() {
            let v_u8 = v as u8;
            *slot = ref_warm_grey(v_u8)
                .unwrap_or_else(|| palette_c[nearest_palette_idx([v_u8, v_u8, v_u8])]);
        }

        let mut cells: Box<[u16; LUT_SIDE * LUT_SIDE * LUT_SIDE]> =
            vec![0u16; LUT_SIDE * LUT_SIDE * LUT_SIDE]
                .into_boxed_slice()
                .try_into()
                .expect("exact LUT size");
        let mut ranges = Vec::new();
        let mut candidates = Vec::new();
        let mut cube_cands = Vec::with_capacity(n);

        for cr in 0..LUT_SIDE {
            let r0 = (cr as i32) * LUT_CUBE_SIZE;
            let r1 = r0 + LUT_CUBE_SIZE - 1;
            for cg in 0..LUT_SIDE {
                let g0 = (cg as i32) * LUT_CUBE_SIZE;
                let g1 = g0 + LUT_CUBE_SIZE - 1;
                for cb in 0..LUT_SIDE {
                    let b0 = (cb as i32) * LUT_CUBE_SIZE;
                    let b1 = b0 + LUT_CUBE_SIZE - 1;
                    let best =
                        nearest_palette_idx([(r0 + 4) as u8, (g0 + 4) as u8, (b0 + 4) as u8]);
                    let p = palette_ir::IR_PALETTE[best].0;
                    let (pr, pg, pb) = (i32::from(p[0]), i32::from(p[1]), i32::from(p[2]));
                    let p_norm = pr * pr + pg * pg + pb * pb;

                    cube_cands.clear();
                    for (j, (q, _)) in palette_ir::IR_PALETTE.iter().enumerate() {
                        if j == best {
                            cube_cands.push(j as u8);
                            continue;
                        }
                        let (qr, qg, qb) = (i32::from(q[0]), i32::from(q[1]), i32::from(q[2]));
                        let q_norm = qr * qr + qg * qg + qb * qb;
                        // Minimize ||x - Q||^2 - ||x - P||^2 over the box [r0..=r1]×[g0..=g1]×[b0..=b1].
                        let xr = if qr > pr { r1 } else { r0 };
                        let xg = if qg > pg { g1 } else { g0 };
                        let xb = if qb > pb { b1 } else { b0 };
                        let min_diff = (q_norm - p_norm)
                            - 2 * ((qr - pr) * xr + (qg - pg) * xg + (qb - pb) * xb);
                        let can_win = if j < best {
                            min_diff <= 0
                        } else {
                            min_diff < 0
                        };
                        if can_win {
                            cube_cands.push(j as u8);
                        }
                    }

                    let cell_idx = (cr << 10) | (cg << 5) | cb;
                    if cube_cands.len() == 1 {
                        cells[cell_idx] = u16::from(cube_cands[0]);
                    } else {
                        let start = candidates.len() as u32;
                        let len = cube_cands.len() as u16;
                        candidates.extend_from_slice(&cube_cands);
                        let tag = n + ranges.len();
                        ranges.push((start, len));
                        cells[cell_idx] = tag as u16;
                    }
                }
            }
        }

        Self {
            grey,
            palette_c,
            cells,
            ranges,
            candidates,
        }
    }
}

#[inline]
fn ir_lut() -> &'static IrLut {
    IR_LUT.get_or_init(IrLut::build)
}

/// Band 13 brightness temperature (°C) of a pixel colour, from GIBS' colormap: the exact entry,
/// else the nearest colour (a resampled edge).
pub fn ir_celsius(rgb: [u8; 3]) -> f32 {
    let lut = ir_lut();
    // Greys are read along the warm grey ramp only. The palette's few cold greys (its −70 °C
    // band) interleave with the warm ramp's values (e.g. 102 is a −74.6 °C entry between the warm
    // 101 and 103), so a grey alone can't tell them apart, and a warm surface misread as a
    // deep-convection top would invent storm cloud. A real −70 °C top over Itanhaém is rare and
    // sits inside coloured cold pixels, which are still matched below.
    if rgb[0] == rgb[1] && rgb[1] == rgb[2] {
        return lut.grey[usize::from(rgb[0])];
    }
    let cell_idx = (usize::from(rgb[0] >> LUT_SHIFT) << 10)
        | (usize::from(rgb[1] >> LUT_SHIFT) << 5)
        | usize::from(rgb[2] >> LUT_SHIFT);
    let tag = usize::from(lut.cells[cell_idx]);
    let palette_len = palette_ir::IR_PALETTE.len();
    if tag < palette_len {
        return lut.palette_c[tag];
    }
    let (start, len) = lut.ranges[tag - palette_len];
    let slice = &lut.candidates[start as usize..start as usize + usize::from(len)];
    let mut best_idx = usize::from(slice[0]);
    let mut best_dist = rgb_dist_sq(palette_ir::IR_PALETTE[best_idx].0, rgb);
    for &idx in &slice[1..] {
        let i = usize::from(idx);
        let dist = rgb_dist_sq(palette_ir::IR_PALETTE[i].0, rgb);
        if dist < best_dist {
            best_dist = dist;
            best_idx = i;
        }
    }
    lut.palette_c[best_idx]
}

// ---------------------------------------------------------------------------------------------
// The mask
// ---------------------------------------------------------------------------------------------

/// Light in a GeoColor image: it renders day and night differently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    Day,
    /// Twilight: GeoColor blends both renderings; it is not used.
    Twilight,
    Night,
}

impl Light {
    /// From the sun over the town at the image time.
    pub fn at(image_ms: u64) -> Self {
        let (lon, lat) = daylight::TOWN;
        let elev = sun::position(image_ms as f64 / 1000.0, lon, lat).elevation_deg;
        if elev > 5.0 {
            Self::Day
        } else if elev < -6.0 {
            Self::Night
        } else {
            Self::Twilight
        }
    }
}

/// A GeoColor image's cells.
#[derive(Clone, Debug, PartialEq)]
pub struct GeoColor {
    pub image_ms: u64,
    pub cells: Vec<Option<[u8; 3]>>,
}

/// What the ingestor last got from GIBS.
#[derive(Clone, Debug, PartialEq)]
pub struct Observation {
    /// Band 13 image time, Unix ms.
    pub image_ms: u64,
    /// When the Band 13 image was fetched, Unix ms.
    pub fetched_ms: u64,
    /// Band 13 brightness temperature per cell, °C.
    pub ir: Vec<Option<f32>>,
    pub geocolor: Option<GeoColor>,
}

/// Open-Meteo values at the town, when fresh.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ground {
    pub temperature_c: Option<f32>,
    pub visibility_m: Option<f32>,
}

fn ramp(x: f32, a: f32, b: f32) -> f32 {
    ((x - a) / (b - a)).clamp(0.0, 1.0)
}

/// White and grey (clouds) by day: bright and unsaturated. 0…1.
fn whiteness([r, g, b]: [u8; 3]) -> f32 {
    let (lo, hi) = (r.min(g).min(b), r.max(g).max(b));
    let sat = if hi == 0 {
        0.0
    } else {
        f32::from(hi - lo) / f32::from(hi)
    };
    ramp(f32::from(lo), 110.0, 180.0) * (1.0 - ramp(sat, 0.12, 0.30))
}

/// GeoColor's night rendering paints low liquid cloud / fog light blue over a dark background
/// (city lights are orange, ice cloud grey from the infrared). 0…1.
fn night_low([r, _, b]: [u8; 3]) -> f32 {
    let (r, b) = (f32::from(r), f32::from(b));
    ramp(b - r, 12.0, 40.0) * ramp(b, 60.0, 120.0)
}

/// Fog weight of Open-Meteo's town-point visibility at a cell: full within 8 km of the town,
/// none past 20 km.
fn town_weight(lon: f64, lat: f64) -> f32 {
    let (tlon, tlat) = daylight::TOWN;
    let dx = (lon - tlon) * 111.32 * tlat.to_radians().cos();
    let dy = (lat - tlat) * 110.57;
    1.0 - ramp((dx * dx + dy * dy).sqrt() as f32, 8.0, 20.0)
}

/// One cell: (cloud cover, low cloud / fog), both 0…1.
///
/// - Infrared: a cloud top 4 °C colder than the surface starts to count, 14 °C colder is
///   overcast. A cloud whose top is warmer than about −8…+2 °C is low.
/// - GeoColor by day: white means cloud; white over a warm infrared top is low cloud / fog.
///   By night: its light blue is low cloud / fog.
/// - Open-Meteo visibility under 3 km raises the low layer near the town (500 m = full).
pub fn cell(
    ir_c: Option<f32>,
    geo: Option<([u8; 3], Light)>,
    surface_c: f32,
    fog_point: f32,
) -> (f32, f32) {
    let ir_cover = ir_c.map_or(0.0, |t| ramp(surface_c - t, 4.0, 14.0));
    let warm = ir_c.map_or(1.0, |t| ramp(t, -8.0, 2.0));
    let (geo_cover, geo_low) = match geo {
        Some((c, Light::Day)) => {
            let w = whiteness(c);
            (w, w * warm)
        }
        Some((c, Light::Night)) => {
            let l = night_low(c);
            (l, l)
        }
        _ => (0.0, 0.0),
    };
    let low = (ir_cover * warm).max(geo_low).max(fog_point);
    (ir_cover.max(geo_cover).max(low), low)
}

fn byte(x: f32) -> u8 {
    (x.clamp(0.0, 1.0) * 255.0).round() as u8
}

const MASK_CELLS: usize = (COLS as usize) * (ROWS as usize);
static TOWN_WEIGHTS: OnceLock<[f32; MASK_CELLS]> = OnceLock::new();

fn town_weights() -> &'static [f32; MASK_CELLS] {
    TOWN_WEIGHTS.get_or_init(|| {
        std::array::from_fn(|i| {
            let col = (i % usize::from(COLS)) as u16;
            let row = (i / usize::from(COLS)) as u16;
            let (lon, lat) = cell_centre(col, row);
            town_weight(lon, lat)
        })
    })
}

/// The mask of the given cells (each `COLS * ROWS`, row-major, north first).
pub fn mask_cells(
    ir: &[Option<f32>],
    geo: Option<(&[Option<[u8; 3]>], Light)>,
    ground: Ground,
) -> (Vec<u8>, Vec<u8>) {
    let surface_c = ground.temperature_c.unwrap_or(DEFAULT_SURFACE_C);
    let fog = ground
        .visibility_m
        .map_or(0.0, |v| 1.0 - ramp(v, 500.0, 3000.0));
    let weights = town_weights();
    let (mut cover, mut low) = (
        Vec::with_capacity(MASK_CELLS),
        Vec::with_capacity(MASK_CELLS),
    );
    for (i, &w) in weights.iter().enumerate() {
        let g = geo.and_then(|(cells, light)| Some((cells.get(i).copied().flatten()?, light)));
        let (c, l) = cell(ir.get(i).copied().flatten(), g, surface_c, fog * w);
        cover.push(byte(c));
        low.push(byte(l));
    }
    (cover, low)
}

impl Observation {
    /// The protocol mask, blended with `ground`.
    pub fn mask(&self, ground: Ground) -> CloudMask {
        let skew = GEOCOLOR_MAX_SKEW.as_millis() as u64;
        let geo = self
            .geocolor
            .as_ref()
            .filter(|g| g.image_ms.abs_diff(self.image_ms) <= skew)
            .map(|g| (g.cells.as_slice(), Light::at(g.image_ms)));
        let (cover, low) = mask_cells(&self.ir, geo, ground);
        CloudMask {
            image_ms: self.image_ms,
            bbox: Some(LonLatBox {
                west: WEST,
                south: SOUTH,
                east: EAST,
                north: NORTH,
            }),
            cols: COLS,
            rows: ROWS,
            cover: Some(cover),
            low: Some(low),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Fetching
// ---------------------------------------------------------------------------------------------

/// An HTTP GET returning the body, or an error message.
pub trait Fetch: Send + Sync {
    fn get(&self, url: String) -> impl Future<Output = Result<Vec<u8>, String>> + Send;
}

impl<T: Fetch> Fetch for Arc<T> {
    fn get(&self, url: String) -> impl Future<Output = Result<Vec<u8>, String>> + Send {
        (**self).get(url)
    }
}

pub struct Http(reqwest::Client);

impl Http {
    pub fn new() -> Result<Self, String> {
        reqwest::Client::builder()
            .user_agent(crate::weather::USER_AGENT)
            .timeout(TIMEOUT)
            .build()
            .map(Self)
            .map_err(|e| format!("HTTP client: {e}"))
    }
}

impl Fetch for Http {
    async fn get(&self, url: String) -> Result<Vec<u8>, String> {
        let resp = self
            .0
            .get(url)
            .send()
            .await
            .map_err(|e| truncate_error(&e.without_url().to_string()))?;
        let status = resp.status();
        if !status.is_success() {
            return Err(format!("HTTP {status}"));
        }
        read_body_capped(resp, MAX_BODY_BYTES).await
    }
}

/// Per-layer counters for `/metrics` (#55).
#[derive(Debug, Default)]
pub struct LayerState {
    /// Image time held, Unix ms (0 = none).
    pub image_ms: AtomicU64,
    pub domains_total: AtomicU64,
    pub crops_image_total: AtomicU64,
    pub crops_empty_total: AtomicU64,
    pub crops_error_total: AtomicU64,
}

impl LayerState {
    pub fn crops_total(&self) -> u64 {
        self.crops_image_total.load(Relaxed)
            + self.crops_empty_total.load(Relaxed)
            + self.crops_error_total.load(Relaxed)
    }
}

/// State of the clouds feed, for `/metrics`. Errors and health are in `itaverso_feed_*`.
#[derive(Debug, Default)]
pub struct CloudsState {
    pub band13: LayerState,
    pub geocolor: LayerState,
}

impl CloudsState {
    pub fn layer(&self, layer: Layer) -> &LayerState {
        match layer {
            Layer::Band13 => &self.band13,
            Layer::GeoColor => &self.geocolor,
        }
    }

    /// Appends the `itaverso_clouds_*` metrics.
    pub fn render(&self, s: &mut String, now_ms: u64) {
        let mut metric = |name: &str, kind: &str, help: &str, rows: Vec<(String, String)>| {
            let _ = writeln!(s, "# HELP {name} {help}\n# TYPE {name} {kind}");
            for (labels, v) in rows {
                let _ = writeln!(s, "{name}{labels} {v}");
            }
        };
        let per = |f: &dyn Fn(&LayerState) -> Option<String>| -> Vec<(String, String)> {
            Layer::ALL
                .iter()
                .filter_map(|&l| {
                    f(self.layer(l)).map(|v| (format!("{{layer=\"{}\"}}", l.label()), v))
                })
                .collect()
        };
        let held = |l: &LayerState| Some(l.image_ms.load(Relaxed)).filter(|&t| t > 0);
        metric(
            "itaverso_clouds_image_time_seconds",
            "gauge",
            "Image time of the GOES image held, Unix s (absent before the first one).",
            per(&|l| held(l).map(|t| format!("{}", t / 1000))),
        );
        metric(
            "itaverso_clouds_image_lag_seconds",
            "gauge",
            "Age of the GOES image held, s.",
            per(&|l| held(l).map(|t| format!("{}", now_ms.saturating_sub(t) / 1000))),
        );
        metric(
            "itaverso_clouds_domain_requests_total",
            "counter",
            "GIBS DescribeDomains calls.",
            per(&|l| Some(l.domains_total.load(Relaxed).to_string())),
        );
        let mut crops = Vec::new();
        for l in Layer::ALL {
            let st = self.layer(l);
            for (outcome, v) in [
                ("image", &st.crops_image_total),
                ("empty", &st.crops_empty_total),
                ("error", &st.crops_error_total),
            ] {
                crops.push((
                    format!("{{layer=\"{}\",outcome=\"{outcome}\"}}", l.label()),
                    v.load(Relaxed).to_string(),
                ));
            }
        }
        metric(
            "itaverso_clouds_crops_total",
            "counter",
            "GIBS GetMap crops by outcome (empty = transparent answer, previous image kept).",
            crops,
        );
    }
}

/// Which time to ask for next, per layer.
#[derive(Debug, Default)]
struct Track {
    held_ms: Option<u64>,
    /// Times listed in the previous `DescribeDomains` answer.
    listed_before: BTreeSet<u64>,
    /// Times that came back empty, and when.
    empty_at: HashMap<u64, u64>,
}

impl Track {
    /// The newest time worth a crop now, if any.
    fn pick(&self, listed: &[u64], now_ms: u64) -> Option<u64> {
        let retry = EMPTY_RETRY_AFTER.as_millis() as u64;
        // Right after start there is no earlier listing: a time [`FIRST_SETTLE`] older than the
        // newest one stands in for it.
        let first = self.listed_before.is_empty();
        let newest = listed.last().copied().unwrap_or(0);
        let settle = FIRST_SETTLE.as_millis() as u64;
        listed.iter().rev().copied().find(|t| {
            self.held_ms.is_none_or(|h| *t > h)
                && if first {
                    *t + settle <= newest
                } else {
                    self.listed_before.contains(t)
                }
                && self
                    .empty_at
                    .get(t)
                    .is_none_or(|&at| now_ms.saturating_sub(at) >= retry)
        })
    }

    fn listed(&mut self, listed: &[u64], now_ms: u64) {
        self.listed_before = listed.iter().copied().collect();
        let keep = LOOKBACK.as_millis() as u64;
        self.empty_at
            .retain(|_, at| now_ms.saturating_sub(*at) < keep);
    }
}

/// One cycle of one layer: the new image's time and cells, if there is one.
async fn cycle(
    layer: Layer,
    track: &mut Track,
    fetch: &impl Fetch,
    feed: &Feed,
    st: &LayerState,
    now_ms: u64,
    shutdown: &mut watch::Receiver<bool>,
) -> Option<(u64, Vec<Option<[u8; 3]>>)> {
    if *shutdown.borrow() {
        return None;
    }
    let start = now_ms.saturating_sub(LOOKBACK.as_millis() as u64);
    feed.request();
    st.domains_total.fetch_add(1, Relaxed);
    let raw_domains = tokio::select! {
        r = fetch.get(describe_domains_url(layer, start, now_ms)) => r,
        _ = shutdown.changed() => return None,
    };
    let listed = match raw_domains.and_then(|b| parse_domains(&String::from_utf8_lossy(&b))) {
        Ok(l) => {
            feed.success(now_ms);
            l
        }
        Err(e) => {
            warn!(feed = feed.name, "GIBS DescribeDomains failed: {e}");
            feed.error(now_ms, e);
            return None;
        }
    };
    let pick = track.pick(&listed, now_ms);
    track.listed(&listed, now_ms);
    let t = pick?;
    if *shutdown.borrow() {
        return None;
    }
    feed.request();
    let raw_crop = tokio::select! {
        r = fetch.get(getmap_url(layer, t)) => r,
        _ = shutdown.changed() => return None,
    };
    let got = raw_crop.and_then(|b| decode_png(&b));
    match got {
        Ok(img) if img.is_empty() => {
            debug!(feed = feed.name, time = %iso(t), "GIBS crop empty; previous image kept");
            st.crops_empty_total.fetch_add(1, Relaxed);
            feed.success(now_ms);
            track.empty_at.insert(t, now_ms);
            None
        }
        Ok(img) => {
            st.crops_image_total.fetch_add(1, Relaxed);
            st.image_ms.store(t, Relaxed);
            feed.success(now_ms);
            track.held_ms = Some(t);
            debug!(feed = feed.name, time = %iso(t), "GIBS image");
            Some((t, img.crop_cells()))
        }
        Err(e) => {
            st.crops_error_total.fetch_add(1, Relaxed);
            warn!(feed = feed.name, time = %iso(t), "GIBS GetMap failed: {e}");
            feed.error(now_ms, e);
            None
        }
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// Runs the feed with the real HTTP client and wall clock until `shutdown` flips.
pub async fn run(
    sky: Arc<Sky>,
    feeds: &Feeds,
    state: Arc<CloudsState>,
    shutdown: watch::Receiver<bool>,
) {
    match Http::new() {
        Ok(http) => run_with(sky, feeds, state, http, now_ms, shutdown).await,
        Err(e) => {
            for l in Layer::ALL {
                feeds.register(l.feed_name()).disable(e.clone());
            }
        }
    }
}

/// The feed loop, with the fetcher and the clock (Unix ms) injected for tests.
pub async fn run_with(
    sky: Arc<Sky>,
    feeds: &Feeds,
    state: Arc<CloudsState>,
    fetch: impl Fetch,
    clock: impl Fn() -> u64 + Sync,
    mut shutdown: watch::Receiver<bool>,
) {
    let feed = Layer::ALL.map(|l| feeds.register(l.feed_name()));
    let mut track: [Track; 2] = Default::default();
    let mut obs: Option<Observation> = None;
    let mut geocolor: Option<GeoColor> = None;
    let mut every = tokio::time::interval(INTERVAL);
    every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = every.tick() => {}
            r = shutdown.changed() => if r.is_err() || *shutdown.borrow() { return },
        }
        let now = clock();
        let [t13, tgc] = &mut track;
        let mut sd2 = shutdown.clone();
        let (ir, gc) = tokio::join!(
            cycle(
                Layer::Band13,
                t13,
                &fetch,
                &feed[0],
                &state.band13,
                now,
                &mut shutdown
            ),
            cycle(
                Layer::GeoColor,
                tgc,
                &fetch,
                &feed[1],
                &state.geocolor,
                now,
                &mut sd2
            ),
        );
        if *shutdown.borrow() {
            return;
        }
        let now = clock();
        let fresh = ir.is_some() || gc.is_some();
        if let Some((image_ms, cells)) = gc {
            geocolor = Some(GeoColor { image_ms, cells });
        }
        if let Some((image_ms, cells)) = ir {
            obs = Some(Observation {
                image_ms,
                fetched_ms: now,
                ir: cells.into_iter().map(|c| c.map(ir_celsius)).collect(),
                geocolor: None,
            });
        }
        if let Some(o) = obs.as_mut() {
            o.geocolor.clone_from(&geocolor);
        }
        sky.update(now, fresh && obs.is_some(), |s| s.clouds.clone_from(&obs));
    }
}

#[cfg(test)]
mod tests;
