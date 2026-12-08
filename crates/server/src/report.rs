//! Privacy-preserving, cookieless client error & load-timing endpoint (`POST /report`, #73).
//!
//! Accepts coarse, low-cardinality telemetry from `crates/viewer` (`backend_init_failure`,
//! `wasm_panic`, `webgl_context_loss`, `tile_fetch_failure`, plus `first_tile` and
//! `viewport_complete` load timings) and exposes aggregates on `GET /metrics`.
//!
//! Strictly rejects query strings, unknown JSON fields (such as `url`, `view`, `b`), raw
//! User-Agent strings, and unbounded tag values so visitor browsing state stays private.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    sync::Mutex,
};

use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;

use crate::AppState;

/// Maximum request payload size accepted on `POST /report`.
pub const MAX_REPORT_BYTES: usize = 2048;

/// Maximum accepted load milestone duration (10 minutes).
const MAX_TIMING_MS: f64 = 600_000.0;

/// Cap on distinct `version` tag values retained in memory to bound Prometheus cardinality.
const MAX_VERSIONS: usize = 16;

const LOAD_BUCKETS_MS: [u64; 7] = [500, 1000, 2000, 5000, 10_000, 30_000, 60_000];
const LOAD_BUCKET_LABELS: [&str; 7] = ["0.5", "1", "2", "5", "10", "30", "60"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ErrorKind {
    BackendInitFailure,
    WasmPanic,
    WebglContextLoss,
    TileFetchFailure,
}

impl ErrorKind {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "backend_init_failure" => Some(Self::BackendInitFailure),
            "wasm_panic" => Some(Self::WasmPanic),
            "webgl_context_loss" => Some(Self::WebglContextLoss),
            "tile_fetch_failure" => Some(Self::TileFetchFailure),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::BackendInitFailure => "backend_init_failure",
            Self::WasmPanic => "wasm_panic",
            Self::WebglContextLoss => "webgl_context_loss",
            Self::TileFetchFailure => "tile_fetch_failure",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimingMark {
    FirstTile,
    ViewportComplete,
}

impl TimingMark {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "first_tile" => Some(Self::FirstTile),
            "viewport_complete" => Some(Self::ViewportComplete),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::FirstTile => "first_tile",
            Self::ViewportComplete => "viewport_complete",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BrowserFamily {
    Chrome,
    Edge,
    Firefox,
    Safari,
    Other,
}

impl BrowserFamily {
    fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "chrome" => Some(Self::Chrome),
            "edge" => Some(Self::Edge),
            "firefox" => Some(Self::Firefox),
            "safari" => Some(Self::Safari),
            "other" => Some(Self::Other),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Chrome => "chrome",
            Self::Edge => "edge",
            Self::Firefox => "firefox",
            Self::Safari => "safari",
            Self::Other => "other",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Backend {
    WebGpu,
    WebGl2,
    None,
    Unknown,
}

impl Backend {
    fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "webgpu" => Some(Self::WebGpu),
            "webgl2" => Some(Self::WebGl2),
            "none" => Some(Self::None),
            "unknown" => Some(Self::Unknown),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::WebGpu => "webgpu",
            Self::WebGl2 => "webgl2",
            Self::None => "none",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawReport {
    kind: String,
    browser: String,
    backend: String,
    version: String,
    #[serde(default)]
    ms: Option<f64>,
}

enum ReportPayload {
    Error {
        kind: ErrorKind,
        browser: BrowserFamily,
        backend: Backend,
        version: String,
    },
    Timing {
        mark: TimingMark,
        browser: BrowserFamily,
        backend: Backend,
        version: String,
        ms: u64,
    },
}

fn valid_version(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 24
        && s.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'+' | b'-'))
}

fn validate(raw: RawReport) -> Result<ReportPayload, &'static str> {
    let browser = BrowserFamily::parse(&raw.browser).ok_or("invalid browser")?;
    let backend = Backend::parse(&raw.backend).ok_or("invalid backend")?;
    if !valid_version(&raw.version) {
        return Err("invalid version");
    }
    if let Some(kind) = ErrorKind::parse(&raw.kind) {
        if raw.ms.is_some() {
            return Err("ms is only valid for timing reports");
        }
        return Ok(ReportPayload::Error {
            kind,
            browser,
            backend,
            version: raw.version,
        });
    }
    if let Some(mark) = TimingMark::parse(&raw.kind) {
        let Some(ms) = raw.ms else {
            return Err("missing ms for timing report");
        };
        if !ms.is_finite() || !(0.0..=MAX_TIMING_MS).contains(&ms) {
            return Err("ms out of range");
        }
        return Ok(ReportPayload::Timing {
            mark,
            browser,
            backend,
            version: raw.version,
            ms: ms.round() as u64,
        });
    }
    Err("invalid kind")
}

#[derive(Clone, Copy, Debug, Default)]
struct TimingHist {
    buckets: [u64; LOAD_BUCKETS_MS.len() + 1],
    sum_ms: u64,
    count: u64,
}

impl TimingHist {
    fn observe(&mut self, ms: u64) {
        for (i, &bound_ms) in LOAD_BUCKETS_MS.iter().enumerate() {
            if ms <= bound_ms {
                self.buckets[i] += 1;
            }
        }
        self.buckets[LOAD_BUCKETS_MS.len()] += 1;
        self.sum_ms = self.sum_ms.saturating_add(ms);
        self.count += 1;
    }
}

#[derive(Default)]
struct ReportState {
    versions: BTreeSet<String>,
    errors: BTreeMap<(ErrorKind, BrowserFamily, Backend, String), u64>,
    timings: BTreeMap<(TimingMark, BrowserFamily, Backend, String), TimingHist>,
}

impl ReportState {
    fn intern_version(&mut self, v: String) -> String {
        if self.versions.contains(&v) {
            return v;
        }
        if self.versions.len() < MAX_VERSIONS {
            self.versions.insert(v.clone());
            v
        } else {
            "other".to_owned()
        }
    }
}

/// Aggregated anonymous client reports exposed on `/metrics`.
#[derive(Default)]
pub struct ClientReports {
    state: Mutex<ReportState>,
}

impl ClientReports {
    fn record(&self, report: ReportPayload) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        match report {
            ReportPayload::Error {
                kind,
                browser,
                backend,
                version,
            } => {
                let ver = s.intern_version(version);
                *s.errors.entry((kind, browser, backend, ver)).or_insert(0) += 1;
            }
            ReportPayload::Timing {
                mark,
                browser,
                backend,
                version,
                ms,
            } => {
                let ver = s.intern_version(version);
                s.timings
                    .entry((mark, browser, backend, ver))
                    .or_default()
                    .observe(ms);
            }
        }
    }

    /// Appends `itaverso_client_*` Prometheus metrics to `out`.
    pub fn render(&self, out: &mut String) {
        let s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let _ = writeln!(
            out,
            "# HELP itaverso_client_errors_total Client errors reported by the viewer.\n\
             # TYPE itaverso_client_errors_total counter"
        );
        for ((kind, browser, backend, ver), count) in &s.errors {
            let _ = writeln!(
                out,
                "itaverso_client_errors_total{{kind=\"{}\",browser=\"{}\",backend=\"{}\",version=\"{ver}\"}} {count}",
                kind.label(),
                browser.label(),
                backend.label(),
            );
        }
        let _ = writeln!(
            out,
            "# HELP itaverso_client_load_seconds Client load milestone timing in seconds.\n\
             # TYPE itaverso_client_load_seconds histogram"
        );
        for ((mark, browser, backend, ver), hist) in &s.timings {
            let tags = format!(
                "mark=\"{}\",browser=\"{}\",backend=\"{}\",version=\"{ver}\"",
                mark.label(),
                browser.label(),
                backend.label()
            );
            for (i, le) in LOAD_BUCKET_LABELS.iter().enumerate() {
                let _ = writeln!(
                    out,
                    "itaverso_client_load_seconds_bucket{{{tags},le=\"{le}\"}} {}",
                    hist.buckets[i]
                );
            }
            let _ = writeln!(
                out,
                "itaverso_client_load_seconds_bucket{{{tags},le=\"+Inf\"}} {}",
                hist.buckets[LOAD_BUCKETS_MS.len()]
            );
            let _ = writeln!(
                out,
                "itaverso_client_load_seconds_sum{{{tags}}} {}.{:03}",
                hist.sum_ms / 1000,
                hist.sum_ms % 1000
            );
            let _ = writeln!(
                out,
                "itaverso_client_load_seconds_count{{{tags}}} {}",
                hist.count
            );
        }
    }
}

/// `POST /report` handler: accepts coarse JSON error and load-timing reports.
pub async fn handler(
    State(state): State<AppState>,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Some(origin) = headers.get(header::ORIGIN) {
        let ok = origin.to_str().is_ok_and(|o| state.cfg.origin_allowed(o));
        if !ok {
            return (StatusCode::FORBIDDEN, "origin not allowed").into_response();
        }
    }
    if uri.query().is_some() {
        return (StatusCode::BAD_REQUEST, "query strings are not accepted").into_response();
    }
    if body.len() > MAX_REPORT_BYTES {
        return (StatusCode::PAYLOAD_TOO_LARGE, "report payload too large").into_response();
    }
    let raw: RawReport = match serde_json::from_slice(&body) {
        Ok(r) => r,
        Err(_) => return (StatusCode::BAD_REQUEST, "invalid report json").into_response(),
    };
    let validated = match validate(raw) {
        Ok(v) => v,
        Err(why) => return (StatusCode::BAD_REQUEST, why).into_response(),
    };
    state.metrics.reports.record(validated);
    StatusCode::NO_CONTENT.into_response()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::{
        body::Body,
        http::{Method, Request, StatusCode, header},
    };
    use tower::ServiceExt;

    use super::*;
    use crate::{Config, app, world::World};

    fn test_app() -> (axum::Router, AppState) {
        let world = Arc::new(World::new(16));
        let state = AppState::new(world, Config::default());
        (app(state.clone()), state)
    }

    async fn post_report(router: &axum::Router, uri: &str, body: &str) -> StatusCode {
        router
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(uri)
                    .header(header::CONTENT_TYPE, "text/plain;charset=UTF-8")
                    .body(Body::from(body.to_owned()))
                    .unwrap(),
            )
            .await
            .unwrap()
            .status()
    }

    #[tokio::test]
    async fn records_errors_and_timings_into_metrics() {
        let (router, state) = test_app();

        for body in [
            r#"{"kind":"backend_init_failure","browser":"chrome","backend":"webgpu","version":"0.1.0"}"#,
            r#"{"kind":"wasm_panic","browser":"firefox","backend":"webgl2","version":"0.1.0"}"#,
            r#"{"kind":"webgl_context_loss","browser":"safari","backend":"webgl2","version":"0.1.0"}"#,
            r#"{"kind":"tile_fetch_failure","browser":"edge","backend":"webgpu","version":"0.1.0"}"#,
            r#"{"kind":"tile_fetch_failure","browser":"edge","backend":"webgpu","version":"0.1.0"}"#,
            r#"{"kind":"first_tile","browser":"chrome","backend":"webgpu","version":"0.1.0","ms":850}"#,
            r#"{"kind":"first_tile","browser":"chrome","backend":"webgpu","version":"0.1.0","ms":2500}"#,
            r#"{"kind":"viewport_complete","browser":"chrome","backend":"webgpu","version":"0.1.0","ms":1500}"#,
        ] {
            assert_eq!(
                post_report(&router, "/report", body).await,
                StatusCode::NO_CONTENT
            );
        }

        let text = state.metrics.render(&state.world);
        assert!(text.contains(
            "itaverso_client_errors_total{kind=\"backend_init_failure\",browser=\"chrome\",backend=\"webgpu\",version=\"0.1.0\"} 1\n"
        ));
        assert!(text.contains(
            "itaverso_client_errors_total{kind=\"wasm_panic\",browser=\"firefox\",backend=\"webgl2\",version=\"0.1.0\"} 1\n"
        ));
        assert!(text.contains(
            "itaverso_client_errors_total{kind=\"webgl_context_loss\",browser=\"safari\",backend=\"webgl2\",version=\"0.1.0\"} 1\n"
        ));
        assert!(text.contains(
            "itaverso_client_errors_total{kind=\"tile_fetch_failure\",browser=\"edge\",backend=\"webgpu\",version=\"0.1.0\"} 2\n"
        ));

        // Cumulative histogram checks for first_tile (850 ms, 2500 ms -> sum = 3.350 s, count = 2).
        let ft = "mark=\"first_tile\",browser=\"chrome\",backend=\"webgpu\",version=\"0.1.0\"";
        assert!(text.contains(&format!(
            "itaverso_client_load_seconds_bucket{{{ft},le=\"0.5\"}} 0\n"
        )));
        assert!(text.contains(&format!(
            "itaverso_client_load_seconds_bucket{{{ft},le=\"1\"}} 1\n"
        )));
        assert!(text.contains(&format!(
            "itaverso_client_load_seconds_bucket{{{ft},le=\"2\"}} 1\n"
        )));
        assert!(text.contains(&format!(
            "itaverso_client_load_seconds_bucket{{{ft},le=\"5\"}} 2\n"
        )));
        assert!(text.contains(&format!(
            "itaverso_client_load_seconds_bucket{{{ft},le=\"+Inf\"}} 2\n"
        )));
        assert!(text.contains(&format!("itaverso_client_load_seconds_sum{{{ft}}} 3.350\n")));
        assert!(text.contains(&format!("itaverso_client_load_seconds_count{{{ft}}} 2\n")));

        let vc =
            "mark=\"viewport_complete\",browser=\"chrome\",backend=\"webgpu\",version=\"0.1.0\"";
        assert!(text.contains(&format!("itaverso_client_load_seconds_sum{{{vc}}} 1.500\n")));
        assert!(text.contains(&format!("itaverso_client_load_seconds_count{{{vc}}} 1\n")));
    }

    #[tokio::test]
    async fn rejects_query_strings_urls_and_unknown_fields() {
        let (router, state) = test_app();
        let valid =
            r#"{"kind":"wasm_panic","browser":"chrome","backend":"webgl2","version":"0.1.0"}"#;

        // Query strings on the request URI must be rejected.
        for bad_uri in [
            "/report?view=57792,15680,2",
            "/report?b=w444654386",
            "/report?list=w1",
            "/report?",
        ] {
            assert_eq!(
                post_report(&router, bad_uri, valid).await,
                StatusCode::BAD_REQUEST,
                "{bad_uri}"
            );
        }

        // Unknown JSON fields, raw User-Agent strings, URLs, or invalid timing fields must fail.
        for bad_body in [
            r#"{"kind":"wasm_panic","browser":"chrome","backend":"webgl2","version":"0.1.0","url":"https://jonathanperis.dev/?view=1,2,3"}"#,
            r#"{"kind":"wasm_panic","browser":"chrome","backend":"webgl2","version":"0.1.0","view":"1,2,3"}"#,
            r#"{"kind":"wasm_panic","browser":"chrome","backend":"webgl2","version":"0.1.0","b":"w444654386"}"#,
            r#"{"kind":"wasm_panic","browser":"Mozilla/5.0","backend":"webgl2","version":"0.1.0"}"#,
            r#"{"kind":"wasm_panic","browser":"chrome","backend":"webgl2?view=1","version":"0.1.0"}"#,
            r#"{"kind":"wasm_panic","browser":"chrome","backend":"webgl2","version":"0.1.0?b=w1"}"#,
            r#"{"kind":"wasm_panic","browser":"chrome","backend":"webgl2","version":"https://x"}"#,
            r#"{"kind":"wasm_panic","browser":"chrome","backend":"webgl2","version":"0.1.0","ms":100}"#,
            r#"{"kind":"first_tile","browser":"chrome","backend":"webgl2","version":"0.1.0"}"#,
            r#"{"kind":"first_tile","browser":"chrome","backend":"webgl2","version":"0.1.0","ms":-1}"#,
            r#"{"kind":"first_tile","browser":"chrome","backend":"webgl2","version":"0.1.0","ms":9999999}"#,
            r#"{"kind":"unknown_kind","browser":"chrome","backend":"webgl2","version":"0.1.0"}"#,
        ] {
            assert_eq!(
                post_report(&router, "/report", bad_body).await,
                StatusCode::BAD_REQUEST,
                "{bad_body}"
            );
        }

        // Oversized payload is rejected.
        let huge = format!(
            "{{\"kind\":\"wasm_panic\",\"browser\":\"chrome\",\"backend\":\"webgl2\",\"version\":\"{}\"}}",
            "a".repeat(MAX_REPORT_BYTES)
        );
        assert_eq!(
            post_report(&router, "/report", &huge).await,
            StatusCode::PAYLOAD_TOO_LARGE
        );

        let text = state.metrics.render(&state.world);
        assert!(!text.contains("itaverso_client_errors_total{"));
        assert!(!text.contains("itaverso_client_load_seconds_bucket{"));
    }

    #[tokio::test]
    async fn enforces_origin_and_cors_without_cookies() {
        let (router, _) = test_app();
        let valid = r#"{"kind":"first_tile","browser":"chrome","backend":"webgpu","version":"0.1.0","ms":500}"#;

        let evil = router
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/report")
                    .header(header::ORIGIN, "https://evil.example")
                    .body(Body::from(valid))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(evil.status(), StatusCode::FORBIDDEN);

        let preflight = router
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::OPTIONS)
                    .uri("/report")
                    .header(header::ORIGIN, "https://jonathanperis.dev")
                    .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                    .header(header::ACCESS_CONTROL_REQUEST_HEADERS, "content-type")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(preflight.status(), StatusCode::OK);
        assert_eq!(
            preflight.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN),
            Some(&header::HeaderValue::from_static(
                "https://jonathanperis.dev"
            ))
        );

        let allowed = router
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/report")
                    .header(header::ORIGIN, "https://jonathanperis.dev")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(valid))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::NO_CONTENT);
        assert!(allowed.headers().get(header::SET_COOKIE).is_none());
        assert_eq!(
            allowed.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN),
            Some(&header::HeaderValue::from_static(
                "https://jonathanperis.dev"
            ))
        );
    }

    #[tokio::test]
    async fn caps_distinct_versions() {
        let (router, state) = test_app();
        for i in 0..(MAX_VERSIONS + 5) {
            let body = format!(
                "{{\"kind\":\"wasm_panic\",\"browser\":\"other\",\"backend\":\"unknown\",\"version\":\"1.0.{i}\"}}"
            );
            assert_eq!(
                post_report(&router, "/report", &body).await,
                StatusCode::NO_CONTENT
            );
        }
        let text = state.metrics.render(&state.world);
        assert!(text.contains("version=\"1.0.0\""));
        assert!(text.contains("version=\"other\"} 5\n"));
        assert!(!text.contains(&format!("version=\"1.0.{MAX_VERSIONS}\"")));
    }
}
