//! Weather, sea state and tide ingestor (#53): keeps the one global `Weather` entity up to date
//! from Open-Meteo (survey #22, `docs/research/weather-marine-tides.md`).
//!
//! Every [`INTERVAL`] it makes one Forecast call for the town and one Marine call for the sea
//! cell just offshore (about 200 calls a day of the free tier's 10,000). A failed call is retried
//! once after [`RETRY_AFTER`]; if that fails too, the previous values are kept until the next
//! cycle, and dropped (sent as null) once they are older than [`KEEP_FOR`]. `is_day` comes from the
//! local NOAA formula ([`itaverso_shared::sun`]), not from the API.
//!
//! The entity also carries the satellite cloud mask of [`crate::clouds`] (#54): both feeds write
//! into one [`Sky`], which builds and publishes the entity.
//!
//! Data: Open-Meteo.com, CC BY 4.0; waves and sea level from the E.U. Copernicus Marine Service.
//! The sea level is a model (tide + surge), not for navigation.

use std::{
    future::Future,
    sync::{Arc, Mutex},
    time::Duration,
};

use itaverso_proto::{
    Kind, entity_id,
    live::{Entity, Payload, Weather},
    pos_from_lonlat,
};
use itaverso_shared::sun;
use serde_json::Value;
use tokio::sync::watch;
use tracing::{debug, warn};

use crate::{
    clouds,
    feed::{Feed, Feeds, read_text_capped, truncate_error},
    world::World,
};

/// The forecast point: Itanhaém centre (lon, lat).
/// The town point (lon, lat), shared with the viewer's sun grade so `is_day` and the lighting agree.
pub const TOWN: (f64, f64) = itaverso_shared::daylight::TOWN;

pub const FORECAST_URL: &str = "https://api.open-meteo.com/v1/forecast?latitude=-24.183&longitude=-46.789&current=temperature_2m,wind_speed_10m,wind_direction_10m,cloud_cover,precipitation,is_day,visibility";
/// Offshore of Praia dos Sonhos; `cell_selection=sea` keeps Open-Meteo from picking a land cell.
pub const MARINE_URL: &str = "https://marine-api.open-meteo.com/v1/marine?latitude=-24.22&longitude=-46.78&cell_selection=sea&current=wave_height,sea_level_height_msl";

/// Open-Meteo's "current" values move in 15-min steps.
pub const INTERVAL: Duration = Duration::from_secs(15 * 60);
/// A failed call is tried once more after this.
pub const RETRY_AFTER: Duration = Duration::from_secs(60);
/// Per-request timeout.
pub const TIMEOUT: Duration = Duration::from_secs(20);
/// Maximum HTTP response body size accepted from Open-Meteo (256 KiB).
pub const MAX_BODY_BYTES: usize = 256 * 1024;
/// Values older than this are sent as null (the viewer drops a weather entity after 3 h too).
pub const KEEP_FOR: Duration = Duration::from_secs(3 * 3600);

/// The id of the global weather entity.
pub const WEATHER_ID: u64 = entity_id(Kind::Weather, 1);

pub const FORECAST_FEED: &str = "open_meteo_forecast";
pub const MARINE_FEED: &str = "open_meteo_marine";

pub(crate) const USER_AGENT: &str = concat!(
    "itaverso-server/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/jonathanperis/itaverso)"
);

/// The Forecast API's current values, in protocol units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Forecast {
    pub temperature_c: Option<f32>,
    pub wind_speed_ms: Option<f32>,
    pub wind_from_deg: Option<f32>,
    pub cloud_cover_pct: Option<f32>,
    pub precipitation_mm_h: Option<f32>,
    /// Open-Meteo's own day flag; only a cross-check, the entity uses the local formula.
    pub is_day: Option<bool>,
    /// Horizontal visibility, m: the fog hint blended into the cloud mask (#54).
    pub visibility_m: Option<f32>,
}

/// The Marine API's current values.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Marine {
    pub wave_height_m: Option<f32>,
    pub sea_level_m: Option<f32>,
}

/// The `current` object of a response and its units.
struct Current<'a> {
    values: &'a serde_json::Map<String, Value>,
    units: Option<&'a serde_json::Map<String, Value>>,
}

/// Parses a body and applies the checks every Open-Meteo response shares.
fn checked(body: &str) -> Result<Value, String> {
    let v: Value = serde_json::from_str(body).map_err(|e| format!("bad JSON: {e}"))?;
    if v.get("error").and_then(Value::as_bool) == Some(true) {
        let reason = v
            .get("reason")
            .and_then(Value::as_str)
            .unwrap_or("no reason");
        return Err(format!("Open-Meteo error: {reason}"));
    }
    if !v.get("current").is_some_and(Value::is_object) {
        return Err("response has no \"current\" object".into());
    }
    Ok(v)
}

impl Current<'_> {
    fn of(v: &Value) -> Current<'_> {
        Current {
            values: v["current"].as_object().expect("checked() requires it"),
            units: v.get("current_units").and_then(Value::as_object),
        }
    }

    /// A finite number, or `None` when the field is missing, null or not a number.
    fn num(&self, key: &str) -> Option<f64> {
        self.values
            .get(key)
            .and_then(Value::as_f64)
            .filter(|x| x.is_finite())
    }

    /// The field's unit string, when the response gives one.
    fn unit(&self, key: &str) -> Option<&str> {
        self.units?.get(key)?.as_str()
    }

    /// The field, if its unit is `want` (or the response states no unit).
    fn in_unit(&self, key: &str, want: &str) -> Option<f32> {
        match self.unit(key) {
            None => self.num(key),
            Some(u) if u == want => self.num(key),
            Some(_) => None,
        }
        .map(|x| x as f32)
    }
}

/// m/s per one of Open-Meteo's wind speed units.
fn ms_per(unit: &str) -> Option<f64> {
    match unit {
        "km/h" => Some(1.0 / 3.6),
        "m/s" => Some(1.0),
        "kn" => Some(1_852.0 / 3_600.0),
        "mp/h" => Some(0.447_04),
        _ => None,
    }
}

/// Parses a Forecast API response (the [`FORECAST_URL`] fields).
pub fn parse_forecast(body: &str) -> Result<Forecast, String> {
    let v = checked(body)?;
    let c = Current::of(&v);
    // Default units are km/h for wind; anything else Open-Meteo can send is converted too.
    let wind_speed_ms = c
        .num("wind_speed_10m")
        .zip(ms_per(c.unit("wind_speed_10m").unwrap_or("km/h")))
        .map(|(x, k)| (x * k) as f32);
    // `precipitation` is the sum over the preceding `interval` seconds (900 = 15 min).
    let precipitation_mm_h = c
        .in_unit("precipitation", "mm")
        .zip(c.num("interval").filter(|&s| s > 0.0))
        .map(|(mm, s)| (f64::from(mm) * 3_600.0 / s) as f32);
    Ok(Forecast {
        temperature_c: c.in_unit("temperature_2m", "°C"),
        wind_speed_ms,
        wind_from_deg: c.in_unit("wind_direction_10m", "°"),
        cloud_cover_pct: c.in_unit("cloud_cover", "%"),
        precipitation_mm_h,
        is_day: c.num("is_day").map(|x| x != 0.0),
        visibility_m: c.in_unit("visibility", "m"),
    })
}

/// Parses a Marine API response (the [`MARINE_URL`] fields).
pub fn parse_marine(body: &str) -> Result<Marine, String> {
    let v = checked(body)?;
    let c = Current::of(&v);
    Ok(Marine {
        wave_height_m: c.in_unit("wave_height", "m"),
        sea_level_m: c.in_unit("sea_level_height_msl", "m"),
    })
}

/// The latest good value of each source and when it was fetched (Unix ms).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub forecast: Option<(Forecast, u64)>,
    pub marine: Option<(Marine, u64)>,
    /// The satellite images of #54; dropped once the Band 13 image is older than
    /// [`clouds::KEEP_FOR`].
    pub clouds: Option<clouds::Observation>,
}

impl State {
    /// The entity for `now_ms`: each source's last values unless older than [`KEEP_FOR`],
    /// `is_day` from the sun. `None` until a source has answered once.
    pub fn entity(&self, now_ms: u64) -> Option<Entity> {
        let fresh = |at: u64| now_ms.saturating_sub(at) <= KEEP_FOR.as_millis() as u64;
        let f = self.forecast.filter(|(_, at)| fresh(*at));
        let m = self.marine.filter(|(_, at)| fresh(*at));
        let c = self
            .clouds
            .as_ref()
            .filter(|o| now_ms.saturating_sub(o.image_ms) <= clouds::KEEP_FOR.as_millis() as u64);
        let updated_ms = f
            .map(|x| x.1)
            .max(m.map(|x| x.1))
            .max(c.map(|o| o.fetched_ms))?;
        let (f, m) = (f.unwrap_or_default().0, m.unwrap_or_default().0);
        let ground = clouds::Ground {
            temperature_c: f.temperature_c,
            visibility_m: f.visibility_m,
        };
        let (lon, lat) = TOWN;
        Some(Entity {
            id: WEATHER_ID,
            pos: Some(pos_from_lonlat(lon, lat)),
            heading_deg: None,
            speed_ms: None,
            altitude_m: None,
            updated_ms,
            payload: Some(Payload::Weather(Box::new(Weather {
                temperature_c: f.temperature_c,
                wind_speed_ms: f.wind_speed_ms,
                wind_from_deg: f.wind_from_deg,
                cloud_cover_pct: f.cloud_cover_pct,
                precipitation_mm_h: f.precipitation_mm_h,
                wave_height_m: m.wave_height_m,
                sea_level_m: m.sea_level_m,
                is_day: Some(sun::is_day(now_ms as f64 / 1000.0, lon, lat)),
                clouds: c.map(|o| Box::new(o.mask(ground))),
            }))),
        })
    }
}

/// The one `Weather` entity, shared by the weather feed and the clouds feed (#54).
pub struct Sky {
    world: Arc<World>,
    /// The sources' values, and whether the world holds the entity (so it is removed once, when
    /// it goes stale).
    inner: Mutex<(State, bool, bool)>,
}

impl Sky {
    pub fn new(world: Arc<World>) -> Self {
        Self {
            world,
            inner: Mutex::default(),
        }
    }

    pub fn state(&self) -> State {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .0
            .clone()
    }

    /// Applies `change`, then publishes. `fresh` = a source brought new values: only then is
    /// the entity upserted, so `updated_ms` keeps the age of the data (also when the cloud mask
    /// appears or ages out, so a stale mask never stays published). When no source has
    /// values younger than its keep time any more, the entity is removed, so viewers do not keep
    /// it.
    pub fn update(&self, now_ms: u64, fresh: bool, change: impl FnOnce(&mut State)) {
        // Keep `self.inner` held across `self.world.upsert`/`remove` so concurrent weather and
        // clouds tasks cannot publish to `World` out of order (`World` never acquires `Sky`).
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let (state, published, published_mask) = &mut *inner;
        change(state);
        let entity = state.entity(now_ms);
        // a mask that just aged past clouds::KEEP_FOR (or a first mask) changes what viewers
        // must see even when no source brought new values: republish then too
        let has_mask =
            |e: &Entity| matches!(&e.payload, Some(Payload::Weather(w)) if w.clouds.is_some());
        let mask_changed = entity
            .as_ref()
            .is_some_and(|e| *published && has_mask(e) != *published_mask);
        match entity {
            Some(e) if fresh || mask_changed => {
                *published_mask = has_mask(&e);
                *published = true;
                if let Some(Payload::Weather(w)) = &e.payload {
                    let mean = |v: &Option<Vec<u8>>| {
                        v.as_ref().filter(|v| !v.is_empty()).map(|v| {
                            v.iter().map(|&x| u32::from(x)).sum::<u32>() * 100
                                / (255 * v.len() as u32)
                        })
                    };
                    let c = w.clouds.as_deref();
                    debug!(
                        temperature_c = ?w.temperature_c,
                        clouds_image = ?c.map(|c| clouds::iso(c.image_ms)),
                        cloud_cover_pct = ?c.and_then(|c| mean(&c.cover)),
                        low_cloud_pct = ?c.and_then(|c| mean(&c.low)),
                        "weather updated"
                    );
                }
                self.world.upsert(e);
            }
            None if *published => {
                *published = false;
                *published_mask = false;
                debug!("weather stale on every source; removed");
                self.world.remove(WEATHER_ID);
            }
            _ => {}
        }
    }
}

/// An HTTP GET returning the body, or an error message.
pub trait Fetch: Send + Sync {
    fn get(&self, url: &'static str) -> impl Future<Output = Result<String, String>> + Send;
}

impl<T: Fetch> Fetch for Arc<T> {
    fn get(&self, url: &'static str) -> impl Future<Output = Result<String, String>> + Send {
        (**self).get(url)
    }
}

/// The real client.
pub struct Http(reqwest::Client);

impl Http {
    pub fn new() -> Result<Self, String> {
        reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(TIMEOUT)
            .build()
            .map(Self)
            .map_err(|e| format!("HTTP client: {e}"))
    }
}

impl Fetch for Http {
    async fn get(&self, url: &'static str) -> Result<String, String> {
        let resp = self
            .0
            .get(url)
            .send()
            .await
            .map_err(|e| truncate_error(&e.without_url().to_string()))?;
        let status = resp.status();
        let body = read_text_capped(resp, MAX_BODY_BYTES).await?;
        if status.is_success() {
            return Ok(body);
        }
        // Open-Meteo explains a 4xx in a JSON `reason`.
        let reason = serde_json::from_str::<Value>(&body)
            .ok()
            .and_then(|v| v.get("reason")?.as_str().map(str::to_owned))
            .unwrap_or_default();
        Err(truncate_error(format!("HTTP {status} {reason}").trim_end()))
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// One call with one retry. `None` when both failed (or shutdown came first).
async fn poll<T>(
    fetch: &impl Fetch,
    url: &'static str,
    parse: fn(&str) -> Result<T, String>,
    feed: &Feed,
    clock: &impl Fn() -> u64,
    shutdown: &mut watch::Receiver<bool>,
) -> Option<T> {
    for attempt in 0..2 {
        if attempt > 0 && !sleep_or_shutdown(RETRY_AFTER, shutdown).await {
            return None;
        }
        if *shutdown.borrow() {
            return None;
        }
        feed.request();
        let fetched = tokio::select! {
            r = fetch.get(url) => r,
            _ = shutdown.changed() => return None,
        };
        match fetched.and_then(|b| parse(&b)) {
            Ok(v) => {
                feed.success(clock());
                return Some(v);
            }
            Err(e) => {
                warn!(feed = feed.name, attempt, "Open-Meteo call failed: {e}");
                feed.error(clock(), e);
            }
        }
    }
    None
}

/// Sleeps; `false` if shutdown was requested meanwhile.
async fn sleep_or_shutdown(d: Duration, shutdown: &mut watch::Receiver<bool>) -> bool {
    if *shutdown.borrow() {
        return false;
    }
    tokio::select! {
        () = tokio::time::sleep(d) => true,
        r = shutdown.changed() => r.is_ok() && !*shutdown.borrow(),
    }
}

/// Runs the feed with the real HTTP client and wall clock until `shutdown` flips.
pub async fn run(sky: Arc<Sky>, feeds: &Feeds, shutdown: watch::Receiver<bool>) {
    match Http::new() {
        Ok(http) => run_with(sky, feeds, http, now_ms, shutdown).await,
        Err(e) => {
            for name in [FORECAST_FEED, MARINE_FEED] {
                feeds.register(name).disable(e.clone());
            }
        }
    }
}

/// The feed loop, with the fetcher and the clock (Unix ms) injected for tests.
pub async fn run_with(
    sky: Arc<Sky>,
    feeds: &Feeds,
    fetch: impl Fetch,
    clock: impl Fn() -> u64 + Sync,
    mut shutdown: watch::Receiver<bool>,
) {
    let forecast_feed = feeds.register(FORECAST_FEED);
    let marine_feed = feeds.register(MARINE_FEED);
    let mut every = tokio::time::interval(INTERVAL);
    every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = every.tick() => {}
            r = shutdown.changed() => if r.is_err() || *shutdown.borrow() { return },
        }
        let mut sd2 = shutdown.clone();
        let (f, m) = tokio::join!(
            poll(
                &fetch,
                FORECAST_URL,
                parse_forecast,
                &forecast_feed,
                &clock,
                &mut shutdown
            ),
            poll(
                &fetch,
                MARINE_URL,
                parse_marine,
                &marine_feed,
                &clock,
                &mut sd2
            ),
        );
        if *shutdown.borrow() {
            return;
        }
        let now = clock();
        sky.update(now, f.is_some() || m.is_some(), |state| {
            if let Some(f) = f {
                state.forecast = Some((f, now));
            }
            if let Some(m) = m {
                state.marine = Some((m, now));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use itaverso_shared::grid::LonLat;

    use super::*;
    use crate::viewport::Area;
    use itaverso_proto::live::Rect;

    // Responses recorded from the real API on 2026-11-29 (13:15 UTC), with the URLs above before
    // `visibility` was added to the forecast (#54).
    const FORECAST: &str = include_str!("../testdata/open-meteo/forecast.json");
    const MARINE: &str = include_str!("../testdata/open-meteo/marine.json");
    // A real 400 answer (an unknown variable).
    const ERROR: &str = include_str!("../testdata/open-meteo/error.json");
    // The recorded responses, edited: nulls and missing fields, as Open-Meteo sends for a cell
    // without data.
    /// A real answer to the current [`FORECAST_URL`] (with `visibility`), 2026-11-29 22:30 UTC.
    const FORECAST_VISIBILITY: &str =
        include_str!("../testdata/open-meteo/forecast-visibility.json");
    const FORECAST_NULLS: &str = include_str!("../testdata/open-meteo/forecast-nulls.json");
    const MARINE_NULLS: &str = include_str!("../testdata/open-meteo/marine-nulls.json");

    /// 2026-11-29 13:15 UTC (10:15 BRT), when the fixtures were recorded.
    const T0_MS: u64 = 1_795_958_100_000;

    fn weather(e: &Entity) -> &Weather {
        match e.payload.as_ref() {
            Some(Payload::Weather(w)) => w,
            other => panic!("not weather: {other:?}"),
        }
    }

    fn close(a: Option<f32>, b: f32) -> bool {
        a.is_some_and(|a| (a - b).abs() < 1e-4)
    }

    #[test]
    fn t0_is_the_fixture_time() {
        let d = sun::days_from_civil(2026, 11, 29) as u64;
        assert_eq!(T0_MS, (d * 86_400 + 13 * 3600 + 15 * 60) * 1000);
    }

    #[test]
    fn recorded_forecast() {
        let f = parse_forecast(FORECAST).unwrap();
        assert!(close(f.temperature_c, 25.4));
        // 19.2 km/h
        assert!(close(f.wind_speed_ms, 5.333_333));
        assert!(close(f.wind_from_deg, 96.0));
        assert!(close(f.cloud_cover_pct, 62.0));
        // 0.10 mm in the 15 min before 13:15 UTC
        assert!(close(f.precipitation_mm_h, 0.4));
        assert_eq!(f.is_day, Some(true));
    }

    #[test]
    fn recorded_forecast_with_visibility() {
        // Open-Meteo accepts the `visibility` parameter of FORECAST_URL and returns it in metres
        let f = parse_forecast(FORECAST_VISIBILITY).unwrap();
        assert!(close(f.visibility_m, 11_480.0));
        assert!(close(f.temperature_c, 23.5));
        assert_eq!(f.is_day, Some(false));
    }

    #[test]
    fn recorded_marine() {
        let m = parse_marine(MARINE).unwrap();
        assert!(close(m.wave_height_m, 1.72));
        assert!(close(m.sea_level_m, 0.13));
    }

    #[test]
    fn missing_and_null_fields_are_none() {
        let f = parse_forecast(FORECAST_NULLS).unwrap();
        assert_eq!(
            f,
            Forecast {
                temperature_c: Some(25.4),
                ..Forecast::default()
            }
        );
        let m = parse_marine(MARINE_NULLS).unwrap();
        assert_eq!(
            m,
            Marine {
                wave_height_m: None,
                sea_level_m: Some(0.13),
            }
        );
    }

    #[test]
    fn unexpected_units_give_none_and_other_wind_units_convert() {
        let f = parse_forecast(
            r#"{"current_units":{"temperature_2m":"°F","wind_speed_10m":"kn"},
                "current":{"interval":900,"temperature_2m":77.7,"wind_speed_10m":10}}"#,
        )
        .unwrap();
        assert_eq!(f.temperature_c, None);
        assert!(close(f.wind_speed_ms, 5.144_444));
        let f = parse_forecast(r#"{"current_units":{"wind_speed_10m":"furlong/fortnight"},"current":{"wind_speed_10m":10}}"#).unwrap();
        assert_eq!(f.wind_speed_ms, None);
        // Precipitation without the interval it is summed over cannot be a rate.
        let f = parse_forecast(r#"{"current":{"precipitation":1.0}}"#).unwrap();
        assert_eq!(f.precipitation_mm_h, None);
    }

    #[test]
    fn visibility_and_the_cloud_mask() {
        let f = parse_forecast(
            r#"{"current_units":{"temperature_2m":"°C","visibility":"m"},
                "current":{"temperature_2m":18.0,"visibility":300.0}}"#,
        )
        .unwrap();
        assert!(close(f.visibility_m, 300.0));
        let n = usize::from(clouds::COLS) * usize::from(clouds::ROWS);
        let clear_sky = clouds::Observation {
            image_ms: T0_MS - 35 * 60_000,
            fetched_ms: T0_MS,
            ir: vec![Some(18.0); n],
            geocolor: None,
        };
        let state = State {
            forecast: Some((f, T0_MS)),
            marine: None,
            clouds: Some(clear_sky),
        };
        let e = state.entity(T0_MS).unwrap();
        let m = weather(&e).clouds.as_deref().expect("mask");
        assert_eq!(m.image_ms, T0_MS - 35 * 60_000);
        let low = m.low.as_ref().unwrap();
        // clear to the satellite, foggy at the town: fog near the town only
        assert!(low.contains(&255) && low.contains(&0));
        // only the mask left: the entity stays until the image is clouds::KEEP_FOR old
        let only = State {
            clouds: state.clouds.clone(),
            ..State::default()
        };
        let keep = clouds::KEEP_FOR.as_millis() as u64;
        assert!(only.entity(T0_MS - 35 * 60_000 + keep).is_some());
        assert!(only.entity(T0_MS - 35 * 60_000 + keep + 1).is_none());
    }

    #[test]
    fn a_mask_that_ages_out_is_unpublished_without_new_data() {
        let world = Arc::new(World::new(64));
        let sky = Sky::new(world.clone());
        let n = usize::from(clouds::COLS) * usize::from(clouds::ROWS);
        let f = parse_forecast(r#"{"current":{"temperature_2m":20.0}}"#).unwrap();
        let image_ms = T0_MS;
        // the forecast came 2 h after the image, so it is still fresh when the mask ages out
        let forecast_ms = T0_MS + 2 * 3_600_000;
        sky.update(forecast_ms, true, |s| {
            s.forecast = Some((f, forecast_ms));
            s.clouds = Some(clouds::Observation {
                image_ms,
                fetched_ms: T0_MS,
                ir: vec![Some(-40.0); n],
                geocolor: None,
            });
        });
        let everywhere = Area {
            rect: Rect {
                min_x: -1e6,
                min_y: -1e6,
                max_x: 1e6,
                max_y: 1e6,
            },
        };
        let mask = || {
            world
                .snapshot(&everywhere)
                .0
                .first()
                .and_then(|e| match &e.payload {
                    Some(Payload::Weather(w)) => Some(w.clouds.is_some()),
                    _ => None,
                })
        };
        assert_eq!(mask(), Some(true));
        // no source brings anything new, the forecast is still fresh, the mask is now too old
        let later = image_ms + clouds::KEEP_FOR.as_millis() as u64 + 60_000;
        sky.update(later, false, |_| {});
        assert_eq!(
            mask(),
            Some(false),
            "the stale mask is unpublished, the weather stays"
        );
    }

    #[test]
    fn errors() {
        assert!(parse_forecast(ERROR).unwrap_err().contains("Invalid value"));
        assert!(
            parse_marine("<html>502</html>")
                .unwrap_err()
                .contains("bad JSON")
        );
        assert!(
            parse_marine(r#"{"latitude":1}"#)
                .unwrap_err()
                .contains("current")
        );
    }

    #[test]
    fn entity_from_both_sources() {
        let state = State {
            forecast: Some((parse_forecast(FORECAST).unwrap(), T0_MS)),
            marine: Some((parse_marine(MARINE).unwrap(), T0_MS - 1000)),
            clouds: None,
        };
        let e = state.entity(T0_MS + 5000).unwrap();
        assert_eq!(e.id, WEATHER_ID);
        assert_eq!(e.updated_ms, T0_MS);
        let w = weather(&e);
        assert!(close(w.temperature_c, 25.4) && close(w.sea_level_m, 0.13));
        // 10:15 BRT: day, as Open-Meteo says.
        assert_eq!(w.is_day, Some(true));
        assert_eq!(w.is_day, parse_forecast(FORECAST).unwrap().is_day);
        // The town point is near the Matriz, the canvas origin, and passes any viewport.
        let p = e.pos.unwrap();
        let (x, y) = itaverso_shared::grid::lonlat_to_px(LonLat::new(TOWN.0, TOWN.1, 0.0));
        assert!((f64::from(p.x) - x).abs() < 1.0 && (f64::from(p.y) - y).abs() < 1.0);
        let far = Area {
            rect: Rect {
                min_x: 1e6,
                min_y: 1e6,
                max_x: 1e6 + 10.0,
                max_y: 1e6 + 10.0,
            },
        };
        assert!(far.contains(&e));
    }

    #[test]
    fn stale_sources_become_null_and_night_is_night() {
        let keep = KEEP_FOR.as_millis() as u64;
        let state = State {
            forecast: Some((parse_forecast(FORECAST).unwrap(), T0_MS)),
            marine: Some((parse_marine(MARINE).unwrap(), T0_MS + keep)),
            clouds: None,
        };
        // 3 h 0 min 1 s after the forecast: its fields are gone, the marine ones stay.
        let e = state.entity(T0_MS + keep + 1).unwrap();
        let w = weather(&e);
        assert_eq!(w.temperature_c, None);
        assert!(close(w.wave_height_m, 1.72));
        assert_eq!(e.updated_ms, T0_MS + keep);
        // 01:00 BRT next day
        let night = State {
            forecast: Some((Forecast::default(), T0_MS + 15 * 3_600_000)),
            marine: None,
            clouds: None,
        };
        let e = night.entity(T0_MS + 15 * 3_600_000).unwrap();
        assert_eq!(weather(&e).is_day, Some(false));
        assert_eq!(State::default().entity(T0_MS), None);
    }

    /// Answers each URL from a script, recording the calls.
    #[derive(Default)]
    struct Fake {
        script: Mutex<Vec<(&'static str, Result<&'static str, &'static str>)>>,
        calls: Mutex<Vec<&'static str>>,
    }

    impl Fetch for Fake {
        async fn get(&self, url: &'static str) -> Result<String, String> {
            self.calls.lock().unwrap().push(url);
            let mut script = self.script.lock().unwrap();
            let i = script
                .iter()
                .position(|(u, _)| *u == url)
                .unwrap_or_else(|| panic!("unscripted call to {url}"));
            let (_, r) = script.remove(i);
            r.map(str::to_owned).map_err(str::to_owned)
        }
    }

    #[tokio::test(start_paused = true)]
    async fn loop_retries_once_and_keeps_previous_values() {
        let world = Arc::new(World::new(64));
        let feeds = Feeds::default();
        let fake = Arc::new(Fake::default());
        *fake.script.lock().unwrap() = vec![
            // cycle 1: both fine
            (FORECAST_URL, Ok(FORECAST)),
            (MARINE_URL, Ok(MARINE)),
            // cycle 2: forecast fails twice, marine fails once then answers
            (FORECAST_URL, Err("timeout")),
            (FORECAST_URL, Err("HTTP 502")),
            (MARINE_URL, Err("timeout")),
            (MARINE_URL, Ok(MARINE_NULLS)),
        ];
        let (tx, rx) = watch::channel(false);
        let start = tokio::time::Instant::now();
        let clock = move || T0_MS + start.elapsed().as_millis() as u64;
        let feeds = Arc::new(feeds);
        let task = tokio::spawn({
            let (world, feeds, fake) = (world.clone(), feeds.clone(), fake.clone());
            async move { run_with(Arc::new(Sky::new(world)), &feeds, fake, clock, rx).await }
        });

        let everywhere = Area {
            rect: Rect {
                min_x: -1e6,
                min_y: -1e6,
                max_x: 1e6,
                max_y: 1e6,
            },
        };
        let get = || world.snapshot(&everywhere).0.first().map(|e| (**e).clone());

        tokio::time::sleep(Duration::from_secs(1)).await;
        let first = get().expect("upserted after the first cycle");
        assert!(close(weather(&first).temperature_c, 25.4));
        assert_eq!(fake.calls.lock().unwrap().len(), 2);

        // Second cycle at +15 min, retry at +16 min.
        tokio::time::sleep(INTERVAL + RETRY_AFTER).await;
        let second = get().unwrap();
        let w = weather(&second);
        // Forecast values kept from cycle 1, marine replaced by the (partly null) new answer.
        assert!(close(w.temperature_c, 25.4));
        assert_eq!(w.wave_height_m, None);
        assert!(close(w.sea_level_m, 0.13));
        assert!(second.updated_ms > first.updated_ms);
        assert_eq!(fake.calls.lock().unwrap().len(), 6);

        let fs = feeds.all();
        let f = fs
            .iter()
            .find(|f| f.name == FORECAST_FEED)
            .unwrap()
            .status();
        assert_eq!(
            (f.successes_total, f.errors_total, f.consecutive_errors),
            (1, 2, 2)
        );
        assert_eq!(f.last_error.as_deref(), Some("HTTP 502"));
        let m = fs.iter().find(|f| f.name == MARINE_FEED).unwrap().status();
        assert_eq!(
            (m.successes_total, m.errors_total, m.consecutive_errors),
            (2, 1, 0)
        );

        tx.send_replace(true);
        task.await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn weather_is_removed_once_both_sources_are_stale() {
        let world = Arc::new(World::new(64));
        let fake = Arc::new(Fake::default());
        {
            let mut script = fake.script.lock().unwrap();
            script.push((FORECAST_URL, Ok(FORECAST)));
            script.push((MARINE_URL, Ok(MARINE)));
            // then every call fails, for longer than KEEP_FOR
            let cycles = (KEEP_FOR.as_secs() / INTERVAL.as_secs()) as usize + 2;
            for _ in 0..cycles {
                for url in [FORECAST_URL, FORECAST_URL, MARINE_URL, MARINE_URL] {
                    script.push((url, Err("HTTP 503")));
                }
            }
        }
        let (tx, rx) = watch::channel(false);
        let start = tokio::time::Instant::now();
        let clock = move || T0_MS + start.elapsed().as_millis() as u64;
        let feeds = Arc::new(Feeds::default());
        let task = tokio::spawn({
            let (world, feeds, fake) = (world.clone(), feeds.clone(), fake.clone());
            async move { run_with(Arc::new(Sky::new(world)), &feeds, fake, clock, rx).await }
        });
        let everywhere = Area {
            rect: Rect {
                min_x: -1e6,
                min_y: -1e6,
                max_x: 1e6,
                max_y: 1e6,
            },
        };
        let count = || world.snapshot(&everywhere).0.len();
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(count(), 1, "published after the first cycle");
        // still kept just inside KEEP_FOR
        tokio::time::sleep(KEEP_FOR - INTERVAL).await;
        assert_eq!(count(), 1, "kept while younger than KEEP_FOR");
        // gone once both sources are older than KEEP_FOR
        tokio::time::sleep(INTERVAL * 2 + RETRY_AFTER).await;
        assert_eq!(count(), 0, "removed when stale on both sources");
        tx.send_replace(true);
        task.await.unwrap();
    }

    #[test]
    fn forecast_url_uses_the_town_point() {
        let (lon, lat) = TOWN;
        assert!(FORECAST_URL.contains(&format!("latitude={lat}&longitude={lon}&")));
    }

    #[tokio::test]
    async fn weather_shutdown_cancels_hanging_fetch() {
        struct HangingFetch;
        impl Fetch for HangingFetch {
            async fn get(&self, _url: &'static str) -> Result<String, String> {
                std::future::pending().await
            }
        }
        let world = Arc::new(World::new(64));
        let feeds = Arc::new(Feeds::default());
        let (tx, rx) = watch::channel(false);
        let task = tokio::spawn({
            let feeds = feeds.clone();
            async move {
                run_with(
                    Arc::new(Sky::new(world)),
                    &feeds,
                    HangingFetch,
                    || T0_MS,
                    rx,
                )
                .await;
            }
        });
        tokio::time::sleep(Duration::from_millis(20)).await;
        tx.send_replace(true);
        tokio::time::timeout(Duration::from_secs(1), task)
            .await
            .expect("weather task must cancel hanging fetch on shutdown")
            .unwrap();
    }
}
