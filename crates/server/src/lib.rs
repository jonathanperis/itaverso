//! Itaverso live server (#50): an in-memory world of live entities (ships, aircraft, weather)
//! pushed to viewers over WebSocket in the FlatBuffers protocol of `itaverso-proto`.
//!
//! - [`world`]: the state and its change broadcast; ingestors (#51–#53) write into it.
//! - [`session`]: one WebSocket client (snapshot, coalesced deltas, heartbeats, backpressure).
//! - [`viewport`], [`coalesce`]: the per-subscription filter and the per-tick delta.
//! - [`ais`]: the AIS ingestor (#51), ships from one aisstream.io WebSocket.
//! - [`adsb`]: the ADS-B ingestor (#52), polling adsb.fi while someone watches.
//! - [`demo`]: the `--demo` fake feed.
//! - [`weather`]: the Open-Meteo weather / sea state / tide ingestor (#53); [`feed`] tracks the
//!   health of every upstream feed.
//! - [`clouds`]: the GOES-East cloud / fog mask from NASA GIBS (#54), carried by the weather entity.
//! - [`report`]: anonymous, cookieless client error and load-timing endpoint (`POST /report`, #73).
//!
//! The protocol is described in the crate README.

pub mod adsb;
pub mod ais;
pub mod clouds;
pub mod coalesce;
pub mod config;
pub mod demo;
pub mod feed;
pub mod metrics;
pub mod report;
pub mod session;
pub mod viewport;
pub mod weather;
pub mod world;

use std::{
    future::Future,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    task::{Context, Poll},
    time::Duration,
};

use axum::{
    Router,
    extract::{DefaultBodyLimit, State, WebSocketUpgrade},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
    serve::Listener,
};
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::{TcpListener, TcpStream},
    sync::{Semaphore, watch},
    time::MissedTickBehavior,
};
use tower_http::cors::{AllowOrigin, CorsLayer};
use tracing::info;

pub use config::{Config, SessionConfig};
use metrics::Metrics;
pub use world::DEFAULT_BROADCAST_CAPACITY;
use world::World;

/// How many world changes a session may fall behind before it is resynced.
pub const DEFAULT_CHANGE_CAPACITY: usize = 4096;

/// Shared by every request handler and session.
#[derive(Clone)]
pub struct AppState {
    pub world: Arc<World>,
    pub cfg: Arc<Config>,
    pub metrics: Arc<Metrics>,
    /// State of the ADS-B feed, for `/metrics` (#55).
    pub adsb: Arc<adsb::FeedState>,
    /// State of the AIS feed, for `/metrics` (#55).
    pub ais: Arc<ais::FeedState>,
    /// State of the clouds feed, for `/metrics` (#55).
    pub clouds: Arc<clouds::CloudsState>,
    conn_permits: Arc<Semaphore>,
    shutdown: Arc<watch::Sender<bool>>,
    ticker_started: Arc<AtomicBool>,
}

impl AppState {
    pub fn new(world: Arc<World>, cfg: Config) -> Self {
        let max_conns = cfg.max_connections.max(1);
        Self {
            world,
            cfg: Arc::new(cfg),
            metrics: Arc::default(),
            adsb: Arc::default(),
            ais: Arc::default(),
            clouds: Arc::default(),
            conn_permits: Arc::new(Semaphore::new(max_conns)),
            shutdown: Arc::new(watch::channel(false).0),
            ticker_started: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Flips to `true` when the server starts shutting down.
    pub fn shutdown_rx(&self) -> watch::Receiver<bool> {
        self.shutdown.subscribe()
    }

    /// Spawns the centralized tick coalescer task once per [`AppState`].
    pub fn ensure_ticker(&self) {
        if self
            .ticker_started
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            let world = self.world.clone();
            let tick = self.cfg.tick;
            let mut shutdown = self.shutdown_rx();
            tokio::spawn(async move {
                let mut interval = tokio::time::interval(tick);
                interval.set_missed_tick_behavior(MissedTickBehavior::Skip);
                loop {
                    tokio::select! {
                        _ = interval.tick() => {
                            world.flush_tick();
                        }
                        r = shutdown.changed() => {
                            if r.is_err() || *shutdown.borrow() {
                                break;
                            }
                        }
                    }
                }
            });
        }
    }
}

pub fn app(state: AppState) -> Router {
    let cfg = state.cfg.clone();
    let cors = CorsLayer::new()
        .allow_methods([Method::GET, Method::POST])
        .allow_headers([header::CONTENT_TYPE])
        .allow_origin(AllowOrigin::predicate(move |origin, _| {
            origin.to_str().is_ok_and(|o| cfg.origin_allowed(o))
        }));
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/metrics", get(metrics_handler))
        .route(
            "/report",
            post(report::handler).layer(DefaultBodyLimit::max(report::MAX_REPORT_BYTES)),
        )
        .route("/ws", get(ws_handler))
        .layer(axum::middleware::map_response(close_non_upgrade))
        .layer(cors)
        .with_state(state)
}

/// Close non-upgrade HTTP responses so HTTP/1.1 keep-alive connections cannot outlive
/// `HeaderTimeoutStream`'s single-request deadline.
async fn close_non_upgrade(mut res: Response) -> Response {
    if res.status() != StatusCode::SWITCHING_PROTOCOLS {
        res.headers_mut()
            .insert(header::CONNECTION, HeaderValue::from_static("close"));
    }
    res
}

async fn metrics_handler(State(state): State<AppState>) -> Response {
    (
        [(
            header::CONTENT_TYPE,
            HeaderValue::from_static("text/plain; version=0.0.4; charset=utf-8"),
        )],
        {
            let mut text = state.metrics.render(&state.world);
            state.adsb.render(&mut text);
            state.ais.render(&mut text);
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64);
            state.clouds.render(&mut text, now_ms);
            text
        },
    )
        .into_response()
}

async fn ws_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    // Browsers always send Origin on a WebSocket upgrade; tools (websocat, tests) may not, and
    // the check protects browsers only, so a missing Origin is allowed.
    if let Some(origin) = headers.get(header::ORIGIN) {
        let ok = origin.to_str().is_ok_and(|o| state.cfg.origin_allowed(o));
        if !ok {
            state
                .metrics
                .rejected_origin_total
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return (StatusCode::FORBIDDEN, "origin not allowed").into_response();
        }
    }
    if *state.shutdown.borrow() {
        return (StatusCode::SERVICE_UNAVAILABLE, "shutting down").into_response();
    }
    let Ok(permit) = state.conn_permits.clone().try_acquire_owned() else {
        state
            .metrics
            .rejected_capacity_total
            .fetch_add(1, Ordering::Relaxed);
        return (StatusCode::SERVICE_UNAVAILABLE, "too many connections").into_response();
    };
    state.ensure_ticker();
    ws.max_message_size(state.cfg.max_client_frame)
        .max_frame_size(state.cfg.max_client_frame)
        .on_upgrade(move |socket| session::run_with_permit(socket, state, Some(permit)))
}

/// Wraps a [`TcpStream`] with an initial HTTP header read deadline (Slowloris defense) that is
/// cleared as soon as the server writes its first response bytes (so upgraded WebSockets are not
/// affected).
struct HeaderTimeoutStream {
    inner: TcpStream,
    deadline: Option<Pin<Box<tokio::time::Sleep>>>,
}

impl AsyncRead for HeaderTimeoutStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        if let Some(deadline) = self.deadline.as_mut()
            && deadline.as_mut().poll(cx).is_ready()
        {
            return Poll::Ready(Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "HTTP header read timeout",
            )));
        }
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl AsyncWrite for HeaderTimeoutStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        self.deadline = None;
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[std::io::IoSlice<'_>],
    ) -> Poll<std::io::Result<usize>> {
        self.deadline = None;
        Pin::new(&mut self.inner).poll_write_vectored(cx, bufs)
    }

    fn is_write_vectored(&self) -> bool {
        self.inner.is_write_vectored()
    }
}

struct HeaderTimeoutListener {
    inner: TcpListener,
    header_timeout: Duration,
}

impl Listener for HeaderTimeoutListener {
    type Io = HeaderTimeoutStream;
    type Addr = std::net::SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        let (stream, addr) = <TcpListener as Listener>::accept(&mut self.inner).await;
        let _ = stream.set_nodelay(true);
        let deadline = (!self.header_timeout.is_zero())
            .then(|| Box::pin(tokio::time::sleep(self.header_timeout)));
        (
            HeaderTimeoutStream {
                inner: stream,
                deadline,
            },
            addr,
        )
    }

    fn local_addr(&self) -> std::io::Result<Self::Addr> {
        self.inner.local_addr()
    }
}

/// Serves until `shutdown` resolves, then closes every WebSocket session (1001) and waits up to
/// `Config::shutdown_grace` for them to finish.
pub async fn serve(
    listener: TcpListener,
    state: AppState,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    state.ensure_ticker();
    let signal_state = state.clone();
    let guarded_listener = HeaderTimeoutListener {
        inner: listener,
        header_timeout: state.cfg.http_header_timeout,
    };
    axum::serve(guarded_listener, app(state.clone()))
        .with_graceful_shutdown(async move {
            shutdown.await;
            info!("shutting down");
            signal_state.shutdown.send_replace(true);
        })
        .await?;
    // Upgraded WebSocket connections are not tracked by axum's graceful shutdown.
    let deadline = tokio::time::Instant::now() + state.cfg.shutdown_grace;
    while state
        .metrics
        .connections_open
        .load(std::sync::atomic::Ordering::Relaxed)
        > 0
        && tokio::time::Instant::now() < deadline
    {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    Ok(())
}
