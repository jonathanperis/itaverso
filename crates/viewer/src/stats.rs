//! Frame-time statistics for the on-screen overlay and the scripted benchmark (issue #7).

use std::collections::VecDeque;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::renderer::RenderAdapterInfo;

use crate::beach_life::BeachStats;
use crate::buses::BusStats;
use crate::camera::CamState;
use crate::easter_eggs::EggStats;
use crate::light::Daylight;
use crate::live::LiveStore;
use crate::occlusion::OcclusionState;
use crate::planes::PlaneStats;
use crate::platform::{BACKEND, Params, send_event, send_stats};
use crate::ships::ShipStats;
use crate::sky::SkyLayer;
use crate::tide::TideLayer;
use crate::tiles::TileCache;
use crate::vehicles::Fleet;

#[derive(Resource, Default)]
pub struct Startup {
    pub bench_started: Option<f64>,
    pub bench_done: bool,
    first_frame_sent: bool,
}

#[derive(Default)]
pub struct FrameLog {
    /// (timestamp, frame time, camera moving) for the last WINDOW seconds
    recent: VecDeque<(f64, f32, bool)>,
    bench: Vec<(f64, f32)>,
    last_emit: f64,
}

const WINDOW: f64 = 10.0;

struct Pct {
    p50: f32,
    p5: f32,
    n: usize,
}

/// fps percentiles from frame times: p5 fps is the 95th-percentile frame time.
fn pct(mut dts: Vec<f32>) -> Option<Pct> {
    if dts.is_empty() {
        return None;
    }
    dts.sort_by(f32::total_cmp);
    let at = |q: f32| dts[((dts.len() - 1) as f32 * q).round() as usize];
    Some(Pct {
        p50: 1.0 / at(0.5).max(1e-4),
        p5: 1.0 / at(0.95).max(1e-4),
        n: dts.len(),
    })
}

fn pct_json(p: Option<Pct>) -> String {
    match p {
        Some(p) => format!(
            "{{\"p50\":{:.1},\"p5\":{:.1},\"frames\":{}}}",
            p.p50, p.p5, p.n
        ),
        None => "null".into(),
    }
}

#[derive(SystemParam)]
pub struct ExtraStats<'w> {
    light: Option<Res<'w, Daylight>>,
    planes: Option<Res<'w, PlaneStats>>,
    ships: Option<Res<'w, ShipStats>>,
    buses: Option<Res<'w, BusStats>>,
    eggs: Option<Res<'w, EggStats>>,
    occlusion: Option<Res<'w, OcclusionState>>,
    sky: Option<Res<'w, SkyLayer>>,
    tide: Option<Res<'w, TideLayer>>,
    beach: Option<Res<'w, BeachStats>>,
}

#[allow(clippy::too_many_arguments)]
pub fn collect(
    time: Res<Time<Real>>,
    params: Res<Params>,
    cam: Res<CamState>,
    tiles: Res<TileCache>,
    fleet: Option<Res<Fleet>>,
    live: Res<LiveStore>,
    extra: ExtraStats,
    adapter: Option<Res<RenderAdapterInfo>>,
    mut start: ResMut<Startup>,
    mut log: Local<FrameLog>,
) {
    let now = time.elapsed_secs_f64();
    let dt = time.delta_secs();
    if !start.first_frame_sent && dt > 0.0 {
        start.first_frame_sent = true;
        send_event("first_frame", &format!("{{\"t\":{now:.3}}}"));
    }
    if dt <= 0.0 {
        return;
    }
    log.recent.push_back((now, dt, cam.moving));
    while log.recent.front().is_some_and(|f| now - f.0 > WINDOW) {
        log.recent.pop_front();
    }

    // scripted benchmark: starts once the first tiles are on screen
    if params.bench_secs > 0.0 && !start.bench_done {
        match start.bench_started {
            None if tiles.loaded_wanted > 0 && now > 1.0 => {
                start.bench_started = Some(now);
                send_event(
                    "bench_start",
                    &format!("{{\"secs\":{}}}", params.bench_secs),
                );
            }
            Some(t0) => {
                log.bench.push((now - t0, dt));
                if now - t0 >= params.bench_secs as f64 {
                    start.bench_done = true;
                    let all = pct(log.bench.iter().map(|f| f.1).collect());
                    let last_min_from = (now - t0 - 60.0).max(0.0);
                    let last = pct(log
                        .bench
                        .iter()
                        .filter(|f| f.0 >= last_min_from)
                        .map(|f| f.1)
                        .collect());
                    let jank = log.bench.iter().filter(|f| f.1 > 0.05).count();
                    let worst = log.bench.iter().map(|f| f.1).fold(0.0, f32::max);
                    send_event(
                        "bench_done",
                        &format!(
                            "{{\"secs\":{},\"n\":{},\"backend\":\"{BACKEND}\",\"all\":{},\"last60\":{},\"jank50ms\":{jank},\"worst_ms\":{:.1},\"tiles_requested\":{},\"tiles_evicted\":{}}}",
                            params.bench_secs,
                            params.sprites,
                            pct_json(all),
                            pct_json(last),
                            worst * 1000.0,
                            tiles.requested_total,
                            tiles.evicted_total
                        ),
                    );
                }
            }
            _ => {}
        }
    }

    if now - log.last_emit < 0.5 {
        return;
    }
    log.last_emit = now;
    let half: Vec<f32> = log
        .recent
        .iter()
        .filter(|f| now - f.0 <= 0.5)
        .map(|f| f.1)
        .collect();
    let fps_now = half.len() as f32 / half.iter().sum::<f32>().max(1e-4);
    let all = pct(log.recent.iter().map(|f| f.1).collect());
    let moving = pct(log.recent.iter().filter(|f| f.2).map(|f| f.1).collect());
    let adapter_name = adapter
        .map(|a| a.name.replace(['"', '\\'], ""))
        .unwrap_or_default();
    let n = fleet.map_or(0, |f| f.len());
    let (depth, occ_active, occ_dbg) = extra.occlusion.as_deref().map_or_else(
        || (UVec2::ZERO, false, "null".to_string()),
        |o| (o.size, o.active, o.stats_json()),
    );
    let bench = match (start.bench_started, start.bench_done) {
        (_, true) => "\"done\"".to_string(),
        (Some(t0), false) => format!("{:.1}", now - t0),
        (None, false) if params.bench_secs > 0.0 => "\"waiting\"".into(),
        _ => "null".into(),
    };
    send_stats(&format!(
        "{{\"fps\":{fps_now:.1},\"all\":{},\"moving\":{},\"n\":{n},\"backend\":\"{BACKEND}\",\"tier\":\"{}\",\"adapter\":\"{adapter_name}\",\
         \"z\":{},\"scale\":{:.3},\"tiles\":{{\"cache\":{},\"wanted\":{},\"loaded\":{},\"visible\":{},\"requested\":{},\"evicted\":{},\"pending\":{},\"uploaded_mb\":{:.1}}},\"blank\":{{\"frames\":{},\"total\":{},\"after_full\":{}}},\
         \"canvas\":[{:.0},{:.0}],\"dpr\":{:.2},\"depth\":[{},{}],\"occlusion\":{occ_active},\"occlusion_debug\":{occ_dbg},\"uptime\":{now:.1},\"bench\":{bench},\"live\":{},\"light\":{},\"planes\":{},\"ships\":{},\"buses\":{},\"eggs\":{},\"sky\":{},\"tide\":{},\"beach\":{}}}",
        pct_json(all),
        pct_json(moving),
        params.tier.as_str(),
        tiles.level,
        cam.scale,
        tiles.len(),
        tiles.wanted,
        tiles.loaded_wanted,
        tiles.visible,
        tiles.requested_total,
        tiles.evicted_total,
        tiles.pending,
        tiles.uploaded_bytes as f64 / 1048576.0,
        tiles.blank_frames,
        tiles.blank_frames_total,
        tiles.frames_after_full,
        cam.viewport.x * cam.dpr,
        cam.viewport.y * cam.dpr,
        cam.dpr,
        depth.x,
        depth.y,
        live.stats_json(now),
        extra.light.map_or("null".into(), |l| l.stats_json()),
        extra.planes.map_or("null".into(), |p| p.json()),
        extra.ships.map_or("null".into(), |s| s.json()),
        extra.buses.map_or("null".into(), |b| b.json()),
        extra.eggs.map_or("null".into(), |e| e.json()),
        extra.sky.map_or("null".into(), |s| s.stats_json()),
        extra.tide.map_or("null".into(), |t| t.stats_json()),
        extra.beach.map_or("null".into(), |b| b.json()),
    ));
}
