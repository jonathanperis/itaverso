//! Scheduled bus simulation on real routes (#66).
//!
//! Loads the filtered ARTESP intercity GTFS (`crates/server/data/buses_artesp.bin`, CC BY)
//! and the Prefeitura de Itanhaém municipal GTFS routed over `roads.bin`
//! (`crates/server/data/buses_municipal.bin`), both encoded in the compact `itaverso-buses 1`
//! binary format by `tools/buses/`.
//!
//! Bus positions are pure deterministic functions of time (with small deterministic per-trip
//! schedule variation smoothed to zero at terminals), always tagged `scheduled = true` and
//! never presented as live telemetry.

use std::{
    collections::HashSet,
    f64::consts::PI,
    fmt::Write as _,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use itaverso_proto::{
    Kind, entity_id,
    live::{Bus, BusKind, Entity, Payload, Vec2},
};
use itaverso_shared::{
    daylight::{BRT_OFFSET_S, parse_time},
    grid::{HEADING_DEG, PITCH_DEG},
    season::Date,
};
use tokio::sync::watch;
use tracing::{info, warn};

use crate::world::World;

/// Embedded filtered ARTESP GTFS (lines 905, 910, 921, 921VP1, 955).
pub const DEFAULT_ARTESP_BIN: &[u8] = include_bytes!("../data/buses_artesp.bin");
/// Embedded municipal GTFS (Prefeitura de Itanhaém, 13 lines + variants routed on `roads.bin`).
pub const DEFAULT_MUNICIPAL_BIN: &[u8] = include_bytes!("../data/buses_municipal.bin");

pub const ARTESP_ENV_VAR: &str = "ITAVERSO_BUSES_ARTESP";
pub const MUNICIPAL_ENV_VAR: &str = "ITAVERSO_BUSES_MUNICIPAL";
pub const TIME_ENV_VAR: &str = "ITAVERSO_BUSES_TIME";
pub const DELAY_ENV_VAR: &str = "ITAVERSO_BUSES_DELAY";

const MAGIC: &[u8] = b"itaverso-buses 1\n";
pub const TICK: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BusDataError {
    Io(String),
    Format(String),
}

impl std::fmt::Display for BusDataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(msg) => write!(f, "bus feed I/O error: {msg}"),
            Self::Format(msg) => write!(f, "invalid bus binary format: {msg}"),
        }
    }
}

impl std::error::Error for BusDataError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedKind {
    Intercity = 0,
    Municipal = 1,
}

impl FeedKind {
    pub fn to_proto(self) -> BusKind {
        match self {
            Self::Intercity => BusKind::Intercity,
            Self::Municipal => BusKind::Municipal,
        }
    }
}

#[derive(Clone, Debug)]
pub struct BusRoute {
    pub short_name: String,
    pub long_name: String,
    pub agency: String,
    pub style: u8,
    pub allowed_streets: Vec<String>,
}

#[derive(Clone, Copy, Debug)]
pub struct ShapePoint {
    pub x: f32,
    pub y: f32,
    pub dist_m: f32,
}

#[derive(Clone, Debug)]
pub struct BusShape {
    pub pts: Vec<ShapePoint>,
    pub total_dist_m: f32,
}

#[derive(Clone, Debug)]
pub struct BusStop {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub osm_id: u64,
    pub stop_kind: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct PatternStop {
    pub stop_idx: usize,
    pub shape_dist_m: f32,
}

#[derive(Clone, Debug)]
pub struct TripPattern {
    pub shape_idx: usize,
    pub stops: Vec<PatternStop>,
}

#[derive(Clone, Copy, Debug)]
pub struct StopTime {
    pub arr_s: i32,
    pub dep_s: i32,
}

#[derive(Clone, Debug)]
pub struct BusTrip {
    pub trip_id: String,
    pub headsign: String,
    pub route_idx: usize,
    pub pattern_idx: usize,
    /// Weekday bitmask (bit 0 = Mon .. bit 6 = Sun).
    pub service_mask: u8,
    pub direction_id: u8,
    pub stop_times: Vec<StopTime>,
}

#[derive(Clone, Debug)]
pub struct BusFeed {
    pub comment: String,
    pub kind: FeedKind,
    pub routes: Vec<BusRoute>,
    pub shapes: Vec<BusShape>,
    pub stops: Vec<BusStop>,
    pub patterns: Vec<TripPattern>,
    pub trips: Vec<BusTrip>,
}

impl BusFeed {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, BusDataError> {
        let head_end = bytes
            .windows(2)
            .position(|w| w == b"\n\0")
            .ok_or_else(|| BusDataError::Format("missing header terminator".into()))?;
        if !bytes.starts_with(MAGIC) {
            return Err(BusDataError::Format("unexpected magic".into()));
        }
        let comment = std::str::from_utf8(&bytes[MAGIC.len()..head_end])
            .map_err(|_| BusDataError::Format("non-UTF-8 header".into()))?
            .to_owned();

        let mut cur = &bytes[head_end + 2..];
        let kind_raw = read_bytes(&mut cur, 4)?[0];
        let kind = match kind_raw {
            0 => FeedKind::Intercity,
            1 => FeedKind::Municipal,
            other => return Err(BusDataError::Format(format!("unknown feed kind {other}"))),
        };

        let strings_n = read_u32(&mut cur)? as usize;
        let routes_n = read_u32(&mut cur)? as usize;
        let allowed_n = read_u32(&mut cur)? as usize;
        let shapes_n = read_u32(&mut cur)? as usize;
        let shape_pts_n = read_u32(&mut cur)? as usize;
        let stops_n = read_u32(&mut cur)? as usize;
        let patterns_n = read_u32(&mut cur)? as usize;
        let pat_stops_n = read_u32(&mut cur)? as usize;
        let trips_n = read_u32(&mut cur)? as usize;
        let stop_times_n = read_u32(&mut cur)? as usize;

        let mut strings = Vec::with_capacity(strings_n);
        for _ in 0..strings_n {
            let slen = read_u16(&mut cur)? as usize;
            let raw = read_bytes(&mut cur, slen)?;
            let s = std::str::from_utf8(raw)
                .map_err(|_| BusDataError::Format("invalid UTF-8 string".into()))?;
            strings.push(s.to_owned());
        }
        let str_at = |idx: usize| -> Result<String, BusDataError> {
            strings
                .get(idx)
                .cloned()
                .ok_or_else(|| BusDataError::Format(format!("string index {idx} out of bounds")))
        };

        struct RouteMeta {
            short_i: usize,
            long_i: usize,
            agency_i: usize,
            style: u8,
            al_start: usize,
            al_count: usize,
        }
        let mut route_meta = Vec::with_capacity(routes_n);
        for _ in 0..routes_n {
            let short_i = read_u32(&mut cur)? as usize;
            let long_i = read_u32(&mut cur)? as usize;
            let agency_i = read_u32(&mut cur)? as usize;
            let style = read_bytes(&mut cur, 4)?[0];
            let al_start = read_u32(&mut cur)? as usize;
            let al_count = read_u32(&mut cur)? as usize;
            route_meta.push(RouteMeta {
                short_i,
                long_i,
                agency_i,
                style,
                al_start,
                al_count,
            });
        }
        let mut allowed_ids = Vec::with_capacity(allowed_n);
        for _ in 0..allowed_n {
            allowed_ids.push(read_u32(&mut cur)? as usize);
        }
        let mut routes = Vec::with_capacity(routes_n);
        for rm in route_meta {
            let end = rm.al_start + rm.al_count;
            if end > allowed_ids.len() {
                return Err(BusDataError::Format(
                    "allowed_streets slice overflow".into(),
                ));
            }
            let mut allowed_streets = Vec::with_capacity(rm.al_count);
            for &sid in &allowed_ids[rm.al_start..end] {
                allowed_streets.push(str_at(sid)?);
            }
            routes.push(BusRoute {
                short_name: str_at(rm.short_i)?,
                long_name: str_at(rm.long_i)?,
                agency: str_at(rm.agency_i)?,
                style: rm.style,
                allowed_streets,
            });
        }

        let mut shape_meta = Vec::with_capacity(shapes_n);
        for _ in 0..shapes_n {
            let pt_start = read_u32(&mut cur)? as usize;
            let pt_count = read_u32(&mut cur)? as usize;
            let total_dist_m = read_f32(&mut cur)?;
            shape_meta.push((pt_start, pt_count, total_dist_m));
        }
        let mut all_pts = Vec::with_capacity(shape_pts_n);
        for _ in 0..shape_pts_n {
            all_pts.push(ShapePoint {
                x: read_f32(&mut cur)?,
                y: read_f32(&mut cur)?,
                dist_m: read_f32(&mut cur)?,
            });
        }
        let mut shapes = Vec::with_capacity(shapes_n);
        for (start, count, total_dist_m) in shape_meta {
            let end = start + count;
            if count < 2 || end > all_pts.len() {
                return Err(BusDataError::Format("invalid shape point span".into()));
            }
            shapes.push(BusShape {
                pts: all_pts[start..end].to_vec(),
                total_dist_m,
            });
        }

        let mut stops = Vec::with_capacity(stops_n);
        for _ in 0..stops_n {
            let name_i = read_u32(&mut cur)? as usize;
            let x = read_f32(&mut cur)?;
            let y = read_f32(&mut cur)?;
            let osm_id = read_u64(&mut cur)?;
            let stop_kind = read_bytes(&mut cur, 4)?[0];
            stops.push(BusStop {
                name: str_at(name_i)?,
                x,
                y,
                osm_id,
                stop_kind,
            });
        }

        let mut pat_meta = Vec::with_capacity(patterns_n);
        for _ in 0..patterns_n {
            let shape_idx = read_u32(&mut cur)? as usize;
            let ps_start = read_u32(&mut cur)? as usize;
            let ps_count = read_u32(&mut cur)? as usize;
            pat_meta.push((shape_idx, ps_start, ps_count));
        }
        let mut all_ps = Vec::with_capacity(pat_stops_n);
        for _ in 0..pat_stops_n {
            let stop_idx = read_u32(&mut cur)? as usize;
            let shape_dist_m = read_f32(&mut cur)?;
            if stop_idx >= stops.len() {
                return Err(BusDataError::Format(
                    "pattern stop index out of bounds".into(),
                ));
            }
            all_ps.push(PatternStop {
                stop_idx,
                shape_dist_m,
            });
        }
        let mut patterns = Vec::with_capacity(patterns_n);
        for (shape_idx, start, count) in pat_meta {
            let end = start + count;
            if shape_idx >= shapes.len() || count < 2 || end > all_ps.len() {
                return Err(BusDataError::Format("invalid pattern span".into()));
            }
            patterns.push(TripPattern {
                shape_idx,
                stops: all_ps[start..end].to_vec(),
            });
        }

        struct TripMeta {
            tid_i: usize,
            hs_i: usize,
            route_idx: usize,
            pattern_idx: usize,
            service_mask: u8,
            direction_id: u8,
            st_start: usize,
        }
        let mut trip_meta = Vec::with_capacity(trips_n);
        for _ in 0..trips_n {
            let tid_i = read_u32(&mut cur)? as usize;
            let hs_i = read_u32(&mut cur)? as usize;
            let route_idx = read_u16(&mut cur)? as usize;
            let pattern_idx = read_u16(&mut cur)? as usize;
            let meta_bytes = read_bytes(&mut cur, 4)?;
            let service_mask = meta_bytes[0];
            let direction_id = meta_bytes[1];
            let st_start = read_u32(&mut cur)? as usize;
            if route_idx >= routes.len() || pattern_idx >= patterns.len() {
                return Err(BusDataError::Format(
                    "trip route/pattern out of bounds".into(),
                ));
            }
            trip_meta.push(TripMeta {
                tid_i,
                hs_i,
                route_idx,
                pattern_idx,
                service_mask,
                direction_id,
                st_start,
            });
        }
        let mut all_st = Vec::with_capacity(stop_times_n);
        for _ in 0..stop_times_n {
            let arr_s = read_i32(&mut cur)?;
            let dep_s = read_i32(&mut cur)?;
            all_st.push(StopTime { arr_s, dep_s });
        }
        if !cur.is_empty() {
            return Err(BusDataError::Format(format!(
                "trailing {} bytes in buses binary",
                cur.len()
            )));
        }

        let mut trips = Vec::with_capacity(trips_n);
        for tm in trip_meta {
            let n = patterns[tm.pattern_idx].stops.len();
            let end = tm.st_start + n;
            if end > all_st.len() {
                return Err(BusDataError::Format(
                    "trip stop_times slice overflow".into(),
                ));
            }
            trips.push(BusTrip {
                trip_id: str_at(tm.tid_i)?,
                headsign: str_at(tm.hs_i)?,
                route_idx: tm.route_idx,
                pattern_idx: tm.pattern_idx,
                service_mask: tm.service_mask,
                direction_id: tm.direction_id,
                stop_times: all_st[tm.st_start..end].to_vec(),
            });
        }

        Ok(Self {
            comment,
            kind,
            routes,
            shapes,
            stops,
            patterns,
            trips,
        })
    }
}

#[derive(Clone, Debug)]
pub struct BusSchedule {
    pub intercity: BusFeed,
    pub municipal: BusFeed,
}

#[derive(Clone, Debug)]
pub struct ActiveBus {
    pub entity_id: u64,
    pub feed_kind: FeedKind,
    pub route_idx: usize,
    pub shape_idx: usize,
    pub trip_id: String,
    pub line: String,
    pub route_name: String,
    pub headsign: String,
    pub direction: u8,
    pub pos: [f32; 2],
    pub heading_deg: f32,
    pub speed_ms: f32,
    pub delay_s: i16,
    pub dist_along_shape_m: f32,
}

impl BusSchedule {
    pub fn load_default() -> Result<Self, BusDataError> {
        Ok(Self {
            intercity: BusFeed::from_bytes(DEFAULT_ARTESP_BIN)?,
            municipal: BusFeed::from_bytes(DEFAULT_MUNICIPAL_BIN)?,
        })
    }

    pub fn load_from_env_or_default() -> Result<Self, BusDataError> {
        let intercity = load_env_or(ARTESP_ENV_VAR, DEFAULT_ARTESP_BIN)?;
        let municipal = load_env_or(MUNICIPAL_ENV_VAR, DEFAULT_MUNICIPAL_BIN)?;
        Ok(Self {
            intercity,
            municipal,
        })
    }

    /// Evaluate every active scheduled bus across intercity and municipal feeds at Unix time `unix_s`.
    pub fn active_buses_at(&self, unix_s: f64, apply_delay: bool) -> Vec<ActiveBus> {
        let mut out = Vec::new();
        eval_feed(&self.intercity, unix_s, apply_delay, &mut out);
        eval_feed(&self.municipal, unix_s, apply_delay, &mut out);
        out
    }

    pub fn to_entity(b: &ActiveBus, updated_ms: u64) -> Entity {
        Entity {
            id: b.entity_id,
            pos: Some(Vec2 {
                x: b.pos[0],
                y: b.pos[1],
            }),
            heading_deg: Some(b.heading_deg),
            speed_ms: Some(b.speed_ms),
            altitude_m: None,
            updated_ms,
            payload: Some(Payload::Bus(Box::new(Bus {
                line: Some(b.line.clone()),
                name: Some(b.route_name.clone()),
                headsign: (!b.headsign.is_empty()).then(|| b.headsign.clone()),
                kind: b.feed_kind.to_proto(),
                direction: b.direction,
                delay_s: b.delay_s,
                scheduled: true,
            }))),
        }
    }
}

fn load_env_or(var: &str, default_bytes: &[u8]) -> Result<BusFeed, BusDataError> {
    match std::env::var(var) {
        Ok(p) if !p.trim().is_empty() => {
            let path = Path::new(p.trim());
            let bytes = std::fs::read(path)
                .map_err(|e| BusDataError::Io(format!("{}: {e}", path.display())))?;
            BusFeed::from_bytes(&bytes)
        }
        _ => BusFeed::from_bytes(default_bytes),
    }
}

fn eval_feed(feed: &BusFeed, unix_s: f64, apply_delay: bool, out: &mut Vec<ActiveBus>) {
    let Some(today) = Date::from_unix_s(unix_s) else {
        return;
    };
    let local_s = unix_s + (BRT_OFFSET_S as f64);
    let tod_s = local_s.rem_euclid(86_400.0);

    for day_offset in [0i64, -1] {
        let service_date = today.add_days(day_offset);
        let wd_bit = 1u8 << (service_date.weekday() as u8);
        let t_rel = tod_s + if day_offset == -1 { 86_400.0 } else { 0.0 };
        let day_days = service_date.days_since_epoch();

        for (trip_idx, trip) in feed.trips.iter().enumerate() {
            if (trip.service_mask & wd_bit) == 0 {
                continue;
            }
            let Some(first) = trip.stop_times.first() else {
                continue;
            };
            let Some(last) = trip.stop_times.last() else {
                continue;
            };
            let t_start = f64::from(first.dep_s);
            let t_end = f64::from(last.arr_s);
            if t_rel < t_start || t_rel > t_end {
                continue;
            }

            let pat = &feed.patterns[trip.pattern_idx];
            let shape = &feed.shapes[pat.shape_idx];
            let route = &feed.routes[trip.route_idx];

            // Deterministic in-trip delay smoothed to 0 at origin & terminus so timetable active
            // intervals match GTFS exactly while mid-route buses carry realistic variance.
            let (t_eval, delay_now_s) = if apply_delay && t_end > t_start {
                let prog = ((t_rel - t_start) / (t_end - t_start)).clamp(0.0, 1.0);
                let env = (prog * 10.0).min((1.0 - prog) * 10.0).clamp(0.0, 1.0);
                let peak = deterministic_delay_s(&trip.trip_id, day_days);
                let cur = (peak as f64) * env;
                ((t_rel - cur).clamp(t_start, t_end), cur.round() as i16)
            } else {
                (t_rel, 0)
            };

            let (dist_m, speed_ms) =
                interpolate_dist_and_speed(&trip.stop_times, &pat.stops, t_eval);
            let (pos, heading_deg) = sample_shape_pos_and_heading(shape, dist_m);

            let id_low = ((day_days.rem_euclid(7) as u64) << 40)
                | ((feed.kind as u64) << 32)
                | (trip_idx as u64);

            out.push(ActiveBus {
                entity_id: entity_id(Kind::Bus, id_low),
                feed_kind: feed.kind,
                route_idx: trip.route_idx,
                shape_idx: pat.shape_idx,
                trip_id: trip.trip_id.clone(),
                line: route.short_name.clone(),
                route_name: route.long_name.clone(),
                headsign: trip.headsign.clone(),
                direction: trip.direction_id,
                pos,
                heading_deg,
                speed_ms,
                delay_s: delay_now_s,
                dist_along_shape_m: dist_m,
            });
        }
    }
}

fn deterministic_delay_s(trip_id: &str, service_days: i64) -> i16 {
    let mut h: u64 = 0x9E37_79B9_7F4A_7C15 ^ (service_days as u64);
    for b in trip_id.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 30;
    }
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 31;
    // -35..=+75 s; avoid exact 0 unless raw bucket happens to land there
    ((h % 111) as i16) - 35
}

fn interpolate_dist_and_speed(
    times: &[StopTime],
    pat_stops: &[PatternStop],
    t_eval: f64,
) -> (f32, f32) {
    if times.len() <= 1 {
        return (pat_stops.first().map_or(0.0, |s| s.shape_dist_m), 0.0);
    }
    let last_i = times.len() - 1;
    if t_eval <= f64::from(times[0].dep_s) {
        return (pat_stops[0].shape_dist_m, 0.0);
    }
    if t_eval >= f64::from(times[last_i].arr_s) {
        return (pat_stops[last_i].shape_dist_m, 0.0);
    }

    // Binary search for the active segment or dwell interval
    let idx = times.partition_point(|st| f64::from(st.arr_s) <= t_eval);
    let i = idx.saturating_sub(1).min(last_i - 1);
    let arr = f64::from(times[i].arr_s);
    let dep = f64::from(times[i].dep_s);
    if t_eval >= arr && t_eval <= dep && dep > arr {
        return (pat_stops[i].shape_dist_m, 0.0);
    }
    let next_arr = f64::from(times[i + 1].arr_s);
    let dt = (next_arr - dep).max(1.0);
    let frac = ((t_eval - dep) / dt).clamp(0.0, 1.0);
    let d0 = f64::from(pat_stops[i].shape_dist_m);
    let d1 = f64::from(pat_stops[i + 1].shape_dist_m);
    let dist_m = d0 + frac * (d1 - d0);
    let speed_ms = ((d1 - d0).max(0.0) / dt) as f32;
    (dist_m as f32, speed_ms)
}

fn sample_shape_pos_and_heading(shape: &BusShape, dist_m: f32) -> ([f32; 2], f32) {
    let pts = &shape.pts;
    if pts.len() < 2 {
        return ([pts[0].x, pts[0].y], 0.0);
    }
    let d_clamped = dist_m.clamp(pts[0].dist_m, pts[pts.len() - 1].dist_m);
    let idx = pts.partition_point(|p| p.dist_m <= d_clamped);
    let i = idx.saturating_sub(1).min(pts.len() - 2);
    let a = pts[i];
    let b = pts[i + 1];
    let span = b.dist_m - a.dist_m;
    let frac = if span > 1e-4 {
        ((d_clamped - a.dist_m) / span).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pos = [a.x + frac * (b.x - a.x), a.y + frac * (b.y - a.y)];

    // Find a non-degenerate tangent segment if a & b share identical coords
    let (mut dx, mut dy) = (f64::from(b.x - a.x), f64::from(b.y - a.y));
    if dx.hypot(dy) < 1e-3 {
        for p in &pts[i + 1..] {
            let (tx, ty) = (f64::from(p.x - a.x), f64::from(p.y - a.y));
            if tx.hypot(ty) >= 1e-3 {
                dx = tx;
                dy = ty;
                break;
            }
        }
    }
    let heading = canvas_tangent_to_true_heading_deg(dx, dy) as f32;
    (pos, heading)
}

/// Convert a tangent `(dx_px, dy_px)` in oblique canvas px (`x` right, `y` down)
/// into ground geographic azimuth clockwise from true north (inverse of `itaverso_shared::grid`).
pub fn canvas_tangent_to_true_heading_deg(dx_px: f64, dy_px: f64) -> f64 {
    if dx_px.hypot(dy_px) < 1e-9 {
        return 0.0;
    }
    let sh = (HEADING_DEG * PI / 180.0).sin();
    let ch = (HEADING_DEG * PI / 180.0).cos();
    let st = ((-PITCH_DEG) * PI / 180.0).sin();
    let ix = dx_px;
    let iy = -dy_px / st;
    let de = ch * ix + sh * iy;
    let dn = -sh * ix + ch * iy;
    de.atan2(dn).to_degrees().rem_euclid(360.0)
}

// ---------------------------------------------------------------------------------------------
// Runtime feed & Prometheus metrics
// ---------------------------------------------------------------------------------------------

#[derive(Default)]
pub struct BusFeedState {
    pub enabled: AtomicBool,
    pub intercity_active: AtomicU64,
    pub municipal_active: AtomicU64,
    pub updates_total: AtomicU64,
    pub last_update_ms: AtomicU64,
}

impl BusFeedState {
    pub fn render(&self, out: &mut String) {
        let on = u64::from(self.enabled.load(Relaxed));
        let _ = writeln!(
            out,
            "# HELP itaverso_buses_enabled Whether the scheduled bus simulation is running (1) or off (0).\n\
             # TYPE itaverso_buses_enabled gauge\n\
             itaverso_buses_enabled {on}"
        );
        let ic = self.intercity_active.load(Relaxed);
        let mn = self.municipal_active.load(Relaxed);
        let _ = writeln!(
            out,
            "# HELP itaverso_buses_active Active scheduled buses currently in service, by feed kind.\n\
             # TYPE itaverso_buses_active gauge\n\
             itaverso_buses_active{{kind=\"intercity\"}} {ic}\n\
             itaverso_buses_active{{kind=\"municipal\"}} {mn}"
        );
        let ups = self.updates_total.load(Relaxed);
        let _ = writeln!(
            out,
            "# HELP itaverso_buses_updates_total Bus simulation ticks published to the world.\n\
             # TYPE itaverso_buses_updates_total counter\n\
             itaverso_buses_updates_total {ups}"
        );
        let last = self.last_update_ms.load(Relaxed);
        let _ = writeln!(
            out,
            "# HELP itaverso_buses_last_update_ms Unix ms of the latest scheduled bus tick.\n\
             # TYPE itaverso_buses_last_update_ms gauge\n\
             itaverso_buses_last_update_ms {last}"
        );
    }
}

pub async fn run(world: Arc<World>, state: Arc<BusFeedState>, shutdown: watch::Receiver<bool>) {
    let schedule = match BusSchedule::load_from_env_or_default() {
        Ok(s) => s,
        Err(e) => {
            warn!("buses: disabled ({e})");
            return;
        }
    };
    let fixed_unix_s = std::env::var(TIME_ENV_VAR)
        .ok()
        .and_then(|raw| parse_time(raw.trim()));
    let apply_delay = std::env::var(DELAY_ENV_VAR).map_or(true, |v| {
        !matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "off" | "0" | "false" | "no"
        )
    });

    state.enabled.store(true, Relaxed);
    info!(
        intercity_routes = schedule.intercity.routes.len(),
        intercity_trips = schedule.intercity.trips.len(),
        municipal_routes = schedule.municipal.routes.len(),
        municipal_trips = schedule.municipal.trips.len(),
        fixed_time = ?fixed_unix_s,
        "buses: scheduled simulation started (ARTESP + Prefeitura de Itanhaém)"
    );

    let mut tick = tokio::time::interval(TICK);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut active_ids: HashSet<u64> = HashSet::new();
    let mut shut = shutdown;

    loop {
        if *shut.borrow() {
            break;
        }
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        let eval_s = fixed_unix_s.unwrap_or((now_ms as f64) / 1000.0);
        let buses = schedule.active_buses_at(eval_s, apply_delay);

        let mut next_ids = HashSet::with_capacity(buses.len());
        let (mut ic, mut mn) = (0u64, 0u64);
        for b in &buses {
            match b.feed_kind {
                FeedKind::Intercity => ic += 1,
                FeedKind::Municipal => mn += 1,
            }
            next_ids.insert(b.entity_id);
            world.upsert(BusSchedule::to_entity(b, now_ms));
        }
        for stale_id in active_ids.difference(&next_ids) {
            world.remove(*stale_id);
        }
        active_ids = next_ids;

        state.intercity_active.store(ic, Relaxed);
        state.municipal_active.store(mn, Relaxed);
        state.updates_total.fetch_add(1, Relaxed);
        state.last_update_ms.store(now_ms, Relaxed);

        tokio::select! {
            _ = tick.tick() => {}
            _ = shut.changed() => {
                if *shut.borrow() {
                    break;
                }
            }
        }
    }

    for id in active_ids {
        world.remove(id);
    }
    state.intercity_active.store(0, Relaxed);
    state.municipal_active.store(0, Relaxed);
    state.enabled.store(false, Relaxed);
}

// ---------------------------------------------------------------------------------------------
// Little-endian binary readers
// ---------------------------------------------------------------------------------------------

fn read_bytes<'a>(cur: &mut &'a [u8], n: usize) -> Result<&'a [u8], BusDataError> {
    if cur.len() < n {
        return Err(BusDataError::Format("unexpected EOF".into()));
    }
    let (h, t) = cur.split_at(n);
    *cur = t;
    Ok(h)
}

fn read_u16(cur: &mut &[u8]) -> Result<u16, BusDataError> {
    let b = read_bytes(cur, 2)?;
    Ok(u16::from_le_bytes([b[0], b[1]]))
}

fn read_u32(cur: &mut &[u8]) -> Result<u32, BusDataError> {
    let b = read_bytes(cur, 4)?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn read_i32(cur: &mut &[u8]) -> Result<i32, BusDataError> {
    let b = read_bytes(cur, 4)?;
    Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn read_u64(cur: &mut &[u8]) -> Result<u64, BusDataError> {
    let b = read_bytes(cur, 8)?;
    Ok(u64::from_le_bytes([
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
    ]))
}

fn read_f32(cur: &mut &[u8]) -> Result<f32, BusDataError> {
    let b = read_bytes(cur, 4)?;
    Ok(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::roads::RoadGraph;

    fn dist_sq_point_seg(px: f32, py: f32, a: [f32; 2], b: [f32; 2]) -> f32 {
        let (vx, vy) = (b[0] - a[0], b[1] - a[1]);
        let l2 = vx * vx + vy * vy;
        let t = if l2 == 0.0 {
            0.0
        } else {
            (((px - a[0]) * vx + (py - a[1]) * vy) / l2).clamp(0.0, 1.0)
        };
        let (qx, qy) = (a[0] + t * vx, a[1] + t * vy);
        (px - qx) * (px - qx) + (py - qy) * (py - qy)
    }

    #[test]
    fn weekday_0730_active_buses_match_gtfs() {
        let sched = BusSchedule::load_default().expect("embedded schedules load");
        // Monday 2026-12-07 07:30:00 BRT
        let t_0730 = parse_time("2026-12-07T07:30:00-03:00").unwrap();
        let active = sched.active_buses_at(t_0730, true);
        assert!(!active.is_empty());

        let mut ic_counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut mun_counts: BTreeMap<String, usize> = BTreeMap::new();
        for b in &active {
            let ent = BusSchedule::to_entity(b, 1_000);
            let Some(Payload::Bus(pb)) = ent.payload else {
                panic!("expected Bus payload");
            };
            assert!(
                pb.scheduled,
                "bus {} must always be marked scheduled",
                b.trip_id
            );
            match b.feed_kind {
                FeedKind::Intercity => *ic_counts.entry(b.line.clone()).or_default() += 1,
                FeedKind::Municipal => *mun_counts.entry(b.line.clone()).or_default() += 1,
            }
        }

        // ARTESP 07:30 WD: 905=7, 910=8, 921=6, 955=8 (total 29)
        assert_eq!(
            ic_counts.get("905").copied().unwrap_or(0),
            7,
            "{ic_counts:?}"
        );
        assert_eq!(
            ic_counts.get("910").copied().unwrap_or(0),
            8,
            "{ic_counts:?}"
        );
        assert_eq!(
            ic_counts.get("921").copied().unwrap_or(0),
            6,
            "{ic_counts:?}"
        );
        assert_eq!(
            ic_counts.get("955").copied().unwrap_or(0),
            8,
            "{ic_counts:?}"
        );
        assert_eq!(ic_counts.values().sum::<usize>(), 29, "{ic_counts:?}");

        // Prefeitura Municipal 07:30 WD: matches operational fleet of 21 vehicles across active lines
        let expected_mun = [
            ("01", 2),
            ("03", 2),
            ("05", 2),
            ("06", 2),
            ("10-1", 1),
            ("10-2", 1),
            ("12-1", 1),
            ("13", 1),
            ("14-1", 1),
            ("15", 1),
            ("19", 2),
            ("29", 2),
            ("31", 1),
            ("33", 2),
        ];
        for (line, n) in expected_mun {
            assert_eq!(
                mun_counts.get(line).copied().unwrap_or(0),
                n,
                "municipal line {line} count mismatch at 07:30: {mun_counts:?}"
            );
        }
        assert_eq!(mun_counts.values().sum::<usize>(), 21);

        // Verify 921VP1 also appears during its scheduled departure window
        let vp1_trip = sched
            .intercity
            .trips
            .iter()
            .find(|t| {
                sched.intercity.routes[t.route_idx].short_name == "921VP1"
                    && (t.service_mask & 1) != 0
            })
            .expect("921VP1 weekday trip");
        let mid_s = (vp1_trip.stop_times[0].dep_s + vp1_trip.stop_times.last().unwrap().arr_s) / 2;
        let t_vp1 = parse_time("2026-12-07T00:00:00-03:00").unwrap() + f64::from(mid_s);
        let at_vp1 = sched.active_buses_at(t_vp1, true);
        assert!(at_vp1.iter().any(|b| b.line == "921VP1"));
    }

    #[test]
    fn intercity_buses_follow_artesp_gtfs_shapes() {
        let sched = BusSchedule::load_default().expect("embedded schedules load");
        for ts in [
            "2026-12-07T06:45:00-03:00",
            "2026-12-07T07:30:00-03:00",
            "2026-12-07T12:15:00-03:00",
            "2026-12-07T18:10:00-03:00",
            "2026-12-12T10:30:00-03:00", // Saturday
            "2026-12-13T14:20:00-03:00", // Sunday
        ] {
            let unix_s = parse_time(ts).unwrap();
            let active = sched.active_buses_at(unix_s, true);
            let ic: Vec<_> = active
                .iter()
                .filter(|b| b.feed_kind == FeedKind::Intercity)
                .collect();
            assert!(!ic.is_empty(), "expected active intercity buses at {ts}");
            for b in ic {
                let shape = &sched.intercity.shapes[b.shape_idx];
                let min_d2 = shape
                    .pts
                    .windows(2)
                    .map(|w| {
                        dist_sq_point_seg(b.pos[0], b.pos[1], [w[0].x, w[0].y], [w[1].x, w[1].y])
                    })
                    .fold(f32::INFINITY, f32::min);
                assert!(
                    min_d2.sqrt() <= 1.0,
                    "intercity bus {} ({}) off ARTESP shape at {ts}: {} px",
                    b.line,
                    b.trip_id,
                    min_d2.sqrt()
                );
            }
        }
    }

    #[test]
    fn municipal_buses_stay_on_line_street_list() {
        let sched = BusSchedule::load_default().expect("embedded schedules load");
        let graph = RoadGraph::load_default().expect("roads.bin");

        for ts in [
            "2026-12-07T07:30:00-03:00",
            "2026-12-07T10:15:00-03:00",
            "2026-12-07T16:50:00-03:00",
            "2026-12-12T11:00:00-03:00", // Saturday
            "2026-12-13T13:30:00-03:00", // Sunday
        ] {
            let unix_s = parse_time(ts).unwrap();
            let active = sched.active_buses_at(unix_s, true);
            let mun: Vec<_> = active
                .iter()
                .filter(|b| b.feed_kind == FeedKind::Municipal)
                .collect();
            assert!(!mun.is_empty(), "expected active municipal buses at {ts}");

            for b in mun {
                let route = &sched.municipal.routes[b.route_idx];
                let shape = &sched.municipal.shapes[b.shape_idx];
                // 1) Bus position lies on its routed shape
                let on_shape = shape
                    .pts
                    .windows(2)
                    .map(|w| {
                        dist_sq_point_seg(b.pos[0], b.pos[1], [w[0].x, w[0].y], [w[1].x, w[1].y])
                    })
                    .fold(f32::INFINITY, f32::min);
                assert!(
                    on_shape.sqrt() <= 1.0,
                    "municipal bus {} off shape at {ts}: {} px",
                    b.line,
                    on_shape.sqrt()
                );

                // 2) Position falls on an allowed road edge (or rural bridge jump between components on Line 14-1)
                let mut best_edge_d2 = f32::INFINITY;
                let mut best_allowed_d2 = f32::INFINITY;
                for ei in 0..graph.edges.len() {
                    let Some(pts) = graph.edge_polyline(ei) else {
                        continue;
                    };
                    let d2 = pts
                        .windows(2)
                        .map(|w| dist_sq_point_seg(b.pos[0], b.pos[1], w[0], w[1]))
                        .fold(f32::INFINITY, f32::min);
                    if d2 < best_edge_d2 {
                        best_edge_d2 = d2;
                    }
                    let is_allowed = match graph.edge_name(ei) {
                        None => true, // unnamed junction/roundabout/bridge connector
                        Some(nm) => route
                            .allowed_streets
                            .iter()
                            .any(|a| a.eq_ignore_ascii_case(nm) || a == nm),
                    };
                    if is_allowed && d2 < best_allowed_d2 {
                        best_allowed_d2 = d2;
                    }
                }
                // Rural component bridge on Line 14-1 spans disconnected farm tracks north of y=-45000
                let on_mambu_bridge = b.line == "14-1" && b.pos[1] < -44_000.0;
                if !on_mambu_bridge {
                    assert!(
                        best_allowed_d2.sqrt() <= 4.0,
                        "municipal bus {} at ({:.1},{:.1}) on {ts} deviated from its line street list (allowed dist={} px, any edge={} px)",
                        b.line,
                        b.pos[0],
                        b.pos[1],
                        best_allowed_d2.sqrt(),
                        best_edge_d2.sqrt()
                    );
                }
            }
        }
    }

    #[test]
    fn deterministic_replay_delay_and_post_midnight_rollover() {
        let a = BusSchedule::load_default().unwrap();
        let b = BusSchedule::load_default().unwrap();
        let ts = parse_time("2026-12-07T07:30:00-03:00").unwrap();
        let ra = a.active_buses_at(ts, true);
        let rb = b.active_buses_at(ts, true);
        assert_eq!(ra.len(), rb.len());
        for (ba, bb) in ra.iter().zip(rb.iter()) {
            assert_eq!(ba.entity_id, bb.entity_id);
            assert_eq!(ba.pos, bb.pos);
            assert_eq!(ba.delay_s, bb.delay_s);
        }
        // Delay shifts active mid-route trips relative to zero-delay timetable
        let r0 = a.active_buses_at(ts, false);
        assert_eq!(ra.len(), r0.len());
        assert!(ra.iter().zip(r0.iter()).any(|(x, y)| x.pos != y.pos));

        // Post-midnight rollover (02:00 BRT): late intercity coaches (>24:00) still active,
        // while municipal service has ended until 05:45 BRT.
        let night = parse_time("2026-12-07T02:00:00-03:00").unwrap();
        let night_active = a.active_buses_at(night, true);
        assert!(
            night_active
                .iter()
                .any(|b| b.feed_kind == FeedKind::Intercity),
            "expected post-midnight ARTESP rollover trips at 02:00 BRT"
        );
        assert!(
            night_active
                .iter()
                .all(|b| b.feed_kind != FeedKind::Municipal),
            "expected no municipal service at 02:00 BRT"
        );

        // 04:30 BRT: municipal service has not started yet (first departures 05:45 BRT).
        let quiet = parse_time("2026-12-07T04:30:00-03:00").unwrap();
        let quiet_active = a.active_buses_at(quiet, true);
        assert!(
            quiet_active
                .iter()
                .all(|b| b.feed_kind != FeedKind::Municipal),
            "expected no municipal service at 04:30 BRT"
        );
    }

    #[test]
    fn canvas_tangent_heading_matches_ground_azimuth() {
        let (right, up, _dir) = itaverso_shared::grid::camera_axes_enu();
        for deg in [0.0_f64, 37.5, 90.0, 145.0, 180.0, 233.0, 270.0, 325.0] {
            let r = deg.to_radians();
            // Ground unit tangent pointing clockwise `deg` from true North (ENU `[sin, cos, 0]`)
            let v_enu = [r.sin(), r.cos(), 0.0];
            let dx_px = (v_enu[0] * right[0] + v_enu[1] * right[1] + v_enu[2] * right[2])
                / itaverso_shared::grid::METRES_PER_PX;
            let dy_px = -(v_enu[0] * up[0] + v_enu[1] * up[1] + v_enu[2] * up[2])
                / itaverso_shared::grid::METRES_PER_PX;
            let got = canvas_tangent_to_true_heading_deg(dx_px, dy_px);
            let mut diff = (got - deg + 540.0) % 360.0 - 180.0;
            diff = diff.abs();
            assert!(
                diff < 1e-6,
                "deg={deg}: expected ~{deg}, got {got} (diff={diff})"
            );
        }
    }
}
