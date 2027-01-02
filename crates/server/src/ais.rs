//! AIS ingestor (#51): ships off Itanhaém from aisstream.io.
//!
//! - **Connection.** One server-side WebSocket to [`STREAM_URL`] (aisstream forbids browser
//!   connections), permessage-deflate on (aisstream limits bandwidth on uncompressed ones). The
//!   subscription ([`subscription`]) is the first frame, sent as soon as the socket opens
//!   (aisstream closes sockets that have not subscribed within 3 s): one box over Peruíbe →
//!   Santos/Guarujá ([`BOX`]) and the four message types of [`MESSAGE_TYPES`].
//! - **Key.** Only from the `AISSTREAM_API_KEY` env var ([`ApiKey::from_env`]). It goes into the
//!   subscription frame and nowhere else: [`ApiKey`] prints as `***`, and anything logged that
//!   came from the server goes through [`ApiKey::redact`].
//! - **Reconnects.** Never more than one connection at a time (aisstream allows 3 per IP). After
//!   a connection ends, the next one waits [`retry_delay`]: [`BACKOFF_START`] doubling on each
//!   failed connection up to [`BACKOFF_CAP`]. A connection counts as healthy (and resets the
//!   doubling) only if it delivered data and stayed open [`STABLE_AFTER`]. The #20 survey saw
//!   every connection dropped ~0.8 s after the subscription with no data: that is a failure,
//!   so the feed settles at one attempt every 5 min.
//! - **Mapping** ([`parse_frame`], [`Tracker`]): position reports (class A `PositionReport`,
//!   class B `StandardClassBPositionReport` / `ExtendedClassBPositionReport`) give the
//!   position, SOG (knots → m/s), true heading (or COG when the heading is not available) and
//!   the navigational status; static data (`ShipStaticData`, `StaticDataReport` parts A and B,
//!   and the name/type in extended class B reports) is merged per MMSI into the same entity.
//!   AIS "not available" values (lat 91, lon 181, SOG 102.3, COG 360, heading 511, type 0, names
//!   of `@`) are dropped.
//! - **Expiry.** The last known position per MMSI is kept across reconnects (aisstream has no
//!   replay). A vessel is removed [`TTL`] after its last position report, or [`TTL_MOORED`] if
//!   its navigational status is "at anchor" or "moored".
//! - **State** for `/metrics` and #55: [`FeedState`] (`itaverso_ais_*`) and the shared
//!   `itaverso_feed_*{feed="aisstream"}` rows.
//!
//! aisstream.io states no data licence; its credit ("Navios: aisstream.io") goes in the About
//! sheet only when the ship layer (#57) ships.

use std::{
    borrow::Cow,
    collections::HashMap,
    fmt::Write as _,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use futures_util::{SinkExt, StreamExt};
use itaverso_proto::{
    Kind, entity_id,
    live::{Entity, Payload, Vec2, Vessel},
    pos_from_lonlat,
};
use serde::{
    Deserialize, Deserializer,
    de::{IgnoredAny, MapAccess, Visitor},
};
use tokio::{sync::watch, time::Instant};
use tracing::{debug, info, warn};
use yawc::{Frame, OpCode, Options, WebSocket};

use crate::{feed::Feed, world::World};

pub const STREAM_URL: &str = "wss://stream.aisstream.io/v0/stream";
/// The env var holding the key.
pub const KEY_VAR: &str = "AISSTREAM_API_KEY";
/// The `itaverso_feed_*` name of this feed.
pub const FEED_NAME: &str = "aisstream";
/// The subscribed box, `[[lat, lon], [lat, lon]]` as aisstream wants it: Peruíbe → Santos/Guarujá,
/// with the Santos anchorage and channel approach.
pub const BOX: [[f64; 2]; 2] = [[-24.45, -47.15], [-23.85, -46.10]];
pub const MESSAGE_TYPES: [&str; 5] = [
    "PositionReport",
    "StandardClassBPositionReport",
    "ExtendedClassBPositionReport",
    "ShipStaticData",
    "StaticDataReport",
];
/// Removal after the last position report.
pub const TTL: Duration = Duration::from_secs(30 * 60);
/// Removal after the last position report of a vessel at anchor or moored.
pub const TTL_MOORED: Duration = Duration::from_secs(6 * 3600);
/// Static data of an MMSI never seen with a position is forgotten after this.
pub const STATIC_TTL: Duration = Duration::from_secs(6 * 3600);
pub const BACKOFF_START: Duration = Duration::from_secs(5);
pub const BACKOFF_CAP: Duration = Duration::from_secs(300);
/// A connection that delivered data and lasted this long resets the backoff.
pub const STABLE_AFTER: Duration = Duration::from_secs(60);
/// TCP + TLS + upgrade. The survey measured 2–17 s for the upgrade alone.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
/// A connection with no frame for this long is treated as dead and replaced. Anchored ships
/// report every 3 min, so the Santos anchorage alone keeps a healthy stream busier than this.
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(10 * 60);
/// How often vessels are checked for expiry (also while disconnected).
const EXPIRE_EVERY: Duration = Duration::from_secs(30);
/// Largest frame accepted from aisstream (its messages are ~1 KB).
const MAX_FRAME: usize = 256 * 1024;
/// Maximum tracked MMSIs retained in memory.
pub const MAX_TRACKS: usize = 5000;
/// Maximum Unicode scalar values retained for vessel names.
pub const MAX_VESSEL_NAME_CHARS: usize = 64;

const KNOT_MS: f64 = 1852.0 / 3600.0;
/// AIS navigational status, ITU-R M.1371 table 45.
pub const NAV_AT_ANCHOR: u8 = 1;
pub const NAV_MOORED: u8 = 5;
pub const NAV_UNDEFINED: u8 = 15;

// ---------------------------------------------------------------------------------------------
// The key
// ---------------------------------------------------------------------------------------------

/// The aisstream API key. Never printed: `Debug` and `Display` show `***`.
#[derive(Clone)]
pub struct ApiKey(String);

impl ApiKey {
    pub fn new(key: impl Into<String>) -> Option<Self> {
        let key = key.into().trim().to_owned();
        (!key.is_empty()).then_some(Self(key))
    }

    /// `AISSTREAM_API_KEY`, if set and not blank.
    pub fn from_env() -> Option<Self> {
        std::env::var(KEY_VAR).ok().and_then(Self::new)
    }

    /// `text` with every occurrence of the key replaced by `***`, for logging what came back
    /// from the server or the WebSocket library.
    pub fn redact(&self, text: &str) -> String {
        text.replace(&self.0, "***")
    }
}

impl std::fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ApiKey(***)")
    }
}

impl std::fmt::Display for ApiKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("***")
    }
}

/// The subscription frame (JSON text). Holds the key: never log it.
pub fn subscription(key: &ApiKey) -> String {
    serde_json::json!({
        "APIKey": key.0,
        "BoundingBoxes": [BOX],
        "FilterMessageTypes": MESSAGE_TYPES,
    })
    .to_string()
}

// ---------------------------------------------------------------------------------------------
// aisstream JSON → reports
// ---------------------------------------------------------------------------------------------

/// What one aisstream message says about one vessel.
#[derive(Clone, Debug, PartialEq)]
pub enum Report {
    Position(PositionReport),
    Static(StaticReport),
}

#[derive(Clone, Debug, PartialEq)]
pub struct PositionReport {
    pub mmsi: u32,
    pub lat: f64,
    pub lon: f64,
    /// m/s.
    pub speed_ms: Option<f32>,
    /// Degrees clockwise from true north: the true heading, else the course over ground.
    pub heading_deg: Option<f32>,
    pub nav_status: u8,
    /// aisstream's `MetaData.ShipName`, used until static data gives a name.
    pub meta_name: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StaticReport {
    pub mmsi: u32,
    pub name: Option<String>,
    pub ship_type: Option<u8>,
}

/// Why a frame gave nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    /// `{"error": "..."}` from aisstream (bad key, bad subscription, …).
    Server(String),
    /// Not JSON, or not the documented shape.
    Bad(String),
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Server(e) => write!(f, "server error: {e}"),
            Self::Bad(e) => write!(f, "unreadable message: {e}"),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
struct Envelope<'a> {
    #[serde(borrow, rename = "MessageType")]
    message_type: Option<Cow<'a, str>>,
    #[serde(borrow, rename = "MetaData", default)]
    meta: Meta<'a>,
    #[serde(borrow, rename = "Message", default)]
    message: RawMessage<'a>,
    #[serde(borrow, default)]
    error: Option<Cow<'a, str>>,
}

#[derive(Debug, Default, Deserialize)]
struct Meta<'a> {
    #[serde(rename = "MMSI")]
    mmsi: Option<u64>,
    #[serde(borrow, rename = "ShipName")]
    ship_name: Option<Cow<'a, str>>,
}

#[derive(Debug, Default)]
struct RawMessage<'a> {
    position_report: Option<RawPosition<'a>>,
    standard_class_b: Option<RawPosition<'a>>,
    extended_class_b: Option<RawPosition<'a>>,
    ship_static_data: Option<RawShipStatic<'a>>,
    static_data_report: Option<RawStaticDataReport<'a>>,
    other_keys: [Option<Cow<'a, str>>; 8],
    other_len: usize,
}

impl<'a> RawMessage<'a> {
    fn has_other(&self, kind: &str) -> bool {
        self.other_keys[..self.other_len]
            .iter()
            .any(|k| k.as_deref() == Some(kind))
    }

    fn push_other(&mut self, key: Cow<'a, str>) {
        if self.other_len < self.other_keys.len() {
            self.other_keys[self.other_len] = Some(key);
            self.other_len += 1;
        }
    }
}

impl<'de: 'a, 'a> Deserialize<'de> for RawMessage<'a> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V<'a>(std::marker::PhantomData<&'a ()>);
        impl<'de: 'a, 'a> Visitor<'de> for V<'a> {
            type Value = RawMessage<'a>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("aisstream Message object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut out = RawMessage::default();
                while let Some(key) = map.next_key::<Cow<'de, str>>()? {
                    match key.as_ref() {
                        "PositionReport" => {
                            out.position_report = Some(map.next_value()?);
                        }
                        "StandardClassBPositionReport" => {
                            out.standard_class_b = Some(map.next_value()?);
                        }
                        "ExtendedClassBPositionReport" => {
                            out.extended_class_b = Some(map.next_value()?);
                        }
                        "ShipStaticData" => {
                            out.ship_static_data = Some(map.next_value()?);
                        }
                        "StaticDataReport" => {
                            out.static_data_report = Some(map.next_value()?);
                        }
                        _ => {
                            let _ = map.next_value::<IgnoredAny>()?;
                            out.push_other(key);
                        }
                    }
                }
                Ok(out)
            }
        }
        deserializer.deserialize_map(V(std::marker::PhantomData))
    }
}

/// The fields of the three position report types that the feed uses.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawPosition<'a> {
    #[serde(rename = "UserID")]
    user_id: Option<u64>,
    latitude: Option<f64>,
    longitude: Option<f64>,
    sog: Option<f64>,
    cog: Option<f64>,
    true_heading: Option<f64>,
    /// Class A only.
    navigational_status: Option<u8>,
    valid: Option<bool>,
    /// Extended class B only.
    #[serde(borrow)]
    name: Option<Cow<'a, str>>,
    /// Extended class B only.
    #[serde(rename = "Type")]
    ship_type: Option<u16>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawShipStatic<'a> {
    #[serde(rename = "UserID")]
    user_id: Option<u64>,
    #[serde(borrow)]
    name: Option<Cow<'a, str>>,
    #[serde(rename = "Type")]
    ship_type: Option<u16>,
    valid: Option<bool>,
}

/// Message 24: part A carries the name, part B the ship type.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawStaticDataReport<'a> {
    #[serde(rename = "UserID")]
    user_id: Option<u64>,
    valid: Option<bool>,
    #[serde(borrow)]
    report_a: Option<RawReportA<'a>>,
    report_b: Option<RawReportB>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawReportA<'a> {
    #[serde(borrow)]
    name: Option<Cow<'a, str>>,
    valid: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawReportB {
    ship_type: Option<u16>,
    valid: Option<bool>,
}

/// A 9-digit MMSI (0 is "not available").
fn mmsi(id: Option<u64>, meta: &Meta<'_>) -> Option<u32> {
    let id = id.filter(|&v| v != 0).or(meta.mmsi)?;
    (1..=999_999_999).contains(&id).then_some(id as u32)
}

/// An AIS 6-bit text field: `@` is padding, blanks are trimmed, empty is none, capped at
/// [`MAX_VESSEL_NAME_CHARS`].
pub fn ais_text(s: Option<&str>) -> Option<String> {
    let s = s?.trim_matches(|c: char| c == '@' || c.is_whitespace());
    if s.is_empty() {
        return None;
    }
    if s.len() <= MAX_VESSEL_NAME_CHARS {
        Some(s.to_owned())
    } else {
        Some(s.chars().take(MAX_VESSEL_NAME_CHARS).collect())
    }
}

/// AIS ship type: 1–99 (0 is "not available"; 100+ are reserved).
fn ship_type(t: Option<u16>) -> Option<u8> {
    t.filter(|t| (1..=99).contains(t)).map(|t| t as u8)
}

/// SOG in knots → m/s; 102.3 is "not available" (102.2 means "102.2 or more").
pub fn sog_ms(sog: Option<f64>) -> Option<f32> {
    sog.filter(|v| v.is_finite() && (0.0..102.25).contains(v))
        .map(|kt| (kt * KNOT_MS) as f32)
}

/// True heading (511 = not available), else COG (360 = not available), as degrees in [0, 360).
pub fn heading_deg(true_heading: Option<f64>, cog: Option<f64>) -> Option<f32> {
    let heading = true_heading.filter(|h| h.is_finite() && (0.0..360.0).contains(h));
    let cog = cog.filter(|c| c.is_finite() && (0.0..360.0).contains(c));
    heading.or(cog).map(|d| d as f32)
}

fn position(raw: RawPosition<'_>, meta: &Meta<'_>, class_a: bool) -> Vec<Report> {
    let Some(mmsi) = mmsi(raw.user_id, meta) else {
        return vec![];
    };
    let mut out = Vec::with_capacity(2);
    if raw.valid != Some(false)
        && let (Some(lat), Some(lon)) = (raw.latitude, raw.longitude)
        // 91 / 181 are "not available"; 0, 0 is a common broken-GPS value.
        && lat.is_finite()
        && lon.is_finite()
        && lat.abs() <= 90.0
        && lon.abs() <= 180.0
        && !(lat == 0.0 && lon == 0.0)
    {
        let nav_status = if class_a {
            raw.navigational_status
                .filter(|s| *s <= 15)
                .unwrap_or(NAV_UNDEFINED)
        } else {
            NAV_UNDEFINED
        };
        out.push(Report::Position(PositionReport {
            mmsi,
            lat,
            lon,
            speed_ms: sog_ms(raw.sog),
            heading_deg: heading_deg(raw.true_heading, raw.cog),
            nav_status,
            meta_name: ais_text(meta.ship_name.as_deref()),
        }));
    }
    let name = ais_text(raw.name.as_deref());
    let ship_type = ship_type(raw.ship_type);
    if name.is_some() || ship_type.is_some() {
        out.push(Report::Static(StaticReport {
            mmsi,
            name,
            ship_type,
        }));
    }
    out
}

/// One aisstream text frame → what it says. Message types the feed does not use give nothing.
pub fn parse_frame(text: &str) -> Result<Vec<Report>, ParseError> {
    let env: Envelope<'_> =
        serde_json::from_str(text).map_err(|e| ParseError::Bad(e.to_string()))?;
    if let Some(e) = env.error {
        return Err(ParseError::Server(e.into_owned()));
    }
    let Some(kind) = env.message_type.as_deref() else {
        return Err(ParseError::Bad("no MessageType".into()));
    };
    let meta = &env.meta;
    let missing = || ParseError::Bad(format!("no Message.{kind}"));
    Ok(match kind {
        "PositionReport" => {
            let raw = env.message.position_report.ok_or_else(missing)?;
            position(raw, meta, true)
        }
        "StandardClassBPositionReport" => {
            let raw = env.message.standard_class_b.ok_or_else(missing)?;
            position(raw, meta, false)
        }
        "ExtendedClassBPositionReport" => {
            let raw = env.message.extended_class_b.ok_or_else(missing)?;
            position(raw, meta, false)
        }
        "ShipStaticData" => {
            let raw = env.message.ship_static_data.ok_or_else(missing)?;
            match mmsi(raw.user_id, meta) {
                Some(mmsi) if raw.valid != Some(false) => vec![Report::Static(StaticReport {
                    mmsi,
                    name: ais_text(raw.name.as_deref()),
                    ship_type: ship_type(raw.ship_type),
                })],
                _ => vec![],
            }
        }
        "StaticDataReport" => {
            let raw = env.message.static_data_report.ok_or_else(missing)?;
            match mmsi(raw.user_id, meta) {
                Some(mmsi) if raw.valid != Some(false) => {
                    let name = raw
                        .report_a
                        .filter(|a| a.valid != Some(false))
                        .and_then(|a| ais_text(a.name.as_deref()));
                    let ship_type = raw
                        .report_b
                        .filter(|b| b.valid != Some(false))
                        .and_then(|b| ship_type(b.ship_type));
                    if name.is_some() || ship_type.is_some() {
                        vec![Report::Static(StaticReport {
                            mmsi,
                            name,
                            ship_type,
                        })]
                    } else {
                        vec![]
                    }
                }
                _ => vec![],
            }
        }
        _ => {
            if !env.message.has_other(kind) {
                return Err(missing());
            }
            vec![]
        }
    })
}

// ---------------------------------------------------------------------------------------------
// Vessels the feed holds
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct Fix {
    lat: f64,
    lon: f64,
    /// Cached canvas projection of `(lon, lat)` to avoid recomputing `pos_from_lonlat`.
    pos: Vec2,
    speed_ms: Option<f32>,
    heading_deg: Option<f32>,
    nav_status: u8,
    /// When it was received (expiry clock).
    at: Instant,
    /// Unix ms of reception, sent as `updated_ms`.
    at_ms: u64,
}

#[derive(Clone, Debug)]
struct Track {
    name: Option<String>,
    meta_name: Option<String>,
    ship_type: Option<u8>,
    fix: Option<Fix>,
    /// Last static data, for forgetting MMSIs never seen with a position.
    static_at: Instant,
}

/// The removal delay for a vessel with this navigational status.
pub fn ttl(nav_status: u8) -> Duration {
    match nav_status {
        NAV_AT_ANCHOR | NAV_MOORED => TTL_MOORED,
        _ => TTL,
    }
}

/// Every MMSI the feed has heard of, with what it knows (position and static data merged). It
/// outlives connections, so last known positions survive a reconnect.
#[derive(Default)]
pub struct Tracker {
    tracks: HashMap<u32, Track>,
    vessels_count: usize,
}

impl Tracker {
    fn entity(mmsi: u32, t: &Track) -> Option<Entity> {
        let fix = t.fix.as_ref()?;
        Some(Entity {
            id: entity_id(Kind::Vessel, u64::from(mmsi)),
            pos: Some(fix.pos),
            heading_deg: fix.heading_deg,
            speed_ms: fix.speed_ms,
            altitude_m: None,
            updated_ms: fix.at_ms,
            payload: Some(Payload::Vessel(Box::new(Vessel {
                mmsi,
                name: t.name.clone().or_else(|| t.meta_name.clone()),
                ship_type: t.ship_type.unwrap_or(0),
                nav_status: fix.nav_status,
            }))),
        })
    }

    fn apply_one(&mut self, report: Report, at: Instant, at_ms: u64) -> Option<Entity> {
        let mmsi = match &report {
            Report::Position(p) => p.mmsi,
            Report::Static(s) => s.mmsi,
        };
        if !self.tracks.contains_key(&mmsi) && self.tracks.len() >= MAX_TRACKS {
            return None;
        }
        let track = self.tracks.entry(mmsi).or_insert_with(|| Track {
            name: None,
            meta_name: None,
            ship_type: None,
            fix: None,
            static_at: at,
        });
        let changed = match report {
            Report::Position(p) => {
                let name_changed = track.name.is_none()
                    && p.meta_name.is_some()
                    && track.meta_name.as_deref() != p.meta_name.as_deref();
                if p.meta_name.is_some() {
                    track.meta_name = p.meta_name;
                }
                let (pos, changed) = match &track.fix {
                    None => {
                        self.vessels_count += 1;
                        (pos_from_lonlat(p.lon, p.lat), true)
                    }
                    Some(prev) => {
                        let (pos, pos_changed) = if prev.lat == p.lat && prev.lon == p.lon {
                            (prev.pos, false)
                        } else {
                            let new_pos = pos_from_lonlat(p.lon, p.lat);
                            (new_pos, prev.pos != new_pos)
                        };
                        let changed = name_changed
                            || prev.speed_ms != p.speed_ms
                            || prev.heading_deg != p.heading_deg
                            || prev.nav_status != p.nav_status
                            || prev.at_ms != at_ms
                            || pos_changed;
                        (pos, changed)
                    }
                };
                track.fix = Some(Fix {
                    lat: p.lat,
                    lon: p.lon,
                    pos,
                    speed_ms: p.speed_ms,
                    heading_deg: p.heading_deg,
                    nav_status: p.nav_status,
                    at,
                    at_ms,
                });
                changed
            }
            Report::Static(s) => {
                track.static_at = at;
                let mut entity_changed = false;
                if s.name.is_some() {
                    if track.fix.is_some() {
                        let old_eff = track.name.as_deref().or(track.meta_name.as_deref());
                        entity_changed |= old_eff != s.name.as_deref();
                    }
                    track.name = s.name;
                }
                if s.ship_type.is_some() {
                    if track.fix.is_some() {
                        entity_changed |= track.ship_type.unwrap_or(0) != s.ship_type.unwrap_or(0);
                    }
                    track.ship_type = s.ship_type;
                }
                entity_changed
            }
        };
        if changed {
            Self::entity(mmsi, track)
        } else {
            None
        }
    }

    /// Merges one report received at `at` (Unix ms `at_ms`) and writes the vessel to `world`
    /// when it has a position. Returns whether the world changed.
    pub fn apply(&mut self, world: &World, report: Report, at: Instant, at_ms: u64) -> bool {
        if let Some(e) = self.apply_one(report, at, at_ms) {
            world.upsert(e);
            true
        } else {
            false
        }
    }

    /// Merges multiple reports from one frame and writes all changed entities to `world` in a
    /// single batch.
    pub fn apply_reports(
        &mut self,
        world: &World,
        reports: Vec<Report>,
        at: Instant,
        at_ms: u64,
    ) -> usize {
        let mut upserts = Vec::with_capacity(reports.len());
        for r in reports {
            if let Some(e) = self.apply_one(r, at, at_ms) {
                upserts.push(e);
            }
        }
        let n = upserts.len();
        if n > 0 {
            world.apply_batch(upserts, Vec::new());
        }
        n
    }

    /// Removes vessels whose last position is older than [`ttl`] of their status, and forgets
    /// static-only MMSIs after [`STATIC_TTL`], writing removals in a single batch. Returns how
    /// many vessels left the world.
    pub fn expire(&mut self, world: &World, now: Instant) -> usize {
        let mut removals = Vec::new();
        let vessels_count = &mut self.vessels_count;
        self.tracks.retain(|mmsi, t| {
            let keep = match &t.fix {
                Some(f) => now.saturating_duration_since(f.at) <= ttl(f.nav_status),
                None => now.saturating_duration_since(t.static_at) <= STATIC_TTL,
            };
            if !keep && t.fix.is_some() {
                removals.push(entity_id(Kind::Vessel, u64::from(*mmsi)));
                *vessels_count -= 1;
            }
            keep
        });
        let removed = removals.len();
        if removed > 0 {
            world.apply_batch(Vec::new(), removals);
        }
        removed
    }

    /// Vessels with a position (the ones in the world).
    pub fn vessels(&self) -> usize {
        self.vessels_count
    }
}

// ---------------------------------------------------------------------------------------------
// Backoff
// ---------------------------------------------------------------------------------------------

/// Wait before the next connection after `failures` failed connections in a row (0 = the last
/// one was healthy): 5 s, 5 s, 10 s, 20 s, … 300 s.
pub fn retry_delay(failures: u32, start: Duration, cap: Duration) -> Duration {
    start
        .saturating_mul(1 << failures.saturating_sub(1).min(16))
        .min(cap)
}

// ---------------------------------------------------------------------------------------------
// Feed state (for /metrics and #55)
// ---------------------------------------------------------------------------------------------

/// Shared, lock-free state of the AIS feed. Rendered into `/metrics`.
#[derive(Default)]
pub struct FeedState {
    /// The feed task runs (a key is set, no `--demo`, `ITAVERSO_AIS` not off).
    pub enabled: AtomicBool,
    /// A WebSocket is open and subscribed right now.
    pub connected: AtomicBool,
    /// Connection attempts.
    pub connects_total: AtomicU64,
    /// Connections that ended (any reason) and were followed by a reconnect.
    pub reconnects_total: AtomicU64,
    /// Failed connections in a row (0 = the last one was healthy).
    pub consecutive_failures: AtomicU64,
    /// Current wait before the next connection, s (0 while connected).
    pub backoff_s: AtomicU64,
    /// Unix ms of the last frame with a usable AIS message (0 = never).
    pub last_message_ms: AtomicU64,
    /// AIS messages parsed.
    pub messages_total: AtomicU64,
    /// Vessels the feed holds in the world.
    pub vessels: AtomicU64,
}

impl FeedState {
    /// Appends the feed's metrics in Prometheus text format.
    pub fn render(&self, s: &mut String) {
        let mut metric = |name: &str, kind: &str, help: &str, v: u64| {
            let _ = writeln!(s, "# HELP {name} {help}\n# TYPE {name} {kind}\n{name} {v}");
        };
        metric(
            "itaverso_ais_enabled",
            "gauge",
            "1 if the AIS feed runs in this process (needs AISSTREAM_API_KEY).",
            self.enabled.load(Relaxed).into(),
        );
        metric(
            "itaverso_ais_connected",
            "gauge",
            "1 while the aisstream WebSocket is open and subscribed.",
            self.connected.load(Relaxed).into(),
        );
        metric(
            "itaverso_ais_connects_total",
            "counter",
            "aisstream connection attempts.",
            self.connects_total.load(Relaxed),
        );
        metric(
            "itaverso_ais_reconnects_total",
            "counter",
            "aisstream connections that ended and were retried.",
            self.reconnects_total.load(Relaxed),
        );
        metric(
            "itaverso_ais_consecutive_failures",
            "gauge",
            "Failed aisstream connections in a row (no data, or closed within 60 s).",
            self.consecutive_failures.load(Relaxed),
        );
        metric(
            "itaverso_ais_backoff_seconds",
            "gauge",
            "Current wait before the next aisstream connection (0 while connected).",
            self.backoff_s.load(Relaxed),
        );
        metric(
            "itaverso_ais_last_message_timestamp_ms",
            "gauge",
            "Unix ms of the last AIS message (0 = never).",
            self.last_message_ms.load(Relaxed),
        );
        metric(
            "itaverso_ais_messages_total",
            "counter",
            "AIS messages received and parsed.",
            self.messages_total.load(Relaxed),
        );
        metric(
            "itaverso_ais_vessels",
            "gauge",
            "Vessels the AIS feed holds in the world.",
            self.vessels.load(Relaxed),
        );
    }
}

// ---------------------------------------------------------------------------------------------
// The task
// ---------------------------------------------------------------------------------------------

/// Endpoint and timings, so tests can run the loop against a local server at a faster pace.
#[derive(Clone, Debug)]
pub struct Settings {
    pub url: String,
    pub backoff_start: Duration,
    pub backoff_cap: Duration,
    pub stable_after: Duration,
    pub connect_timeout: Duration,
    pub idle_timeout: Duration,
    pub expire_every: Duration,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            url: STREAM_URL.to_owned(),
            backoff_start: BACKOFF_START,
            backoff_cap: BACKOFF_CAP,
            stable_after: STABLE_AFTER,
            connect_timeout: CONNECT_TIMEOUT,
            idle_timeout: IDLE_TIMEOUT,
            expire_every: EXPIRE_EVERY,
        }
    }
}

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// How one connection ended.
struct Ended {
    /// Usable AIS messages it delivered.
    messages: u64,
    /// How long it stayed open after the subscription (zero if it never opened).
    open_for: Duration,
    reason: String,
    shutdown: bool,
}

/// Everything one connection needs.
struct Ctx<'a> {
    world: &'a World,
    state: &'a FeedState,
    feed: &'a Feed,
    key: &'a ApiKey,
    settings: &'a Settings,
    tracker: &'a mut Tracker,
}

impl Ctx<'_> {
    fn expire(&mut self) {
        let removed = self.tracker.expire(self.world, Instant::now());
        if removed > 0 {
            debug!(removed, "ais: vessels expired");
        }
        self.state
            .vessels
            .store(self.tracker.vessels() as u64, Relaxed);
    }

    /// One connection, from dialling to its end.
    async fn session(&mut self, shutdown: &mut watch::Receiver<bool>) -> Ended {
        let ended = |reason: String, open_for, messages| Ended {
            messages,
            open_for,
            reason,
            shutdown: false,
        };
        let url: url::Url = match self.settings.url.parse() {
            Ok(u) => u,
            Err(e) => return ended(format!("bad url: {e}"), Duration::ZERO, 0),
        };
        let options = Options::default()
            .with_balanced_compression()
            .with_limits(MAX_FRAME, 2 * MAX_FRAME);
        let connect = WebSocket::connect(url).with_options(options);
        let mut ws = tokio::select! {
            r = tokio::time::timeout(self.settings.connect_timeout, connect) => match r {
                Ok(Ok(ws)) => ws,
                Ok(Err(e)) => {
                    return ended(self.key.redact(&format!("connect: {e}")), Duration::ZERO, 0);
                }
                Err(_) => return ended("connect: timed out".into(), Duration::ZERO, 0),
            },
            _ = shutdown.changed() => return Ended { shutdown: true, ..ended(String::new(), Duration::ZERO, 0) },
        };
        // aisstream closes sockets that have not subscribed within 3 s: this is the first frame.
        let sub_send = tokio::time::timeout(
            self.settings.connect_timeout,
            ws.send(Frame::text(subscription(self.key))),
        );
        tokio::select! {
            r = sub_send => match r {
                Ok(Ok(())) => {}
                Ok(Err(e)) => {
                    return ended(
                        self.key.redact(&format!("subscribe: {e}")),
                        Duration::ZERO,
                        0,
                    );
                }
                Err(_) => {
                    return ended("subscribe: timed out".into(), Duration::ZERO, 0);
                }
            },
            _ = shutdown.changed() => {
                return Ended { shutdown: true, ..ended(String::new(), Duration::ZERO, 0) };
            }
        }
        let opened = Instant::now();
        self.state.connected.store(true, Relaxed);
        self.state.backoff_s.store(0, Relaxed);
        info!("ais: connected and subscribed");
        let mut messages = 0u64;
        let mut expire = tokio::time::interval(self.settings.expire_every);
        let mut last_frame = Instant::now();
        let reason = loop {
            let idle_at = last_frame + self.settings.idle_timeout;
            let frame = tokio::select! {
                f = ws.next() => f,
                _ = expire.tick() => { self.expire(); continue; }
                () = tokio::time::sleep_until(idle_at) => break "no frame for too long".to_owned(),
                _ = shutdown.changed() => {
                    let _ = tokio::time::timeout(Duration::from_secs(1), ws.close()).await;
                    self.state.connected.store(false, Relaxed);
                    return Ended { shutdown: true, ..ended(String::new(), opened.elapsed(), messages) };
                }
            };
            let Some(frame) = frame else {
                break "connection closed".to_owned();
            };
            last_frame = Instant::now();
            match frame.opcode() {
                OpCode::Text | OpCode::Binary => {}
                OpCode::Close => {
                    let code = frame.close_code().map(u16::from);
                    let why = frame.close_reason().ok().flatten().unwrap_or("").to_owned();
                    break self
                        .key
                        .redact(&format!("closed by server ({code:?} {why})"));
                }
                _ => continue,
            }
            let Ok(text) = std::str::from_utf8(frame.payload()) else {
                debug!("ais: non-UTF-8 frame skipped");
                continue;
            };
            match parse_frame(text) {
                Ok(reports) => {
                    let now_ms = unix_ms();
                    let at = Instant::now();
                    messages += 1;
                    self.state.messages_total.fetch_add(1, Relaxed);
                    self.state.last_message_ms.store(now_ms, Relaxed);
                    self.feed.success(now_ms);
                    self.tracker.apply_reports(self.world, reports, at, now_ms);
                    self.state
                        .vessels
                        .store(self.tracker.vessels() as u64, Relaxed);
                }
                Err(ParseError::Server(e)) => {
                    break self.key.redact(&format!("server error: {e}"));
                }
                Err(e) => debug!("ais: {}", self.key.redact(&e.to_string())),
            }
        };
        self.state.connected.store(false, Relaxed);
        ended(reason, opened.elapsed(), messages)
    }
}

/// Runs the feed against aisstream.io until `shutdown` flips.
pub async fn run(
    world: Arc<World>,
    state: Arc<FeedState>,
    feed: Arc<Feed>,
    key: ApiKey,
    shutdown: watch::Receiver<bool>,
) {
    run_with(world, state, feed, key, Settings::default(), shutdown).await;
}

/// The feed loop with explicit settings (tests point it at a local server).
pub async fn run_with(
    world: Arc<World>,
    state: Arc<FeedState>,
    feed: Arc<Feed>,
    key: ApiKey,
    settings: Settings,
    mut shutdown: watch::Receiver<bool>,
) {
    state.enabled.store(true, Relaxed);
    let mut tracker = Tracker::default();
    let mut failures = 0u32;
    loop {
        if *shutdown.borrow() {
            break;
        }
        state.connects_total.fetch_add(1, Relaxed);
        feed.request();
        let mut ctx = Ctx {
            world: &world,
            state: &state,
            feed: &feed,
            key: &key,
            settings: &settings,
            tracker: &mut tracker,
        };
        let end = ctx.session(&mut shutdown).await;
        if end.shutdown {
            break;
        }
        let healthy = end.messages > 0 && end.open_for >= settings.stable_after;
        failures = if healthy {
            0
        } else {
            failures.saturating_add(1)
        };
        let wait = retry_delay(failures, settings.backoff_start, settings.backoff_cap);
        if healthy {
            feed.backing_off();
        } else {
            feed.error(unix_ms(), end.reason.clone());
        }
        state.reconnects_total.fetch_add(1, Relaxed);
        state.consecutive_failures.store(failures.into(), Relaxed);
        state.backoff_s.store(wait.as_secs(), Relaxed);
        warn!(
            messages = end.messages,
            open_ms = end.open_for.as_millis() as u64,
            failures,
            retry_in_s = wait.as_secs_f64(),
            "ais: connection ended: {}",
            end.reason
        );
        // Wait, still expiring vessels, before the next (single) connection.
        let until = Instant::now() + wait;
        loop {
            let mut ctx = Ctx {
                world: &world,
                state: &state,
                feed: &feed,
                key: &key,
                settings: &settings,
                tracker: &mut tracker,
            };
            ctx.expire();
            let next = (Instant::now() + settings.expire_every).min(until);
            tokio::select! {
                () = tokio::time::sleep_until(next) => {}
                r = shutdown.changed() => if r.is_err() || *shutdown.borrow() {
                    state.connected.store(false, Relaxed);
                    return;
                },
            }
            if Instant::now() >= until {
                break;
            }
        }
    }
    state.connected.store(false, Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    // Sample frames in aisstream's documented format (https://aisstream.io/documentation). The
    // #20 survey recorded none: aisstream sent no data at all.
    const CLASS_A: &str = r#"{"Message":{"PositionReport":{"Cog":123.4,"CommunicationState":59916,"Latitude":-24.0123,"Longitude":-46.3012,"MessageID":1,"NavigationalStatus":0,"PositionAccuracy":true,"Raim":false,"RateOfTurn":0,"RepeatIndicator":0,"Sog":10.5,"Spare":0,"SpecialManoeuvreIndicator":0,"Timestamp":31,"TrueHeading":120,"UserID":710000001,"Valid":true}},"MessageType":"PositionReport","MetaData":{"MMSI":710000001,"MMSI_String":710000001,"ShipName":"NAVIO TESTE         ","latitude":-24.0123,"longitude":-46.3012,"time_utc":"2026-11-29 12:00:00.123456789 +0000 UTC"}}"#;
    const CLASS_A_ANCHORED: &str = r#"{"Message":{"PositionReport":{"Cog":360,"Latitude":-24.05,"Longitude":-46.25,"MessageID":3,"NavigationalStatus":1,"Sog":0,"TrueHeading":511,"UserID":710000002,"Valid":true}},"MessageType":"PositionReport","MetaData":{"MMSI":710000002,"ShipName":"","latitude":-24.05,"longitude":-46.25,"time_utc":"2026-11-29 12:00:01 +0000 UTC"}}"#;
    const CLASS_B: &str = r#"{"Message":{"StandardClassBPositionReport":{"AssignedMode":false,"ClassBBand":true,"ClassBDisplay":false,"ClassBDsc":true,"ClassBMsg22":true,"ClassBUnit":true,"Cog":45,"CommunicationState":393222,"CommunicationStateIsItdma":true,"Latitude":-24.2,"Longitude":-46.7,"MessageID":18,"PositionAccuracy":false,"Raim":false,"RepeatIndicator":0,"Sog":102.3,"Spare1":0,"Spare2":0,"Timestamp":40,"TrueHeading":511,"UserID":710000003,"Valid":true}},"MessageType":"StandardClassBPositionReport","MetaData":{"MMSI":710000003,"ShipName":"VELEIRO@@@@","latitude":-24.2,"longitude":-46.7,"time_utc":"2026-11-29 12:00:02 +0000 UTC"}}"#;
    const EXTENDED_B: &str = r#"{"Message":{"ExtendedClassBPositionReport":{"AssignedMode":false,"Cog":200.5,"Dimension":{"A":5,"B":5,"C":2,"D":2},"Dte":true,"FixType":1,"Latitude":-24.1,"Longitude":-46.6,"MessageID":19,"Name":"PESQUEIRO UM@@@@@@@@","PositionAccuracy":false,"Raim":false,"RepeatIndicator":0,"Sog":6.2,"Spare1":0,"Spare2":0,"Spare3":0,"Timestamp":12,"TrueHeading":198,"Type":30,"UserID":710000004,"Valid":true}},"MessageType":"ExtendedClassBPositionReport","MetaData":{"MMSI":710000004,"ShipName":"PESQUEIRO UM","latitude":-24.1,"longitude":-46.6,"time_utc":"2026-11-29 12:00:03 +0000 UTC"}}"#;
    const SHIP_STATIC: &str = r#"{"Message":{"ShipStaticData":{"AisVersion":2,"CallSign":"PP1234 ","Destination":"SANTOS@@@@@@@@@@@@@@","Dimension":{"A":150,"B":30,"C":15,"D":15},"Dte":false,"Eta":{"Day":30,"Hour":8,"Minute":0,"Month":11},"FixType":1,"ImoNumber":9000001,"MaximumStaticDraught":10.2,"MessageID":5,"Name":"CARGUEIRO GRANDE    ","RepeatIndicator":0,"Spare":false,"Type":70,"UserID":710000001,"Valid":true}},"MessageType":"ShipStaticData","MetaData":{"MMSI":710000001,"ShipName":"NAVIO TESTE","latitude":-24.0123,"longitude":-46.3012,"time_utc":"2026-11-29 12:00:04 +0000 UTC"}}"#;
    const STATIC_A: &str = r#"{"Message":{"StaticDataReport":{"MessageID":24,"PartNumber":false,"ReportA":{"Name":"VELEIRO AZUL@@@@@@@@","Valid":true},"ReportB":{"CallSign":"","Dimension":{"A":0,"B":0,"C":0,"D":0},"FixType":0,"ShipType":0,"Spare":0,"VenderIDModel":0,"VenderIDSerial":0,"VendorIDName":"","Valid":false},"RepeatIndicator":0,"Reserved":0,"UserID":710000003,"Valid":true}},"MessageType":"StaticDataReport","MetaData":{"MMSI":710000003,"ShipName":"","latitude":-24.2,"longitude":-46.7,"time_utc":"2026-11-29 12:00:05 +0000 UTC"}}"#;
    const STATIC_B: &str = r#"{"Message":{"StaticDataReport":{"MessageID":24,"PartNumber":true,"ReportA":{"Name":"","Valid":false},"ReportB":{"CallSign":"PU0000","Dimension":{"A":6,"B":4,"C":2,"D":1},"FixType":1,"ShipType":36,"Spare":0,"VenderIDModel":1,"VenderIDSerial":2,"VendorIDName":"ABC","Valid":true},"RepeatIndicator":0,"Reserved":0,"UserID":710000003,"Valid":true}},"MessageType":"StaticDataReport","MetaData":{"MMSI":710000003,"ShipName":"","latitude":-24.2,"longitude":-46.7,"time_utc":"2026-11-29 12:00:06 +0000 UTC"}}"#;
    const NO_POSITION: &str = r#"{"Message":{"PositionReport":{"Cog":360,"Latitude":91,"Longitude":181,"NavigationalStatus":15,"Sog":102.3,"TrueHeading":511,"UserID":710000005,"Valid":true}},"MessageType":"PositionReport","MetaData":{"MMSI":710000005}}"#;
    const BAD_KEY: &str = r#"{"error": "Api Key Is Not Valid"}"#;

    fn one(text: &str) -> Report {
        let mut r = parse_frame(text).unwrap();
        assert_eq!(r.len(), 1, "{r:?}");
        r.remove(0)
    }

    fn pos(text: &str) -> PositionReport {
        match one(text) {
            Report::Position(p) => p,
            r => panic!("{r:?}"),
        }
    }

    fn vessel(e: &Entity) -> &Vessel {
        match e.payload.as_ref().unwrap() {
            Payload::Vessel(v) => v,
            p => panic!("{p:?}"),
        }
    }

    fn get(world: &World, mmsi: u32) -> Option<Arc<Entity>> {
        let area = crate::viewport::Area {
            rect: itaverso_proto::live::Rect {
                min_x: f32::MIN,
                min_y: f32::MIN,
                max_x: f32::MAX,
                max_y: f32::MAX,
            },
        };
        let (all, _) = world.snapshot(&area);
        all.into_iter()
            .find(|e| e.id == entity_id(Kind::Vessel, u64::from(mmsi)))
    }

    #[test]
    fn class_a_position_report() {
        let p = pos(CLASS_A);
        assert_eq!(p.mmsi, 710_000_001);
        assert_eq!((p.lat, p.lon), (-24.0123, -46.3012));
        // 10.5 kt = 5.4017 m/s.
        assert!((p.speed_ms.unwrap() - 5.401_667).abs() < 1e-4);
        // True heading wins over COG.
        assert_eq!(p.heading_deg, Some(120.0));
        assert_eq!(p.nav_status, 0);
        assert_eq!(p.meta_name.as_deref(), Some("NAVIO TESTE"));
    }

    #[test]
    fn not_available_values_are_dropped() {
        let p = pos(CLASS_A_ANCHORED);
        assert_eq!(p.speed_ms, Some(0.0));
        // Heading 511 and COG 360 are both "not available".
        assert_eq!(p.heading_deg, None);
        assert_eq!(p.nav_status, NAV_AT_ANCHOR);
        assert_eq!(p.meta_name, None);
        // Lat 91 / lon 181: no position, and nothing static either.
        assert_eq!(parse_frame(NO_POSITION).unwrap(), vec![]);
        assert_eq!(heading_deg(None, Some(359.9)), Some(359.9));
        assert_eq!(heading_deg(Some(511.0), Some(90.0)), Some(90.0));
        assert_eq!(sog_ms(Some(102.3)), None);
        assert!(sog_ms(Some(102.2)).is_some());
        assert_eq!(sog_ms(Some(-1.0)), None);
    }

    #[test]
    fn class_b_reports() {
        let p = pos(CLASS_B);
        assert_eq!(p.mmsi, 710_000_003);
        assert_eq!(p.speed_ms, None);
        // No true heading: the COG.
        assert_eq!(p.heading_deg, Some(45.0));
        // Class B has no navigational status.
        assert_eq!(p.nav_status, NAV_UNDEFINED);
        assert_eq!(p.meta_name.as_deref(), Some("VELEIRO"));

        // Extended class B carries a position and static data.
        let r = parse_frame(EXTENDED_B).unwrap();
        assert_eq!(r.len(), 2);
        assert!(matches!(&r[0], Report::Position(p) if p.heading_deg == Some(198.0)));
        assert_eq!(
            r[1],
            Report::Static(StaticReport {
                mmsi: 710_000_004,
                name: Some("PESQUEIRO UM".into()),
                ship_type: Some(30),
            })
        );
    }

    #[test]
    fn static_messages() {
        assert_eq!(
            one(SHIP_STATIC),
            Report::Static(StaticReport {
                mmsi: 710_000_001,
                name: Some("CARGUEIRO GRANDE".into()),
                ship_type: Some(70),
            })
        );
        // Message 24 part A: the name (part B is marked invalid).
        assert_eq!(
            one(STATIC_A),
            Report::Static(StaticReport {
                mmsi: 710_000_003,
                name: Some("VELEIRO AZUL".into()),
                ship_type: None,
            })
        );
        // Part B: the ship type.
        assert_eq!(
            one(STATIC_B),
            Report::Static(StaticReport {
                mmsi: 710_000_003,
                name: None,
                ship_type: Some(36),
            })
        );
    }

    #[test]
    fn errors_and_other_frames() {
        assert_eq!(
            parse_frame(BAD_KEY),
            Err(ParseError::Server("Api Key Is Not Valid".into()))
        );
        assert!(matches!(parse_frame("not json"), Err(ParseError::Bad(_))));
        assert!(matches!(
            parse_frame(r#"{"MessageType":"PositionReport","Message":{}}"#),
            Err(ParseError::Bad(_))
        ));
        // A type the feed does not use.
        assert_eq!(
            parse_frame(
                r#"{"MessageType":"BaseStationReport","Message":{"BaseStationReport":{"UserID":7100}}}"#
            ),
            Ok(vec![])
        );
        // MMSI 0 with no MetaData fallback.
        assert_eq!(
            parse_frame(
                r#"{"MessageType":"ShipStaticData","Message":{"ShipStaticData":{"UserID":0,"Name":"X","Type":70}}}"#
            ),
            Ok(vec![])
        );
        assert_eq!(ais_text(Some("@@@@  ")), None);
        assert_eq!(ais_text(Some(" A B@@")), Some("A B".into()));
    }

    #[test]
    fn key_is_never_printed() {
        let key = ApiKey::new(" 0123456789abcdef0123456789abcdef01234567 \n").unwrap();
        assert_eq!(format!("{key} {key:?}"), "*** ApiKey(***)");
        assert_eq!(
            key.redact("x 0123456789abcdef0123456789abcdef01234567 y"),
            "x *** y"
        );
        assert!(ApiKey::new("  ").is_none());
        let sub: serde_json::Value = serde_json::from_str(&subscription(&key)).unwrap();
        assert_eq!(sub["APIKey"], "0123456789abcdef0123456789abcdef01234567");
        assert_eq!(
            sub["BoundingBoxes"],
            serde_json::json!([[[-24.45, -47.15], [-23.85, -46.10]]])
        );
        assert_eq!(sub["FilterMessageTypes"].as_array().unwrap().len(), 5);
    }

    #[test]
    fn static_data_merges_into_the_position_entity() {
        let world = World::new(64);
        let mut t = Tracker::default();
        let t0 = Instant::now();
        // Static data first: nothing in the world yet (no position).
        assert!(!t.apply(&world, one(SHIP_STATIC), t0, 1_000));
        assert!(get(&world, 710_000_001).is_none());
        assert_eq!(t.vessels(), 0);

        // The position arrives: the entity has the static name and type.
        assert!(t.apply(&world, one(CLASS_A), t0, 2_000));
        let e = get(&world, 710_000_001).unwrap();
        assert_eq!(e.pos, Some(pos_from_lonlat(-46.3012, -24.0123)));
        assert_eq!(e.updated_ms, 2_000);
        assert_eq!(e.heading_deg, Some(120.0));
        let v = vessel(&e);
        assert_eq!(v.mmsi, 710_000_001);
        assert_eq!(v.name.as_deref(), Some("CARGUEIRO GRANDE"));
        assert_eq!(v.ship_type, 70);
        assert_eq!(v.nav_status, 0);

        // Class B: MetaData's name until message 24 gives one; parts A and B merge.
        assert!(t.apply(&world, one(CLASS_B), t0, 3_000));
        let e = get(&world, 710_000_003).unwrap();
        assert_eq!(vessel(&e).name.as_deref(), Some("VELEIRO"));
        assert_eq!(vessel(&e).ship_type, 0);
        assert!(t.apply(&world, one(STATIC_A), t0, 3_100));
        assert!(t.apply(&world, one(STATIC_B), t0, 3_200));
        let v = get(&world, 710_000_003).unwrap();
        assert_eq!(vessel(&v).name.as_deref(), Some("VELEIRO AZUL"));
        assert_eq!(vessel(&v).ship_type, 36);
        // The same static data again changes nothing.
        assert!(!t.apply(&world, one(STATIC_B), t0, 3_300));

        // Extended class B: both at once.
        for r in parse_frame(EXTENDED_B).unwrap() {
            t.apply(&world, r, t0, 4_000);
        }
        let v = get(&world, 710_000_004).unwrap();
        assert_eq!(vessel(&v).name.as_deref(), Some("PESQUEIRO UM"));
        assert_eq!(vessel(&v).ship_type, 30);
        assert_eq!(t.vessels(), 3);
    }

    #[test]
    fn removal_after_30_min_or_6_h_at_anchor() {
        let world = World::new(64);
        let mut t = Tracker::default();
        let t0 = Instant::now();
        t.apply(&world, one(CLASS_A), t0, 1); // under way
        t.apply(&world, one(CLASS_A_ANCHORED), t0, 1); // at anchor
        let moored = CLASS_A_ANCHORED
            .replace("710000002", "710000006")
            .replace("\"NavigationalStatus\":1", "\"NavigationalStatus\":5");
        t.apply(&world, one(&moored), t0, 1);
        // Static data only, never a position.
        t.apply(
            &world,
            Report::Static(StaticReport {
                mmsi: 710_000_009,
                name: Some("SEM POSICAO".into()),
                ship_type: None,
            }),
            t0,
            1,
        );
        assert_eq!(t.vessels(), 3);

        assert_eq!(t.expire(&world, t0 + TTL), 0);
        assert_eq!(t.expire(&world, t0 + TTL + Duration::from_secs(1)), 1);
        assert!(get(&world, 710_000_001).is_none());
        assert!(get(&world, 710_000_002).is_some());

        // A fresh report restarts the clock.
        let later = t0 + Duration::from_secs(3600);
        t.apply(&world, one(CLASS_A_ANCHORED), later, 2);
        assert_eq!(
            t.expire(&world, t0 + TTL_MOORED + Duration::from_secs(1)),
            1
        );
        assert!(get(&world, 710_000_006).is_none());
        assert!(get(&world, 710_000_002).is_some());
        // The static-only MMSI was forgotten with it (nothing to remove from the world).
        assert_eq!(t.tracks.len(), 1);
        assert_eq!(
            t.expire(&world, later + TTL_MOORED + Duration::from_secs(1)),
            1
        );
        assert!(get(&world, 710_000_002).is_none());
        assert_eq!(t.vessels(), 0);
    }

    #[test]
    fn anchored_vessel_getting_under_way_falls_back_to_30_min() {
        let world = World::new(64);
        let mut t = Tracker::default();
        let t0 = Instant::now();
        t.apply(&world, one(CLASS_A_ANCHORED), t0, 1);
        let under_way =
            CLASS_A_ANCHORED.replace("\"NavigationalStatus\":1", "\"NavigationalStatus\":0");
        t.apply(&world, one(&under_way), t0, 2);
        assert_eq!(t.expire(&world, t0 + TTL + Duration::from_secs(1)), 1);
    }

    #[test]
    fn backoff_doubles_from_5_s_to_5_min() {
        let d = |n| retry_delay(n, BACKOFF_START, BACKOFF_CAP).as_secs();
        let got: Vec<_> = (0..9).map(d).collect();
        assert_eq!(got, [5, 5, 10, 20, 40, 80, 160, 300, 300]);
        assert_eq!(d(u32::MAX), 300);
    }

    #[test]
    fn metrics_text() {
        let s = FeedState::default();
        s.enabled.store(true, Relaxed);
        s.reconnects_total.store(3, Relaxed);
        let mut out = String::new();
        s.render(&mut out);
        assert!(out.contains("itaverso_ais_enabled 1\n"));
        assert!(out.contains("itaverso_ais_connected 0\n"));
        assert!(out.contains("itaverso_ais_reconnects_total 3\n"));
        assert!(out.contains("# TYPE itaverso_ais_last_message_timestamp_ms gauge\n"));
    }

    #[test]
    fn escaped_strings_parse_cleanly() {
        let frame = r#"{"Message":{"ShipStaticData":{"Name":"BARCO \"SOL\"\u0020","Type":70,"UserID":710000099,"Valid":true}},"MessageType":"ShipStaticData","MetaData":{"MMSI":710000099,"ShipName":"SOL\u0040"}}"#;
        assert_eq!(
            one(frame),
            Report::Static(StaticReport {
                mmsi: 710_000_099,
                name: Some("BARCO \"SOL\"".into()),
                ship_type: Some(70),
            })
        );
    }

    #[test]
    fn hardening_caps_tracks_and_vessel_names() {
        let long_name = "A".repeat(MAX_VESSEL_NAME_CHARS + 50);
        assert_eq!(
            ais_text(Some(&long_name)).unwrap().len(),
            MAX_VESSEL_NAME_CHARS
        );

        let world = World::new(8192);
        let mut t = Tracker::default();
        let t0 = Instant::now();
        for i in 1..=(MAX_TRACKS as u32 + 25) {
            let applied = t.apply(
                &world,
                Report::Position(PositionReport {
                    mmsi: 700_000_000 + i,
                    lat: -24.1,
                    lon: -46.6,
                    speed_ms: Some(1.0),
                    heading_deg: Some(90.0),
                    nav_status: 0,
                    meta_name: None,
                }),
                t0,
                1,
            );
            if i <= MAX_TRACKS as u32 {
                assert!(applied);
            } else {
                assert!(!applied, "track beyond MAX_TRACKS must be rejected");
            }
        }
        assert_eq!(t.vessels(), MAX_TRACKS);
    }
}
