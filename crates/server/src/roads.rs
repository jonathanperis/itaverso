//! Routable road graph of Itanhaém from OpenStreetMap (#63).
//!
//! Reads the compact little-endian `itaverso-roads 1` binary built by
//! `tools/roads/build_roads.py` (defaulting to the embedded `crates/server/data/roads.bin` or an
//! `ITAVERSO_ROADS` override), validates node/edge/signal invariants and strongly connected
//! component (SCC) coverage, and provides an A* shortest-path router respecting `oneway` and
//! `maxspeed` for the car (#64) and bus (#66) simulations.
//!
//! Coordinates are **canvas px** of `docs/grid.md` (deepest level, 0.25 m/px, origin at the
//! Igreja Matriz, x right, y down) at ground height 0 m.

use std::{
    cmp::Ordering,
    collections::{BinaryHeap, HashMap},
    fmt,
    path::Path,
};

use itaverso_shared::grid::{self, LonLat};

/// Embedded municipality road graph built from cached OpenStreetMap data.
pub const DEFAULT_ROADS_BIN: &[u8] = include_bytes!("../data/roads.bin");
/// Optional environment variable pointing to an updated `roads.bin` file on disk.
pub const ROADS_ENV_VAR: &str = "ITAVERSO_ROADS";

const MAGIC: &[u8] = b"itaverso-roads 1\n";
const FLAG_ONEWAY: u8 = 1 << 0;
const FLAG_ROUNDABOUT: u8 = 1 << 1;
const UNNAMED_IDX: u16 = u16::MAX;
const NO_NODE_IDX: u32 = u32::MAX;

/// Drivable OSM `highway=*` classes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum HighwayClass {
    Motorway = 0,
    MotorwayLink = 1,
    Trunk = 2,
    TrunkLink = 3,
    Primary = 4,
    PrimaryLink = 5,
    Secondary = 6,
    SecondaryLink = 7,
    Tertiary = 8,
    TertiaryLink = 9,
    Unclassified = 10,
    Residential = 11,
    LivingStreet = 12,
    Service = 13,
}

impl HighwayClass {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Motorway),
            1 => Some(Self::MotorwayLink),
            2 => Some(Self::Trunk),
            3 => Some(Self::TrunkLink),
            4 => Some(Self::Primary),
            5 => Some(Self::PrimaryLink),
            6 => Some(Self::Secondary),
            7 => Some(Self::SecondaryLink),
            8 => Some(Self::Tertiary),
            9 => Some(Self::TertiaryLink),
            10 => Some(Self::Unclassified),
            11 => Some(Self::Residential),
            12 => Some(Self::LivingStreet),
            13 => Some(Self::Service),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Motorway => "motorway",
            Self::MotorwayLink => "motorway_link",
            Self::Trunk => "trunk",
            Self::TrunkLink => "trunk_link",
            Self::Primary => "primary",
            Self::PrimaryLink => "primary_link",
            Self::Secondary => "secondary",
            Self::SecondaryLink => "secondary_link",
            Self::Tertiary => "tertiary",
            Self::TertiaryLink => "tertiary_link",
            Self::Unclassified => "unclassified",
            Self::Residential => "residential",
            Self::LivingStreet => "living_street",
            Self::Service => "service",
        }
    }
}

/// OSM traffic control / transit node kinds attached to edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum SignalKind {
    TrafficSignals = 0,
    Stop = 1,
    GiveWay = 2,
    Crossing = 3,
    BusStop = 4,
}

impl SignalKind {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::TrafficSignals),
            1 => Some(Self::Stop),
            2 => Some(Self::GiveWay),
            3 => Some(Self::Crossing),
            4 => Some(Self::BusStop),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::TrafficSignals => "traffic_signals",
            Self::Stop => "stop",
            Self::GiveWay => "give_way",
            Self::Crossing => "crossing",
            Self::BusStop => "bus_stop",
        }
    }
}

/// Graph split vertex (intersection or way endpoint).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoadNode {
    pub osm_id: u64,
    /// Canvas px (origin at Igreja Matriz, x right, y down).
    pub pos: [f32; 2],
}

/// One split segment of an OSM drivable way.
#[derive(Clone, Debug, PartialEq)]
pub struct RoadEdge {
    pub from: usize,
    pub to: usize,
    pub way_id: u64,
    pub length_m: f32,
    pub name_idx: Option<usize>,
    pub mid_start: usize,
    pub mid_count: usize,
    pub class: HighwayClass,
    pub oneway: bool,
    pub roundabout: bool,
    pub maxspeed_kmh: u8,
    pub lanes: u8,
}

impl RoadEdge {
    /// Travel time along this edge at its posted/default `maxspeed_kmh`, in seconds.
    pub fn travel_time_s(&self) -> f64 {
        let speed_mps = f64::from(self.maxspeed_kmh.max(1)) / 3.6;
        f64::from(self.length_m) / speed_mps
    }
}

/// Traffic signal, stop sign, give-way, crossing, or bus stop attached to an edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoadSignal {
    pub osm_id: u64,
    /// Projected canvas px of the OSM node itself.
    pub pos: [f32; 2],
    pub edge_idx: usize,
    /// Graph split node if the signal sits directly on an intersection/endpoint.
    pub node_idx: Option<usize>,
    /// Normalized arc-length fraction `0.0..=1.0` along `edges[edge_idx]` (`from` -> `to`).
    pub edge_t: f32,
    pub kind: SignalKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct DirectedLink {
    edge_idx: usize,
    target: usize,
    cost_s: f64,
}

/// Validation summary and strongly connected component stats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GraphValidation {
    pub ways: usize,
    pub nodes: usize,
    pub edges: usize,
    pub signals: usize,
    pub total_length_m: f64,
    pub scc_count: usize,
    pub main_scc_nodes: usize,
    pub main_scc_length_m: f64,
    pub main_scc_length_share: f64,
}

/// One directed step along a routed path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RouteStep {
    pub edge_idx: usize,
    pub from: usize,
    pub to: usize,
    pub length_m: f32,
    pub travel_time_s: f64,
}

/// Shortest-path route produced by [`RoadGraph::shortest_path`].
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub steps: Vec<RouteStep>,
    pub total_length_m: f64,
    pub total_time_s: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoadGraphError {
    Io(String),
    Format(String),
}

impl fmt::Display for RoadGraphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(msg) => write!(f, "road graph I/O error: {msg}"),
            Self::Format(msg) => write!(f, "invalid road graph binary: {msg}"),
        }
    }
}

impl std::error::Error for RoadGraphError {}

/// Directed road graph with adjacency list and A* router.
#[derive(Clone, Debug)]
pub struct RoadGraph {
    pub osm_timestamp: String,
    pub way_ids: Vec<u64>,
    pub nodes: Vec<RoadNode>,
    pub names: Vec<String>,
    pub edges: Vec<RoadEdge>,
    pub mid_points: Vec<[f32; 2]>,
    pub signals: Vec<RoadSignal>,
    outgoing: Vec<Vec<DirectedLink>>,
    max_speed_mps: f64,
}

impl RoadGraph {
    /// Load the embedded municipality road graph (`crates/server/data/roads.bin`).
    pub fn load_default() -> Result<Self, RoadGraphError> {
        Self::from_bytes(DEFAULT_ROADS_BIN)
    }

    /// Load a `roads.bin` file from `path`.
    pub fn load_from_path(path: impl AsRef<Path>) -> Result<Self, RoadGraphError> {
        let bytes = std::fs::read(path.as_ref())
            .map_err(|e| RoadGraphError::Io(format!("{}: {e}", path.as_ref().display())))?;
        Self::from_bytes(&bytes)
    }

    /// Load from `ITAVERSO_ROADS` if set, otherwise fall back to the embedded graph.
    pub fn load_from_env_or_default() -> Result<Self, RoadGraphError> {
        match std::env::var(ROADS_ENV_VAR) {
            Ok(p) if !p.trim().is_empty() => Self::load_from_path(p.trim()),
            _ => Self::load_default(),
        }
    }

    /// Parse and validate an `itaverso-roads 1` binary payload.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, RoadGraphError> {
        let head_end = bytes
            .windows(2)
            .position(|w| w == b"\n\0")
            .ok_or_else(|| RoadGraphError::Format("missing header terminator".into()))?;
        if !bytes.starts_with(MAGIC) {
            return Err(RoadGraphError::Format("unexpected magic header".into()));
        }
        let header = std::str::from_utf8(&bytes[..head_end])
            .map_err(|_| RoadGraphError::Format("non-UTF-8 header".into()))?;
        let osm_timestamp = header
            .split("osm_timestamp=")
            .nth(1)
            .and_then(|rest| rest.split(';').next())
            .unwrap_or("unknown")
            .trim()
            .to_owned();

        let mut cur = &bytes[head_end + 2..];
        let ways_count = read_u32(&mut cur)? as usize;
        let nodes_count = read_u32(&mut cur)? as usize;
        let edges_count = read_u32(&mut cur)? as usize;
        let mid_count = read_u32(&mut cur)? as usize;
        let signals_count = read_u32(&mut cur)? as usize;
        let names_count = read_u32(&mut cur)? as usize;

        let way_bytes = ways_count
            .checked_mul(8)
            .ok_or_else(|| RoadGraphError::Format("way count overflow".into()))?;
        if cur.len() < way_bytes {
            return Err(RoadGraphError::Format("truncated way_ids table".into()));
        }
        let mut way_ids = Vec::with_capacity(ways_count);
        for _ in 0..ways_count {
            way_ids.push(read_u64(&mut cur)?);
        }

        let node_bytes = nodes_count
            .checked_mul(16)
            .ok_or_else(|| RoadGraphError::Format("node count overflow".into()))?;
        if cur.len() < node_bytes {
            return Err(RoadGraphError::Format("truncated nodes table".into()));
        }
        let mut nodes = Vec::with_capacity(nodes_count);
        for _ in 0..nodes_count {
            let osm_id = read_u64(&mut cur)?;
            let x = read_f32(&mut cur)?;
            let y = read_f32(&mut cur)?;
            if !(x.is_finite() && y.is_finite()) {
                return Err(RoadGraphError::Format("non-finite node coordinate".into()));
            }
            nodes.push(RoadNode {
                osm_id,
                pos: [x, y],
            });
        }

        let mut names = Vec::with_capacity(names_count);
        for _ in 0..names_count {
            let len = read_u16(&mut cur)? as usize;
            if cur.len() < len {
                return Err(RoadGraphError::Format("truncated names table".into()));
            }
            let (raw, rest) = cur.split_at(len);
            cur = rest;
            let s = std::str::from_utf8(raw)
                .map_err(|_| RoadGraphError::Format("non-UTF-8 road name".into()))?;
            names.push(s.to_owned());
        }

        let edge_bytes = edges_count
            .checked_mul(24)
            .ok_or_else(|| RoadGraphError::Format("edge count overflow".into()))?;
        if cur.len() < edge_bytes {
            return Err(RoadGraphError::Format("truncated edges table".into()));
        }
        let mut edges = Vec::with_capacity(edges_count);
        let mut mid_cursor = 0usize;
        let mut max_speed_kmh = 1u8;
        for _ in 0..edges_count {
            let from = read_u32(&mut cur)? as usize;
            let to = read_u32(&mut cur)? as usize;
            let way_idx = read_u32(&mut cur)? as usize;
            let length_m = read_f32(&mut cur)?;
            let raw_name = read_u16(&mut cur)?;
            let mcnt = read_u16(&mut cur)? as usize;
            let raw_class = read_u8(&mut cur)?;
            let flags = read_u8(&mut cur)?;
            let maxspeed_kmh = read_u8(&mut cur)?;
            let lanes = read_u8(&mut cur)?;

            if from >= nodes_count || to >= nodes_count {
                return Err(RoadGraphError::Format(
                    "edge node index out of range".into(),
                ));
            }
            let way_id = *way_ids
                .get(way_idx)
                .ok_or_else(|| RoadGraphError::Format("edge way_idx out of range".into()))?;
            if !length_m.is_finite() || length_m <= 0.0 {
                return Err(RoadGraphError::Format("invalid edge length_m".into()));
            }
            let name_idx = if raw_name == UNNAMED_IDX {
                None
            } else {
                let idx = usize::from(raw_name);
                if idx >= names_count {
                    return Err(RoadGraphError::Format("edge name_idx out of range".into()));
                }
                Some(idx)
            };
            let class = HighwayClass::from_u8(raw_class)
                .ok_or_else(|| RoadGraphError::Format("unknown highway class".into()))?;
            if maxspeed_kmh == 0 || lanes == 0 {
                return Err(RoadGraphError::Format(
                    "edge speed/lanes must be >= 1".into(),
                ));
            }
            max_speed_kmh = max_speed_kmh.max(maxspeed_kmh);
            let mid_start = mid_cursor;
            mid_cursor = mid_cursor
                .checked_add(mcnt)
                .ok_or_else(|| RoadGraphError::Format("midpoint count overflow".into()))?;
            edges.push(RoadEdge {
                from,
                to,
                way_id,
                length_m,
                name_idx,
                mid_start,
                mid_count: mcnt,
                class,
                oneway: (flags & FLAG_ONEWAY) != 0,
                roundabout: (flags & FLAG_ROUNDABOUT) != 0,
                maxspeed_kmh,
                lanes,
            });
        }
        if mid_cursor != mid_count {
            return Err(RoadGraphError::Format(
                "midpoint count mismatch against header".into(),
            ));
        }

        let mid_bytes = mid_count
            .checked_mul(8)
            .ok_or_else(|| RoadGraphError::Format("midpoint table overflow".into()))?;
        if cur.len() < mid_bytes {
            return Err(RoadGraphError::Format("truncated mid_points table".into()));
        }
        let mut mid_points = Vec::with_capacity(mid_count);
        for _ in 0..mid_count {
            let x = read_f32(&mut cur)?;
            let y = read_f32(&mut cur)?;
            if !(x.is_finite() && y.is_finite()) {
                return Err(RoadGraphError::Format(
                    "non-finite midpoint coordinate".into(),
                ));
            }
            mid_points.push([x, y]);
        }

        let sig_bytes = signals_count
            .checked_mul(32)
            .ok_or_else(|| RoadGraphError::Format("signal count overflow".into()))?;
        if cur.len() < sig_bytes {
            return Err(RoadGraphError::Format("truncated signals table".into()));
        }
        let mut signals = Vec::with_capacity(signals_count);
        for _ in 0..signals_count {
            let osm_id = read_u64(&mut cur)?;
            let x = read_f32(&mut cur)?;
            let y = read_f32(&mut cur)?;
            let edge_idx = read_u32(&mut cur)? as usize;
            let raw_node = read_u32(&mut cur)?;
            let edge_t = read_f32(&mut cur)?;
            let raw_kind = read_u8(&mut cur)?;
            // 3 reserved alignment bytes
            let _ = read_u8(&mut cur)?;
            let _ = read_u8(&mut cur)?;
            let _ = read_u8(&mut cur)?;

            if !(x.is_finite() && y.is_finite() && edge_t.is_finite()) {
                return Err(RoadGraphError::Format("non-finite signal fields".into()));
            }
            if !(0.0..=1.0).contains(&edge_t) {
                return Err(RoadGraphError::Format("signal edge_t out of 0..=1".into()));
            }
            if edge_idx >= edges_count {
                return Err(RoadGraphError::Format(
                    "signal edge_idx out of range".into(),
                ));
            }
            let node_idx = if raw_node == NO_NODE_IDX {
                None
            } else {
                let idx = raw_node as usize;
                if idx >= nodes_count {
                    return Err(RoadGraphError::Format(
                        "signal node_idx out of range".into(),
                    ));
                }
                Some(idx)
            };
            let kind = SignalKind::from_u8(raw_kind)
                .ok_or_else(|| RoadGraphError::Format("unknown signal kind".into()))?;
            signals.push(RoadSignal {
                osm_id,
                pos: [x, y],
                edge_idx,
                node_idx,
                edge_t,
                kind,
            });
        }

        if !cur.is_empty() {
            return Err(RoadGraphError::Format(format!(
                "{} trailing bytes after signals table",
                cur.len()
            )));
        }

        let mut outgoing = vec![Vec::new(); nodes_count];
        for (edge_idx, e) in edges.iter().enumerate() {
            let cost_s = e.travel_time_s();
            outgoing[e.from].push(DirectedLink {
                edge_idx,
                target: e.to,
                cost_s,
            });
            if !e.oneway {
                outgoing[e.to].push(DirectedLink {
                    edge_idx,
                    target: e.from,
                    cost_s,
                });
            }
        }

        Ok(Self {
            osm_timestamp,
            way_ids,
            nodes,
            names,
            edges,
            mid_points,
            signals,
            outgoing,
            max_speed_mps: f64::from(max_speed_kmh) / 3.6,
        })
    }

    pub fn edge_name(&self, edge_idx: usize) -> Option<&str> {
        self.edges
            .get(edge_idx)
            .and_then(|e| e.name_idx)
            .and_then(|idx| self.names.get(idx))
            .map(String::as_str)
    }

    /// Full polyline in canvas px from `edge.from` to `edge.to`.
    pub fn edge_polyline(&self, edge_idx: usize) -> Option<Vec<[f32; 2]>> {
        let e = self.edges.get(edge_idx)?;
        let mut pts = Vec::with_capacity(2 + e.mid_count);
        pts.push(self.nodes[e.from].pos);
        pts.extend_from_slice(&self.mid_points[e.mid_start..e.mid_start + e.mid_count]);
        pts.push(self.nodes[e.to].pos);
        Some(pts)
    }

    /// Compute per-node Tarjan SCC ids, total SCC count, and the largest SCC id.
    fn tarjan_scc(&self) -> (Vec<usize>, usize, usize) {
        let n = self.nodes.len();
        if n == 0 || self.edges.is_empty() {
            return (Vec::new(), 0, 0);
        }

        let mut index = vec![usize::MAX; n];
        let mut lowlink = vec![0usize; n];
        let mut on_stack = vec![false; n];
        let mut stack = Vec::new();
        let mut call_stack: Vec<(usize, usize)> = Vec::new();
        let mut comp_id = vec![0usize; n];
        let mut comp_sizes: Vec<usize> = Vec::new();
        let mut cur_idx = 0usize;

        for start in 0..n {
            if index[start] != usize::MAX {
                continue;
            }
            index[start] = cur_idx;
            lowlink[start] = cur_idx;
            cur_idx += 1;
            stack.push(start);
            on_stack[start] = true;
            call_stack.push((start, 0));

            while let Some((v, ni)) = call_stack.last_mut() {
                let v = *v;
                if *ni < self.outgoing[v].len() {
                    let w = self.outgoing[v][*ni].target;
                    *ni += 1;
                    if index[w] == usize::MAX {
                        index[w] = cur_idx;
                        lowlink[w] = cur_idx;
                        cur_idx += 1;
                        stack.push(w);
                        on_stack[w] = true;
                        call_stack.push((w, 0));
                    } else if on_stack[w] {
                        lowlink[v] = lowlink[v].min(index[w]);
                    }
                } else {
                    call_stack.pop();
                    if let Some(&(parent, _)) = call_stack.last() {
                        lowlink[parent] = lowlink[parent].min(lowlink[v]);
                    }
                    if lowlink[v] == index[v] {
                        let cid = comp_sizes.len();
                        let mut count = 0usize;
                        while let Some(w) = stack.pop() {
                            on_stack[w] = false;
                            comp_id[w] = cid;
                            count += 1;
                            if w == v {
                                break;
                            }
                        }
                        comp_sizes.push(count);
                    }
                }
            }
        }

        let (main_cid, main_scc_nodes) = comp_sizes
            .iter()
            .copied()
            .enumerate()
            .max_by_key(|&(_, sz)| sz)
            .unwrap_or((0, 0));
        let _ = main_scc_nodes;
        (comp_id, comp_sizes.len(), main_cid)
    }

    /// Boolean mask indicating whether each node lies in the single largest SCC.
    pub fn main_scc_mask(&self) -> Vec<bool> {
        let (comp_id, scc_count, main_cid) = self.tarjan_scc();
        if scc_count == 0 {
            return vec![false; self.nodes.len()];
        }
        comp_id.into_iter().map(|cid| cid == main_cid).collect()
    }

    /// Compute graph counts and strongly connected component coverage (iterative Tarjan).
    pub fn validate(&self) -> GraphValidation {
        let n = self.nodes.len();
        let total_length_m: f64 = self.edges.iter().map(|e| f64::from(e.length_m)).sum();
        if n == 0 || self.edges.is_empty() {
            return GraphValidation {
                ways: self.way_ids.len(),
                nodes: n,
                edges: self.edges.len(),
                signals: self.signals.len(),
                total_length_m,
                scc_count: 0,
                main_scc_nodes: 0,
                main_scc_length_m: 0.0,
                main_scc_length_share: 0.0,
            };
        }

        let (comp_id, scc_count, main_cid) = self.tarjan_scc();
        let main_scc_nodes = comp_id.iter().filter(|&&cid| cid == main_cid).count();
        let main_scc_length_m: f64 = self
            .edges
            .iter()
            .filter(|e| comp_id[e.from] == main_cid && comp_id[e.to] == main_cid)
            .map(|e| f64::from(e.length_m))
            .sum();
        let main_scc_length_share = if total_length_m > 0.0 {
            main_scc_length_m / total_length_m
        } else {
            0.0
        };

        GraphValidation {
            ways: self.way_ids.len(),
            nodes: n,
            edges: self.edges.len(),
            signals: self.signals.len(),
            total_length_m,
            scc_count,
            main_scc_nodes,
            main_scc_length_m,
            main_scc_length_share,
        }
    }

    /// Nearest graph split node to a canvas-px coordinate.
    pub fn nearest_node(&self, canvas_px: [f32; 2]) -> Option<usize> {
        self.nodes
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                dist_sq(a.pos, canvas_px).total_cmp(&dist_sq(b.pos, canvas_px))
            })
            .map(|(i, _)| i)
    }

    /// Nearest graph split node to a geodetic coordinate.
    pub fn nearest_node_lonlat(&self, pos: LonLat) -> Option<usize> {
        let (x, y) = grid::lonlat_to_px(pos);
        self.nearest_node([x as f32, y as f32])
    }

    /// A* shortest-path routing (minimizing travel time in seconds, respecting `oneway` and `maxspeed`).
    pub fn shortest_path(&self, start_node: usize, goal_node: usize) -> Option<Route> {
        if start_node >= self.nodes.len() || goal_node >= self.nodes.len() {
            return None;
        }
        if start_node == goal_node {
            return Some(Route {
                steps: Vec::new(),
                total_length_m: 0.0,
                total_time_s: 0.0,
            });
        }

        let goal_pos = self.nodes[goal_node].pos;
        let heuristic = |node: usize| -> f64 {
            let p = self.nodes[node].pos;
            let dx = f64::from(goal_pos[0] - p[0]) * grid::METRES_PER_PX;
            let dy = f64::from(goal_pos[1] - p[1]) * grid::METRES_PER_PX;
            // Image Y is foreshortened by sin(45 deg), so planar canvas hypot is <= true ground
            // distance (0.99 factor keeps admissibility even across WGS84 tangent-plane curvature).
            0.99 * dx.hypot(dy) / self.max_speed_mps
        };

        let mut g_best: HashMap<usize, f64> = HashMap::new();
        let mut parent: HashMap<usize, (usize, usize, f64)> = HashMap::new();
        let mut heap = BinaryHeap::new();

        g_best.insert(start_node, 0.0);
        heap.push(HeapEntry {
            f: heuristic(start_node),
            g: 0.0,
            node: start_node,
        });

        while let Some(HeapEntry { g, node, .. }) = heap.pop() {
            if node == goal_node {
                let mut steps = Vec::new();
                let mut total_length_m = 0.0;
                let mut cur = goal_node;
                while let Some(&(prev, edge_idx, travel_time_s)) = parent.get(&cur) {
                    let length_m = self.edges[edge_idx].length_m;
                    total_length_m += f64::from(length_m);
                    steps.push(RouteStep {
                        edge_idx,
                        from: prev,
                        to: cur,
                        length_m,
                        travel_time_s,
                    });
                    cur = prev;
                }
                steps.reverse();
                return Some(Route {
                    steps,
                    total_length_m,
                    total_time_s: g,
                });
            }
            if g > g_best.get(&node).copied().unwrap_or(f64::INFINITY) {
                continue;
            }
            for link in &self.outgoing[node] {
                let next_g = g + link.cost_s;
                if next_g < g_best.get(&link.target).copied().unwrap_or(f64::INFINITY) {
                    g_best.insert(link.target, next_g);
                    parent.insert(link.target, (node, link.edge_idx, link.cost_s));
                    heap.push(HeapEntry {
                        f: next_g + heuristic(link.target),
                        g: next_g,
                        node: link.target,
                    });
                }
            }
        }
        None
    }

    /// Shortest path between two canvas-px positions (snapped to nearest split nodes).
    pub fn shortest_path_px(&self, start_px: [f32; 2], goal_px: [f32; 2]) -> Option<Route> {
        let start = self.nearest_node(start_px)?;
        let goal = self.nearest_node(goal_px)?;
        self.shortest_path(start, goal)
    }

    /// Shortest path between two WGS84 points (snapped to nearest split nodes).
    pub fn shortest_path_lonlat(&self, start: LonLat, goal: LonLat) -> Option<Route> {
        let start_node = self.nearest_node_lonlat(start)?;
        let goal_node = self.nearest_node_lonlat(goal)?;
        self.shortest_path(start_node, goal_node)
    }
}

#[derive(Clone, Copy, Debug)]
struct HeapEntry {
    f: f64,
    g: f64,
    node: usize,
}

impl PartialEq for HeapEntry {
    fn eq(&self, other: &Self) -> bool {
        self.f.to_bits() == other.f.to_bits() && self.node == other.node
    }
}

impl Eq for HeapEntry {}

impl PartialOrd for HeapEntry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for HeapEntry {
    fn cmp(&self, other: &Self) -> Ordering {
        // Min-heap by f-score, breaking ties deterministically by node index.
        other
            .f
            .total_cmp(&self.f)
            .then_with(|| other.node.cmp(&self.node))
    }
}

fn dist_sq(a: [f32; 2], b: [f32; 2]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    dx * dx + dy * dy
}

fn take_bytes<'a>(cur: &mut &'a [u8], n: usize) -> Result<&'a [u8], RoadGraphError> {
    if cur.len() < n {
        return Err(RoadGraphError::Format("unexpected end of binary".into()));
    }
    let (head, tail) = cur.split_at(n);
    *cur = tail;
    Ok(head)
}

fn read_u8(cur: &mut &[u8]) -> Result<u8, RoadGraphError> {
    Ok(take_bytes(cur, 1)?[0])
}

fn read_u16(cur: &mut &[u8]) -> Result<u16, RoadGraphError> {
    let b = take_bytes(cur, 2)?;
    Ok(u16::from_le_bytes([b[0], b[1]]))
}

fn read_u32(cur: &mut &[u8]) -> Result<u32, RoadGraphError> {
    let b = take_bytes(cur, 4)?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn read_u64(cur: &mut &[u8]) -> Result<u64, RoadGraphError> {
    let b = take_bytes(cur, 8)?;
    Ok(u64::from_le_bytes([
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
    ]))
}

fn read_f32(cur: &mut &[u8]) -> Result<f32, RoadGraphError> {
    let b = take_bytes(cur, 4)?;
    Ok(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a valid `itaverso-roads 1` binary buffer for unit tests.
    fn encode_test_graph(
        nodes: &[(u64, [f32; 2])],
        names: &[&str],
        way_ids: &[u64],
        // (from, to, way_idx, length_m, name_idx, mid_pts, class, oneway, roundabout, maxspeed, lanes)
        edges: &[(
            u32,
            u32,
            u32,
            f32,
            u16,
            &[[f32; 2]],
            HighwayClass,
            bool,
            bool,
            u8,
            u8,
        )],
        signals: &[(u64, [f32; 2], u32, u32, f32, SignalKind)],
    ) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(
            b"itaverso-roads 1\ntest; osm_timestamp=2026-12-08T00:00:00Z; (c) OpenStreetMap contributors, ODbL 1.0\n\0",
        );
        let mid_count: usize = edges.iter().map(|e| e.5.len()).sum();
        for v in [
            way_ids.len() as u32,
            nodes.len() as u32,
            edges.len() as u32,
            mid_count as u32,
            signals.len() as u32,
            names.len() as u32,
        ] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for &wid in way_ids {
            out.extend_from_slice(&wid.to_le_bytes());
        }
        for &(osm_id, [x, y]) in nodes {
            out.extend_from_slice(&osm_id.to_le_bytes());
            out.extend_from_slice(&x.to_le_bytes());
            out.extend_from_slice(&y.to_le_bytes());
        }
        for &nm in names {
            out.extend_from_slice(&(nm.len() as u16).to_le_bytes());
            out.extend_from_slice(nm.as_bytes());
        }
        for e in edges {
            out.extend_from_slice(&e.0.to_le_bytes());
            out.extend_from_slice(&e.1.to_le_bytes());
            out.extend_from_slice(&e.2.to_le_bytes());
            out.extend_from_slice(&e.3.to_le_bytes());
            out.extend_from_slice(&e.4.to_le_bytes());
            out.extend_from_slice(&(e.5.len() as u16).to_le_bytes());
            out.push(e.6 as u8);
            let flags = if e.7 { FLAG_ONEWAY } else { 0 } | if e.8 { FLAG_ROUNDABOUT } else { 0 };
            out.push(flags);
            out.push(e.9);
            out.push(e.10);
        }
        for e in edges {
            for &[x, y] in e.5 {
                out.extend_from_slice(&x.to_le_bytes());
                out.extend_from_slice(&y.to_le_bytes());
            }
        }
        for &(osm_id, [x, y], edge_idx, node_idx, edge_t, kind) in signals {
            out.extend_from_slice(&osm_id.to_le_bytes());
            out.extend_from_slice(&x.to_le_bytes());
            out.extend_from_slice(&y.to_le_bytes());
            out.extend_from_slice(&edge_idx.to_le_bytes());
            out.extend_from_slice(&node_idx.to_le_bytes());
            out.extend_from_slice(&edge_t.to_le_bytes());
            out.push(kind as u8);
            out.extend_from_slice(&[0u8; 3]);
        }
        out
    }

    #[test]
    fn municipality_graph_meets_counts_scc_and_signal_attachment() {
        let graph = RoadGraph::load_default().expect("embedded roads.bin loads cleanly");
        let v = graph.validate();
        assert!(
            v.ways >= 3_600,
            "expected >= 3600 drivable ways, got {}",
            v.ways
        );
        assert!(v.edges >= 3_600, "expected >= 3600 edges, got {}", v.edges);
        assert!(v.nodes >= 3_600, "expected >= 3600 nodes, got {}", v.nodes);
        assert!(
            v.main_scc_length_share >= 0.95,
            "expected >= 95% main SCC length coverage, got {:.2}%",
            v.main_scc_length_share * 100.0
        );
        assert!(
            !graph.signals.is_empty(),
            "expected signal/stop nodes in Itanhaém"
        );
        for s in &graph.signals {
            assert!(s.edge_idx < graph.edges.len());
            assert!((0.0..=1.0).contains(&s.edge_t));
            if let Some(ni) = s.node_idx {
                assert!(ni < graph.nodes.len());
            }
        }
        assert!(
            graph
                .signals
                .iter()
                .any(|s| s.kind == SignalKind::TrafficSignals)
        );
        assert!(graph.signals.iter().any(|s| s.kind == SignalKind::Stop));
        assert!(graph.signals.iter().any(|s| s.kind == SignalKind::Crossing));
        assert!(graph.signals.iter().any(|s| s.kind == SignalKind::BusStop));
    }

    #[test]
    fn routes_between_rodoviaria_and_praca_narciso_respecting_oneways() {
        let graph = RoadGraph::load_default().expect("embedded roads.bin loads cleanly");
        // Terminal Rodoviário de Itanhaém (OSM way 557388585) and Praça Narciso de Andrade (way 544665486).
        let rodoviaria = LonLat::new(-46.817_881_2, -24.184_794_3, 0.0);
        let narciso = LonLat::new(-46.788_865_1, -24.183_599_2, 0.0);

        let outbound = graph
            .shortest_path_lonlat(rodoviaria, narciso)
            .expect("route Rodoviária -> Praça Narciso de Andrade must exist");
        let inbound = graph
            .shortest_path_lonlat(narciso, rodoviaria)
            .expect("route Praça Narciso de Andrade -> Rodoviária must exist");

        assert!(
            (2_500.0..=8_000.0).contains(&outbound.total_length_m),
            "unexpected outbound length {} m",
            outbound.total_length_m
        );
        assert!(
            (2_500.0..=8_000.0).contains(&inbound.total_length_m),
            "unexpected inbound length {} m",
            inbound.total_length_m
        );
        // Verify every step strictly respects one-way directionality and matches the adjacency list.
        for route in [&outbound, &inbound] {
            for step in &route.steps {
                let edge = &graph.edges[step.edge_idx];
                if edge.oneway {
                    assert_eq!((step.from, step.to), (edge.from, edge.to));
                } else {
                    assert!(
                        (step.from == edge.from && step.to == edge.to)
                            || (step.from == edge.to && step.to == edge.from)
                    );
                }
            }
        }
        // One-way streets around Centro and SP-055 force distinct outbound and inbound edge sequences.
        let out_edges: Vec<usize> = outbound.steps.iter().map(|s| s.edge_idx).collect();
        let in_rev_edges: Vec<usize> = inbound.steps.iter().rev().map(|s| s.edge_idx).collect();
        assert_ne!(out_edges, in_rev_edges);
    }

    #[test]
    fn astar_respects_oneway_and_maxspeed() {
        // 0 -> 1 is one-way (500 m @ 20 km/h = 90 s)
        // 0 <-> 2 (300 m @ 60 km/h = 18 s) and 2 <-> 1 (300 m @ 60 km/h = 18 s)
        let bytes = encode_test_graph(
            &[(1, [0.0, 0.0]), (2, [2000.0, 0.0]), (3, [1000.0, 400.0])],
            &["Slow One-Way", "Fast Avenue"],
            &[10, 11],
            &[
                (
                    0,
                    1,
                    0,
                    500.0,
                    0,
                    &[],
                    HighwayClass::Residential,
                    true,
                    false,
                    20,
                    1,
                ),
                (
                    0,
                    2,
                    1,
                    300.0,
                    1,
                    &[],
                    HighwayClass::Secondary,
                    false,
                    false,
                    60,
                    2,
                ),
                (
                    2,
                    1,
                    1,
                    300.0,
                    1,
                    &[],
                    HighwayClass::Secondary,
                    false,
                    false,
                    60,
                    2,
                ),
            ],
            &[(99, [1000.0, 0.0], 0, NO_NODE_IDX, 0.5, SignalKind::Stop)],
        );
        let g = RoadGraph::from_bytes(&bytes).unwrap();
        // Faster route 0 -> 2 -> 1 (36 s, 600 m) beats direct 0 -> 1 (90 s, 500 m).
        let r = g.shortest_path(0, 1).unwrap();
        assert_eq!(r.steps.iter().map(|s| s.to).collect::<Vec<_>>(), vec![2, 1]);
        assert!((r.total_time_s - 36.0).abs() < 1e-6);
        assert_eq!(g.edge_name(0), Some("Slow One-Way"));
        assert_eq!(g.edge_polyline(0).unwrap(), vec![[0.0, 0.0], [2000.0, 0.0]]);

        // Now make 0 -> 2 -> 1 one-way only, and verify 1 -> 0 has NO path (respects one-way).
        let bytes_oneway = encode_test_graph(
            &[(1, [0.0, 0.0]), (2, [2000.0, 0.0])],
            &["Only East"],
            &[10],
            &[(
                0,
                1,
                0,
                500.0,
                0,
                &[],
                HighwayClass::Residential,
                true,
                false,
                30,
                1,
            )],
            &[],
        );
        let g2 = RoadGraph::from_bytes(&bytes_oneway).unwrap();
        assert!(g2.shortest_path(0, 1).is_some());
        assert!(g2.shortest_path(1, 0).is_none());
    }

    #[test]
    fn malformed_binaries_are_rejected() {
        assert!(RoadGraph::from_bytes(b"").is_err());
        assert!(RoadGraph::from_bytes(b"bad-magic\n\0").is_err());
        let mut truncated = DEFAULT_ROADS_BIN[..64].to_vec();
        truncated.extend_from_slice(b"\n\0");
        assert!(RoadGraph::from_bytes(&truncated).is_err());
    }
}
