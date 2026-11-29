//! Health of the upstream feeds (one per external call an ingestor makes), for `/metrics` and the
//! observability work of #55.

use std::{
    fmt::Write as _,
    sync::{Arc, Mutex},
};

/// What one feed last did. Times are Unix ms, 0 = never.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FeedStatus {
    pub last_attempt_ms: u64,
    pub last_success_ms: u64,
    pub successes_total: u64,
    pub errors_total: u64,
    /// Errors since the last success.
    pub consecutive_errors: u64,
    /// The most recent error message, cleared on success.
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

    pub fn status(&self) -> FeedStatus {
        self.status
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn success(&self, now_ms: u64) {
        let mut s = self.status.lock().unwrap_or_else(|e| e.into_inner());
        s.last_attempt_ms = now_ms;
        s.last_success_ms = now_ms;
        s.successes_total += 1;
        s.consecutive_errors = 0;
        s.last_error = None;
    }

    pub fn error(&self, now_ms: u64, message: String) {
        let mut s = self.status.lock().unwrap_or_else(|e| e.into_inner());
        s.last_attempt_ms = now_ms;
        s.errors_total += 1;
        s.consecutive_errors += 1;
        s.last_error = Some(message);
    }
}

/// Every feed the server runs, in registration order.
#[derive(Debug, Default)]
pub struct Feeds {
    feeds: Mutex<Vec<Arc<Feed>>>,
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
            |out: &mut String, name: &str, kind: &str, help: &str, v: fn(&FeedStatus) -> u64| {
                let _ = writeln!(out, "# HELP {name} {help}\n# TYPE {name} {kind}");
                for (feed, s) in &rows {
                    let _ = writeln!(out, "{name}{{feed=\"{feed}\"}} {}", v(s));
                }
            };
        metric(
            out,
            "itaverso_feed_last_success_ms",
            "gauge",
            "Unix ms of the feed's last successful call (0 = never).",
            |s| s.last_success_ms,
        );
        metric(
            out,
            "itaverso_feed_last_attempt_ms",
            "gauge",
            "Unix ms of the feed's last call (0 = never).",
            |s| s.last_attempt_ms,
        );
        metric(
            out,
            "itaverso_feed_successes_total",
            "counter",
            "Successful upstream calls.",
            |s| s.successes_total,
        );
        metric(
            out,
            "itaverso_feed_errors_total",
            "counter",
            "Failed upstream calls (network, HTTP status or unparsable body).",
            |s| s.errors_total,
        );
        metric(
            out,
            "itaverso_feed_consecutive_errors",
            "gauge",
            "Failed calls since the last success.",
            |s| s.consecutive_errors,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_and_metrics() {
        let feeds = Feeds::default();
        let mut s = String::new();
        feeds.render(&mut s);
        assert!(s.is_empty());

        let f = feeds.register("open_meteo_forecast");
        assert!(Arc::ptr_eq(&f, &feeds.register("open_meteo_forecast")));
        f.error(10, "timeout".into());
        f.error(20, "HTTP 502".into());
        assert_eq!(f.status().consecutive_errors, 2);
        assert_eq!(f.status().last_error.as_deref(), Some("HTTP 502"));
        f.success(30);
        let st = f.status();
        assert_eq!(
            st,
            FeedStatus {
                last_attempt_ms: 30,
                last_success_ms: 30,
                successes_total: 1,
                errors_total: 2,
                consecutive_errors: 0,
                last_error: None,
            }
        );
        feeds.render(&mut s);
        assert!(s.contains("itaverso_feed_errors_total{feed=\"open_meteo_forecast\"} 2\n"));
        assert!(s.contains("itaverso_feed_last_success_ms{feed=\"open_meteo_forecast\"} 30\n"));
    }
}
