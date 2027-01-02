//! Health of the upstream feeds (one per upstream an ingestor calls), for `/metrics` (#55).
//!
//! Every ingestor registers its feed in [`Feeds`] and reports into it:
//! [`Feed::request`] before each upstream call (an HTTP request, a WebSocket connection),
//! then [`Feed::success`] or [`Feed::error`]. The [`Health`] follows:
//!
//! ```text
//! starting ──success──▶ up ──error──▶ backing_off ──success──▶ up
//!     └─────error──────────────────────▲
//! any ──disable──▶ disabled  (the ingestor gave up; only a restart brings it back)
//! ```
//!
//! `itaverso_feed_up{feed}` is 1 only while the health is `up`, so the first failed call after the
//! network goes away flips it to 0.

use std::{
    fmt::Write as _,
    sync::{Arc, Mutex},
};

use tracing::{info, warn};

/// Maximum UTF-8 byte length retained for upstream error messages stored in memory.
pub const MAX_ERROR_BYTES: usize = 256;

/// Truncates `s` to at most [`MAX_ERROR_BYTES`] UTF-8 bytes without splitting a char boundary.
pub(crate) fn truncate_error(s: &str) -> String {
    if s.len() <= MAX_ERROR_BYTES {
        return s.to_owned();
    }
    let mut end = MAX_ERROR_BYTES.saturating_sub(3);
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    let mut out = String::with_capacity(end + 3);
    out.push_str(&s[..end]);
    out.push_str("...");
    out
}

/// Reads an HTTP response body up to `max_bytes`, rejecting oversized payloads before buffering
/// the full stream (checks `Content-Length` up front, then reads chunks).
pub(crate) async fn read_body_capped(
    mut resp: reqwest::Response,
    max_bytes: usize,
) -> Result<Vec<u8>, String> {
    if let Some(len) = resp.content_length()
        && len > max_bytes as u64
    {
        return Err(format!("response too large ({len} bytes > {max_bytes})"));
    }
    let initial_cap = resp
        .content_length()
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(0)
        .min(max_bytes)
        .min(64 * 1024);
    let mut buf = Vec::with_capacity(initial_cap);
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| truncate_error(&e.without_url().to_string()))?
    {
        if buf.len().saturating_add(chunk.len()) > max_bytes {
            return Err(format!("response exceeded {max_bytes} bytes"));
        }
        buf.extend_from_slice(&chunk);
    }
    Ok(buf)
}

/// Reads an HTTP response body as UTF-8 text up to `max_bytes`.
pub(crate) async fn read_text_capped(
    resp: reqwest::Response,
    max_bytes: usize,
) -> Result<String, String> {
    let bytes = read_body_capped(resp, max_bytes).await?;
    String::from_utf8(bytes).map_err(|e| truncate_error(&format!("non-UTF-8 body: {e}")))
}

/// Where a feed stands. Only [`Health::Up`] counts as up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Health {
    /// Registered, no call has finished yet.
    #[default]
    Starting,
    /// The last call succeeded.
    Up,
    /// The last call failed, or the connection ended; the ingestor waits before the next one.
    BackingOff,
    /// The ingestor stopped for good (it cannot run in this process).
    Disabled,
}

impl Health {
    pub const ALL: [Self; 4] = [Self::Starting, Self::Up, Self::BackingOff, Self::Disabled];

    pub fn label(self) -> &'static str {
        match self {
            Self::Starting => "starting",
            Self::Up => "up",
            Self::BackingOff => "backing_off",
            Self::Disabled => "disabled",
        }
    }
}

/// What one feed last did. Times are Unix ms, 0 = never.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FeedStatus {
    pub health: Health,
    pub last_attempt_ms: u64,
    pub last_success_ms: u64,
    /// Upstream calls started (requests, connection attempts): what upstream rate limits count.
    pub requests_total: u64,
    pub successes_total: u64,
    pub errors_total: u64,
    /// Errors since the last success.
    pub consecutive_errors: u64,
    /// The most recent error message, cleared on success. Callers redact keys before reporting.
    pub last_error: Option<String>,
}

/// One feed's live state, shared between its ingestor and `/metrics`.
#[derive(Debug)]
pub struct Feed {
    pub name: &'static str,
    status: Mutex<FeedStatus>,
}

impl Feed {
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            status: Mutex::default(),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, FeedStatus> {
        self.status.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn status(&self) -> FeedStatus {
        self.lock().clone()
    }

    pub fn health(&self) -> Health {
        self.lock().health
    }

    /// One upstream call starts.
    pub fn request(&self) {
        self.lock().requests_total += 1;
    }

    pub fn success(&self, now_ms: u64) {
        let mut s = self.lock();
        let was = s.health;
        s.last_attempt_ms = now_ms;
        s.last_success_ms = now_ms;
        s.successes_total += 1;
        s.consecutive_errors = 0;
        s.last_error = None;
        if was != Health::Disabled {
            s.health = Health::Up;
        }
        drop(s);
        if was != Health::Up && was != Health::Disabled {
            info!(feed = self.name, from = was.label(), "feed up");
        }
    }

    /// A call failed. `message` must not hold keys or URLs with keys.
    pub fn error(&self, now_ms: u64, message: String) {
        let message = truncate_error(&message);
        let mut s = self.lock();
        let was = s.health;
        s.last_attempt_ms = now_ms;
        s.errors_total += 1;
        s.consecutive_errors += 1;
        if was != Health::Disabled {
            s.health = Health::BackingOff;
        }
        s.last_error = Some(message.clone());
        drop(s);
        // down from up, and a feed that never came up at all, are both logged once
        if was == Health::Up || was == Health::Starting {
            warn!(feed = self.name, error = %message, "feed down");
        }
    }

    /// A long-lived connection ended without counting as an error; the feed is not up until the
    /// next success.
    pub fn backing_off(&self) {
        let mut s = self.lock();
        if s.health == Health::Up {
            s.health = Health::BackingOff;
            drop(s);
            warn!(feed = self.name, "feed down (connection ended)");
        }
    }

    /// The ingestor gives up for good (for example, its HTTP client cannot be built).
    pub fn disable(&self, reason: String) {
        let reason = truncate_error(&reason);
        let mut s = self.lock();
        s.health = Health::Disabled;
        s.last_error = Some(reason.clone());
        drop(s);
        warn!(feed = self.name, reason = %reason, "feed disabled");
    }
}

/// Every feed the server runs, in registration order.
#[derive(Debug, Default)]
pub struct Feeds {
    feeds: Mutex<Vec<Arc<Feed>>>,
}

/// Unix ms as Prometheus seconds (`1764417600.123`).
fn seconds(ms: u64) -> String {
    format!("{}.{:03}", ms / 1000, ms % 1000)
}

impl Feeds {
    /// Adds a feed and returns its handle (registering a name twice gives the same feed).
    pub fn register(&self, name: &'static str) -> Arc<Feed> {
        let mut feeds = self.feeds.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(f) = feeds.iter().find(|f| f.name == name) {
            return f.clone();
        }
        let f = Arc::new(Feed::new(name));
        feeds.push(f.clone());
        f
    }

    pub fn all(&self) -> Vec<Arc<Feed>> {
        self.feeds.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Appends the `itaverso_feed_*` metrics (Prometheus text format) to `out`.
    pub fn render(&self, out: &mut String) {
        let feeds = self.all();
        if feeds.is_empty() {
            return;
        }
        let rows: Vec<_> = feeds.iter().map(|f| (f.name, f.status())).collect();
        let metric =
            |out: &mut String, name: &str, kind: &str, help: &str, v: fn(&FeedStatus) -> String| {
                let _ = writeln!(out, "# HELP {name} {help}\n# TYPE {name} {kind}");
                for (feed, s) in &rows {
                    let _ = writeln!(out, "{name}{{feed=\"{feed}\"}} {}", v(s));
                }
            };
        metric(
            out,
            "itaverso_feed_up",
            "gauge",
            "1 if the feed's last upstream call succeeded (health up), else 0.",
            |s| u8::from(s.health == Health::Up).to_string(),
        );
        let _ = writeln!(
            out,
            "# HELP itaverso_feed_state Feed health, one series per state (1 = current).\n\
             # TYPE itaverso_feed_state gauge"
        );
        for (feed, s) in &rows {
            for h in Health::ALL {
                let _ = writeln!(
                    out,
                    "itaverso_feed_state{{feed=\"{feed}\",state=\"{}\"}} {}",
                    h.label(),
                    u8::from(s.health == h)
                );
            }
        }
        metric(
            out,
            "itaverso_feed_last_success_seconds",
            "gauge",
            "Unix time of the feed's last successful call (0 = never).",
            |s| seconds(s.last_success_ms),
        );
        metric(
            out,
            "itaverso_feed_last_attempt_seconds",
            "gauge",
            "Unix time of the feed's last finished call (0 = never).",
            |s| seconds(s.last_attempt_ms),
        );
        metric(
            out,
            "itaverso_feed_requests_total",
            "counter",
            "Upstream calls started (HTTP requests or WebSocket connections), for rate caps.",
            |s| s.requests_total.to_string(),
        );
        metric(
            out,
            "itaverso_feed_successes_total",
            "counter",
            "Successful upstream calls (for a stream: messages received).",
            |s| s.successes_total.to_string(),
        );
        metric(
            out,
            "itaverso_feed_errors_total",
            "counter",
            "Failed upstream calls (network, HTTP status, unparsable body, failed connection).",
            |s| s.errors_total.to_string(),
        );
        metric(
            out,
            "itaverso_feed_consecutive_errors",
            "gauge",
            "Failed calls since the last success.",
            |s| s.consecutive_errors.to_string(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line<'a>(text: &'a str, series: &str) -> Option<&'a str> {
        text.lines()
            .find_map(|l| l.strip_prefix(series)?.strip_prefix(' '))
    }

    #[test]
    fn status_transitions() {
        let f = Feed::new("t");
        assert_eq!(f.health(), Health::Starting);
        // starting → backing_off on a first failure
        f.request();
        f.error(10, "timeout".into());
        assert_eq!(f.health(), Health::BackingOff);
        f.request();
        f.error(20, "HTTP 502".into());
        let st = f.status();
        assert_eq!(st.health, Health::BackingOff);
        assert_eq!(st.consecutive_errors, 2);
        assert_eq!(st.last_error.as_deref(), Some("HTTP 502"));
        // backing_off → up
        f.request();
        f.success(30);
        assert_eq!(
            f.status(),
            FeedStatus {
                health: Health::Up,
                last_attempt_ms: 30,
                last_success_ms: 30,
                requests_total: 3,
                successes_total: 1,
                errors_total: 2,
                consecutive_errors: 0,
                last_error: None,
            }
        );
        // up → backing_off on a connection that ended without an error, and back
        f.backing_off();
        assert_eq!(f.health(), Health::BackingOff);
        assert_eq!(f.status().errors_total, 2);
        f.success(40);
        // up → backing_off on an error
        f.error(50, "network".into());
        assert_eq!(f.health(), Health::BackingOff);
        assert_eq!(f.status().last_success_ms, 40);
        // starting → up
        let g = Feed::new("g");
        g.success(1);
        assert_eq!(g.health(), Health::Up);
        // disabled is final
        g.disable("no HTTP client".into());
        g.success(2);
        g.error(3, "x".into());
        g.backing_off();
        assert_eq!(g.health(), Health::Disabled);
    }

    #[test]
    fn metrics() {
        let feeds = Feeds::default();
        let mut s = String::new();
        feeds.render(&mut s);
        assert!(s.is_empty());

        let f = feeds.register("open_meteo_forecast");
        assert!(Arc::ptr_eq(&f, &feeds.register("open_meteo_forecast")));
        let g = feeds.register("adsb");
        f.request();
        f.success(1_764_417_600_123);
        g.request();
        g.request();
        g.error(5, "network".into());
        feeds.render(&mut s);
        for (series, v) in [
            ("itaverso_feed_up{feed=\"open_meteo_forecast\"}", "1"),
            ("itaverso_feed_up{feed=\"adsb\"}", "0"),
            (
                "itaverso_feed_state{feed=\"adsb\",state=\"backing_off\"}",
                "1",
            ),
            ("itaverso_feed_state{feed=\"adsb\",state=\"up\"}", "0"),
            (
                "itaverso_feed_last_success_seconds{feed=\"open_meteo_forecast\"}",
                "1764417600.123",
            ),
            ("itaverso_feed_last_success_seconds{feed=\"adsb\"}", "0.000"),
            ("itaverso_feed_requests_total{feed=\"adsb\"}", "2"),
            ("itaverso_feed_errors_total{feed=\"adsb\"}", "1"),
        ] {
            assert_eq!(line(&s, series), Some(v), "{series}");
        }
        assert_eq!(s.matches("\nitaverso_feed_up{").count(), 2);
        assert_eq!(s.matches("# TYPE itaverso_feed_up gauge").count(), 1);
    }

    #[test]
    fn error_messages_are_truncated_to_max_bytes_on_utf8_boundaries() {
        let f = Feed::new("t");
        let long = "é".repeat(300); // 600 bytes, 2 bytes per char
        f.error(1, long);
        let stored = f.status().last_error.unwrap();
        assert!(stored.len() <= MAX_ERROR_BYTES, "len={}", stored.len());
        assert!(stored.ends_with("..."));
    }
}
