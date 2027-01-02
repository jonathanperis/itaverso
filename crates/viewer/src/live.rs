//! Live layers client (#155): the entity store fed by `itaverso-server` over a WebSocket.
//!
//! The socket itself lives in the shell (`web/live.js`): it connects only when the page names a
//! server (`<meta name="itaverso-live">` or `?live=ws://…`), reconnects with backoff and pauses
//! while the tab is hidden. Binary frames are queued there and taken here a few per frame
//! ([`crate::platform::live_take`]), like the map tiles. With no server configured nothing in
//! this module does anything.
//!
//! Each frame [`pump`]:
//! 1. notices a new connection ([`crate::platform::live_conn`] changed) and sends `Subscribe`
//!    with the current viewport in canvas px (pyramid px − `MATRIZ_PYRAMID_PX`);
//! 2. decodes the queued `ServerMessage`s into the [`LiveStore`]: a `Snapshot` replaces it, a
//!    `Delta` upserts and removes, and a `seq` that is not the previous + 1 sends `Subscribe`
//!    again, which the server answers with a fresh `Snapshot`; `Error { Closing }` closes the
//!    socket (the shell reconnects);
//! 3. re-sends `Subscribe`, debounced, when the view moves;
//! 4. drops entities whose last report is older than a per-kind limit.
//!
//! Positions and headings between reports are dead-reckoned from `heading_deg` / `speed_ms`,
//! and the jump to each new report is eased out, so vessels and aircraft glide instead of stepping
//! once a second. Both aircraft ([`crate::planes`], #58) and ships ([`crate::ships`], #57) now
//! have real sprites.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

use bevy::prelude::*;
use itaverso_proto::{
    Kind, decode_server, encode_client,
    live::{
        self, ClientBody, ClientMessage, ErrorCode, Payload, Rect as LiveRect, ServerBody,
        Subscribe,
    },
};
use itaverso_shared::grid::{self, LonLat};
use itaverso_shared::pyramid::{MATRIZ_PYRAMID_PX, MAX_LEVEL, WORLD_LEVEL};
use itaverso_shared::vessel;

use crate::camera::CamState;
use crate::platform;

/// Maximum tracked live entities held in memory at once.
const MAX_LIVE_ENTITIES: usize = 512;
/// Maximum accepted server-vs-local clock skew (±24 hours, ms) so malformed timestamps cannot wipe live state.
const MAX_CLOCK_OFFSET_MS: f64 = 86_400_000.0;
/// Most frames decoded per Bevy frame; the rest wait in the shell's queue.
const FRAMES_PER_UPDATE: usize = 32;
/// Re-send `Subscribe` once the view has been still this long...
const SUBSCRIBE_SETTLE_S: f64 = 0.25;
/// ... or at least this often while it keeps moving.
const SUBSCRIBE_EVERY_S: f64 = 0.5;
/// The viewport is rounded out to this many canvas px, so sub-pixel moves send nothing.
const VIEW_ROUND_PX: f32 = 32.0;
/// A position is extrapolated at most this long past its report; then it waits for the next.
const MAX_EXTRAPOLATE_S: f32 = 20.0;
/// Time constant of the ease from the drawn position to a new report, seconds.
const EASE_S: f32 = 0.6;
/// A correction larger than this (canvas px, 250 m) snaps instead of gliding.
const SNAP_PX: f32 = 1000.0;
/// Below this speed (m/s) an entity is treated as still.
const MIN_SPEED_MS: f32 = 0.05;
/// Canvas px per metre at the deepest level (0.25 m/px).
const PX_PER_M: f32 = 4.0;
/// Metres per degree of latitude, for the 1 s dead-reckoning step.
const M_PER_DEG: f64 = 111_320.0;

/// How long after its last report an entity is dropped, ms. AIS class A reports every 2–10 s
/// under way and every 3 min at anchor; ADS-B about every second; weather every 15–60 min.
pub fn stale_after_ms(kind: Kind) -> f64 {
    match kind {
        Kind::Vessel => 6.0 * 60_000.0,
        Kind::Aircraft => 60_000.0,
        Kind::Weather => 3.0 * 3_600_000.0,
        Kind::Car => 90_000.0,
        Kind::Bus => 60_000.0,
    }
}

/// Set by the exported `live_drop_next` (smoke test): the next `Delta` is thrown away as if the
/// network had lost it, so the following one shows a `seq` gap.
static DROP_NEXT_DELTA: AtomicBool = AtomicBool::new(false);

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub fn drop_next_delta() {
    DROP_NEXT_DELTA.store(true, Ordering::Relaxed);
}

/// One moving (or still) entity as last reported, plus what is needed to draw it in between.
#[derive(Clone, Debug)]
pub struct Tracked {
    pub kind: Kind,
    pub entity: live::Entity,
    /// Local clock (s) when the report arrived.
    at: f64,
    /// Reported ground position, canvas px.
    base: Vec2,
    /// Ground velocity, canvas px per second (zero when unknown or still).
    vel: Vec2,
    /// Drawn position minus `base` when the report arrived, eased out over [`EASE_S`].
    err: Vec2,
    /// Reported heading (degrees clockwise from true north), or `None` if never known.
    heading_base: Option<f32>,
    /// Previous drawn heading minus `heading_base`, signed in (-180, 180], eased out over [`EASE_S`].
    heading_err: f32,
}

/// Shortest signed angular difference in `(-180, 180]`, degrees.
fn wrap_deg_delta(d: f32) -> f32 {
    let w = (d + 180.0).rem_euclid(360.0) - 180.0;
    if w <= -180.0 { w + 360.0 } else { w }
}

impl Tracked {
    /// The ground position to draw at local time `now` (s), canvas px.
    pub fn position(&self, now: f64) -> Vec2 {
        let t = ((now - self.at) as f32).max(0.0);
        self.base + self.vel * t.min(MAX_EXTRAPOLATE_S) + self.err * (-t / EASE_S).exp()
    }

    /// The heading to draw at local time `now` (s), degrees clockwise from true north, eased
    /// along the shortest arc from the previous report.
    pub fn heading(&self, now: f64) -> Option<f32> {
        let base = self.heading_base?;
        let t = ((now - self.at) as f32).max(0.0);
        Some((base + self.heading_err * (-t / EASE_S).exp()).rem_euclid(360.0))
    }
}

/// Screen directions of the ground's east and north, world px per ground metre, at canvas
/// point `p` (y up, as Bevy draws): the map's 45° view foreshortens one of them.
pub fn ground_basis(p: Vec2) -> (Vec2, Vec2) {
    let to_world = |v: Vec2| Vec2::new(v.x, -v.y) / (PX_PER_M * 10.0);
    (
        to_world(velocity_px(p, 90.0, 10.0)),
        to_world(velocity_px(p, 0.0, 10.0)),
    )
}

/// Ground velocity in canvas px/s from a course (degrees clockwise from true north) and a
/// speed (m/s) at canvas point `p`: the point one second ahead, projected like the server does.
pub fn velocity_px(p: Vec2, heading_deg: f32, speed_ms: f32) -> Vec2 {
    if !(speed_ms.is_finite() && heading_deg.is_finite()) || speed_ms < MIN_SPEED_MS {
        return Vec2::ZERO;
    }
    let ll = grid::px_to_lonlat(f64::from(p.x), f64::from(p.y), 0.0);
    let (s, c) = f64::from(heading_deg).to_radians().sin_cos();
    let d = f64::from(speed_ms);
    let lat = ll.lat + d * c / M_PER_DEG;
    let lon = ll.lon + d * s / (M_PER_DEG * ll.lat.to_radians().cos());
    let (x, y) = grid::lonlat_to_px(LonLat::new(lon, lat, 0.0));
    let v = Vec2::new(x as f32 - p.x, y as f32 - p.y);
    // a projection hiccup must not fling a marker across the map: 4x the speed is plenty
    if v.is_finite() && v.length() <= speed_ms * PX_PER_M * 4.0 {
        v
    } else {
        Vec2::ZERO
    }
}

/// What the caller must do after a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    /// `seq` gap: send `Subscribe` again for a fresh `Snapshot`.
    Resubscribe,
    /// `Error { Closing }`: close the socket (the shell reconnects with backoff).
    Close,
}

/// Counters for the debug HUD and the smoke test.
#[derive(Clone, Copy, Debug, Default)]
pub struct LiveStats {
    pub snapshots: u32,
    pub deltas: u32,
    pub gaps: u32,
    pub heartbeats: u32,
    pub errors: u32,
    pub bad_frames: u32,
    pub stale_dropped: u32,
    pub subscribes: u32,
    pub connects: u32,
}

/// The live entities the viewer knows about, keyed by id.
#[derive(Resource, Default)]
pub struct LiveStore {
    pub entities: HashMap<u64, Tracked>,
    /// The global weather / tide point (sent whatever the viewport).
    pub weather: Option<live::Entity>,
    /// `seq` of the last applied message; `None` until a `Snapshot` (deltas before it are
    /// ignored).
    seq: Option<u64>,
    /// Server clock minus local clock, ms: the largest `updated_ms` / `server_time_ms` seen
    /// ahead of the local clock, so a phone with a wrong clock does not drop everything.
    clock_offset_ms: Option<f64>,
    /// Set on a new connection: the next server timestamp replaces the offset instead of
    /// raising it. The old offset stays in use until then, so pruning across a reconnect
    /// keeps using a sane clock (no blink on a device whose clock is ahead).
    clock_renew: bool,
    pub stats: LiveStats,
    /// Connection id the last `Subscribe` went to (0: none).
    conn: u32,
    /// Last viewport sent, and when.
    sent: Option<(LiveRect, f64)>,
    /// The viewport last frame, and since when it has been that.
    seen: Option<(LiveRect, f64)>,
}

impl LiveStore {
    /// Applies one server message at local time `now` (s) and local wall clock `now_ms`.
    pub fn apply(&mut self, msg: live::ServerMessage, now: f64, now_ms: f64) -> Action {
        match msg.body {
            Some(ServerBody::Snapshot(s)) => {
                self.stats.snapshots += 1;
                self.seq = Some(s.seq);
                let mut old = std::mem::take(&mut self.entities);
                // the snapshot is the whole state: weather it omits is gone too
                self.weather = None;
                for e in s.entities.unwrap_or_default() {
                    let prev = old.remove(&e.id);
                    self.upsert(e, prev, now, now_ms);
                }
                Action::None
            }
            Some(ServerBody::Delta(d)) => {
                if DROP_NEXT_DELTA.swap(false, Ordering::Relaxed) {
                    return Action::None;
                }
                let Some(prev) = self.seq else {
                    // before the first Snapshot, or waiting for one after a gap
                    return Action::None;
                };
                if d.seq != prev + 1 {
                    self.stats.gaps += 1;
                    self.seq = None;
                    return Action::Resubscribe;
                }
                self.stats.deltas += 1;
                self.seq = Some(d.seq);
                for id in d.removals.unwrap_or_default() {
                    self.entities.remove(&id);
                    if self.weather.as_ref().is_some_and(|w| w.id == id) {
                        self.weather = None;
                    }
                }
                for e in d.upserts.unwrap_or_default() {
                    let prev = self.entities.remove(&e.id);
                    self.upsert(e, prev, now, now_ms);
                }
                Action::None
            }
            Some(ServerBody::Heartbeat(h)) => {
                self.stats.heartbeats += 1;
                if h.protocol_version != itaverso_proto::PROTOCOL_VERSION {
                    warn!(
                        "live server speaks protocol {} (viewer: {})",
                        h.protocol_version,
                        itaverso_proto::PROTOCOL_VERSION
                    );
                }
                self.see_clock(h.server_time_ms as f64, now_ms);
                Action::None
            }
            Some(ServerBody::Error(e)) => {
                self.stats.errors += 1;
                if e.code == ErrorCode::Closing {
                    self.seq = None;
                    Action::Close
                } else {
                    Action::None
                }
            }
            None => Action::None,
        }
    }

    fn see_clock(&mut self, server_ms: f64, now_ms: f64) {
        if !server_ms.is_finite() || !now_ms.is_finite() {
            return;
        }
        let d = server_ms - now_ms;
        if d.abs() > MAX_CLOCK_OFFSET_MS {
            return;
        }
        self.clock_offset_ms = Some(match self.clock_offset_ms {
            Some(o) if !self.clock_renew => o.max(d),
            _ => d,
        });
        self.clock_renew = false;
    }

    /// Inserts `e`, easing from where `prev` (its last report) drew it.
    fn upsert(&mut self, e: live::Entity, prev: Option<Tracked>, now: f64, now_ms: f64) {
        let kind = match e.payload.as_ref().map(Kind::of_payload) {
            Some(k) => k,
            None => match Kind::of_id(e.id) {
                Some(k) => k,
                None => return,
            },
        };
        if matches!(kind, Kind::Car | Kind::Bus) {
            return;
        }
        self.see_clock(e.updated_ms as f64, now_ms);
        if kind == Kind::Weather {
            self.weather = Some(e);
            return;
        }
        if !self.entities.contains_key(&e.id) && self.entities.len() >= MAX_LIVE_ENTITIES {
            return;
        }
        let Some(p) = e.pos else { return };
        let base = Vec2::new(p.x, p.y);
        if !base.is_finite() {
            return;
        }
        let stationary_vessel = match &e.payload {
            Some(Payload::Vessel(v)) => vessel::is_stationary(v.nav_status),
            _ => false,
        };
        let vel = if stationary_vessel {
            Vec2::ZERO
        } else {
            match (e.heading_deg, e.speed_ms) {
                (Some(h), Some(s)) => velocity_px(base, h, s),
                _ => Vec2::ZERO,
            }
        };
        let prev_heading = prev.as_ref().and_then(|t| t.heading(now));
        let heading_base = e
            .heading_deg
            .filter(|h| h.is_finite())
            .map(|h| h.rem_euclid(360.0))
            .or(prev_heading);
        let heading_err = match (prev_heading, heading_base) {
            (Some(ph), Some(nh)) if !stationary_vessel => wrap_deg_delta(ph - nh),
            _ => 0.0,
        };
        let err = prev
            .map(|t| t.position(now) - base)
            .filter(|d| d.length() < SNAP_PX)
            .unwrap_or(Vec2::ZERO);
        self.entities.insert(
            e.id,
            Tracked {
                kind,
                entity: e,
                at: now,
                base,
                vel,
                err,
                heading_base,
                heading_err,
            },
        );
    }

    /// The server's clock now (local wall clock plus the learned offset), Unix ms: for ages of
    /// server timestamps (a phone with a wrong clock must not misplace them).
    pub fn server_now_ms(&self) -> f64 {
        now_ms() + self.clock_offset_ms.unwrap_or(0.0)
    }

    /// Drops entities (and the weather) whose last report is older than [`stale_after_ms`].
    pub fn prune(&mut self, now_ms: f64) {
        let server_now = now_ms + self.clock_offset_ms.unwrap_or(0.0);
        let before = self.entities.len();
        self.entities
            .retain(|_, t| server_now - (t.entity.updated_ms as f64) <= stale_after_ms(t.kind));
        self.stats.stale_dropped += (before - self.entities.len()) as u32;
        if self
            .weather
            .as_ref()
            .is_some_and(|w| server_now - (w.updated_ms as f64) > stale_after_ms(Kind::Weather))
        {
            self.weather = None;
            self.stats.stale_dropped += 1;
        }
    }

    /// A new connection: forget the sequence and re-learn the clock from the next server
    /// timestamp (the server may have restarted); until then the old offset keeps pruning sane.
    /// Entities stay until the first `Snapshot` replaces them, so a reconnect does not blink.
    fn connected(&mut self, conn: u32) {
        self.conn = conn;
        self.seq = None;
        self.clock_renew = true;
        self.sent = None;
        self.stats.connects += 1;
    }

    /// JSON for the debug stats (`itaverso.stats`): counters plus, for the smoke test, the drawn
    /// position of the first moving entity (by id) so it can check that markers move.
    pub fn stats_json(&self, now: f64) -> String {
        let s = &self.stats;
        let moving = self
            .entities
            .values()
            .filter(|t| t.vel != Vec2::ZERO)
            .count();
        let probe = self
            .entities
            .iter()
            .filter(|(_, t)| t.vel != Vec2::ZERO)
            .min_by_key(|(id, _)| **id)
            .map(|(id, t)| {
                let p = t.position(now);
                format!("{{\"id\":{id},\"x\":{:.2},\"y\":{:.2}}}", p.x, p.y)
            })
            .unwrap_or_else(|| "null".into());
        let temp = self
            .weather
            .as_ref()
            .and_then(|w| match &w.payload {
                Some(Payload::Weather(x)) => x.temperature_c,
                _ => None,
            })
            .map_or_else(|| "null".into(), |t| format!("{t:.1}"));
        format!(
            "{{\"conn\":{},\"seq\":{},\"entities\":{},\"moving\":{moving},\"weather\":{},\"temp_c\":{temp},\
             \"snapshots\":{},\"deltas\":{},\"gaps\":{},\"heartbeats\":{},\"errors\":{},\"bad\":{},\"stale\":{},\
             \"subscribes\":{},\"connects\":{},\"probe\":{probe}}}",
            platform::live_conn(),
            self.seq.map_or_else(|| "null".into(), |q| q.to_string()),
            self.entities.len(),
            self.weather.is_some(),
            s.snapshots,
            s.deltas,
            s.gaps,
            s.heartbeats,
            s.errors,
            s.bad_frames,
            s.stale_dropped,
            s.subscribes,
            s.connects,
        )
    }
}

/// Wall clock, Unix ms.
pub fn now_ms() -> f64 {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Date::now();
    #[cfg(not(target_arch = "wasm32"))]
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

/// The view in canvas px, rounded out to [`VIEW_ROUND_PX`].
fn viewport_canvas(cam: &CamState) -> LiveRect {
    let r = cam.view_rect(); // Bevy world: x right, y up; pyramid px = (x, -y)
    let (ox, oy) = (MATRIZ_PYRAMID_PX.0 as f32, MATRIZ_PYRAMID_PX.1 as f32);
    let down = |v: f32| (v / VIEW_ROUND_PX).floor() * VIEW_ROUND_PX;
    let up = |v: f32| (v / VIEW_ROUND_PX).ceil() * VIEW_ROUND_PX;
    LiveRect {
        min_x: down(r.min.x - ox),
        min_y: down(-r.max.y - oy),
        max_x: up(r.max.x - ox),
        max_y: up(-r.min.y - oy),
    }
}

/// The pyramid level on screen, fractional (0 = whole map ... 8 = 0.25 m/px, 9 = 0.125 m/px).
fn zoom_level(cam: &CamState) -> f32 {
    let w = cam.world_per_physical_px().max(1e-3);
    (f32::from(WORLD_LEVEL) - w.log2()).clamp(0.0, f32::from(MAX_LEVEL))
}

fn send_subscribe(store: &mut LiveStore, rect: LiveRect, zoom: f32, now: f64) {
    let msg = ClientMessage {
        body: Some(ClientBody::Subscribe(Box::new(Subscribe {
            viewport: Some(rect),
            zoom,
        }))),
    };
    platform::live_send(&encode_client(&msg));
    store.sent = Some((rect, now));
    store.stats.subscribes += 1;
}

/// Takes queued frames, applies them, keeps the subscription in step with the view and drops
/// stale entities. Does nothing (one cheap call into the shell) without a live server.
pub fn pump(time: Res<Time<Real>>, cam: Res<CamState>, mut store: ResMut<LiveStore>) {
    let conn = platform::live_conn();
    if conn == 0 && store.entities.is_empty() && store.weather.is_none() {
        return;
    }
    let now = time.elapsed_secs_f64();
    let wall = now_ms();
    let rect = viewport_canvas(&cam);
    let zoom = zoom_level(&cam);

    if conn != 0 && conn != store.conn {
        store.connected(conn);
        send_subscribe(&mut store, rect, zoom, now);
    }

    if conn != 0 {
        let mut resubscribe = false;
        for _ in 0..FRAMES_PER_UPDATE {
            let Some(bytes) = platform::live_take() else {
                break;
            };
            match decode_server(&bytes) {
                Ok(msg) => match store.apply(msg, now, wall) {
                    Action::None => {}
                    Action::Resubscribe => resubscribe = true,
                    Action::Close => {
                        platform::live_close();
                        break;
                    }
                },
                Err(_) => store.stats.bad_frames += 1,
            }
        }
        if platform::live_conn() == conn {
            if store.seen.is_none_or(|(r, _)| r != rect) {
                store.seen = Some((rect, now));
            }
            let since = store.seen.map_or(now, |(_, t)| t);
            let moved = store.sent.is_none_or(|(r, _)| r != rect);
            let last = store.sent.map_or(f64::NEG_INFINITY, |(_, t)| t);
            if resubscribe
                || (moved && (now - since >= SUBSCRIBE_SETTLE_S || now - last >= SUBSCRIBE_EVERY_S))
            {
                send_subscribe(&mut store, rect, zoom, now);
            }
        }
    }
    store.prune(wall);
}

#[cfg(test)]
mod tests {
    use super::*;
    use itaverso_proto::entity_id;
    use itaverso_proto::live::{
        Bus, BusKind, Car, Delta, Entity as LEntity, Error, ServerMessage, Snapshot, Vec2 as LVec2,
        Vessel, Weather,
    };

    fn vessel(
        id: u64,
        x: f32,
        y: f32,
        heading: Option<f32>,
        speed: Option<f32>,
        ms: u64,
    ) -> LEntity {
        LEntity {
            id: entity_id(Kind::Vessel, id),
            pos: Some(LVec2 { x, y }),
            heading_deg: heading,
            speed_ms: speed,
            altitude_m: None,
            updated_ms: ms,
            payload: Some(Payload::Vessel(Box::new(Vessel {
                mmsi: id as u32,
                name: None,
                ship_type: 0,
                nav_status: 0,
            }))),
        }
    }

    fn weather(ms: u64) -> LEntity {
        LEntity {
            id: entity_id(Kind::Weather, 1),
            pos: None,
            heading_deg: None,
            speed_ms: None,
            altitude_m: None,
            updated_ms: ms,
            payload: Some(Payload::Weather(Box::new(Weather {
                temperature_c: Some(24.0),
                ..Default::default()
            }))),
        }
    }

    fn snapshot(seq: u64, entities: Vec<LEntity>) -> ServerMessage {
        ServerMessage {
            body: Some(ServerBody::Snapshot(Box::new(Snapshot {
                seq,
                area: None,
                entities: Some(entities),
            }))),
        }
    }

    fn delta(seq: u64, upserts: Vec<LEntity>, removals: Vec<u64>) -> ServerMessage {
        ServerMessage {
            body: Some(ServerBody::Delta(Box::new(Delta {
                seq,
                upserts: Some(upserts),
                removals: Some(removals),
            }))),
        }
    }

    const T0: f64 = 1_700_000_000_000.0;

    #[test]
    fn snapshot_replaces_and_delta_applies() {
        let mut s = LiveStore::default();
        let a = vessel(1, 0.0, 0.0, None, None, T0 as u64);
        let b = vessel(2, 10.0, 0.0, None, None, T0 as u64);
        assert_eq!(
            s.apply(snapshot(1, vec![a.clone(), b, weather(T0 as u64)]), 0.0, T0),
            Action::None
        );
        assert_eq!(s.entities.len(), 2);
        assert!(s.weather.is_some());
        let c = vessel(3, 5.0, 5.0, None, None, T0 as u64);
        assert_eq!(
            s.apply(delta(2, vec![c], vec![b_id()]), 0.1, T0),
            Action::None
        );
        assert_eq!(s.entities.len(), 2);
        assert!(s.entities.contains_key(&a.id) && !s.entities.contains_key(&b_id()));
        // a new snapshot replaces everything
        s.apply(
            snapshot(3, vec![vessel(9, 1.0, 1.0, None, None, T0 as u64)]),
            0.2,
            T0,
        );
        assert_eq!(s.entities.len(), 1);
        assert_eq!(s.stats.snapshots, 2);
        assert_eq!(s.stats.deltas, 1);
    }

    fn b_id() -> u64 {
        entity_id(Kind::Vessel, 2)
    }

    #[test]
    fn seq_gap_asks_for_a_fresh_snapshot() {
        let mut s = LiveStore::default();
        // deltas before any snapshot are ignored
        assert_eq!(
            s.apply(
                delta(5, vec![vessel(1, 0.0, 0.0, None, None, 0)], vec![]),
                0.0,
                T0
            ),
            Action::None
        );
        assert!(s.entities.is_empty());
        s.apply(snapshot(1, vec![]), 0.0, T0);
        assert_eq!(s.apply(delta(2, vec![], vec![]), 0.0, T0), Action::None);
        assert_eq!(
            s.apply(delta(4, vec![], vec![]), 0.0, T0),
            Action::Resubscribe
        );
        assert_eq!(s.stats.gaps, 1);
        // until the next snapshot, deltas are ignored (no second resubscribe)
        assert_eq!(s.apply(delta(5, vec![], vec![]), 0.0, T0), Action::None);
        s.apply(snapshot(6, vec![]), 0.0, T0);
        assert_eq!(s.apply(delta(7, vec![], vec![]), 0.0, T0), Action::None);
        assert_eq!(s.stats.gaps, 1);
    }

    #[test]
    fn closing_error_closes() {
        let mut s = LiveStore::default();
        let closing = ServerMessage {
            body: Some(ServerBody::Error(Box::new(Error {
                code: ErrorCode::Closing,
                message: None,
            }))),
        };
        assert_eq!(s.apply(closing, 0.0, T0), Action::Close);
        let bad = ServerMessage {
            body: Some(ServerBody::Error(Box::new(Error {
                code: ErrorCode::BadViewport,
                message: None,
            }))),
        };
        assert_eq!(s.apply(bad, 0.0, T0), Action::None);
    }

    #[test]
    fn moving_entities_are_extrapolated_and_eased() {
        let mut s = LiveStore::default();
        // 10 m/s due east near the Matriz
        s.apply(
            snapshot(
                1,
                vec![vessel(1, 0.0, 3000.0, Some(90.0), Some(10.0), T0 as u64)],
            ),
            0.0,
            T0,
        );
        let t = &s.entities[&entity_id(Kind::Vessel, 1)];
        let v = t.vel;
        assert!((v.length() - 40.0).abs() < 25.0, "{v:?}"); // ~40 px/s, foreshortened
        let p1 = t.position(1.0);
        assert!(p1.distance(Vec2::new(0.0, 3000.0) + v) < 1e-3);
        // capped after MAX_EXTRAPOLATE_S
        assert_eq!(t.position(100.0), t.position(f64::from(MAX_EXTRAPOLATE_S)));
        // a new report 5 px off where it was drawn: no jump, eased
        let drawn = t.position(1.0);
        let next = vessel(
            1,
            drawn.x + 5.0,
            drawn.y,
            Some(90.0),
            Some(10.0),
            T0 as u64 + 1000,
        );
        s.apply(delta(2, vec![next], vec![]), 1.0, T0 + 1000.0);
        let t = &s.entities[&entity_id(Kind::Vessel, 1)];
        assert!(t.position(1.0).distance(drawn) < 1e-3);
        assert!((t.position(4.0) - (t.base + t.vel * 3.0)).length() < 0.05);
    }

    #[test]
    fn heading_follows_the_map_north() {
        // north on screen points up and to the right (the compass, ~39°)
        let v = velocity_px(Vec2::new(0.0, 3000.0), 0.0, 10.0);
        assert!(v.y < 0.0 && v.x > 0.0, "{v:?}");
        assert_eq!(velocity_px(Vec2::ZERO, 90.0, 0.0), Vec2::ZERO);
        assert_eq!(velocity_px(Vec2::ZERO, f32::NAN, 5.0), Vec2::ZERO);
    }

    #[test]
    fn stale_entities_are_dropped_per_kind() {
        let mut s = LiveStore::default();
        let now = T0;
        let old_ship = vessel(1, 0.0, 0.0, None, None, (now - 7.0 * 60_000.0) as u64);
        let fresh_ship = vessel(2, 0.0, 0.0, None, None, now as u64);
        s.apply(
            snapshot(
                1,
                vec![old_ship, fresh_ship, weather((now - 3_600_000.0) as u64)],
            ),
            0.0,
            now,
        );
        s.prune(now);
        assert_eq!(s.entities.len(), 1);
        assert!(s.weather.is_some());
        s.prune(now + 3.0 * 3_600_000.0);
        assert!(s.entities.is_empty() && s.weather.is_none());
    }

    #[test]
    fn a_wrong_local_clock_does_not_drop_everything() {
        let mut s = LiveStore::default();
        // the phone's clock is an hour ahead of the server's
        let local = T0 + 3_600_000.0;
        s.apply(
            snapshot(1, vec![vessel(1, 0.0, 0.0, None, None, T0 as u64)]),
            0.0,
            local,
        );
        s.prune(local);
        assert_eq!(s.entities.len(), 1);
    }

    #[test]
    fn snapshot_without_weather_clears_it() {
        let mut s = LiveStore::default();
        s.apply(snapshot(1, vec![weather(T0 as u64)]), 0.0, T0);
        assert!(s.weather.is_some());
        s.apply(snapshot(2, vec![]), 1.0, T0 + 1000.0);
        assert!(s.weather.is_none(), "a snapshot is the whole state");
    }

    #[test]
    fn reconnect_keeps_the_clock_until_the_next_timestamp() {
        // the device clock is 20 min ahead of the server (ships go stale after 6 min)
        let ahead = 1_200_000.0;
        let mut s = LiveStore::default();
        let ship = vessel(1, 0.0, 0.0, None, None, T0 as u64);
        s.apply(snapshot(1, vec![ship]), 0.0, T0 + ahead);
        s.connected(2);
        s.prune(T0 + ahead + 1_000.0);
        assert_eq!(s.entities.len(), 1, "no blink across a reconnect");
        // the next server timestamp replaces the offset (not max with the old one)
        s.apply(
            snapshot(
                1,
                vec![vessel(1, 0.0, 0.0, None, None, (T0 + 5_000.0) as u64)],
            ),
            2.0,
            T0 + 2_000.0,
        );
        assert_eq!(s.clock_offset_ms, Some(3_000.0));
    }

    #[test]
    fn headings_ease_across_north_and_anchored_vessels_stay_still() {
        let mut s = LiveStore::default();
        s.apply(
            snapshot(
                1,
                vec![vessel(1, 0.0, 3000.0, Some(350.0), Some(4.0), T0 as u64)],
            ),
            0.0,
            T0,
        );
        s.apply(
            delta(
                2,
                vec![vessel(
                    1,
                    4.0,
                    3000.0,
                    Some(10.0),
                    Some(4.0),
                    T0 as u64 + 1000,
                )],
                vec![],
            ),
            1.0,
            T0 + 1000.0,
        );
        let t = &s.entities[&entity_id(Kind::Vessel, 1)];
        let h0 = t.heading(1.0).unwrap();
        assert!((h0 - 350.0).abs() < 1e-2, "{h0}");
        let h_mid = t.heading(1.0 + f64::from(EASE_S)).unwrap();
        // Should ease through 0°/360° (~2.6°), not backwards through 180°.
        assert!(h_mid < 15.0 || h_mid > 345.0, "wrapped wrong way: {h_mid}");
        assert!((t.heading(10.0).unwrap() - 10.0).abs() < 0.05);

        // Anchored or moored vessels never get dead-reckoned velocity even with noisy SOG.
        for status in [vessel::NAV_AT_ANCHOR, vessel::NAV_MOORED] {
            let mut anchored = vessel(2, 0.0, 3000.0, Some(90.0), Some(1.5), T0 as u64);
            if let Some(Payload::Vessel(v)) = &mut anchored.payload {
                v.nav_status = status;
            }
            s.apply(delta(3, vec![anchored], vec![]), 2.0, T0 + 2000.0);
            let tv = &s.entities[&entity_id(Kind::Vessel, 2)];
            assert_eq!(tv.vel, Vec2::ZERO);
            assert_eq!(tv.position(2.0), tv.position(20.0));
        }
    }

    #[test]
    fn retired_car_and_bus_entities_are_ignored() {
        let mut s = LiveStore::default();
        let retired_car = LEntity {
            id: entity_id(Kind::Car, 42),
            pos: Some(LVec2 {
                x: 57_000.0,
                y: 15_000.0,
            }),
            heading_deg: Some(90.0),
            speed_ms: Some(10.0),
            altitude_m: None,
            updated_ms: T0 as u64,
            payload: Some(Payload::Car(Box::new(Car { style: 3 }))),
        };
        let retired_bus = LEntity {
            id: entity_id(Kind::Bus, 5),
            pos: Some(LVec2 {
                x: 56_800.0,
                y: 15_200.0,
            }),
            heading_deg: Some(180.0),
            speed_ms: Some(8.0),
            altitude_m: None,
            updated_ms: T0 as u64,
            payload: Some(Payload::Bus(Box::new(Bus {
                line: Some("05".into()),
                name: Some("Linha 05".into()),
                headsign: Some("Centro".into()),
                kind: BusKind::Municipal,
                direction: 0,
                delay_s: 0,
                scheduled: true,
            }))),
        };
        let live_vessel = vessel(7, 0.0, 3000.0, Some(90.0), Some(2.0), T0 as u64);
        assert_eq!(
            s.apply(
                snapshot(1, vec![retired_car, retired_bus, live_vessel]),
                0.0,
                T0
            ),
            Action::None
        );
        assert_eq!(s.entities.len(), 1);
        assert!(s.entities.contains_key(&entity_id(Kind::Vessel, 7)));
    }
}
