//! Deterministic server-side car simulation on the `#63` OSM road graph (#64).
//!
//! State is a deterministic function of `(seed, unix_s)`: any server instance starting inside the
//! same Brasília service day (`03:00` BRT anchor) replays identical fixed 1 s steps and produces
//! bit-for-bit identical car positions, headings, speeds, and styles.
//!
//! * Trips are A* shortest paths across the main strongly connected component within the drawn
//!   map bounds, weighted toward Centro, the Rodoviária, and coastal avenues (`Av. Presidente
//!   Vargas`, `Av. Vicente de Carvalho`, `Av. Governador Mário Covas Júnior`, `Av. Ruy Barbosa`,
//!   and `Rodovia Padre Manoel da Nóbrega` / SP-55).
//! * Demand scales by local BRT hour (morning and evening commute peaks, quiet night, midday/weekend
//!   beach traffic shifted onto Av. Presidente Vargas and SP-55) multiplied by
//!   `itaverso_shared::season::crowd_factor` (#65) and capped at `Config::car_cap` (default 500).
//! * Cars strictly obey `oneway`, `maxspeed`, fixed 60 s `traffic_signals` phases, `stop` /
//!   `give_way` controls, and maintain a minimum car-following gap.
//! * Dead-reckoned `World::upsert` / `World::remove` keeps per-viewer Delta bandwidth low (`<= 20 KB/s`).

use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use itaverso_proto::{
    Kind, entity_id,
    live::{Car, Entity, Payload, Vec2 as ProtoVec2},
};
use itaverso_shared::{
    daylight::BRT_OFFSET_S,
    grid::{self, LonLat},
    season::{Date, crowd_factor},
};
use tokio::{sync::watch, time::MissedTickBehavior};
use tracing::{info, warn};

use crate::{
    roads::{RoadGraph, SignalKind},
    world::World,
};

/// Default upper bound on active simulated cars (`ITAVERSO_CAR_CAP`).
pub const DEFAULT_CAR_CAP: usize = 500;
/// Default deterministic PRNG seed (`ITAVERSO_CAR_SEED`).
pub const DEFAULT_CAR_SEED: u64 = 0x4954_4156_4552_534F;
/// Fixed simulation step in seconds.
pub const SIM_DT_S: f64 = 1.0;

const M_PER_DEG: f64 = 111_320.0;
const SECONDS_PER_DAY: i64 = 86_400;
/// Service-day rollover at 03:00 BRT (lowest nocturnal traffic).
const SERVICE_ROLLOVER_BRT_S: i64 = 3 * 3_600;
const SIGNAL_CYCLE_S: f64 = 60.0;
const SIGNAL_GREEN_S: f64 = 26.0;
const MIN_GAP_M: f32 = 8.0;
const STOP_DWELL_S: f32 = 1.8;
const GIVE_WAY_DWELL_S: f32 = 0.5;
const RIGHT_LANE_OFFSET_M: f32 = 1.4;
const MAX_ACCEL_MPS2: f32 = 2.6;
const MAX_DECEL_MPS2: f32 = 4.5;
const MAX_TRIP_DURATION_S: i64 = 900;
const PUBLISH_KEEPALIVE_S: i64 = 8;

/// Drawn map rectangle in canvas px (`rect 0 0 106 22` around Matriz origin).
const DRAWN_MIN_X: f32 = -52_000.0;
const DRAWN_MAX_X: f32 = 36_000.0;
const DRAWN_MIN_Y: f32 = -13_000.0;
const DRAWN_MAX_Y: f32 = 3_800.0;

/// Landmark anchors in canvas px (from `tools/places` & `roads.rs`).
const CENTRO_PX: [f32; 2] = [0.0, 0.0];
const RODOVIARIA_PX: [f32; 2] = [-10_661.3, -3_776.4];

/// Prometheus counters/gauges exposed on `/metrics`.
#[derive(Default)]
pub struct CarMetrics {
    pub target_cars: AtomicUsize,
    pub active_cars: AtomicUsize,
    pub stopped_signal: AtomicUsize,
    pub trips_started_total: AtomicU64,
    pub trips_completed_total: AtomicU64,
    pub red_signal_stops_total: AtomicU64,
    pub sign_stops_total: AtomicU64,
    pub published_upserts_total: AtomicU64,
    pub published_removals_total: AtomicU64,
}

impl CarMetrics {
    pub fn render(&self, out: &mut String) {
        use std::fmt::Write as _;
        let mut row = |kind: &str, name: &str, help: &str, v: u64| {
            let _ = writeln!(
                out,
                "# HELP {name} {help}\n# TYPE {name} {kind}\n{name} {v}"
            );
        };
        row(
            "gauge",
            "itaverso_cars_target",
            "Target simulated car count for the current hour and season.",
            self.target_cars.load(Relaxed) as u64,
        );
        row(
            "gauge",
            "itaverso_cars_active",
            "Currently active simulated cars on the road network.",
            self.active_cars.load(Relaxed) as u64,
        );
        row(
            "gauge",
            "itaverso_cars_stopped_signal",
            "Simulated cars currently stopped at red traffic signals.",
            self.stopped_signal.load(Relaxed) as u64,
        );
        row(
            "counter",
            "itaverso_cars_trips_started_total",
            "Simulated car trips started since server boot.",
            self.trips_started_total.load(Relaxed),
        );
        row(
            "counter",
            "itaverso_cars_trips_completed_total",
            "Simulated car trips completed since server boot.",
            self.trips_completed_total.load(Relaxed),
        );
        row(
            "counter",
            "itaverso_cars_red_signal_stops_total",
            "Simulated car stops at red traffic lights.",
            self.red_signal_stops_total.load(Relaxed),
        );
        row(
            "counter",
            "itaverso_cars_sign_stops_total",
            "Simulated car stops at stop and give-way signs.",
            self.sign_stops_total.load(Relaxed),
        );
        row(
            "counter",
            "itaverso_cars_published_upserts_total",
            "Car entity upserts pushed to the world broadcast.",
            self.published_upserts_total.load(Relaxed),
        );
        row(
            "counter",
            "itaverso_cars_published_removals_total",
            "Car entity removals pushed to the world broadcast.",
            self.published_removals_total.load(Relaxed),
        );
    }
}

#[derive(Clone, Copy, Debug)]
struct EdgeSeg {
    p0: [f32; 2],
    p1: [f32; 2],
    s_start: f32,
    s_end: f32,
    heading_deg: f32,
    right_px_per_m: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ControlKind {
    TrafficSignals { phase_offset_s: u32, ew_axis: bool },
    Stop,
    GiveWay,
}

#[derive(Clone, Copy, Debug)]
struct ControlPoint {
    s_line: f32,
    kind: ControlKind,
}

#[derive(Clone, Debug)]
struct DirEdge {
    from: usize,
    to: usize,
    length_m: f32,
    maxspeed_mps: f32,
    oneway: bool,
    lanes: u8,
    segs: Vec<EdgeSeg>,
    controls: Vec<ControlPoint>,
}

#[derive(Clone, Copy, Debug)]
struct RouteStep {
    dir_idx: usize,
}

#[derive(Clone, Debug)]
struct SimRoute {
    steps: Vec<RouteStep>,
    beach_sp55: bool,
}

/// Precomputed directed geometry, control points, and weighted route catalog.
#[derive(Clone, Debug)]
pub struct RoadCatalog {
    edges: Vec<DirEdge>,
    routes: Vec<SimRoute>,
    beach_routes: Vec<usize>,
    general_routes: Vec<usize>,
    east_px_per_m: [f32; 2],
    north_px_per_m: [f32; 2],
}

impl RoadCatalog {
    pub fn build(graph: &RoadGraph, seed: u64) -> Self {
        let (east_px_per_m, north_px_per_m) = ground_basis_px();
        let mut dir_edges = Vec::with_capacity(graph.edges.len() * 2);

        for (edge_idx, e) in graph.edges.iter().enumerate() {
            let mut pts = graph.edge_polyline(edge_idx).unwrap_or_default();
            if pts.len() < 2 {
                pts = vec![graph.nodes[e.from].pos, graph.nodes[e.to].pos];
            }
            for forward in [true, false] {
                let ordered: Vec<[f32; 2]> = if forward {
                    pts.clone()
                } else {
                    pts.iter().copied().rev().collect()
                };
                let (from, to) = if forward {
                    (e.from, e.to)
                } else {
                    (e.to, e.from)
                };
                let segs = build_edge_segs(&ordered, e.length_m, east_px_per_m, north_px_per_m);
                dir_edges.push(DirEdge {
                    from,
                    to,
                    length_m: e.length_m.max(0.5),
                    maxspeed_mps: (f32::from(e.maxspeed_kmh.max(1)) / 3.6).clamp(2.5, 34.0),
                    oneway: e.oneway,
                    lanes: e.lanes.max(1),
                    segs,
                    controls: Vec::new(),
                });
            }
        }

        // Index incoming directed edges per node so node-attached traffic signals enforce every
        // approach entering that intersection.
        let mut incoming_dirs: Vec<Vec<usize>> = vec![Vec::new(); graph.nodes.len()];
        for (dir_idx, de) in dir_edges.iter().enumerate() {
            let forward = dir_idx.is_multiple_of(2);
            if forward || !de.oneway {
                incoming_dirs[de.to].push(dir_idx);
            }
        }

        for sig in &graph.signals {
            let phase_offset_s = (sig.osm_id % (SIGNAL_CYCLE_S as u64)) as u32;
            match sig.kind {
                SignalKind::TrafficSignals => {
                    if let Some(node_idx) = sig.node_idx
                        && node_idx < incoming_dirs.len()
                    {
                        for &dir_idx in &incoming_dirs[node_idx] {
                            let de = &mut dir_edges[dir_idx];
                            let s_line = (de.length_m - 2.0).clamp(0.0, de.length_m);
                            let ew_axis = seg_ew_axis(de.segs.last());
                            de.controls.push(ControlPoint {
                                s_line,
                                kind: ControlKind::TrafficSignals {
                                    phase_offset_s,
                                    ew_axis,
                                },
                            });
                        }
                    } else if sig.edge_idx < graph.edges.len() {
                        let e = &graph.edges[sig.edge_idx];
                        let dirs = if e.oneway {
                            vec![sig.edge_idx * 2]
                        } else {
                            vec![sig.edge_idx * 2, sig.edge_idx * 2 + 1]
                        };
                        for dir_idx in dirs {
                            let forward = dir_idx.is_multiple_of(2);
                            let frac = if forward {
                                sig.edge_t
                            } else {
                                1.0 - sig.edge_t
                            };
                            let de = &mut dir_edges[dir_idx];
                            let s_line = (frac * de.length_m - 2.0).clamp(0.0, de.length_m);
                            let ew_axis = seg_ew_axis(segment_at(&de.segs, s_line));
                            de.controls.push(ControlPoint {
                                s_line,
                                kind: ControlKind::TrafficSignals {
                                    phase_offset_s,
                                    ew_axis,
                                },
                            });
                        }
                    }
                }
                SignalKind::Stop | SignalKind::GiveWay => {
                    let kind = if sig.kind == SignalKind::Stop {
                        ControlKind::Stop
                    } else {
                        ControlKind::GiveWay
                    };
                    if let Some(node_idx) = sig.node_idx
                        && node_idx < incoming_dirs.len()
                    {
                        for &dir_idx in &incoming_dirs[node_idx] {
                            let de = &mut dir_edges[dir_idx];
                            let s_line = (de.length_m - 2.0).clamp(0.0, de.length_m);
                            de.controls.push(ControlPoint { s_line, kind });
                        }
                    } else if sig.edge_idx < graph.edges.len() {
                        let e = &graph.edges[sig.edge_idx];
                        let dirs = if e.oneway {
                            vec![sig.edge_idx * 2]
                        } else {
                            vec![sig.edge_idx * 2, sig.edge_idx * 2 + 1]
                        };
                        for dir_idx in dirs {
                            let forward = dir_idx.is_multiple_of(2);
                            let frac = if forward {
                                sig.edge_t
                            } else {
                                1.0 - sig.edge_t
                            };
                            let de = &mut dir_edges[dir_idx];
                            let s_line = (frac * de.length_m - 1.5).clamp(0.0, de.length_m);
                            de.controls.push(ControlPoint { s_line, kind });
                        }
                    }
                }
                SignalKind::Crossing | SignalKind::BusStop => {}
            }
        }

        for de in &mut dir_edges {
            de.controls.sort_by(|a, b| a.s_line.total_cmp(&b.s_line));
        }

        let (routes, beach_routes, general_routes) = build_routes(graph, &dir_edges, seed);
        Self {
            edges: dir_edges,
            routes,
            beach_routes,
            general_routes,
            east_px_per_m,
            north_px_per_m,
        }
    }

    pub fn route_count(&self) -> usize {
        self.routes.len()
    }
}

fn build_routes(
    graph: &RoadGraph,
    dir_edges: &[DirEdge],
    seed: u64,
) -> (Vec<SimRoute>, Vec<usize>, Vec<usize>) {
    let scc = graph.main_scc_mask();
    let drawn = |p: [f32; 2]| {
        p[0] >= DRAWN_MIN_X && p[0] <= DRAWN_MAX_X && p[1] >= DRAWN_MIN_Y && p[1] <= DRAWN_MAX_Y
    };

    // Detect nodes touching beach avenues / SP-55 / signalized intersections / Centro / Rodoviária.
    let mut node_beach = vec![false; graph.nodes.len()];
    let mut node_signal = vec![false; graph.nodes.len()];
    for (edge_idx, e) in graph.edges.iter().enumerate() {
        let name = graph.edge_name(edge_idx).unwrap_or("");
        let beach = is_beach_or_sp55(name);
        if beach {
            node_beach[e.from] = true;
            node_beach[e.to] = true;
        }
    }
    for sig in &graph.signals {
        if matches!(sig.kind, SignalKind::TrafficSignals | SignalKind::Stop)
            && sig.edge_idx < graph.edges.len()
        {
            let e = &graph.edges[sig.edge_idx];
            node_signal[e.from] = true;
            node_signal[e.to] = true;
        }
    }

    let mut all_nodes = Vec::new();
    let mut centro_nodes = Vec::new();
    let mut rodoviaria_nodes = Vec::new();
    let mut beach_nodes = Vec::new();
    let mut signal_nodes = Vec::new();

    for (idx, n) in graph.nodes.iter().enumerate() {
        if !scc.get(idx).copied().unwrap_or(false) {
            continue;
        }
        // If a test graph uses arbitrary small coords around (0,0), it still falls inside DRAWN_*.
        if !drawn(n.pos) && graph.nodes.len() > 200 {
            continue;
        }
        all_nodes.push(idx);
        if dist_sq(n.pos, CENTRO_PX) <= 1_800.0 * 1_800.0 {
            centro_nodes.push(idx);
        }
        if dist_sq(n.pos, RODOVIARIA_PX) <= 1_400.0 * 1_400.0 {
            rodoviaria_nodes.push(idx);
        }
        if node_beach[idx] {
            beach_nodes.push(idx);
        }
        if node_signal[idx] {
            signal_nodes.push(idx);
        }
    }
    if all_nodes.is_empty() {
        all_nodes = (0..graph.nodes.len()).collect();
    }

    let mut rng = Rng64::new(seed ^ 0xA5A5_5A5A_1234_5678);
    let mut routes = Vec::new();
    let mut beach_routes = Vec::new();
    let mut general_routes = Vec::new();

    let target_routes = if graph.nodes.len() > 500 { 384 } else { 48 };
    let max_attempts = target_routes * 5;

    for attempt in 0..max_attempts {
        if routes.len() >= target_routes {
            break;
        }
        let pick = |pool: &[usize], rng: &mut Rng64| -> usize {
            if pool.is_empty() {
                all_nodes[rng.index(all_nodes.len())]
            } else {
                pool[rng.index(pool.len())]
            }
        };

        let (o, d) = match attempt % 6 {
            0 => (
                pick(&centro_nodes, &mut rng),
                pick(&rodoviaria_nodes, &mut rng),
            ),
            1 => (
                pick(&rodoviaria_nodes, &mut rng),
                pick(&centro_nodes, &mut rng),
            ),
            2 => (pick(&beach_nodes, &mut rng), pick(&centro_nodes, &mut rng)),
            3 => (pick(&beach_nodes, &mut rng), pick(&beach_nodes, &mut rng)),
            4 if !signal_nodes.is_empty() => {
                (pick(&signal_nodes, &mut rng), pick(&centro_nodes, &mut rng))
            }
            _ => (pick(&all_nodes, &mut rng), pick(&all_nodes, &mut rng)),
        };
        if o == d {
            continue;
        }
        let Some(route) = graph.shortest_path(o, d) else {
            continue;
        };
        if route.steps.is_empty() || route.total_time_s > 600.0 {
            continue;
        }
        if graph.nodes.len() > 500 && route.total_length_m < 120.0 {
            continue;
        }

        let mut sim_steps = Vec::with_capacity(route.steps.len());
        let mut beach_sp55 = false;
        let mut oneway_ok = true;
        for st in &route.steps {
            let e = &graph.edges[st.edge_idx];
            if e.oneway && st.from != e.from {
                oneway_ok = false;
                break;
            }
            let forward = st.from == e.from;
            let dir_idx = st.edge_idx * 2 + usize::from(!forward);
            debug_assert_eq!(dir_edges[dir_idx].from, st.from);
            debug_assert_eq!(dir_edges[dir_idx].to, st.to);
            if let Some(name) = graph.edge_name(st.edge_idx)
                && is_beach_or_sp55(name)
            {
                beach_sp55 = true;
            }
            sim_steps.push(RouteStep { dir_idx });
        }
        if !oneway_ok || sim_steps.is_empty() {
            continue;
        }

        let r_idx = routes.len();
        if beach_sp55 {
            beach_routes.push(r_idx);
        } else {
            general_routes.push(r_idx);
        }
        routes.push(SimRoute {
            steps: sim_steps,
            beach_sp55,
        });
    }

    // Fallback for small synthetic test graphs: allow single-edge two-way/cyclic paths if short.
    if routes.is_empty() {
        for (dir_idx, de) in dir_edges.iter().enumerate() {
            let forward = dir_idx.is_multiple_of(2);
            if forward || !de.oneway {
                general_routes.push(routes.len());
                routes.push(SimRoute {
                    steps: vec![RouteStep { dir_idx }],
                    beach_sp55: false,
                });
            }
        }
    }

    (routes, beach_routes, general_routes)
}

fn is_beach_or_sp55(name: &str) -> bool {
    name.contains("Presidente Vargas")
        || name.contains("Padre Manoel da Nóbrega")
        || name.contains("Vicente de Carvalho")
        || name.contains("Mário Covas")
        || name.contains("Ruy Barbosa")
}

fn ground_basis_px() -> ([f32; 2], [f32; 2]) {
    let origin = grid::px_to_lonlat(0.0, 0.0, 0.0);
    let dlat = 10.0 / M_PER_DEG;
    let dlon = 10.0 / (M_PER_DEG * origin.lat.to_radians().cos());
    let (ex, ey) = grid::lonlat_to_px(LonLat::new(origin.lon + dlon, origin.lat, 0.0));
    let (nx, ny) = grid::lonlat_to_px(LonLat::new(origin.lon, origin.lat + dlat, 0.0));
    (
        [ex as f32 / 10.0, ey as f32 / 10.0],
        [nx as f32 / 10.0, ny as f32 / 10.0],
    )
}

fn build_edge_segs(
    pts: &[[f32; 2]],
    edge_length_m: f32,
    east_px_per_m: [f32; 2],
    north_px_per_m: [f32; 2],
) -> Vec<EdgeSeg> {
    let mut raw_len = Vec::with_capacity(pts.len().saturating_sub(1));
    let mut headings = Vec::with_capacity(pts.len().saturating_sub(1));
    let mut rights = Vec::with_capacity(pts.len().saturating_sub(1));
    let mut total = 0.0f64;

    for w in pts.windows(2) {
        let ll0 = grid::px_to_lonlat(f64::from(w[0][0]), f64::from(w[0][1]), 0.0);
        let ll1 = grid::px_to_lonlat(f64::from(w[1][0]), f64::from(w[1][1]), 0.0);
        let east_m = (ll1.lon - ll0.lon) * M_PER_DEG * ll0.lat.to_radians().cos();
        let north_m = (ll1.lat - ll0.lat) * M_PER_DEG;
        let seg_m = east_m.hypot(north_m).max(1e-4);
        total += seg_m;
        raw_len.push(seg_m);

        let heading_deg = east_m.atan2(north_m).to_degrees().rem_euclid(360.0) as f32;
        headings.push(heading_deg);
        let (ux, uy) = ((east_m / seg_m) as f32, (north_m / seg_m) as f32);
        // Ground right vector = (uy, -ux) -> canvas px per metre.
        rights.push([
            east_px_per_m[0] * uy - north_px_per_m[0] * ux,
            east_px_per_m[1] * uy - north_px_per_m[1] * ux,
        ]);
    }

    let scale = if total > 0.0 {
        f64::from(edge_length_m.max(0.5)) / total
    } else {
        1.0
    };
    let mut out = Vec::with_capacity(raw_len.len());
    let mut acc = 0.0f64;
    for (i, w) in pts.windows(2).enumerate() {
        let next = if i + 1 == raw_len.len() {
            f64::from(edge_length_m.max(0.5))
        } else {
            acc + raw_len[i] * scale
        };
        out.push(EdgeSeg {
            p0: w[0],
            p1: w[1],
            s_start: acc as f32,
            s_end: next as f32,
            heading_deg: headings[i],
            right_px_per_m: rights[i],
        });
        acc = next;
    }
    out
}

fn seg_ew_axis(seg: Option<&EdgeSeg>) -> bool {
    seg.is_some_and(|s| {
        let r = s.heading_deg.to_radians();
        r.sin().abs() >= r.cos().abs()
    })
}

fn segment_at(segs: &[EdgeSeg], s: f32) -> Option<&EdgeSeg> {
    segs.iter()
        .find(|seg| s <= seg.s_end)
        .or_else(|| segs.last())
}

/// Whether a traffic signal with `phase_offset_s` and axis orientation `ew_axis` is green at
/// `unix_s`.
pub fn signal_is_green(phase_offset_s: u32, ew_axis: bool, unix_s: f64) -> bool {
    let phase = (unix_s + f64::from(phase_offset_s)).rem_euclid(SIGNAL_CYCLE_S);
    if ew_axis {
        phase < SIGNAL_GREEN_S
    } else {
        (30.0..30.0 + SIGNAL_GREEN_S).contains(&phase)
    }
}

/// Returns the hourly demand multiplier (`0.08..=1.0`) for local BRT hour `0.0..24.0` and whether
/// it is a weekend/holiday beach day.
pub fn hourly_demand(brt_hour: f64, weekend: bool) -> f32 {
    let h = brt_hour.rem_euclid(24.0);
    // Piecewise smooth keyframes: (hour, weekday_factor, weekend_factor).
    const CURVE: [(f64, f32, f32); 13] = [
        (0.0, 0.14, 0.22),
        (3.0, 0.08, 0.10),
        (5.0, 0.14, 0.12),
        (7.0, 0.50, 0.28),
        (8.0, 0.62, 0.42),
        (10.0, 0.48, 0.64),
        (12.0, 0.52, 0.72),
        (14.0, 0.48, 0.75),
        (16.0, 0.56, 0.72),
        (18.0, 0.68, 0.64),
        (20.0, 0.44, 0.48),
        (22.0, 0.26, 0.34),
        (24.0, 0.14, 0.22),
    ];
    for w in CURVE.windows(2) {
        let (h0, wd0, we0) = w[0];
        let (h1, wd1, we1) = w[1];
        if h >= h0 && h <= h1 {
            let t = ((h - h0) / (h1 - h0)) as f32;
            let (a, b) = if weekend { (we0, we1) } else { (wd0, wd1) };
            return a + (b - a) * t;
        }
    }
    0.2
}

/// Target active cars at `unix_s`, multiplying [`hourly_demand`] by
/// [`itaverso_shared::season::crowd_factor`] and clamping to `max_cars`.
pub fn target_active_cars(unix_s: f64, max_cars: usize) -> usize {
    if max_cars == 0 || !unix_s.is_finite() {
        return 0;
    }
    let brt_sec = unix_s + BRT_OFFSET_S as f64;
    let brt_hour = brt_sec.rem_euclid(SECONDS_PER_DAY as f64) / 3600.0;
    let weekend = Date::from_unix_s(unix_s).is_some_and(|d| d.is_weekend());
    let season = crowd_factor(unix_s);
    let raw = (hourly_demand(brt_hour, weekend) * season).min(1.0);
    ((raw * max_cars as f32).round() as usize).clamp(1, max_cars)
}

/// Service day start (`03:00:00` BRT <= `unix_s`), in integer UTC seconds.
pub fn service_day_start_s(unix_s: f64) -> i64 {
    let sec = unix_s.floor() as i64;
    let shifted = sec + BRT_OFFSET_S - SERVICE_ROLLOVER_BRT_S;
    let day = shifted.div_euclid(SECONDS_PER_DAY);
    day * SECONDS_PER_DAY + SERVICE_ROLLOVER_BRT_S - BRT_OFFSET_S
}

/// Safety & traffic counters collected during stepping (verified in tests and `/metrics`).
#[derive(Clone, Copy, Debug, Default)]
pub struct StepStats {
    pub signal_green_crossings: u64,
    pub red_light_violations: u64,
    pub oneway_violations: u64,
    pub gap_violations: u64,
    pub red_stops: u64,
    pub sign_stops: u64,
    pub trips_started: u64,
    pub trips_completed: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ActiveCar {
    route_idx: u32,
    step_idx: u16,
    edge_s: f32,
    speed_mps: f32,
    speed_factor: f32,
    style: u8,
    lane_slot: u8,
    dwell_s: f32,
    cleared_ctrl: u32,
    trip_elapsed_s: i64,
}

#[derive(Clone, Debug)]
struct CarSlot {
    trip_seq: u32,
    cooldown_s: i64,
    active: Option<ActiveCar>,
}

/// Output snapshot of a simulated car at `sim_time_s`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarState {
    pub slot: usize,
    pub id: u64,
    pub pos_px: [f32; 2],
    pub heading_deg: f32,
    pub speed_mps: f32,
    pub style: u8,
    pub route_idx: u32,
    pub beach_sp55: bool,
    pub stopped_at_signal: bool,
}

/// Deterministic traffic simulation engine on a [`RoadCatalog`].
#[derive(Clone, Debug)]
pub struct CarSim {
    catalog: Arc<RoadCatalog>,
    seed: u64,
    max_cars: usize,
    day_anchor_s: i64,
    sim_time_s: i64,
    slots: Vec<CarSlot>,
    stats: StepStats,
    scratch_occ: Vec<(usize, f32, f32, usize)>,
    min_entry_s: Vec<f32>,
    dirty_entries: Vec<usize>,
    next_snap_buf: Vec<Option<(usize, f32, f32)>>,
}

impl CarSim {
    /// Construct and advance deterministically from the service day's `03:00 BRT` anchor to
    /// `target_unix_s` (floored to integer seconds).
    pub fn at(catalog: Arc<RoadCatalog>, seed: u64, max_cars: usize, target_unix_s: f64) -> Self {
        let day_anchor_s = service_day_start_s(target_unix_s);
        let mut sim = Self::from_anchor(catalog, seed, max_cars, day_anchor_s);
        let target_s = target_unix_s.floor() as i64;
        sim.advance_to(target_s);
        sim
    }

    pub fn from_anchor(
        catalog: Arc<RoadCatalog>,
        seed: u64,
        max_cars: usize,
        anchor_s: i64,
    ) -> Self {
        let n_edges = catalog.edges.len();
        Self {
            catalog,
            seed,
            max_cars,
            day_anchor_s: anchor_s,
            sim_time_s: anchor_s,
            slots: (0..max_cars)
                .map(|_| CarSlot {
                    trip_seq: 0,
                    cooldown_s: 0,
                    active: None,
                })
                .collect(),
            stats: StepStats::default(),
            scratch_occ: Vec::with_capacity(max_cars),
            min_entry_s: vec![f32::INFINITY; n_edges],
            dirty_entries: Vec::with_capacity(max_cars),
            next_snap_buf: vec![None; max_cars],
        }
    }

    pub fn sim_time_s(&self) -> i64 {
        self.sim_time_s
    }

    pub fn stats(&self) -> StepStats {
        self.stats
    }

    /// Advance the simulation to integer `target_unix_s`. If `target_unix_s` crossed into a new
    /// `03:00 BRT` service day, rolls over deterministically at `service_day_start_s`.
    pub fn advance_to(&mut self, target_unix_s: i64) {
        let anchor = service_day_start_s(target_unix_s as f64);
        if anchor != self.day_anchor_s || target_unix_s < self.sim_time_s {
            self.day_anchor_s = anchor;
            self.sim_time_s = anchor;
            for slot in &mut self.slots {
                slot.trip_seq = 0;
                slot.cooldown_s = 0;
                slot.active = None;
            }
        }
        while self.sim_time_s < target_unix_s {
            self.step_one();
        }
    }

    /// Current active simulated cars with projected canvas coordinates and true-north headings.
    pub fn active_states(&self) -> Vec<CarState> {
        let mut out = Vec::with_capacity(self.max_cars);
        let t_f = self.sim_time_s as f64;
        for (slot_idx, slot) in self.slots.iter().enumerate() {
            let Some(car) = slot.active else { continue };
            let route = &self.catalog.routes[car.route_idx as usize];
            let step = route.steps[car.step_idx as usize];
            let de = &self.catalog.edges[step.dir_idx];
            let (pos_px, heading_deg) = interpolate_car_pose(de, car.edge_s, car.lane_slot);
            let stopped_at_signal = car.speed_mps == 0.0
                && de.controls.iter().any(|c| {
                    matches!(c.kind, ControlKind::TrafficSignals { phase_offset_s, ew_axis }
                        if (c.s_line - car.edge_s).abs() <= 0.5 && !signal_is_green(phase_offset_s, ew_axis, t_f))
                });
            out.push(CarState {
                slot: slot_idx,
                id: entity_id(Kind::Car, slot_idx as u64 + 1),
                pos_px,
                heading_deg,
                speed_mps: car.speed_mps,
                style: car.style,
                route_idx: car.route_idx,
                beach_sp55: route.beach_sp55,
                stopped_at_signal,
            });
        }
        out
    }

    /// Advance exactly one 1.0 s step.
    pub fn step_one(&mut self) {
        if self.catalog.routes.is_empty() || self.max_cars == 0 {
            self.sim_time_s += 1;
            return;
        }
        let next_t = self.sim_time_s + 1;
        let t_f = self.sim_time_s as f64;
        let next_t_f = next_t as f64;
        let target = target_active_cars(t_f, self.max_cars);
        let weekend_beach =
            Date::from_unix_s(t_f).is_some_and(|d| d.is_weekend()) || crowd_factor(t_f) > 1.3;

        // Track occupied entry edges `[0.0..MIN_GAP_M]` so spawned cars start with safe headroom.
        for slot in &self.slots {
            if let Some(car) = slot.active {
                let dir_idx = self.catalog.routes[car.route_idx as usize].steps
                    [car.step_idx as usize]
                    .dir_idx;
                let prev = self.min_entry_s[dir_idx];
                if prev.is_infinite() {
                    self.dirty_entries.push(dir_idx);
                }
                if car.edge_s < prev {
                    self.min_entry_s[dir_idx] = car.edge_s;
                }
            }
        }

        // 1. Spawn idle slots up to `target` deterministically.
        for (slot_idx, slot) in self.slots.iter_mut().enumerate() {
            if slot.active.is_some() {
                continue;
            }
            if slot_idx >= target {
                continue;
            }
            if slot.cooldown_s > 0 {
                slot.cooldown_s -= 1;
                continue;
            }
            slot.trip_seq = slot.trip_seq.wrapping_add(1);
            let h = mix64(
                self.seed
                    ^ ((self.day_anchor_s as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
                    ^ ((slot_idx as u64) << 32)
                    ^ u64::from(slot.trip_seq),
            );
            let mut chosen = None;
            for probe in 0..4u64 {
                let r_idx = pick_route(&self.catalog, mix64(h ^ probe), weekend_beach);
                let first_dir = self.catalog.routes[r_idx].steps[0].dir_idx;
                if self.min_entry_s[first_dir] >= MIN_GAP_M {
                    chosen = Some(r_idx);
                    if self.min_entry_s[first_dir].is_infinite() {
                        self.dirty_entries.push(first_dir);
                    }
                    self.min_entry_s[first_dir] = 0.0;
                    break;
                }
            }
            let Some(route_idx) = chosen else {
                slot.cooldown_s = 1;
                continue;
            };
            let route = &self.catalog.routes[route_idx];
            let first_dir = route.steps[0].dir_idx;
            let first_de = &self.catalog.edges[first_dir];
            let speed_factor = 0.88 + ((h >> 8) & 0xFF) as f32 * (0.17 / 255.0);
            let init_speed = (first_de.maxspeed_mps * speed_factor * 0.75).min(12.0);
            slot.active = Some(ActiveCar {
                route_idx: route_idx as u32,
                step_idx: 0,
                edge_s: 0.0,
                speed_mps: init_speed,
                speed_factor,
                style: ((h >> 16) % 10) as u8,
                lane_slot: ((h >> 24) & 1) as u8,
                dwell_s: 0.0,
                cleared_ctrl: u32::MAX,
                trip_elapsed_s: 0,
            });
            self.stats.trips_started += 1;
        }

        // 2. Build spatial car-following index across directed edges (zero allocations).
        self.scratch_occ.clear();
        for (slot_idx, slot) in self.slots.iter().enumerate() {
            let Some(car) = slot.active else { continue };
            let dir_idx =
                self.catalog.routes[car.route_idx as usize].steps[car.step_idx as usize].dir_idx;
            self.scratch_occ
                .push((dir_idx, car.edge_s, car.speed_mps, slot_idx));
        }
        self.scratch_occ.sort_unstable_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.total_cmp(&b.1))
                .then_with(|| a.3.cmp(&b.3))
        });

        self.next_snap_buf.fill(None);
        for w in self.scratch_occ.windows(2) {
            if w[0].0 == w[1].0 {
                let gap = w[1].1 - w[0].1;
                if gap < MIN_GAP_M - 1.5 && w[0].1 > 0.5 && w[1].1 > 0.5 {
                    self.stats.gap_violations += 1;
                }
                self.next_snap_buf[w[0].3] = Some((w[1].3, gap, w[1].2));
            }
        }

        // 3. Advance every active car with hard one-way, signal, stop-sign, and gap invariants.
        for (slot_idx, slot) in self.slots.iter_mut().enumerate() {
            let Some(mut car) = slot.active else { continue };
            car.trip_elapsed_s += 1;
            let route = &self.catalog.routes[car.route_idx as usize];
            let step = route.steps[car.step_idx as usize];
            let de = &self.catalog.edges[step.dir_idx];

            if de.oneway && !step.dir_idx.is_multiple_of(2) {
                self.stats.oneway_violations += 1;
            }

            // Compute distance to leader (on current edge or start of next edge).
            let mut leader_gap = f32::INFINITY;
            let mut leader_speed = de.maxspeed_mps;
            if let Some((_, gap, lspd)) = self.next_snap_buf[slot_idx] {
                leader_gap = gap;
                leader_speed = lspd;
            } else if usize::from(car.step_idx) + 1 < route.steps.len() {
                let next_dir = route.steps[usize::from(car.step_idx) + 1].dir_idx;
                let entry_s = self.min_entry_s[next_dir];
                if entry_s.is_finite() {
                    leader_gap = (de.length_m - car.edge_s).max(0.0) + entry_s;
                    leader_speed = 0.0;
                }
            }

            // Inspect upcoming traffic control on the current directed edge.
            let mut ctrl_dist = f32::INFINITY;
            let mut ctrl_stop = false;
            let mut active_ctrl: Option<(u32, &ControlPoint)> = None;
            for (ci, cp) in de.controls.iter().enumerate() {
                let key = (u32::from(car.step_idx) << 16) | (ci as u32);
                if cp.s_line + 0.05 < car.edge_s {
                    continue;
                }
                match cp.kind {
                    ControlKind::TrafficSignals {
                        phase_offset_s,
                        ew_axis,
                    } => {
                        let green_now = signal_is_green(phase_offset_s, ew_axis, t_f)
                            && signal_is_green(phase_offset_s, ew_axis, next_t_f);
                        if !green_now {
                            ctrl_dist = (cp.s_line - car.edge_s).max(0.0);
                            ctrl_stop = true;
                            active_ctrl = Some((key, cp));
                            break;
                        } else if car.edge_s <= cp.s_line {
                            active_ctrl = Some((key, cp));
                            break;
                        }
                    }
                    ControlKind::Stop | ControlKind::GiveWay => {
                        if car.cleared_ctrl != key {
                            ctrl_dist = (cp.s_line - car.edge_s).max(0.0);
                            ctrl_stop = true;
                            active_ctrl = Some((key, cp));
                            break;
                        }
                    }
                }
            }

            // Handle stop/give-way dwell once at stop line.
            if let Some((key, cp)) = active_ctrl
                && matches!(cp.kind, ControlKind::Stop | ControlKind::GiveWay)
                && ctrl_dist <= 0.6
            {
                if car.dwell_s <= 0.0 && car.cleared_ctrl != key {
                    car.dwell_s = match cp.kind {
                        ControlKind::Stop => STOP_DWELL_S,
                        ControlKind::GiveWay => GIVE_WAY_DWELL_S,
                        ControlKind::TrafficSignals { .. } => 0.0,
                    };
                    self.stats.sign_stops += 1;
                }
                if car.dwell_s > 0.0 {
                    car.dwell_s = (car.dwell_s - SIM_DT_S as f32).max(0.0);
                    car.speed_mps = 0.0;
                    car.edge_s = cp.s_line;
                    if car.dwell_s == 0.0 {
                        car.cleared_ctrl = key;
                    }
                    slot.active = Some(car);
                    continue;
                }
            }

            // Desired speed from edge maxspeed, car-following gap, and upcoming signal/stop.
            let mut v_des = de.maxspeed_mps * car.speed_factor;
            if leader_gap < 30.0 {
                if leader_gap <= MIN_GAP_M {
                    v_des = 0.0;
                } else {
                    let safe_v = ((leader_gap - MIN_GAP_M) * 0.6).max(0.0);
                    v_des = v_des.min(safe_v.max(leader_speed * 0.9));
                }
            }
            if ctrl_stop && ctrl_dist < 45.0 {
                let brake_v = (2.0 * 2.4 * ctrl_dist).sqrt();
                v_des = v_des.min(brake_v);
                if ctrl_dist <= 0.3 {
                    v_des = 0.0;
                }
            }

            let dv = v_des - car.speed_mps;
            let max_dv = if dv >= 0.0 {
                MAX_ACCEL_MPS2 * SIM_DT_S as f32
            } else {
                MAX_DECEL_MPS2 * SIM_DT_S as f32
            };
            car.speed_mps = (car.speed_mps + dv.clamp(-max_dv, max_dv)).max(0.0);
            let mut ds = car.speed_mps * SIM_DT_S as f32;

            if leader_gap.is_finite() {
                ds = ds.min((leader_gap - MIN_GAP_M).max(0.0));
            }
            if ctrl_stop {
                if ctrl_dist <= 0.5
                    && car.speed_mps < 0.25
                    && let Some((_, cp)) = active_ctrl
                    && matches!(cp.kind, ControlKind::TrafficSignals { .. })
                {
                    self.stats.red_stops += 1;
                }
                ds = ds.min(ctrl_dist);
                if (ds - ctrl_dist).abs() < 1e-4 && ctrl_dist <= ds + 0.05 {
                    car.speed_mps = 0.0;
                }
            }

            // Advance along current and any short subsequent junction edges cleanly while enforcing
            // signals and stop controls on every edge entered.
            let mut remaining = ds;
            let mut finished = false;
            for _ in 0..6 {
                let cur_route = &self.catalog.routes[car.route_idx as usize];
                let cur_step = cur_route.steps[car.step_idx as usize];
                let cur_de = &self.catalog.edges[cur_step.dir_idx];
                let old_s = car.edge_s;
                let proposed_s = old_s + remaining;

                // Enforce any control point between `old_s` and `proposed_s`.
                let mut blocked_at: Option<f32> = None;
                for (ci, cp) in cur_de.controls.iter().enumerate() {
                    let key = (u32::from(car.step_idx) << 16) | (ci as u32);
                    if cp.s_line >= old_s - 1e-4 && proposed_s > cp.s_line {
                        match cp.kind {
                            ControlKind::TrafficSignals {
                                phase_offset_s,
                                ew_axis,
                            } => {
                                let ok = signal_is_green(phase_offset_s, ew_axis, t_f)
                                    && signal_is_green(phase_offset_s, ew_axis, next_t_f);
                                if !ok {
                                    blocked_at = Some(cp.s_line);
                                    self.stats.red_stops += 1;
                                    break;
                                } else {
                                    self.stats.signal_green_crossings += 1;
                                }
                            }
                            ControlKind::Stop | ControlKind::GiveWay => {
                                if car.cleared_ctrl != key {
                                    blocked_at = Some(cp.s_line);
                                    break;
                                }
                            }
                        }
                    }
                }
                if let Some(stop_s) = blocked_at {
                    car.edge_s = stop_s;
                    car.speed_mps = 0.0;
                    break;
                }

                // Double-check strict red-light invariant before crossing any TrafficSignals line.
                for cp in &cur_de.controls {
                    if let ControlKind::TrafficSignals {
                        phase_offset_s,
                        ew_axis,
                    } = cp.kind
                        && old_s <= cp.s_line
                        && proposed_s > cp.s_line
                        && !(signal_is_green(phase_offset_s, ew_axis, t_f)
                            && signal_is_green(phase_offset_s, ew_axis, next_t_f))
                    {
                        self.stats.red_light_violations += 1;
                    }
                }

                if proposed_s < cur_de.length_m {
                    car.edge_s = proposed_s;
                    break;
                }

                remaining = proposed_s - cur_de.length_m;
                if usize::from(car.step_idx) + 1 >= cur_route.steps.len() {
                    finished = true;
                    break;
                }
                let next_step = cur_route.steps[usize::from(car.step_idx) + 1];
                let next_de = &self.catalog.edges[next_step.dir_idx];
                if next_de.oneway && !next_step.dir_idx.is_multiple_of(2) {
                    self.stats.oneway_violations += 1;
                }
                // Check next edge queue clearance and reserve entry gap immediately so merging
                // streams from multiple incoming edges cannot overlap at entry.
                let next_entry = self.min_entry_s[next_step.dir_idx];
                if next_entry < MIN_GAP_M {
                    car.edge_s = (cur_de.length_m - 0.5).max(0.0);
                    car.speed_mps = 0.0;
                    break;
                }
                car.step_idx += 1;
                car.edge_s = 0.0;
                if next_entry.is_infinite() {
                    self.dirty_entries.push(next_step.dir_idx);
                }
                self.min_entry_s[next_step.dir_idx] = 0.0;
                if remaining <= 0.05 {
                    break;
                }
            }

            if finished || car.trip_elapsed_s >= MAX_TRIP_DURATION_S {
                slot.active = None;
                let h = mix64(
                    self.seed
                        ^ ((slot_idx as u64) << 16)
                        ^ u64::from(slot.trip_seq)
                        ^ (next_t as u64),
                );
                slot.cooldown_s = 2 + (h % 8) as i64;
                self.stats.trips_completed += 1;
            } else {
                slot.active = Some(car);
            }
        }

        for idx in self.dirty_entries.drain(..) {
            self.min_entry_s[idx] = f32::INFINITY;
        }
        self.sim_time_s = next_t;
    }
}

fn interpolate_car_pose(de: &DirEdge, edge_s: f32, lane_slot: u8) -> ([f32; 2], f32) {
    let s = edge_s.clamp(0.0, de.length_m);
    let seg = segment_at(&de.segs, s).expect("edge always has >= 1 segment");
    let span = (seg.s_end - seg.s_start).max(1e-4);
    let t = ((s - seg.s_start) / span).clamp(0.0, 1.0);
    let base_x = seg.p0[0] + (seg.p1[0] - seg.p0[0]) * t;
    let base_y = seg.p0[1] + (seg.p1[1] - seg.p0[1]) * t;

    let offset_m = if !de.oneway {
        RIGHT_LANE_OFFSET_M
    } else if de.lanes >= 2 {
        if lane_slot == 0 { -1.1 } else { 1.1 }
    } else {
        0.0
    };
    let pos = [
        base_x + seg.right_px_per_m[0] * offset_m,
        base_y + seg.right_px_per_m[1] * offset_m,
    ];
    (pos, seg.heading_deg)
}

fn pick_route(catalog: &RoadCatalog, h: u64, weekend_beach: bool) -> usize {
    if weekend_beach && !catalog.beach_routes.is_empty() && (h % 10) < 6 {
        return catalog.beach_routes[((h >> 12) as usize) % catalog.beach_routes.len()];
    }
    if !catalog.general_routes.is_empty() && (h % 10) >= 4 {
        return catalog.general_routes[((h >> 12) as usize) % catalog.general_routes.len()];
    }
    ((h >> 12) as usize) % catalog.routes.len()
}

fn mix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

#[derive(Clone, Copy, Debug)]
struct Rng64(u64);

impl Rng64 {
    fn new(seed: u64) -> Self {
        Self(mix64(seed | 1))
    }
    fn next(&mut self) -> u64 {
        self.0 = mix64(self.0);
        self.0
    }
    fn index(&mut self, len: usize) -> usize {
        (self.next() as usize) % len.max(1)
    }
}

fn dist_sq(a: [f32; 2], b: [f32; 2]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    dx * dx + dy * dy
}

#[derive(Clone, Copy, Debug)]
struct PublishedCar {
    pos: [f32; 2],
    heading_deg: f32,
    speed_mps: f32,
    at_s: i64,
}

/// Dead-reckoning publisher writing simulated cars into [`World`] while keeping Delta rate small.
pub struct CarPublisher {
    east_px_per_m: [f32; 2],
    north_px_per_m: [f32; 2],
    published: Vec<Option<PublishedCar>>,
    prev_stats: StepStats,
}

impl CarPublisher {
    pub fn new(catalog: &RoadCatalog, max_cars: usize) -> Self {
        Self {
            east_px_per_m: catalog.east_px_per_m,
            north_px_per_m: catalog.north_px_per_m,
            published: vec![None; max_cars],
            prev_stats: StepStats::default(),
        }
    }

    pub fn sync(&mut self, sim: &CarSim, world: &World, metrics: &CarMetrics, now_ms: u64) {
        let now_s = sim.sim_time_s();
        let active = sim.active_states();
        let mut seen = vec![false; self.published.len()];
        let mut stopped_signal = 0usize;

        for st in &active {
            seen[st.slot] = true;
            if st.stopped_at_signal {
                stopped_signal += 1;
            }
            let needs_send = match self.published[st.slot] {
                None => true,
                Some(pub_car) => self.diverged(&pub_car, st, now_s),
            };
            if needs_send {
                world.upsert(Entity {
                    id: st.id,
                    pos: Some(ProtoVec2 {
                        x: st.pos_px[0],
                        y: st.pos_px[1],
                    }),
                    heading_deg: Some(st.heading_deg),
                    speed_ms: Some(st.speed_mps),
                    altitude_m: None,
                    updated_ms: now_ms,
                    payload: Some(Payload::Car(Box::new(Car { style: st.style }))),
                });
                self.published[st.slot] = Some(PublishedCar {
                    pos: st.pos_px,
                    heading_deg: st.heading_deg,
                    speed_mps: st.speed_mps,
                    at_s: now_s,
                });
                metrics.published_upserts_total.fetch_add(1, Relaxed);
            }
        }

        for (slot, slot_pub) in self.published.iter_mut().enumerate() {
            if !seen[slot] && slot_pub.is_some() {
                world.remove(entity_id(Kind::Car, slot as u64 + 1));
                *slot_pub = None;
                metrics.published_removals_total.fetch_add(1, Relaxed);
            }
        }

        let target = target_active_cars(now_s as f64, sim.max_cars);
        metrics.target_cars.store(target, Relaxed);
        metrics.active_cars.store(active.len(), Relaxed);
        metrics.stopped_signal.store(stopped_signal, Relaxed);

        let stats = sim.stats();
        metrics
            .trips_started_total
            .fetch_add(stats.trips_started - self.prev_stats.trips_started, Relaxed);
        metrics.trips_completed_total.fetch_add(
            stats.trips_completed - self.prev_stats.trips_completed,
            Relaxed,
        );
        metrics
            .red_signal_stops_total
            .fetch_add(stats.red_stops - self.prev_stats.red_stops, Relaxed);
        metrics
            .sign_stops_total
            .fetch_add(stats.sign_stops - self.prev_stats.sign_stops, Relaxed);
        self.prev_stats = stats;
    }

    fn diverged(&self, prev: &PublishedCar, cur: &CarState, now_s: i64) -> bool {
        let dt = now_s - prev.at_s;
        if dt >= PUBLISH_KEEPALIVE_S {
            return true;
        }
        if (prev.speed_mps < 0.05) != (cur.speed_mps < 0.05) {
            return true;
        }
        if (cur.speed_mps - prev.speed_mps).abs() >= 1.2 {
            return true;
        }
        if angle_diff_deg(cur.heading_deg, prev.heading_deg) >= 6.0 {
            return true;
        }
        let dt_f = dt.max(0) as f32;
        let (s, c) = prev.heading_deg.to_radians().sin_cos();
        let vx = (self.east_px_per_m[0] * s + self.north_px_per_m[0] * c) * prev.speed_mps;
        let vy = (self.east_px_per_m[1] * s + self.north_px_per_m[1] * c) * prev.speed_mps;
        let pred = [prev.pos[0] + vx * dt_f, prev.pos[1] + vy * dt_f];
        // ~2.0 m dead-reckon drift tolerance keeps curves crisp and straight corridors light.
        dist_sq(pred, cur.pos_px) >= 8.0 * 8.0
    }
}

fn angle_diff_deg(a: f32, b: f32) -> f32 {
    let d = (a - b + 180.0).rem_euclid(360.0) - 180.0;
    d.abs()
}

fn unix_now_s() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

/// Async server task running deterministic simulated cars into `world` until shutdown.
pub async fn run(
    world: Arc<World>,
    metrics: Arc<CarMetrics>,
    seed: u64,
    max_cars: usize,
    mut shutdown: watch::Receiver<bool>,
) {
    if max_cars == 0 {
        return;
    }
    let boot_s = unix_now_s();
    let init = tokio::task::spawn_blocking(move || {
        let graph = RoadGraph::load_from_env_or_default()?;
        let catalog = Arc::new(RoadCatalog::build(&graph, seed));
        let sim = CarSim::at(catalog.clone(), seed, max_cars, boot_s);
        let pub_state = CarPublisher::new(&catalog, max_cars);
        Ok::<_, crate::roads::RoadGraphError>((catalog, sim, pub_state))
    })
    .await;

    let (catalog, mut sim, mut publisher) = match init {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => {
            warn!("cars simulation disabled: failed to load road graph: {e}");
            return;
        }
        Err(e) => {
            warn!("cars simulation init task failed: {e}");
            return;
        }
    };

    info!(
        routes = catalog.route_count(),
        max_cars,
        seed,
        sim_time_s = sim.sim_time_s(),
        "cars simulation started"
    );

    let now_ms = (unix_now_s() * 1000.0) as u64;
    publisher.sync(&sim, &world, &metrics, now_ms);

    let mut tick = tokio::time::interval(Duration::from_secs(1));
    tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
    tick.tick().await;

    loop {
        tokio::select! {
            r = shutdown.changed() => {
                if r.is_err() || *shutdown.borrow() {
                    break;
                }
            }
            _ = tick.tick() => {
                let now_f = unix_now_s();
                let now_s = now_f.floor() as i64;
                sim.advance_to(now_s);
                publisher.sync(&sim, &world, &metrics, (now_f * 1000.0) as u64);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{session, viewport::Area};
    use itaverso_proto::{
        encode_server,
        live::{Delta, Rect, ServerBody, ServerMessage},
    };
    use itaverso_shared::daylight::BRT_OFFSET_S;
    use itaverso_shared::sun::days_from_civil;
    use std::sync::OnceLock;

    fn brt_unix(y: i32, m: u8, d: u8, hh: i64, mm: i64) -> f64 {
        let days = days_from_civil(y, m as u32, d as u32);
        (days * SECONDS_PER_DAY + hh * 3_600 + mm * 60 - BRT_OFFSET_S) as f64
    }

    fn shared_catalog() -> Arc<RoadCatalog> {
        static CATALOG: OnceLock<Arc<RoadCatalog>> = OnceLock::new();
        CATALOG
            .get_or_init(|| {
                let graph = RoadGraph::load_default().expect("embedded roads.bin parses");
                Arc::new(RoadCatalog::build(&graph, DEFAULT_CAR_SEED))
            })
            .clone()
    }

    #[test]
    fn deterministic_replay_matches_across_restarts_and_differs_across_seeds() {
        let cat = shared_catalog();
        let t_target = brt_unix(2026, 5, 12, 8, 30);

        let a = CarSim::at(cat.clone(), DEFAULT_CAR_SEED, DEFAULT_CAR_CAP, t_target);
        // Simulate a server booted 30 min earlier and stepped live up to t_target.
        let mut b = CarSim::at(
            cat.clone(),
            DEFAULT_CAR_SEED,
            DEFAULT_CAR_CAP,
            t_target - 1800.0,
        );
        b.advance_to(t_target as i64);

        let sa = a.active_states();
        let sb = b.active_states();
        assert!(!sa.is_empty());
        assert_eq!(
            sa, sb,
            "cold start and warm-stepped server must match identically"
        );

        // Different seed or different time must diverge.
        let c = CarSim::at(cat.clone(), DEFAULT_CAR_SEED + 1, DEFAULT_CAR_CAP, t_target);
        let d = CarSim::at(cat, DEFAULT_CAR_SEED, DEFAULT_CAR_CAP, t_target + 60.0);
        assert_ne!(sa, c.active_states());
        assert_ne!(sa, d.active_states());
    }

    #[test]
    fn safety_invariants_hold_over_one_hour_of_simulated_traffic() {
        let cat = shared_catalog();
        // Morning rush hour: 07:30 -> 08:30 BRT on a weekday.
        let t0 = brt_unix(2026, 5, 12, 7, 30);
        let mut sim = CarSim::at(cat, DEFAULT_CAR_SEED, DEFAULT_CAR_CAP, t0);
        let start_stats = sim.stats();

        for _ in 0..3_600 {
            sim.step_one();
        }
        let end_stats = sim.stats();
        let signal_crossings =
            end_stats.signal_green_crossings - start_stats.signal_green_crossings;
        let red_stops = end_stats.red_stops - start_stats.red_stops;
        let sign_stops = end_stats.sign_stops - start_stats.sign_stops;

        assert_eq!(end_stats.red_light_violations, 0, "car ran a red light");
        assert_eq!(end_stats.oneway_violations, 0, "car drove wrong-way");
        assert_eq!(end_stats.gap_violations, 0, "car violated leader gap");
        assert!(
            signal_crossings > 0 && red_stops > 0,
            "expected cars to meet and obey signals during 1h rush (crossings={signal_crossings}, stops={red_stops})"
        );
        assert!(
            sign_stops > 0,
            "expected cars to stop at stop signs during 1h rush"
        );
    }

    #[test]
    fn demand_curve_respects_cap_hour_season_and_weekend_beach_shift() {
        let night = brt_unix(2026, 5, 12, 3, 0);
        let weekday_rush = brt_unix(2026, 5, 12, 18, 0);
        let summer_sat = brt_unix(2026, 1, 10, 14, 0);
        let carnaval_tue = brt_unix(2027, 2, 9, 15, 0);

        let n_night = target_active_cars(night, DEFAULT_CAR_CAP);
        let n_rush = target_active_cars(weekday_rush, DEFAULT_CAR_CAP);
        let n_summer = target_active_cars(summer_sat, DEFAULT_CAR_CAP);
        let n_carnaval = target_active_cars(carnaval_tue, DEFAULT_CAR_CAP);

        assert!(
            n_night < n_rush,
            "night {n_night} should be < rush {n_rush}"
        );
        assert!(n_rush <= DEFAULT_CAR_CAP);
        assert!(n_summer >= n_rush && n_summer <= DEFAULT_CAR_CAP);
        assert_eq!(n_carnaval, DEFAULT_CAR_CAP);

        // Weekend beach traffic routes higher fraction via Av. Presidente Vargas / SP-55.
        let cat = shared_catalog();
        let wd_sim = CarSim::at(cat.clone(), DEFAULT_CAR_SEED, DEFAULT_CAR_CAP, weekday_rush);
        let we_sim = CarSim::at(cat, DEFAULT_CAR_SEED, DEFAULT_CAR_CAP, summer_sat);
        let share = |sim: &CarSim| -> f64 {
            let s = sim.active_states();
            s.iter().filter(|c| c.beach_sp55).count() as f64 / s.len().max(1) as f64
        };
        assert!(
            share(&we_sim) > share(&wd_sim),
            "weekend/summer beach+SP-55 share ({:.2}) should exceed weekday ({:.2})",
            share(&we_sim),
            share(&wd_sim)
        );
    }

    #[test]
    fn default_zoom_delta_bandwidth_stays_under_20_kb_per_second() {
        let cat = shared_catalog();
        // Peak demand so we test under max 500 active cars.
        let peak_t = brt_unix(2026, 1, 10, 14, 0);
        let mut sim = CarSim::at(cat.clone(), DEFAULT_CAR_SEED, DEFAULT_CAR_CAP, peak_t);
        let n_active = sim.active_states().len();
        assert!(
            (450..=DEFAULT_CAR_CAP).contains(&n_active),
            "expected near-cap active cars at summer peak, got {n_active}"
        );

        let world = World::new(4096);
        let metrics = CarMetrics::default();
        let mut publisher = CarPublisher::new(&cat, DEFAULT_CAR_CAP);
        // Default viewer viewport around Matriz (~1280x800 + margin -> ~2000x1400 px).
        let area = Area::from_subscribe(
            &itaverso_proto::live::Subscribe {
                viewport: Some(Rect {
                    min_x: -1000.0,
                    min_y: -700.0,
                    max_x: 1000.0,
                    max_y: 700.0,
                }),
                zoom: 7.0,
            },
            200_000.0,
        )
        .unwrap();

        publisher.sync(&sim, &world, &metrics, (peak_t * 1000.0) as u64);
        let (snap_entities, mut rx) = world.snapshot(&area);
        let mut known: std::collections::HashSet<u64> =
            snap_entities.iter().map(|e| e.id).collect();
        let mut pending = crate::coalesce::Pending::default();

        let mut total_delta_bytes = 0usize;
        let secs = 60;
        for step in 1..=secs {
            sim.step_one();
            publisher.sync(
                &sim,
                &world,
                &metrics,
                ((peak_t + step as f64) * 1000.0) as u64,
            );
            while let Ok(ch) = rx.try_recv() {
                pending.push(ch);
            }
            if let Some(parts) = pending.flush(&area, &mut known) {
                let msg = ServerMessage {
                    body: Some(ServerBody::Delta(Box::new(Delta {
                        seq: step as u64,
                        upserts: Some(
                            parts
                                .upserts
                                .into_iter()
                                .map(Arc::unwrap_or_clone)
                                .collect(),
                        ),
                        removals: Some(parts.removals),
                    }))),
                };
                total_delta_bytes += encode_server(&msg).len();
            }
        }
        let avg_bps = total_delta_bytes as f64 / secs as f64;
        assert!(
            avg_bps <= 20_480.0,
            "default zoom delta bandwidth {avg_bps:.1} B/s exceeded 20 KB/s limit"
        );
        // Also touch `session` import check cleanly.
        let _ = session::run;
    }
}
