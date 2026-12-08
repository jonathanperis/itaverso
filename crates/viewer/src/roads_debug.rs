//! `?debug=roads` overlay (#63): renders the OSM road graph (classes, one-way arrows,
//! roundabouts, traffic signals, stop/give-way signs, crossings, and bus stops) over the map.
//!
//! Nothing is fetched or built unless `?debug=roads` is passed in the query string, so normal
//! loads pay zero download or CPU cost, and `roads.bin` stays out of the wasm bundle.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, Mesh2d, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, MeshMaterial2d};
use itaverso_shared::pyramid::MATRIZ_PYRAMID_PX;

use crate::camera::CamState;
use crate::platform::{self, Params};

/// Above the map, day/night tint, paper, and frame; under live planes (25) and debug markers (30).
const ROADS_Z: f32 = 22.0;

const MAGIC: &[u8] = b"itaverso-roads 1\n";
const FLAG_ONEWAY: u8 = 1 << 0;
const FLAG_ROUNDABOUT: u8 = 1 << 1;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct RoadsDebugMaterial {}

impl Material2d for RoadsDebugMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/roads-debug.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

#[derive(Clone, Debug)]
struct DebugEdge {
    pts: Vec<Vec2>,
    class: u8,
    oneway: bool,
    roundabout: bool,
}

#[derive(Clone, Copy, Debug)]
struct DebugSignal {
    pos: Vec2,
    edge_pos: Option<Vec2>,
    kind: u8,
}

#[derive(Clone, Debug)]
pub struct ParsedRoads {
    ways: u32,
    nodes: u32,
    edges: Vec<DebugEdge>,
    signals: Vec<DebugSignal>,
}

#[derive(Resource)]
pub struct RoadsDebug {
    entity: Entity,
    mesh: Handle<Mesh>,
    parsed: Option<ParsedRoads>,
    built_bucket: Option<i32>,
}

fn canvas_to_world(cx: f32, cy: f32) -> Vec2 {
    let (ox, oy) = (MATRIZ_PYRAMID_PX.0 as f32, MATRIZ_PYRAMID_PX.1 as f32);
    Vec2::new(cx + ox, -(cy + oy))
}

fn take<'a>(cur: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    if cur.len() < n {
        return None;
    }
    let (head, tail) = cur.split_at(n);
    *cur = tail;
    Some(head)
}

fn read_u16(cur: &mut &[u8]) -> Option<u16> {
    let b = take(cur, 2)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

fn read_u32(cur: &mut &[u8]) -> Option<u32> {
    let b = take(cur, 4)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn read_f32(cur: &mut &[u8]) -> Option<f32> {
    let b = take(cur, 4)?;
    Some(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

pub fn parse_roads_bin(bytes: &[u8]) -> Option<ParsedRoads> {
    let head_end = bytes.windows(2).position(|w| w == b"\n\0")?;
    if !bytes.starts_with(MAGIC) {
        return None;
    }
    let mut cur = &bytes[head_end + 2..];
    let ways = read_u32(&mut cur)?;
    let nodes_count = read_u32(&mut cur)? as usize;
    let edges_count = read_u32(&mut cur)? as usize;
    let mid_count = read_u32(&mut cur)? as usize;
    let signals_count = read_u32(&mut cur)? as usize;
    let names_count = read_u32(&mut cur)? as usize;

    // Skip way_ids table (8 bytes each).
    take(&mut cur, (ways as usize).checked_mul(8)?)?;

    // Read node positions (osm_id u64, x f32, y f32).
    let mut nodes = Vec::with_capacity(nodes_count);
    for _ in 0..nodes_count {
        take(&mut cur, 8)?;
        let x = read_f32(&mut cur)?;
        let y = read_f32(&mut cur)?;
        if !(x.is_finite() && y.is_finite()) {
            return None;
        }
        nodes.push(canvas_to_world(x, y));
    }

    // Skip names table.
    for _ in 0..names_count {
        let len = usize::from(read_u16(&mut cur)?);
        take(&mut cur, len)?;
    }

    // Read edges (24 bytes each).
    let mut raw_edges = Vec::with_capacity(edges_count);
    let mut total_mids = 0usize;
    for _ in 0..edges_count {
        let from = read_u32(&mut cur)? as usize;
        let to = read_u32(&mut cur)? as usize;
        take(&mut cur, 4)?; // way_idx
        take(&mut cur, 4)?; // length_m
        take(&mut cur, 2)?; // name_idx
        let mid_cnt = usize::from(read_u16(&mut cur)?);
        let class = take(&mut cur, 1)?[0];
        let flags = take(&mut cur, 1)?[0];
        take(&mut cur, 2)?; // maxspeed, lanes
        if from >= nodes_count || to >= nodes_count {
            return None;
        }
        total_mids = total_mids.checked_add(mid_cnt)?;
        raw_edges.push((
            from,
            to,
            mid_cnt,
            class,
            (flags & FLAG_ONEWAY) != 0,
            (flags & FLAG_ROUNDABOUT) != 0,
        ));
    }
    if total_mids != mid_count {
        return None;
    }

    // Read mid-points.
    let mut mids = Vec::with_capacity(mid_count);
    for _ in 0..mid_count {
        let x = read_f32(&mut cur)?;
        let y = read_f32(&mut cur)?;
        if !(x.is_finite() && y.is_finite()) {
            return None;
        }
        mids.push(canvas_to_world(x, y));
    }

    let mut edges = Vec::with_capacity(edges_count);
    let mut mid_at = 0usize;
    for (from, to, mid_cnt, class, oneway, roundabout) in raw_edges {
        let mut pts = Vec::with_capacity(2 + mid_cnt);
        pts.push(nodes[from]);
        pts.extend_from_slice(&mids[mid_at..mid_at + mid_cnt]);
        pts.push(nodes[to]);
        mid_at += mid_cnt;
        edges.push(DebugEdge {
            pts,
            class,
            oneway,
            roundabout,
        });
    }

    // Read signals (32 bytes each).
    let mut signals = Vec::with_capacity(signals_count);
    for _ in 0..signals_count {
        take(&mut cur, 8)?; // osm_id
        let x = read_f32(&mut cur)?;
        let y = read_f32(&mut cur)?;
        let edge_idx = read_u32(&mut cur)? as usize;
        take(&mut cur, 4)?; // node_idx
        let edge_t = read_f32(&mut cur)?;
        let kind = take(&mut cur, 1)?[0];
        take(&mut cur, 3)?; // padding
        if !(x.is_finite() && y.is_finite() && edge_t.is_finite()) {
            return None;
        }
        let pos = canvas_to_world(x, y);
        let edge_pos = edges
            .get(edge_idx)
            .and_then(|e| sample_polyline(&e.pts, edge_t));
        signals.push(DebugSignal {
            pos,
            edge_pos,
            kind,
        });
    }

    cur.is_empty().then_some(ParsedRoads {
        ways,
        nodes: nodes_count as u32,
        edges,
        signals,
    })
}

fn sample_polyline(pts: &[Vec2], t: f32) -> Option<Vec2> {
    if pts.is_empty() {
        return None;
    }
    if pts.len() == 1 || t <= 0.0 {
        return Some(pts[0]);
    }
    let mut total = 0.0f32;
    for w in pts.windows(2) {
        total += w[0].distance(w[1]);
    }
    if total <= 0.0 || t >= 1.0 {
        return pts.last().copied();
    }
    let target = t * total;
    let mut acc = 0.0f32;
    for w in pts.windows(2) {
        let len = w[0].distance(w[1]);
        if acc + len >= target && len > 0.0 {
            let f = (target - acc) / len;
            return Some(w[0].lerp(w[1], f));
        }
        acc += len;
    }
    pts.last().copied()
}

fn lin(r: u8, g: u8, b: u8, a: u8) -> [f32; 4] {
    Color::srgba_u8(r, g, b, a).to_linear().to_f32_array()
}

fn edge_style(e: &DebugEdge, scale: f32) -> ([f32; 4], f32) {
    // Keep thin ribbons at street zoom so they align inside the drawn carriageways, while
    // clamping minimum CSS pixel width when zoomed out so the network stays legible.
    let (base_hw, min_css_hw, col): (f32, f32, [f32; 4]) = if e.roundabout {
        (5.5, 1.4, lin(194, 24, 91, 225)) // magenta-crimson roundabouts
    } else {
        match e.class {
            0..=3 => (7.5, 1.8, lin(230, 81, 0, 230)), // motorway / trunk: amber-orange
            4..=7 => (6.0, 1.5, lin(21, 101, 192, 225)), // primary / secondary: royal blue
            8..=10 => (4.5, 1.25, lin(0, 131, 143, 215)), // tertiary / unclassified: teal
            _ => (3.5, 1.05, lin(94, 53, 177, 195)),   // residential / service: indigo
        }
    };
    (col, base_hw.max(min_css_hw * scale))
}

fn push_tri(
    pos: &mut Vec<[f32; 3]>,
    col: &mut Vec<[f32; 4]>,
    idx: &mut Vec<u32>,
    pts: [Vec2; 3],
    z: f32,
    c: [f32; 4],
) {
    let base = pos.len() as u32;
    for p in pts {
        pos.push([p.x, p.y, z]);
        col.push(c);
    }
    idx.extend_from_slice(&[base, base + 1, base + 2]);
}

fn push_quad(
    pos: &mut Vec<[f32; 3]>,
    col: &mut Vec<[f32; 4]>,
    idx: &mut Vec<u32>,
    pts: [Vec2; 4],
    z: f32,
    c: [f32; 4],
) {
    let base = pos.len() as u32;
    for p in pts {
        pos.push([p.x, p.y, z]);
        col.push(c);
    }
    idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

fn push_diamond(
    pos: &mut Vec<[f32; 3]>,
    col: &mut Vec<[f32; 4]>,
    idx: &mut Vec<u32>,
    c: Vec2,
    r: f32,
    z: f32,
    color: [f32; 4],
) {
    push_quad(
        pos,
        col,
        idx,
        [
            c + Vec2::new(0.0, -r),
            c + Vec2::new(r, 0.0),
            c + Vec2::new(0.0, r),
            c + Vec2::new(-r, 0.0),
        ],
        z,
        color,
    );
}

fn build_mesh(parsed: &ParsedRoads, scale: f32) -> Mesh {
    let seg_est: usize = parsed
        .edges
        .iter()
        .map(|e| e.pts.len().saturating_sub(1))
        .sum();
    let mut pos: Vec<[f32; 3]> = Vec::with_capacity(seg_est * 3);
    let mut col: Vec<[f32; 4]> = Vec::with_capacity(seg_est * 3);
    let mut idx: Vec<u32> = Vec::with_capacity(seg_est * 6);

    // 1. Road ribbons (continuous strip per edge polyline).
    for e in &parsed.edges {
        if e.pts.len() < 2 {
            continue;
        }
        let (c, hw) = edge_style(e, scale);
        let base = pos.len() as u32;
        let last = e.pts.len() - 1;
        for i in 0..e.pts.len() {
            let perp = |a: Vec2, b: Vec2| -> Vec2 {
                let d = (b - a).normalize_or_zero();
                Vec2::new(-d.y, d.x)
            };
            let n = if i == 0 {
                perp(e.pts[0], e.pts[1])
            } else if i == last {
                perp(e.pts[last - 1], e.pts[last])
            } else {
                let n0 = perp(e.pts[i - 1], e.pts[i]);
                let n1 = perp(e.pts[i], e.pts[i + 1]);
                let sum = n0 + n1;
                if sum.length_squared() < 0.04 {
                    n0
                } else {
                    let m = sum.normalize();
                    let factor = (1.0 / m.dot(n0).max(0.5)).min(1.6);
                    m * factor
                }
            };
            let a = e.pts[i] - n * hw;
            let b = e.pts[i] + n * hw;
            pos.push([a.x, a.y, 0.0]);
            pos.push([b.x, b.y, 0.0]);
            col.push(c);
            col.push(c);
        }
        for i in 0..last as u32 {
            let v0 = base + i * 2;
            idx.extend_from_slice(&[v0, v0 + 2, v0 + 3, v0, v0 + 3, v0 + 1]);
        }
    }

    // 2. One-way directional arrowheads along every one-way edge.
    let arrow_col = lin(255, 241, 118, 245);
    let arrow_len = (10.0_f32).max(4.5 * scale);
    let arrow_hw = arrow_len * 0.52;
    let arrow_step = (260.0_f32).max(110.0 * scale);
    for e in &parsed.edges {
        if !e.oneway || e.pts.len() < 2 {
            continue;
        }
        let mut total_len = 0.0f32;
        for w in e.pts.windows(2) {
            total_len += w[0].distance(w[1]);
        }
        if total_len < arrow_len * 1.4 {
            continue;
        }
        let count = (total_len / arrow_step).floor().max(1.0) as usize;
        for k in 0..count {
            let target = (k as f32 + 0.5) * total_len / count as f32;
            let mut acc = 0.0f32;
            for w in e.pts.windows(2) {
                let len = w[0].distance(w[1]);
                if acc + len >= target && len > 0.0 {
                    let f = (target - acc) / len;
                    let center = w[0].lerp(w[1], f);
                    let dir = (w[1] - w[0]) / len;
                    let side = Vec2::new(-dir.y, dir.x);
                    let tip = center + dir * (arrow_len * 0.55);
                    let back = center - dir * (arrow_len * 0.45);
                    push_tri(
                        &mut pos,
                        &mut col,
                        &mut idx,
                        [tip, back - side * arrow_hw, back + side * arrow_hw],
                        0.1,
                        arrow_col,
                    );
                    break;
                }
                acc += len;
            }
        }
    }

    // 3. Signals, stops, give-way signs, crossings, and bus stops (with attachment tethers).
    let outline_col = lin(32, 24, 18, 245);
    let tether_col = lin(250, 204, 21, 210);
    let marker_r = (8.0_f32).max(4.5 * scale);
    let tether_hw = (1.5_f32).max(0.75 * scale);
    for s in &parsed.signals {
        if let Some(ep) = s.edge_pos
            && ep.distance(s.pos) > 2.0
        {
            let d = (ep - s.pos).normalize_or_zero();
            let n = Vec2::new(-d.y, d.x) * tether_hw;
            push_quad(
                &mut pos,
                &mut col,
                &mut idx,
                [s.pos - n, ep - n, ep + n, s.pos + n],
                0.15,
                tether_col,
            );
        }
        let inner_col = match s.kind {
            0 => lin(239, 68, 68, 255),  // traffic_signals: bright red
            1 => lin(220, 38, 38, 255),  // stop: crimson
            2 => lin(245, 158, 11, 255), // give_way: amber
            3 => lin(6, 182, 212, 255),  // crossing: cyan
            _ => lin(250, 204, 21, 255), // bus_stop: gold-yellow
        };
        push_diamond(
            &mut pos,
            &mut col,
            &mut idx,
            s.pos,
            marker_r * 1.35,
            0.2,
            outline_col,
        );
        push_diamond(
            &mut pos, &mut col, &mut idx, s.pos, marker_r, 0.25, inner_col,
        );
    }

    let n_verts = pos.len();
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 0.0, 1.0]; n_verts]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32, 0.0]; n_verts]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    mesh.insert_indices(Indices::U32(idx));
    mesh
}

pub fn setup(
    mut commands: Commands,
    params: Res<Params>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<RoadsDebugMaterial>>,
) {
    if !params.debug_roads {
        return;
    }
    let mesh = meshes.add(Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    ));
    let material = materials.add(RoadsDebugMaterial {});
    let entity = commands
        .spawn((
            Mesh2d(mesh.clone()),
            MeshMaterial2d(material),
            Transform::from_xyz(0.0, 0.0, ROADS_Z),
            NoFrustumCulling,
            Visibility::Hidden,
        ))
        .id();
    commands.insert_resource(RoadsDebug {
        entity,
        mesh,
        parsed: None,
        built_bucket: None,
    });
}

pub fn update(
    cam: Res<CamState>,
    layer: Option<ResMut<RoadsDebug>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut q: Query<&mut Visibility>,
) {
    let Some(mut layer) = layer else { return };
    if layer.parsed.is_none()
        && let Some(bytes) = platform::roads_bytes()
    {
        if let Some(parsed) = parse_roads_bin(&bytes) {
            platform::send_roads(&format!(
                "{{\"ways\":{},\"nodes\":{},\"edges\":{},\"signals\":{}}}",
                parsed.ways,
                parsed.nodes,
                parsed.edges.len(),
                parsed.signals.len()
            ));
            layer.parsed = Some(parsed);
        } else {
            platform::send_roads("{\"error\":\"invalid roads.bin\"}");
        }
    }

    let Some(parsed) = layer.parsed.as_ref() else {
        return;
    };
    let bucket = (cam.scale.max(0.05).log2() * 2.0).round() as i32;
    if layer.built_bucket != Some(bucket) {
        let new_mesh = build_mesh(parsed, cam.scale);
        if let Some(mut m) = meshes.get_mut(&layer.mesh) {
            *m = new_mesh;
        }
        layer.built_bucket = Some(bucket);
        if let Ok(mut vis) = q.get_mut(layer.entity) {
            *vis = Visibility::Inherited;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_real_roads_bin_and_builds_mesh() {
        let bytes = include_bytes!("../../server/data/roads.bin");
        let parsed = parse_roads_bin(bytes).expect("roads.bin parses");
        assert!(parsed.ways >= 3_600);
        assert!(parsed.edges.len() >= 3_600);
        assert!(!parsed.signals.is_empty());
        let mesh = build_mesh(&parsed, 1.0);
        assert!(mesh.count_vertices() > 10_000);
        assert!(mesh.indices().is_some_and(|i| !i.is_empty()));
    }

    #[test]
    fn rejects_invalid_roads_bin() {
        assert!(parse_roads_bin(b"").is_none());
        assert!(parse_roads_bin(b"bad\n\0").is_none());
    }
}
