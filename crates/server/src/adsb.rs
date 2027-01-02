//! ADS-B ingestor (#52): aircraft around Itanhaém from adsb.fi, with adsb.lol as a fallback.
//!
//! - **When.** One request every [`INTERVAL`], and only while at least one viewer is connected.
//!   With no viewer the feed makes no request at all; aircraft it already has still expire.
//! - **What.** `GET https://opendata.adsb.fi/api/v3/lat/{lat}/lon/{lon}/dist/{nm}`: every
//!   aircraft within [`RADIUS_NM`] of the Igreja Matriz, in readsb JSON (survey #21,
//!   `docs/research/adsb.md`). The circle covers the whole map box.
//! - **Errors.** Any failed request (HTTP 429, 5xx, other 4xx, network, unreadable body) backs
//!   that source off: [`BACKOFF_START`] doubling to [`BACKOFF_CAP`]. adsb.fi's limit is 1 req/s
//!   and 4xx answers count towards it, so nothing is retried early. Once adsb.fi has been failing
//!   for longer than the cap, requests go to adsb.lol (same JSON shape); adsb.fi is still probed
//!   at its capped backoff (every 10 min) and takes over again on its first success.
//! - **Mapping** ([`to_observation`]): `hex` → ICAO address and entity id, `flight` → callsign,
//!   `t` → type designator, `alt_baro` (ft, or `"ground"`) / `ground` → `altitude_m` / on ground,
//!   `gs` (kt) → m/s, `track` → heading. A position older than [`STALE`] (`seen_pos`) is dropped,
//!   and an aircraft is removed from the world [`STALE`] after its last fresh position.
//! - **State** for `/metrics` and #55: [`FeedState`].
//!
//! adsb.fi data is for personal, non-commercial use and must be credited ("Aviões: adsb.fi",
//! link to <https://adsb.fi>, and adsb.lol when the fallback is used) once the plane layer (#58)
//! ships.

use std::{
    borrow::Cow,
    collections::HashMap,
    fmt::Write as _,
    future::Future,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use itaverso_proto::{
    Kind, entity_id,
    live::{Aircraft, Entity, Payload},
    pos_from_lonlat,
};
use serde::{
    Deserialize, Deserializer,
    de::{IgnoredAny, MapAccess, SeqAccess, Visitor},
};
use tokio::{sync::watch, time::Instant};
use tracing::{debug, info, warn};

use crate::{
    feed::{Feed, read_text_capped, truncate_error},
    world::World,
};

/// Centre of the query: the Igreja Matriz (the canvas origin, `docs/grid.md`).
pub const CENTER_LAT: f64 = -24.18321;
pub const CENTER_LON: f64 = -46.78859;
/// The map box (−24.35…−23.95, −47.10…−46.55) reaches ~21 NM from the Matriz at its corners.
pub const RADIUS_NM: u32 = 25;
/// Time between two requests while someone is watching (the issue asks for 10–15 s).
pub const INTERVAL: Duration = Duration::from_secs(12);
/// First wait after a failed request; doubles on each further failure, up to [`BACKOFF_CAP`].
pub const BACKOFF_START: Duration = Duration::from_secs(60);
pub const BACKOFF_CAP: Duration = Duration::from_secs(600);
/// Positions older than this are ignored, and aircraft without a fresher one are removed.
pub const STALE: Duration = Duration::from_secs(60);
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// Maximum HTTP response body size accepted from an ADS-B upstream (2 MiB).
pub const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;
/// Maximum tracked aircraft in memory / parsed per poll.
pub const MAX_AIRCRAFT: usize = 2000;
/// Maximum Unicode scalar values retained for callsigns and ICAO type codes.
pub const MAX_CALLSIGN_CHARS: usize = 16;
pub const MAX_TYPE_CODE_CHARS: usize = 8;
/// Maximum tolerated clock skew between `resp.now` and the local wall clock (±5 min).
pub const MAX_CLOCK_SKEW_MS: u64 = 5 * 60 * 1000;
/// How often the feed re-checks the viewer count and expires aircraft while it waits.
const RECHECK: Duration = Duration::from_secs(1);
/// The `itaverso_feed_*` name of this feed (both sources; per-source counts are in
/// `itaverso_adsb_requests_total`).
pub const FEED_NAME: &str = "adsb";
/// Sent with every request, as adsb.fi asks: who is calling and where to read about it.
pub const USER_AGENT: &str = concat!(
    "itaverso-server/",
    env!("CARGO_PKG_VERSION"),
    " (live map of Itanhaem; +https://github.com/jonathanperis/itaverso)"
);

const KNOT_MS: f64 = 1852.0 / 3600.0;
const FOOT_M: f64 = 0.3048;

// ---------------------------------------------------------------------------------------------
// Sources
// ---------------------------------------------------------------------------------------------

/// While adsb.lol answered this recently, a failed adsb.fi probe does not mark the feed down.
const FALLBACK_FRESH: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    AdsbFi = 0,
    AdsbLol = 1,
}

impl Source {
    pub const ALL: [Self; 2] = [Self::AdsbFi, Self::AdsbLol];

    /// The point-radius query for this source.
    pub fn url(self, lat: f64, lon: f64, nm: u32) -> String {
        match self {
            Self::AdsbFi => {
                format!("https://opendata.adsb.fi/api/v3/lat/{lat}/lon/{lon}/dist/{nm}")
            }
            Self::AdsbLol => format!("https://api.adsb.lol/v2/point/{lat}/{lon}/{nm}"),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::AdsbFi => "adsb.fi",
            Self::AdsbLol => "adsb.lol",
        }
    }
}

/// Why a request failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FetchError {
    /// HTTP 429.
    RateLimited,
    /// HTTP 5xx.
    Server(u16),
    /// Any other non-2xx status.
    Status(u16),
    /// Connection, TLS or timeout.
    Network(String),
    /// A 2xx whose body is not readsb JSON.
    BadBody(String),
}

impl FetchError {
    fn outcome(&self) -> Outcome {
        match self {
            Self::RateLimited => Outcome::RateLimited,
            Self::Server(_) => Outcome::ServerError,
            Self::Status(_) => Outcome::ClientError,
            Self::Network(_) => Outcome::Network,
            Self::BadBody(_) => Outcome::BadBody,
        }
    }
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::RateLimited => write!(f, "HTTP 429 (rate limited)"),
            Self::Server(s) | Self::Status(s) => write!(f, "HTTP {s}"),
            Self::Network(e) => write!(f, "network: {e}"),
            Self::BadBody(e) => write!(f, "bad body: {e}"),
        }
    }
}

/// Maps an HTTP status to `Ok(())` or the error it stands for.
pub fn check_status(status: u16) -> Result<(), FetchError> {
    match status {
        200..=299 => Ok(()),
        429 => Err(FetchError::RateLimited),
        500..=599 => Err(FetchError::Server(status)),
        _ => Err(FetchError::Status(status)),
    }
}

/// One GET with `client`; the body as text, capped at [`MAX_BODY_BYTES`].
pub async fn fetch(client: &reqwest::Client, source: Source) -> Result<String, FetchError> {
    let url = source.url(CENTER_LAT, CENTER_LON, RADIUS_NM);
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| FetchError::Network(truncate_error(&e.without_url().to_string())))?;
    check_status(resp.status().as_u16())?;
    read_text_capped(resp, MAX_BODY_BYTES)
        .await
        .map_err(FetchError::Network)
}

// ---------------------------------------------------------------------------------------------
// readsb JSON → entities
// ---------------------------------------------------------------------------------------------

/// A readsb `/v3/lat/…` or `/v2/point/…` answer. Each element in `ac` is parsed directly into
/// [`Ac`] in a single pass; individual odd records are skipped without failing the whole poll.
#[derive(Debug, Deserialize)]
pub struct Response {
    #[serde(default, alias = "aircraft", deserialize_with = "deserialize_ac_vec")]
    pub ac: Vec<Ac>,
    /// Server time of the answer, Unix ms.
    pub now: Option<f64>,
}

impl Response {
    pub fn parse(body: &str) -> Result<Self, FetchError> {
        serde_json::from_str(body).map_err(|e| FetchError::BadBody(e.to_string()))
    }
}

/// The readsb fields the feed uses.
#[derive(Debug, Default, Deserialize)]
pub struct Ac {
    pub hex: String,
    pub flight: Option<String>,
    pub t: Option<String>,
    pub alt_baro: Option<AltBaro>,
    pub ground: Option<bool>,
    pub gs: Option<f64>,
    pub track: Option<f64>,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub seen_pos: Option<f64>,
}

/// `alt_baro` is feet, or the string `"ground"`.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum AltBaro {
    Feet(f64),
    Text(String),
}

enum Lenient<T> {
    Value(Option<T>),
    Bad,
}

fn drain_seq<'de, A: SeqAccess<'de>>(mut seq: A) -> Result<(), A::Error> {
    while seq.next_element::<IgnoredAny>()?.is_some() {}
    Ok(())
}

fn drain_map<'de, A: MapAccess<'de>>(mut map: A) -> Result<(), A::Error> {
    while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
    Ok(())
}

struct LenientString(Lenient<String>);

impl<'de> Deserialize<'de> for LenientString {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = LenientString;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("optional string")
            }
            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(LenientString(Lenient::Value(None)))
            }
            fn visit_none<E>(self) -> Result<Self::Value, E> {
                Ok(LenientString(Lenient::Value(None)))
            }
            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
                Ok(LenientString(Lenient::Value(Some(v.to_owned()))))
            }
            fn visit_string<E>(self, v: String) -> Result<Self::Value, E> {
                Ok(LenientString(Lenient::Value(Some(v))))
            }
            fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
                Ok(LenientString(Lenient::Bad))
            }
            fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
                Ok(LenientString(Lenient::Bad))
            }
            fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
                Ok(LenientString(Lenient::Bad))
            }
            fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
                Ok(LenientString(Lenient::Bad))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
                drain_seq(seq)?;
                Ok(LenientString(Lenient::Bad))
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                drain_map(map)?;
                Ok(LenientString(Lenient::Bad))
            }
        }
        deserializer.deserialize_any(V)
    }
}

struct LenientBool(Lenient<bool>);

impl<'de> Deserialize<'de> for LenientBool {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = LenientBool;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("optional bool")
            }
            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(LenientBool(Lenient::Value(None)))
            }
            fn visit_none<E>(self) -> Result<Self::Value, E> {
                Ok(LenientBool(Lenient::Value(None)))
            }
            fn visit_bool<E>(self, v: bool) -> Result<Self::Value, E> {
                Ok(LenientBool(Lenient::Value(Some(v))))
            }
            fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> {
                Ok(LenientBool(Lenient::Bad))
            }
            fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
                Ok(LenientBool(Lenient::Bad))
            }
            fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
                Ok(LenientBool(Lenient::Bad))
            }
            fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
                Ok(LenientBool(Lenient::Bad))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
                drain_seq(seq)?;
                Ok(LenientBool(Lenient::Bad))
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                drain_map(map)?;
                Ok(LenientBool(Lenient::Bad))
            }
        }
        deserializer.deserialize_any(V)
    }
}

struct LenientF64(Lenient<f64>);

impl<'de> Deserialize<'de> for LenientF64 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = LenientF64;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("optional f64")
            }
            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(LenientF64(Lenient::Value(None)))
            }
            fn visit_none<E>(self) -> Result<Self::Value, E> {
                Ok(LenientF64(Lenient::Value(None)))
            }
            fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E> {
                Ok(LenientF64(Lenient::Value(Some(v as f64))))
            }
            fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E> {
                Ok(LenientF64(Lenient::Value(Some(v as f64))))
            }
            fn visit_f64<E>(self, v: f64) -> Result<Self::Value, E> {
                Ok(LenientF64(Lenient::Value(Some(v))))
            }
            fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> {
                Ok(LenientF64(Lenient::Bad))
            }
            fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
                Ok(LenientF64(Lenient::Bad))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
                drain_seq(seq)?;
                Ok(LenientF64(Lenient::Bad))
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                drain_map(map)?;
                Ok(LenientF64(Lenient::Bad))
            }
        }
        deserializer.deserialize_any(V)
    }
}

struct LenientAltBaro(Lenient<AltBaro>);

impl<'de> Deserialize<'de> for LenientAltBaro {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = LenientAltBaro;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("optional alt_baro")
            }
            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(LenientAltBaro(Lenient::Value(None)))
            }
            fn visit_none<E>(self) -> Result<Self::Value, E> {
                Ok(LenientAltBaro(Lenient::Value(None)))
            }
            fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E> {
                Ok(LenientAltBaro(Lenient::Value(Some(AltBaro::Feet(
                    v as f64,
                )))))
            }
            fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E> {
                Ok(LenientAltBaro(Lenient::Value(Some(AltBaro::Feet(
                    v as f64,
                )))))
            }
            fn visit_f64<E>(self, v: f64) -> Result<Self::Value, E> {
                Ok(LenientAltBaro(Lenient::Value(Some(AltBaro::Feet(v)))))
            }
            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
                Ok(LenientAltBaro(Lenient::Value(Some(AltBaro::Text(
                    v.to_owned(),
                )))))
            }
            fn visit_string<E>(self, v: String) -> Result<Self::Value, E> {
                Ok(LenientAltBaro(Lenient::Value(Some(AltBaro::Text(v)))))
            }
            fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
                Ok(LenientAltBaro(Lenient::Bad))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
                drain_seq(seq)?;
                Ok(LenientAltBaro(Lenient::Bad))
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                drain_map(map)?;
                Ok(LenientAltBaro(Lenient::Bad))
            }
        }
        deserializer.deserialize_any(V)
    }
}

struct MaybeAc(Option<Ac>);

impl<'de> Deserialize<'de> for MaybeAc {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = MaybeAc;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("aircraft object")
            }
            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(MaybeAc(None))
            }
            fn visit_none<E>(self) -> Result<Self::Value, E> {
                Ok(MaybeAc(None))
            }
            fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
                Ok(MaybeAc(None))
            }
            fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
                Ok(MaybeAc(None))
            }
            fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
                Ok(MaybeAc(None))
            }
            fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
                Ok(MaybeAc(None))
            }
            fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> {
                Ok(MaybeAc(None))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
                drain_seq(seq)?;
                Ok(MaybeAc(None))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut hex: Option<String> = None;
                let mut flight: Option<String> = None;
                let mut t: Option<String> = None;
                let mut alt_baro: Option<AltBaro> = None;
                let mut ground: Option<bool> = None;
                let mut gs: Option<f64> = None;
                let mut track: Option<f64> = None;
                let mut lat: Option<f64> = None;
                let mut lon: Option<f64> = None;
                let mut seen_pos: Option<f64> = None;
                let mut valid = true;

                fn assign<T>(dst: &mut Option<T>, got: Lenient<T>, valid: &mut bool) {
                    match got {
                        Lenient::Value(v) => *dst = v,
                        Lenient::Bad => *valid = false,
                    }
                }

                while valid {
                    let Some(key) = map.next_key::<Cow<'de, str>>()? else {
                        break;
                    };
                    match key.as_ref() {
                        "hex" => {
                            let v = map.next_value::<LenientString>()?.0;
                            match v {
                                Lenient::Value(Some(s)) => hex = Some(s),
                                Lenient::Value(None) | Lenient::Bad => valid = false,
                            }
                        }
                        "flight" => assign(
                            &mut flight,
                            map.next_value::<LenientString>()?.0,
                            &mut valid,
                        ),
                        "t" => assign(&mut t, map.next_value::<LenientString>()?.0, &mut valid),
                        "alt_baro" => {
                            assign(
                                &mut alt_baro,
                                map.next_value::<LenientAltBaro>()?.0,
                                &mut valid,
                            );
                        }
                        "ground" => {
                            assign(&mut ground, map.next_value::<LenientBool>()?.0, &mut valid)
                        }
                        "gs" => assign(&mut gs, map.next_value::<LenientF64>()?.0, &mut valid),
                        "track" => {
                            assign(&mut track, map.next_value::<LenientF64>()?.0, &mut valid)
                        }
                        "lat" => assign(&mut lat, map.next_value::<LenientF64>()?.0, &mut valid),
                        "lon" => assign(&mut lon, map.next_value::<LenientF64>()?.0, &mut valid),
                        "seen_pos" => {
                            assign(&mut seen_pos, map.next_value::<LenientF64>()?.0, &mut valid);
                        }
                        _ => {
                            let _ = map.next_value::<IgnoredAny>()?;
                        }
                    }
                }

                if !valid {
                    drain_map(map)?;
                    return Ok(MaybeAc(None));
                }
                let Some(hex) = hex else {
                    return Ok(MaybeAc(None));
                };
                Ok(MaybeAc(Some(Ac {
                    hex,
                    flight,
                    t,
                    alt_baro,
                    ground,
                    gs,
                    track,
                    lat,
                    lon,
                    seen_pos,
                })))
            }
        }
        deserializer.deserialize_any(V)
    }
}

fn deserialize_ac_vec<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Ac>, D::Error> {
    struct V;
    impl<'de> Visitor<'de> for V {
        type Value = Vec<Ac>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("aircraft array")
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut out = Vec::with_capacity(seq.size_hint().unwrap_or(0).min(MAX_AIRCRAFT));
            while out.len() < MAX_AIRCRAFT {
                let Some(MaybeAc(item)) = seq.next_element()? else {
                    return Ok(out);
                };
                if let Some(ac) = item {
                    out.push(ac);
                }
            }
            drain_seq(seq)?;
            Ok(out)
        }
    }
    deserializer.deserialize_seq(V)
}

/// An aircraft's id and ICAO address from readsb's `hex`. A leading `~` marks a non-ICAO
/// address (TIS-B): it gets bit 24 in the id so it can never collide with a real ICAO address.
pub fn parse_hex(hex: &str) -> Option<(u64, u32)> {
    let hex = hex.trim();
    let (non_icao, digits) = match hex.strip_prefix('~') {
        Some(rest) => (true, rest),
        None => (false, hex),
    };
    if digits.is_empty() || digits.len() > 6 {
        return None;
    }
    let addr = u32::from_str_radix(digits, 16).ok()?;
    let native = u64::from(addr) | if non_icao { 1 << 24 } else { 0 };
    Some((entity_id(Kind::Aircraft, native), addr))
}

fn text_capped(s: Option<&str>, max_chars: usize) -> Option<String> {
    let s = s?.trim();
    if s.is_empty() {
        return None;
    }
    if s.len() <= max_chars {
        Some(s.to_owned())
    } else {
        Some(s.chars().take(max_chars).collect())
    }
}

/// An aircraft as the world holds it, and how old its position was when the answer was made.
#[derive(Clone, Debug, PartialEq)]
pub struct Observation {
    pub entity: Entity,
    pub age: Duration,
}

/// One readsb aircraft → entity, or `None` without a usable, fresh position.
/// `now_ms` is the answer's `now` (Unix ms).
pub fn to_observation(ac: &Ac, now_ms: u64) -> Option<Observation> {
    let (id, icao24) = parse_hex(&ac.hex)?;
    let (lat, lon) = (ac.lat?, ac.lon?);
    if !(lat.is_finite() && lon.is_finite() && lat.abs() <= 90.0 && lon.abs() <= 180.0) {
        return None;
    }
    let age_s = ac.seen_pos.unwrap_or(0.0).max(0.0);
    if !age_s.is_finite() || age_s > STALE.as_secs_f64() {
        return None;
    }
    let on_ground =
        ac.ground == Some(true) || matches!(&ac.alt_baro, Some(AltBaro::Text(s)) if s == "ground");
    // Pressure altitude, not QNH-corrected; unknown on the ground (field elevation varies).
    let altitude_m = match (&ac.alt_baro, on_ground) {
        (Some(AltBaro::Feet(ft)), false) if ft.is_finite() => Some((ft * FOOT_M) as f32),
        _ => None,
    };
    let finite = |v: Option<f64>| v.filter(|v| v.is_finite());
    let age = Duration::from_secs_f64(age_s);
    Some(Observation {
        entity: Entity {
            id,
            pos: Some(pos_from_lonlat(lon, lat)),
            heading_deg: finite(ac.track).map(|t| t.rem_euclid(360.0) as f32),
            speed_ms: finite(ac.gs).map(|kt| (kt.max(0.0) * KNOT_MS) as f32),
            altitude_m,
            updated_ms: now_ms.saturating_sub(age.as_millis() as u64),
            payload: Some(Payload::Aircraft(Box::new(Aircraft {
                icao24,
                callsign: text_capped(ac.flight.as_deref(), MAX_CALLSIGN_CHARS),
                type_code: text_capped(ac.t.as_deref(), MAX_TYPE_CODE_CHARS),
                on_ground,
            }))),
        },
        age,
    })
}

/// Every usable aircraft in an answer. `fallback_now_ms` stands in for a missing `now`, and
/// when non-zero clamps `resp.now` within ±[`MAX_CLOCK_SKEW_MS`] so future timestamps cannot
/// freeze aircraft updates.
pub fn observations(resp: &Response, fallback_now_ms: u64) -> Vec<Observation> {
    let raw_now = resp
        .now
        .filter(|n| n.is_finite() && *n > 0.0)
        .map_or(fallback_now_ms, |n| n as u64);
    let now_ms = if fallback_now_ms > 0 {
        let lo = fallback_now_ms.saturating_sub(MAX_CLOCK_SKEW_MS);
        let hi = fallback_now_ms.saturating_add(MAX_CLOCK_SKEW_MS);
        raw_now.clamp(lo, hi)
    } else {
        raw_now
    };
    resp.ac
        .iter()
        .filter_map(|ac| to_observation(ac, now_ms))
        .collect()
}

// ---------------------------------------------------------------------------------------------
// The aircraft the feed has put in the world
// ---------------------------------------------------------------------------------------------

/// What the feed wrote into the world, so it can expire aircraft and skip unchanged ones.
#[derive(Default)]
pub struct Tracker {
    /// id → (when its last fresh position was taken, last `updated_ms` written to the world).
    known: HashMap<u64, (Instant, u64)>,
}

impl Tracker {
    /// Writes one poll's aircraft (received at `at`) into `world` in a single batch; returns how
    /// many changed.
    pub fn apply(&mut self, world: &World, obs: Vec<Observation>, at: Instant) -> usize {
        let mut upserts = Vec::new();
        for Observation { entity, age } in obs {
            let fresh_at = at.checked_sub(age).unwrap_or(at);
            match self.known.get_mut(&entity.id) {
                // The same or an older report (e.g. the other source lagging behind): keep ours,
                // and its age, so a position that stops changing still expires.
                Some((_, updated_ms)) if *updated_ms >= entity.updated_ms => {}
                Some((slot_at, slot_ms)) => {
                    *slot_at = fresh_at;
                    *slot_ms = entity.updated_ms;
                    upserts.push(entity);
                }
                None => {
                    if self.known.len() >= MAX_AIRCRAFT {
                        continue;
                    }
                    self.known.insert(entity.id, (fresh_at, entity.updated_ms));
                    upserts.push(entity);
                }
            }
        }
        let changed = upserts.len();
        if changed > 0 {
            world.apply_batch(upserts, Vec::new());
        }
        changed
    }

    /// Removes aircraft whose last fresh position is older than [`STALE`] in a single batch;
    /// returns how many.
    pub fn expire(&mut self, world: &World, now: Instant) -> usize {
        let mut removals = Vec::new();
        self.known.retain(|id, (t, _)| {
            let keep = now.saturating_duration_since(*t) <= STALE;
            if !keep {
                removals.push(*id);
            }
            keep
        });
        let removed = removals.len();
        if removed > 0 {
            world.apply_batch(Vec::new(), removals);
        }
        removed
    }

    pub fn len(&self) -> usize {
        self.known.len()
    }

    pub fn is_empty(&self) -> bool {
        self.known.is_empty()
    }
}

// ---------------------------------------------------------------------------------------------
// When to ask, and whom
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default)]
struct Health {
    failures: u32,
    retry_at: Option<Instant>,
    failing_since: Option<Instant>,
}

/// The wait after `failures` consecutive failures: 60 s, 120 s, 240 s, 480 s, then 600 s.
pub fn backoff(failures: u32) -> Duration {
    if failures == 0 {
        return Duration::ZERO;
    }
    BACKOFF_START
        .saturating_mul(1 << (failures - 1).min(16))
        .min(BACKOFF_CAP)
}

/// What the feed should do now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Request(Source),
    WaitUntil(Instant),
}

/// Request spacing, per-source backoff and the fallback switch. Pure: time comes in as an
/// argument.
pub struct Scheduler {
    interval: Duration,
    last_request: Option<Instant>,
    health: [Health; 2],
}

impl Scheduler {
    pub fn new(interval: Duration) -> Self {
        Self {
            interval,
            last_request: None,
            health: [Health::default(); 2],
        }
    }

    pub fn next(&self, now: Instant) -> Next {
        let earliest = self.last_request.map_or(now, |t| t + self.interval);
        let fi = self.health[Source::AdsbFi as usize];
        let lol = self.health[Source::AdsbLol as usize];
        let mut best = (
            Source::AdsbFi,
            earliest.max(fi.retry_at.unwrap_or(earliest)),
        );
        if let Some(since) = fi.failing_since {
            let t = earliest
                .max(since + BACKOFF_CAP)
                .max(lol.retry_at.unwrap_or(earliest));
            if t < best.1 {
                best = (Source::AdsbLol, t);
            }
        }
        if best.1 <= now {
            Next::Request(best.0)
        } else {
            Next::WaitUntil(best.1)
        }
    }

    /// Records a request sent at `at` and whether it succeeded.
    pub fn record(&mut self, source: Source, at: Instant, ok: bool) {
        self.last_request = Some(at);
        let h = &mut self.health[source as usize];
        if ok {
            *h = Health::default();
        } else {
            h.failures += 1;
            h.failing_since.get_or_insert(at);
            h.retry_at = Some(at + backoff(h.failures));
        }
    }

    /// Current backoff of `source` (zero when healthy).
    pub fn backoff_of(&self, source: Source) -> Duration {
        backoff(self.health[source as usize].failures)
    }
}

// ---------------------------------------------------------------------------------------------
// Feed state (for /metrics and #55)
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Ok = 0,
    RateLimited = 1,
    ServerError = 2,
    ClientError = 3,
    Network = 4,
    BadBody = 5,
}

const OUTCOME_LABELS: [&str; 6] = [
    "ok",
    "rate_limited",
    "server_error",
    "client_error",
    "network",
    "bad_body",
];

/// Shared, lock-free state of the ADS-B feed. Rendered into `/metrics`.
#[derive(Default)]
pub struct FeedState {
    /// The feed task is running (it is not with `--demo` or `ITAVERSO_ADSB=off`).
    pub enabled: AtomicBool,
    /// Polling right now (at least one viewer connected).
    pub polling: AtomicBool,
    /// `Source as u8` of the last request.
    pub source: AtomicU8,
    requests: [[AtomicU64; 6]; 2],
    /// Aircraft the feed holds in the world.
    pub aircraft: AtomicU64,
    /// Aircraft with a usable position in the last successful answer.
    pub last_poll_aircraft: AtomicU64,
    /// Unix ms of the last successful answer (0 = never).
    pub last_success_ms: AtomicU64,
    /// Current backoff of adsb.fi, s (0 = healthy).
    pub backoff_s: AtomicU64,
}

impl FeedState {
    fn count(&self, source: Source, outcome: Outcome) {
        self.requests[source as usize][outcome as usize].fetch_add(1, Relaxed);
    }

    /// Requests sent so far to `source`, all outcomes.
    pub fn requests_total(&self, source: Source) -> u64 {
        self.requests[source as usize]
            .iter()
            .map(|a| a.load(Relaxed))
            .sum()
    }

    /// Appends the feed's metrics in Prometheus text format.
    pub fn render(&self, s: &mut String) {
        let mut metric = |name: &str, kind: &str, help: &str, rows: &[(String, u64)]| {
            let _ = writeln!(s, "# HELP {name} {help}\n# TYPE {name} {kind}");
            for (labels, v) in rows {
                let _ = writeln!(s, "{name}{labels} {v}");
            }
        };
        let one = |v: u64| [(String::new(), v)];
        metric(
            "itaverso_adsb_enabled",
            "gauge",
            "1 if the ADS-B feed runs in this process.",
            &one(self.enabled.load(Relaxed).into()),
        );
        metric(
            "itaverso_adsb_polling",
            "gauge",
            "1 while the ADS-B feed polls (at least one viewer connected).",
            &one(self.polling.load(Relaxed).into()),
        );
        let current = self.source.load(Relaxed);
        let sources: Vec<_> = Source::ALL
            .iter()
            .map(|src| {
                (
                    format!("{{source=\"{}\"}}", src.label()),
                    u64::from(*src as u8 == current),
                )
            })
            .collect();
        metric(
            "itaverso_adsb_source",
            "gauge",
            "1 for the source of the last ADS-B request.",
            &sources,
        );
        let mut rows = Vec::new();
        for src in Source::ALL {
            for (i, label) in OUTCOME_LABELS.iter().enumerate() {
                rows.push((
                    format!("{{source=\"{}\",outcome=\"{label}\"}}", src.label()),
                    self.requests[src as usize][i].load(Relaxed),
                ));
            }
        }
        metric(
            "itaverso_adsb_requests_total",
            "counter",
            "ADS-B requests sent, by source and outcome.",
            &rows,
        );
        metric(
            "itaverso_adsb_aircraft",
            "gauge",
            "Aircraft the ADS-B feed holds in the world (fresh position within 60 s).",
            &one(self.aircraft.load(Relaxed)),
        );
        metric(
            "itaverso_adsb_last_poll_aircraft",
            "gauge",
            "Aircraft with a usable position in the last successful ADS-B answer.",
            &one(self.last_poll_aircraft.load(Relaxed)),
        );
        metric(
            "itaverso_adsb_last_success_timestamp_ms",
            "gauge",
            "Unix ms of the last successful ADS-B answer (0 = never).",
            &one(self.last_success_ms.load(Relaxed)),
        );
        metric(
            "itaverso_adsb_backoff_seconds",
            "gauge",
            "Current backoff of adsb.fi after failures (0 = healthy).",
            &one(self.backoff_s.load(Relaxed)),
        );
    }
}

// ---------------------------------------------------------------------------------------------
// The task
// ---------------------------------------------------------------------------------------------

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// Runs the feed with a real HTTP client until `shutdown` flips. `viewers` returns how many
/// viewer sessions are connected.
pub async fn run(
    world: Arc<World>,
    state: Arc<FeedState>,
    feed: Arc<Feed>,
    viewers: impl Fn() -> usize,
    shutdown: watch::Receiver<bool>,
) {
    let client = match reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(REQUEST_TIMEOUT)
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            feed.disable(format!("cannot build the HTTP client: {e}"));
            return;
        }
    };
    run_with(world, state, feed, viewers, shutdown, |src| {
        let client = client.clone();
        async move { fetch(&client, src).await }
    })
    .await;
}

/// The feed loop over any `fetch` (tests pass a fake one).
pub async fn run_with<F, Fut>(
    world: Arc<World>,
    state: Arc<FeedState>,
    feed: Arc<Feed>,
    viewers: impl Fn() -> usize,
    mut shutdown: watch::Receiver<bool>,
    mut fetch: F,
) where
    F: FnMut(Source) -> Fut,
    Fut: Future<Output = Result<String, FetchError>>,
{
    state.enabled.store(true, Relaxed);
    let mut sched = Scheduler::new(INTERVAL);
    let mut tracker = Tracker::default();
    // when adsb.lol last answered: while it serves, a failed adsb.fi probe is not a feed outage
    let mut fallback_ok_at: Option<Instant> = None;
    let mut was_polling = false;
    let mut last_source = Source::AdsbFi;
    loop {
        if *shutdown.borrow() {
            break;
        }
        let now = Instant::now();
        tracker.expire(&world, now);
        state.aircraft.store(tracker.len() as u64, Relaxed);
        let polling = viewers() > 0;
        if polling != was_polling {
            info!(
                polling,
                "adsb: viewers {}",
                if polling {
                    "connected, polling"
                } else {
                    "gone, paused"
                }
            );
            was_polling = polling;
            state.polling.store(polling, Relaxed);
        }
        let mut wake = now + RECHECK;
        if polling {
            match sched.next(now) {
                Next::Request(src) => {
                    if src != last_source {
                        info!(
                            from = last_source.label(),
                            to = src.label(),
                            "adsb: switching source"
                        );
                        last_source = src;
                    }
                    state.source.store(src as u8, Relaxed);
                    feed.request();
                    let result = tokio::select! {
                        r = fetch(src) => r,
                        _ = shutdown.changed() => break,
                    };
                    let result = result.and_then(|body| Response::parse(&body));
                    let done = Instant::now();
                    match result {
                        Ok(resp) => {
                            let obs = observations(&resp, unix_ms());
                            let total = obs.len();
                            let changed = tracker.apply(&world, obs, done);
                            debug!(source = src.label(), total, changed, "adsb: poll");
                            state.count(src, Outcome::Ok);
                            state.last_poll_aircraft.store(total as u64, Relaxed);
                            state.last_success_ms.store(unix_ms(), Relaxed);
                            feed.success(unix_ms());
                            if src == Source::AdsbLol {
                                fallback_ok_at = Some(now);
                            }
                            sched.record(src, now, true);
                        }
                        Err(e) => {
                            state.count(src, e.outcome());
                            let probe = src == Source::AdsbFi
                                && fallback_ok_at.is_some_and(|t| {
                                    now.saturating_duration_since(t) < FALLBACK_FRESH
                                });
                            if !probe {
                                feed.error(unix_ms(), format!("{}: {e}", src.label()));
                            }
                            sched.record(src, now, false);
                            warn!(
                                source = src.label(),
                                retry_in_s = sched.backoff_of(src).as_secs(),
                                "adsb: request failed: {e}"
                            );
                        }
                    }
                    state
                        .backoff_s
                        .store(sched.backoff_of(Source::AdsbFi).as_secs(), Relaxed);
                    tracker.expire(&world, done);
                    state.aircraft.store(tracker.len() as u64, Relaxed);
                    continue;
                }
                Next::WaitUntil(t) => wake = wake.min(t),
            }
        }
        tokio::select! {
            () = tokio::time::sleep_until(wake) => {}
            r = shutdown.changed() => if r.is_err() { break },
        }
    }
    state.polling.store(false, Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    const SAMPLE: &str = include_str!("../../../docs/research/adsb/adsb-sample.jsonl");

    fn sample_polls() -> Vec<Response> {
        SAMPLE
            .lines()
            .map(|l| Response::parse(l).unwrap())
            .collect()
    }

    fn plane(e: &Entity) -> &Aircraft {
        match e.payload.as_ref().unwrap() {
            Payload::Aircraft(a) => a,
            p => panic!("{p:?}"),
        }
    }

    #[test]
    fn recorded_polls_map_to_aircraft() {
        let polls = sample_polls();
        assert_eq!(polls.len(), 6);
        for resp in &polls {
            let now = resp.now.unwrap() as u64;
            let obs = observations(resp, 0);
            assert!(!obs.is_empty());
            // Every record with a position is kept unless it is older than 60 s.
            let usable = resp
                .ac
                .iter()
                .filter(|a| a.lat.is_some() && a.seen_pos.unwrap_or(0.0) <= 60.0)
                .count();
            assert_eq!(obs.len(), usable);
            for o in &obs {
                let e = &o.entity;
                assert_eq!(Kind::of_id(e.id), Some(Kind::Aircraft));
                assert!(o.age <= STALE);
                assert!(e.updated_ms <= now && now - e.updated_ms <= 60_000);
                let a = plane(e);
                assert_eq!(e.id & 0xff_ffff, u64::from(a.icao24));
                if let Some(alt) = e.altitude_m {
                    assert!((-500.0..16_000.0).contains(&alt), "{alt}");
                }
                if let Some(v) = e.speed_ms {
                    assert!((0.0..400.0).contains(&v), "{v}");
                }
                if let Some(h) = e.heading_deg {
                    assert!((0.0..360.0).contains(&h), "{h}");
                }
                if a.on_ground {
                    assert_eq!(e.altitude_m, None);
                }
            }
        }
    }

    #[test]
    fn first_recorded_aircraft_field_by_field() {
        let resp = &sample_polls()[0];
        let now = resp.now.unwrap() as u64;
        // {"hex":"e493b9","flight":"AZU8202 ","t":"A20N","alt_baro":23950,"gs":402.1,
        //  "track":194.11,"lat":-23.908624,"lon":-47.417873,"seen_pos":0.183}
        let o = to_observation(&resp.ac[0], now).unwrap();
        let e = &o.entity;
        assert_eq!(e.id, entity_id(Kind::Aircraft, 0xe4_93_b9));
        assert_eq!(e.pos, Some(pos_from_lonlat(-47.417873, -23.908624)));
        assert!((e.altitude_m.unwrap() - 7_299.96).abs() < 0.1);
        assert!((e.speed_ms.unwrap() - 206.86).abs() < 0.01);
        assert!((e.heading_deg.unwrap() - 194.11).abs() < 1e-3);
        assert_eq!(e.updated_ms, now - 183);
        let a = plane(e);
        assert_eq!(a.icao24, 0xe4_93_b9);
        assert_eq!(a.callsign.as_deref(), Some("AZU8202"));
        assert_eq!(a.type_code.as_deref(), Some("A20N"));
        assert!(!a.on_ground);
    }

    #[test]
    fn ground_traffic_is_on_ground_without_altitude() {
        let polls = sample_polls();
        let ground: Vec<_> = polls
            .iter()
            .flat_map(|r| observations(r, 0))
            .filter(|o| plane(&o.entity).on_ground)
            .collect();
        assert!(!ground.is_empty(), "the sample has GRU/CGH ground traffic");
        assert!(ground.iter().all(|o| o.entity.altitude_m.is_none()));
        let ac = Ac {
            hex: "abc123".into(),
            lat: Some(-24.0),
            lon: Some(-46.7),
            alt_baro: Some(AltBaro::Feet(25.0)),
            ground: Some(true),
            ..Ac::default()
        };
        assert!(plane(&to_observation(&ac, 0).unwrap().entity).on_ground);
    }

    #[test]
    fn stale_or_missing_positions_are_dropped() {
        let base = || Ac {
            hex: "e49821".into(),
            lat: Some(-24.0),
            lon: Some(-46.7),
            seen_pos: Some(60.0),
            ..Ac::default()
        };
        assert!(to_observation(&base(), 100_000).is_some());
        let old = Ac {
            seen_pos: Some(60.5),
            ..base()
        };
        assert!(to_observation(&old, 100_000).is_none());
        let nopos = Ac {
            lat: None,
            ..base()
        };
        assert!(to_observation(&nopos, 100_000).is_none());
        let bad = Ac {
            lat: Some(f64::NAN),
            ..base()
        };
        assert!(to_observation(&bad, 100_000).is_none());
        let blank = Ac {
            flight: Some("   ".into()),
            t: Some(String::new()),
            ..base()
        };
        let o = to_observation(&blank, 100_000).unwrap();
        assert_eq!(plane(&o.entity).callsign, None);
        assert_eq!(plane(&o.entity).type_code, None);
        assert_eq!(o.entity.speed_ms, None);
        assert_eq!(o.entity.heading_deg, None);
    }

    #[test]
    fn hex_ids() {
        assert_eq!(
            parse_hex("e493b9"),
            Some((entity_id(Kind::Aircraft, 0xe4_93_b9), 0xe4_93_b9))
        );
        let (tisb, addr) = parse_hex("~e493b9").unwrap();
        assert_eq!(addr, 0xe4_93_b9);
        assert_ne!(tisb, parse_hex("e493b9").unwrap().0);
        assert_eq!(Kind::of_id(tisb), Some(Kind::Aircraft));
        assert_eq!(parse_hex(""), None);
        assert_eq!(parse_hex("~"), None);
        assert_eq!(parse_hex("1234567"), None);
        assert_eq!(parse_hex("zzzzzz"), None);
    }

    #[test]
    fn odd_records_do_not_spoil_the_poll() {
        let body = r#"{"ac":[{"hex":"e493b9","lat":-24,"lon":-46.7,"seen_pos":1},
            {"lat":-24},{"hex":42},{"hex":"e49821","lat":null,"lon":-46.7},
            {"hex":"e49823","lat":-24.1,"lon":-46.8,"gs":"bad"},
            {"hex":"e49824","lat":-24.1,"lon":-46.8,"flight":{"nested":1}},
            null,123,
            {"hex":"e49822","lat":-24.1,"lon":-46.8,"alt_baro":"ground","gs":null}],
            "now":1000000,"msg":"No error"}"#;
        let resp = Response::parse(body).unwrap();
        let obs = observations(&resp, 0);
        assert_eq!(obs.len(), 2);
        assert_eq!(obs[0].entity.updated_ms, 999_000);
        // A missing `now` uses the local clock.
        let resp = Response::parse(r#"{"ac":[{"hex":"a","lat":0,"lon":0}]}"#).unwrap();
        assert_eq!(observations(&resp, 5).first().unwrap().entity.updated_ms, 5);
        assert!(Response::parse("<html>").is_err());
        assert!(
            Response::parse(r#"{"msg":"No error","now":1}"#)
                .unwrap()
                .ac
                .is_empty()
        );
    }

    #[test]
    fn statuses() {
        assert_eq!(check_status(200), Ok(()));
        assert_eq!(check_status(429), Err(FetchError::RateLimited));
        assert_eq!(check_status(503), Err(FetchError::Server(503)));
        assert_eq!(check_status(404), Err(FetchError::Status(404)));
    }

    #[test]
    fn urls() {
        assert_eq!(
            Source::AdsbFi.url(-24.18321, -46.78859, 25),
            "https://opendata.adsb.fi/api/v3/lat/-24.18321/lon/-46.78859/dist/25"
        );
        assert_eq!(
            Source::AdsbLol.url(-24.18321, -46.78859, 25),
            "https://api.adsb.lol/v2/point/-24.18321/-46.78859/25"
        );
        assert!(!USER_AGENT.contains('@'));
    }

    #[test]
    fn backoff_doubles_to_the_cap() {
        let s: Vec<_> = (0..7).map(|n| backoff(n).as_secs()).collect();
        assert_eq!(s, [0, 60, 120, 240, 480, 600, 600]);
        assert_eq!(backoff(u32::MAX), BACKOFF_CAP);
    }

    #[test]
    fn scheduler_spacing_backoff_and_fallback() {
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let mut s = Scheduler::new(INTERVAL);
        assert_eq!(s.next(t0), Next::Request(Source::AdsbFi));
        s.record(Source::AdsbFi, t0, true);
        assert_eq!(s.next(at(5)), Next::WaitUntil(at(12)));
        assert_eq!(s.next(at(12)), Next::Request(Source::AdsbFi));

        // adsb.fi fails from t=12: retries at +60, +120, +240, then the fallback at +600.
        let mut t = 12;
        let mut fi = vec![];
        loop {
            match s.next(at(t)) {
                Next::Request(Source::AdsbFi) => {
                    fi.push(t);
                    s.record(Source::AdsbFi, at(t), false);
                }
                Next::Request(Source::AdsbLol) => break,
                Next::WaitUntil(w) => t = (w - t0).as_secs(),
            }
        }
        assert_eq!(fi, [12, 72, 192, 432]);
        assert_eq!(
            t, 612,
            "fallback once adsb.fi has failed for the 10 min cap"
        );
        assert_eq!(s.backoff_of(Source::AdsbFi), Duration::from_secs(480));

        // On the fallback: the normal interval, and adsb.fi is probed when its backoff ends.
        let mut lol = 0;
        loop {
            match s.next(at(t)) {
                Next::Request(Source::AdsbLol) => {
                    lol += 1;
                    s.record(Source::AdsbLol, at(t), true);
                }
                Next::Request(Source::AdsbFi) => break,
                Next::WaitUntil(w) => t = (w - t0).as_secs(),
            }
        }
        assert_eq!(t, 912, "adsb.fi retried at 432 + 480 s");
        assert_eq!(lol, 25);
        s.record(Source::AdsbFi, at(t), false);
        assert_eq!(s.backoff_of(Source::AdsbFi), BACKOFF_CAP);
        assert_eq!(s.next(at(t + 12)), Next::Request(Source::AdsbLol));
        s.record(Source::AdsbLol, at(t + 12), true);
        // adsb.fi recovers on its next probe and takes over again.
        let mut t = t + 12;
        while s.next(at(t)) != Next::Request(Source::AdsbFi) {
            if let Next::Request(src) = s.next(at(t)) {
                s.record(src, at(t), true);
            }
            t += 1;
        }
        assert_eq!(t, 912 + 600);
        s.record(Source::AdsbFi, at(t), true);
        assert_eq!(s.next(at(t + 12)), Next::Request(Source::AdsbFi));
        assert_eq!(s.backoff_of(Source::AdsbFi), Duration::ZERO);
    }

    #[test]
    fn both_sources_failing_still_respects_the_backoffs() {
        let t0 = Instant::now();
        let mut s = Scheduler::new(INTERVAL);
        let mut sent = vec![];
        let mut t = t0;
        while t < t0 + Duration::from_secs(3600) {
            match s.next(t) {
                Next::Request(src) => {
                    sent.push((src, (t - t0).as_secs()));
                    s.record(src, t, false);
                }
                Next::WaitUntil(w) => t = w,
            }
        }
        // 1 h of total outage: a handful of requests, never two within 60 s of each other per source.
        assert!(sent.len() <= 20, "{sent:?}");
        for src in Source::ALL {
            let times: Vec<_> = sent
                .iter()
                .filter(|(s, _)| *s == src)
                .map(|x| x.1)
                .collect();
            assert!(times.windows(2).all(|w| w[1] - w[0] >= 60), "{times:?}");
        }
    }

    fn obs(hex: &str, updated_ms: u64, age_s: u64) -> Observation {
        let (id, icao24) = parse_hex(hex).unwrap();
        Observation {
            entity: Entity {
                id,
                pos: Some(pos_from_lonlat(-46.8, -24.1)),
                heading_deg: None,
                speed_ms: None,
                altitude_m: Some(10_000.0),
                updated_ms,
                payload: Some(Payload::Aircraft(Box::new(Aircraft {
                    icao24,
                    callsign: None,
                    type_code: None,
                    on_ground: false,
                }))),
            },
            age: Duration::from_secs(age_s),
        }
    }

    fn world_ids(world: &World) -> Vec<u64> {
        let all = crate::viewport::Area {
            rect: itaverso_proto::live::Rect {
                min_x: f32::MIN,
                min_y: f32::MIN,
                max_x: f32::MAX,
                max_y: f32::MAX,
            },
        };
        world.snapshot(&all).0.iter().map(|e| e.id).collect()
    }

    #[test]
    fn tracker_upserts_changes_and_expires_after_60_s() {
        let world = World::new(64);
        let mut tr = Tracker::default();
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let (a, b) = ("e493b9", "e49821");
        assert_eq!(
            tr.apply(&world, vec![obs(a, 1_000, 0), obs(b, 1_000, 30)], at(0)),
            2
        );
        // The same reports again change nothing; an older one is ignored.
        assert_eq!(
            tr.apply(&world, vec![obs(a, 1_000, 0), obs(b, 500, 0)], at(12)),
            0
        );
        assert_eq!(tr.len(), 2);
        // b's position was 30 s old at t=0: it goes at t>30. a (the same report again at t=12,
        // so still from t=0) goes at t>60.
        assert_eq!(tr.expire(&world, at(30)), 0);
        assert_eq!(tr.expire(&world, at(31)), 1);
        assert_eq!(world_ids(&world), [parse_hex(a).unwrap().0]);
        assert_eq!(tr.apply(&world, vec![obs(a, 2_000, 0)], at(50)), 1);
        assert_eq!(tr.expire(&world, at(110)), 0);
        assert_eq!(tr.expire(&world, at(111)), 1);
        assert!(tr.is_empty() && world_ids(&world).is_empty());
    }

    #[test]
    fn hardening_caps_aircraft_strings_and_clamps_future_now() {
        // Callsign & type_code truncation.
        let ac = Ac {
            hex: "e493b9".into(),
            flight: Some("CALLSIGN_TOO_LONG_1234567890".into()),
            t: Some("TYPECODE_OVERLONG".into()),
            lat: Some(-24.0),
            lon: Some(-46.7),
            ..Ac::default()
        };
        let o = to_observation(&ac, 1_700_000_000_000).unwrap();
        let a = plane(&o.entity);
        assert_eq!(a.callsign.as_deref().unwrap().len(), MAX_CALLSIGN_CHARS);
        assert_eq!(a.type_code.as_deref().unwrap().len(), MAX_TYPE_CODE_CHARS);

        // Future resp.now is clamped to fallback_now_ms + MAX_CLOCK_SKEW_MS.
        let local_now = 1_700_000_000_000u64;
        let resp = Response {
            ac: vec![ac],
            now: Some((local_now + 10 * 3_600_000) as f64),
        };
        let parsed_obs = observations(&resp, local_now);
        assert_eq!(
            parsed_obs[0].entity.updated_ms,
            local_now + MAX_CLOCK_SKEW_MS
        );

        // MAX_AIRCRAFT cap in both parser and Tracker.
        let mut items = Vec::with_capacity(MAX_AIRCRAFT + 50);
        for i in 0..(MAX_AIRCRAFT + 50) {
            items.push(format!(
                "{{\"hex\":\"{:06x}\",\"lat\":-24.0,\"lon\":-46.7}}",
                i + 1
            ));
        }
        let body = format!("{{\"ac\":[{}],\"now\":{local_now}}}", items.join(","));
        let parsed = Response::parse(&body).unwrap();
        assert_eq!(parsed.ac.len(), MAX_AIRCRAFT);

        let world = World::new(4096);
        let mut tr = Tracker::default();
        let t0 = Instant::now();
        let mut many = Vec::with_capacity(MAX_AIRCRAFT + 10);
        for i in 0..(MAX_AIRCRAFT + 10) {
            many.push(obs(&format!("{:06x}", i + 1), local_now, 0));
        }
        assert_eq!(tr.apply(&world, many, t0), MAX_AIRCRAFT);
        assert_eq!(tr.len(), MAX_AIRCRAFT);
    }

    /// The loop over a fake fetcher, in paused tokio time.
    #[tokio::test(start_paused = true)]
    async fn polls_only_while_someone_watches() {
        let world = Arc::new(World::new(1024));
        let state = Arc::new(FeedState::default());
        let viewers = Arc::new(AtomicUsize::new(0));
        let calls = Arc::new(AtomicUsize::new(0));
        let (stop, stop_rx) = watch::channel(false);
        let body = SAMPLE.lines().next().unwrap().to_owned();
        let task = tokio::spawn({
            let (world, state, viewers, calls) =
                (world.clone(), state.clone(), viewers.clone(), calls.clone());
            async move {
                run_with(
                    world,
                    state,
                    Arc::new(Feed::new(FEED_NAME)),
                    move || viewers.load(Relaxed),
                    stop_rx,
                    move |_| {
                        calls.fetch_add(1, Relaxed);
                        let body = body.clone();
                        async move { Ok(body) }
                    },
                )
                .await;
            }
        });
        let step = |s| tokio::time::sleep(Duration::from_secs(s));

        // Half-second offsets keep the test off the loop's 1 s wake-ups.
        tokio::time::sleep(Duration::from_millis(600_500)).await;
        assert_eq!(calls.load(Relaxed), 0, "no viewer, no request");
        assert!(!state.polling.load(Relaxed));

        viewers.store(1, Relaxed);
        step(1).await;
        assert_eq!(
            calls.load(Relaxed),
            1,
            "first request within a second of a viewer"
        );
        assert!(state.polling.load(Relaxed));
        assert!(state.aircraft.load(Relaxed) > 0);
        step(3599).await;
        // 1 h with a viewer: one request every 12 s.
        let n = calls.load(Relaxed);
        assert!((299..=301).contains(&n), "{n}");
        assert_eq!(state.requests_total(Source::AdsbFi), n as u64);

        viewers.store(0, Relaxed);
        step(2).await;
        let n = calls.load(Relaxed);
        step(3600).await;
        assert_eq!(calls.load(Relaxed), n, "viewer gone, requests stop");
        // The canned answer is old news by now: everything expired from the world.
        assert_eq!(state.aircraft.load(Relaxed), 0);
        assert!(world_ids(&world).is_empty());

        // A quick reconnect does not beat the interval.
        viewers.store(1, Relaxed);
        step(1).await;
        viewers.store(0, Relaxed);
        step(2).await;
        viewers.store(1, Relaxed);
        step(5).await;
        assert_eq!(calls.load(Relaxed), n + 1);

        stop.send_replace(true);
        task.await.unwrap();
        let mut text = String::new();
        state.render(&mut text);
        assert!(text.contains("itaverso_adsb_requests_total{source=\"adsb.fi\",outcome=\"ok\"}"));
    }

    #[tokio::test(start_paused = true)]
    async fn rate_limits_back_off_and_switch_to_the_fallback() {
        let world = Arc::new(World::new(1024));
        let state = Arc::new(FeedState::default());
        let (stop, stop_rx) = watch::channel(false);
        let log = Arc::new(std::sync::Mutex::new(Vec::new()));
        let body = SAMPLE.lines().next().unwrap().to_owned();
        let start = Instant::now();
        let feed = Arc::new(Feed::new(FEED_NAME));
        let task = tokio::spawn({
            let (world, state, log, feed) =
                (world.clone(), state.clone(), log.clone(), feed.clone());
            async move {
                run_with(
                    world,
                    state,
                    feed,
                    || 1,
                    stop_rx,
                    move |src| {
                        log.lock().unwrap().push((src, start.elapsed().as_secs()));
                        let body = body.clone();
                        async move {
                            match src {
                                Source::AdsbFi => Err(FetchError::RateLimited),
                                Source::AdsbLol => Ok(body),
                            }
                        }
                    },
                )
                .await;
            }
        });
        tokio::time::sleep(Duration::from_secs(700)).await;
        stop.send_replace(true);
        task.await.unwrap();
        let log = log.lock().unwrap();
        let fi: Vec<_> = log
            .iter()
            .filter(|(s, _)| *s == Source::AdsbFi)
            .map(|x| x.1)
            .collect();
        assert_eq!(fi, [0, 60, 180, 420]);
        let first_lol = log.iter().find(|(s, _)| *s == Source::AdsbLol).unwrap().1;
        assert_eq!(first_lol, 600);
        assert_eq!(state.source.load(Relaxed), Source::AdsbLol as u8);
        assert_eq!(state.backoff_s.load(Relaxed), 480);
        assert!(state.requests[0][Outcome::RateLimited as usize].load(Relaxed) == 4);
        assert_eq!(feed.status().requests_total, log.len() as u64);
        assert_eq!(feed.status().errors_total, 4);
    }

    /// #55: once the network goes away, the feed reports down at the next poll (12 s), and its
    /// aircraft leave the world 60 s after their last fresh position.
    #[tokio::test(start_paused = true)]
    async fn network_loss_flips_the_feed_down_within_one_interval() {
        let world = Arc::new(World::new(1024));
        let state = Arc::new(FeedState::default());
        let feed = Arc::new(Feed::new(FEED_NAME));
        let online = Arc::new(AtomicBool::new(true));
        let (stop, stop_rx) = watch::channel(false);
        let body = SAMPLE.lines().next().unwrap().to_owned();
        let task = tokio::spawn({
            let (world, state, feed, online) =
                (world.clone(), state.clone(), feed.clone(), online.clone());
            async move {
                run_with(
                    world,
                    state,
                    feed,
                    || 1,
                    stop_rx,
                    move |_| {
                        // Fresh positions: rewrite the sample's `now` to the wall clock.
                        let mut v: serde_json::Value = serde_json::from_str(&body).unwrap();
                        v["now"] = serde_json::json!(unix_ms() as f64);
                        let ok = online.load(Relaxed);
                        async move {
                            if ok {
                                Ok(v.to_string())
                            } else {
                                Err(FetchError::Network("connection refused".into()))
                            }
                        }
                    },
                )
                .await;
            }
        });
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert_eq!(feed.health(), crate::feed::Health::Up);
        assert!(!world_ids(&world).is_empty());

        online.store(false, Relaxed);
        tokio::time::sleep(INTERVAL).await;
        assert_eq!(feed.health(), crate::feed::Health::BackingOff);
        assert_eq!(feed.status().errors_total, 1);
        tokio::time::sleep(STALE + RECHECK).await;
        assert!(world_ids(&world).is_empty(), "no frozen planes");

        // Back online: up again at the next retry (the backoff has doubled by now).
        online.store(true, Relaxed);
        tokio::time::sleep(BACKOFF_CAP).await;
        assert_eq!(feed.health(), crate::feed::Health::Up);

        stop.send_replace(true);
        task.await.unwrap();
    }
}
