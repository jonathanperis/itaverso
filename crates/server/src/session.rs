//! One WebSocket session: subscription, snapshot, coalesced deltas, heartbeats, backpressure.
//!
//! Life of a connection:
//!
//! 1. Nothing is sent until the client's first `Subscribe` (apart from answers to `Ping`).
//! 2. `Subscribe` → `Snapshot` of the area (viewport + margin). Re-sending `Subscribe` replaces
//!    the subscription and answers with a new `Snapshot`.
//! 3. World changes are coalesced centrally once per tick (5 Hz) into a shared [`TickBatch`]; each
//!    session filters it to its `Area` and patches its per-connection `seq` in-place onto the shared
//!    serialized FlatBuffer template. Quiet connections get a `Heartbeat` every `Config::heartbeat`.
//! 4. Backpressure: tick batches reach the session through a bounded broadcast channel. A session
//!    that falls behind (or a tick whose raw change burst exceeds `World` capacity) skips what it
//!    missed and gets a fresh `Snapshot` instead of an ever-growing queue. A send stuck for
//!    `Config::send_timeout` closes the connection.
//! 5. Shutdown: `Error { Closing }`, then a close frame with code 1001 (going away).

use std::{
    collections::HashSet,
    sync::{Arc, atomic::Ordering::Relaxed},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::{
    body::Bytes,
    extract::ws::{CloseFrame, Message, WebSocket, close_code},
};
use futures_util::{SinkExt, StreamExt, stream::SplitSink};
use itaverso_proto::{
    PROTOCOL_VERSION, decode_client_ref, encode_server,
    live::{ClientBodyRef, Error, ErrorCode, Heartbeat, Rect, ServerBody, ServerMessage},
};
use tokio::{
    sync::{
        OwnedSemaphorePermit,
        broadcast::{self, error::RecvError},
        watch,
    },
    time::Instant,
};
use tracing::{debug, info};

use crate::{
    AppState,
    coalesce::TickBatch,
    metrics::{Metrics, Sent},
    viewport::Area,
};

/// Deadline for each send once shutdown has started (see `Session::send_frame`).
const SHUTDOWN_SEND_TIMEOUT: Duration = Duration::from_secs(1);

/// Lightweight, allocation-free token bucket using monotonic wall time.
#[derive(Clone, Debug)]
pub(crate) struct TokenBucket {
    capacity: f64,
    tokens: f64,
    refill_per_sec: f64,
    last: std::time::Instant,
}

impl TokenBucket {
    pub(crate) fn new(burst: u32, refill_per_sec: f64) -> Self {
        let capacity = f64::from(burst.max(1));
        Self {
            capacity,
            tokens: capacity,
            refill_per_sec: refill_per_sec.max(0.0),
            last: std::time::Instant::now(),
        }
    }

    pub(crate) fn try_take(&mut self) -> bool {
        self.try_take_at(std::time::Instant::now())
    }

    pub(crate) fn try_take_at(&mut self, now: std::time::Instant) -> bool {
        let elapsed = now.saturating_duration_since(self.last).as_secs_f64();
        if elapsed > 0.0 {
            self.tokens = (self.tokens + elapsed * self.refill_per_sec).min(self.capacity);
            self.last = now;
        }
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

/// RAII guard for open WebSocket session metrics and semaphore permit so panics or early returns
/// never leak `connections_open` or capacity permits.
struct ConnGuard {
    metrics: Arc<Metrics>,
    _permit: Option<OwnedSemaphorePermit>,
}

impl ConnGuard {
    fn new(metrics: Arc<Metrics>, permit: Option<OwnedSemaphorePermit>) -> Self {
        metrics.connections_open.fetch_add(1, Relaxed);
        metrics.connections_total.fetch_add(1, Relaxed);
        Self {
            metrics,
            _permit: permit,
        }
    }
}

impl Drop for ConnGuard {
    fn drop(&mut self) {
        self.metrics.connections_open.fetch_sub(1, Relaxed);
    }
}

struct Subscription {
    area: Area,
    known: Arc<HashSet<u64>>,
    snap_seq: u64,
    rx: broadcast::Receiver<Arc<TickBatch>>,
}

struct Session {
    sink: SplitSink<WebSocket, Message>,
    state: AppState,
    shutdown: watch::Receiver<bool>,
    seq: u64,
    last_sent: Instant,
    sub_limiter: TokenBucket,
    ping_limiter: TokenBucket,
    consecutive_bad: u32,
}

/// The session must end (socket closed, errored or stuck).
struct Closed;

pub async fn run(socket: WebSocket, state: AppState) {
    run_with_permit(socket, state, None).await;
}

pub(crate) async fn run_with_permit(
    socket: WebSocket,
    state: AppState,
    permit: Option<OwnedSemaphorePermit>,
) {
    let _guard = ConnGuard::new(state.metrics.clone(), permit);
    let m = state.metrics.clone();
    let (sink, mut stream) = socket.split();
    let scfg = &state.cfg.session;
    let now = Instant::now();
    let mut session = Session {
        sink,
        state: state.clone(),
        shutdown: state.shutdown_rx(),
        seq: 0,
        last_sent: now,
        sub_limiter: TokenBucket::new(scfg.subscribe_burst, scfg.subscribe_refill_per_sec),
        ping_limiter: TokenBucket::new(scfg.ping_burst, scfg.ping_refill_per_sec),
        consecutive_bad: 0,
    };
    let mut sub: Option<Subscription> = None;
    let mut shutdown = state.shutdown_rx();
    let connected_at = now;
    let mut last_client_frame = now;
    let mut last_ws_probe: Option<Instant> = None;

    loop {
        if *shutdown.borrow() {
            let _ = session.close_going_away().await;
            break;
        }
        let hb_at = session.last_sent + state.cfg.heartbeat;
        let sub_deadline = (sub.is_none() && !state.cfg.session.subscribe_timeout.is_zero())
            .then(|| connected_at + state.cfg.session.subscribe_timeout);
        let idle_timeout = state.cfg.session.idle_timeout;
        let idle_at = (!idle_timeout.is_zero()).then(|| last_client_frame + idle_timeout);
        let probe_at = (sub.is_some() && !idle_timeout.is_zero()).then(|| {
            let half = idle_timeout / 2;
            let step = (idle_timeout / 4).max(Duration::from_millis(10));
            let first_probe = last_client_frame + half;
            match last_ws_probe {
                Some(p) if p >= first_probe => p + step,
                _ => first_probe,
            }
        });
        let ok = tokio::select! {
            // Err: the sender is gone, which only happens when the server is going down.
            r = shutdown.changed() => r.map_err(|_| Closed),
            frame = stream.next() => match frame {
                Some(Ok(Message::Binary(bytes))) => {
                    last_client_frame = Instant::now();
                    session.client_frame(&bytes, &mut sub).await
                }
                Some(Ok(Message::Text(_))) => {
                    last_client_frame = Instant::now();
                    m.bad_client_messages_total.fetch_add(1, Relaxed);
                    session
                        .record_bad_frame(
                            ErrorCode::BadMessage,
                            "text frames are not used: send a FlatBuffers ClientMessage as a binary frame",
                        )
                        .await
                }
                // axum answers pings itself; either Ping or Pong proves client liveness.
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {
                    last_client_frame = Instant::now();
                    Ok(())
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => Err(Closed),
            },
            batch = recv(&mut sub) => match batch {
                Ok(b) => session.apply_batch(&b, &mut sub).await,
                Err(RecvError::Lagged(n)) => {
                    debug!(missed = n, "session lagged, resyncing");
                    session.resync(&mut sub).await
                }
                Err(RecvError::Closed) => Err(Closed),
            },
            () = sleep_until_opt(sub_deadline) => {
                debug!("session timed out waiting for initial Subscribe");
                Err(Closed)
            }
            () = sleep_until_opt(idle_at) => {
                debug!("session idle timeout exceeded");
                Err(Closed)
            }
            () = sleep_until_opt(probe_at) => {
                last_ws_probe = Some(Instant::now());
                session.send_frame(Message::Ping(Bytes::new())).await
            }
            () = tokio::time::sleep_until(hb_at) => session.heartbeat(None).await,
        };
        if ok.is_err() {
            break;
        }
    }
}

async fn sleep_until_opt(deadline: Option<Instant>) {
    match deadline {
        Some(t) => tokio::time::sleep_until(t).await,
        None => std::future::pending().await,
    }
}

/// The next coalesced tick batch for the subscription, or never when there is none yet.
async fn recv(sub: &mut Option<Subscription>) -> Result<Arc<TickBatch>, RecvError> {
    match sub {
        Some(s) => s.rx.recv().await,
        None => std::future::pending().await,
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

impl Session {
    async fn record_bad_frame(&mut self, code: ErrorCode, message: &str) -> Result<(), Closed> {
        self.consecutive_bad = self.consecutive_bad.saturating_add(1);
        self.error(code, message).await?;
        if self.consecutive_bad >= self.state.cfg.session.max_consecutive_bad_frames {
            debug!(
                bad_frames = self.consecutive_bad,
                "disconnecting session after repeated invalid frames"
            );
            return Err(Closed);
        }
        Ok(())
    }

    async fn client_frame(
        &mut self,
        bytes: &[u8],
        sub: &mut Option<Subscription>,
    ) -> Result<(), Closed> {
        let msg = match decode_client_ref(bytes) {
            Ok(m) => m,
            Err(e) => {
                self.state
                    .metrics
                    .bad_client_messages_total
                    .fetch_add(1, Relaxed);
                return self
                    .record_bad_frame(ErrorCode::BadMessage, &format!("bad ClientMessage: {e}"))
                    .await;
            }
        };
        let body = match msg.body() {
            Ok(b) => b,
            Err(e) => {
                self.state
                    .metrics
                    .bad_client_messages_total
                    .fetch_add(1, Relaxed);
                return self
                    .record_bad_frame(ErrorCode::BadMessage, &format!("bad ClientMessage: {e}"))
                    .await;
            }
        };
        match body {
            Some(ClientBodyRef::Subscribe(s)) => {
                let viewport = match s.viewport() {
                    Ok(v) => v.map(Rect::from),
                    Err(e) => {
                        self.state
                            .metrics
                            .bad_client_messages_total
                            .fetch_add(1, Relaxed);
                        return self
                            .record_bad_frame(
                                ErrorCode::BadMessage,
                                &format!("bad ClientMessage: {e}"),
                            )
                            .await;
                    }
                };
                let zoom = match s.zoom() {
                    Ok(z) => z,
                    Err(e) => {
                        self.state
                            .metrics
                            .bad_client_messages_total
                            .fetch_add(1, Relaxed);
                        return self
                            .record_bad_frame(
                                ErrorCode::BadMessage,
                                &format!("bad ClientMessage: {e}"),
                            )
                            .await;
                    }
                };
                match Area::from_rect_and_zoom(viewport, zoom, self.state.cfg.max_viewport_px) {
                    Ok(area) => {
                        self.consecutive_bad = 0;
                        if !self.sub_limiter.try_take() {
                            self.state.metrics.rate_limited_total.fetch_add(1, Relaxed);
                            debug!("Subscribe rate limited");
                            return Ok(());
                        }
                        self.subscribe(area, sub).await
                    }
                    Err(why) => self.record_bad_frame(ErrorCode::BadViewport, &why).await,
                }
            }
            Some(ClientBodyRef::Ping(p)) => {
                let nonce = match p.nonce() {
                    Ok(n) => n,
                    Err(e) => {
                        self.state
                            .metrics
                            .bad_client_messages_total
                            .fetch_add(1, Relaxed);
                        return self
                            .record_bad_frame(
                                ErrorCode::BadMessage,
                                &format!("bad ClientMessage: {e}"),
                            )
                            .await;
                    }
                };
                self.consecutive_bad = 0;
                if !self.ping_limiter.try_take() {
                    self.state.metrics.rate_limited_total.fetch_add(1, Relaxed);
                    debug!("Ping rate limited");
                    return Ok(());
                }
                self.heartbeat(Some(nonce)).await
            }
            None => {
                self.state
                    .metrics
                    .bad_client_messages_total
                    .fetch_add(1, Relaxed);
                self.record_bad_frame(ErrorCode::BadMessage, "ClientMessage has no body")
                    .await
            }
        }
    }

    /// (Re)subscribes to `area` and sends its snapshot.
    async fn subscribe(
        &mut self,
        area: Area,
        sub: &mut Option<Subscription>,
    ) -> Result<(), Closed> {
        let snap = self.state.world.subscribe_snapshot(&area);
        *sub = Some(Subscription {
            area,
            known: snap.known,
            snap_seq: snap.snap_seq,
            rx: snap.rx,
        });
        self.seq += 1;
        let bytes = snap.frame.with_seq(self.seq);
        self.send_bytes(Sent::Snapshot, bytes).await
    }

    /// The client missed changes: start over from a fresh snapshot of the same area.
    async fn resync(&mut self, sub: &mut Option<Subscription>) -> Result<(), Closed> {
        self.state.metrics.resyncs_total.fetch_add(1, Relaxed);
        let area = sub
            .as_ref()
            .map(|s| s.area)
            .expect("resync needs a subscription");
        self.subscribe(area, sub).await
    }

    /// Applies one centrally coalesced tick batch to this subscription.
    async fn apply_batch(
        &mut self,
        batch: &TickBatch,
        sub: &mut Option<Subscription>,
    ) -> Result<(), Closed> {
        let Some(s) = sub.as_mut() else {
            return Ok(());
        };
        if batch.end_change_seq <= s.snap_seq {
            return Ok(());
        }
        if batch.overflow {
            debug!("tick batch overflowed capacity, resyncing");
            return self.resync(sub).await;
        }
        let Some(frame) = batch.delta_for(&s.area, &mut s.known, s.snap_seq) else {
            return Ok(());
        };
        self.seq += 1;
        let bytes = frame.with_seq(self.seq);
        self.send_bytes(Sent::Delta, bytes).await
    }

    async fn heartbeat(&mut self, nonce: Option<u64>) -> Result<(), Closed> {
        let msg = ServerBody::Heartbeat(Box::new(Heartbeat {
            server_time_ms: now_ms(),
            nonce,
            protocol_version: PROTOCOL_VERSION,
        }));
        self.send(Sent::Heartbeat, msg).await
    }

    async fn error(&mut self, code: ErrorCode, message: &str) -> Result<(), Closed> {
        debug!(?code, message, "client error");
        let msg = ServerBody::Error(Box::new(Error {
            code,
            message: Some(message.to_owned()),
        }));
        self.send(Sent::Error, msg).await
    }

    async fn send(&mut self, kind: Sent, body: ServerBody) -> Result<(), Closed> {
        let bytes = encode_server(&ServerMessage { body: Some(body) });
        self.send_bytes(kind, bytes).await
    }

    async fn send_bytes(&mut self, kind: Sent, bytes: Vec<u8>) -> Result<(), Closed> {
        let len = bytes.len();
        self.send_frame(Message::Binary(bytes.into())).await?;
        self.state.metrics.sent(kind, len);
        self.last_sent = Instant::now();
        Ok(())
    }

    /// Sends one frame. Normally a send may take up to `Config::send_timeout`; once shutdown has
    /// started, every send (the `Closing` error included) gets [`SHUTDOWN_SEND_TIMEOUT`], so the
    /// goodbye fits well inside `Config::shutdown_grace`. A send already in flight when shutdown
    /// starts is abandoned at once: that client is backed up and would not read `Closing` anyway.
    async fn send_frame(&mut self, frame: Message) -> Result<(), Closed> {
        let going = *self.shutdown.borrow();
        let limit = if going {
            SHUTDOWN_SEND_TIMEOUT
        } else {
            self.state.cfg.send_timeout
        };
        let send = tokio::time::timeout(limit, self.sink.send(frame));
        let r = if going {
            send.await
        } else {
            tokio::select! {
                r = send => r,
                _ = self.shutdown.wait_for(|v| *v) => {
                    info!("shutdown during a send, ending the session");
                    return Err(Closed);
                }
            }
        };
        match r {
            Ok(Ok(())) => Ok(()),
            Ok(Err(_)) => Err(Closed),
            Err(_) => {
                info!("WebSocket send timed out, closing the session");
                Err(Closed)
            }
        }
    }

    async fn close_going_away(&mut self) -> Result<(), Closed> {
        self.error(ErrorCode::Closing, "server shutting down")
            .await?;
        let frame = Message::Close(Some(CloseFrame {
            code: close_code::AWAY,
            reason: "server shutting down".into(),
        }));
        // Best effort, with a short deadline: the process is exiting.
        let _ = tokio::time::timeout(SHUTDOWN_SEND_TIMEOUT, self.sink.send(frame)).await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_bucket_enforces_burst_and_refill() {
        let t0 = std::time::Instant::now();
        let mut b = TokenBucket {
            capacity: 4.0,
            tokens: 4.0,
            refill_per_sec: 2.0,
            last: t0,
        };
        for _ in 0..4 {
            assert!(b.try_take_at(t0));
        }
        assert!(!b.try_take_at(t0));
        assert!(!b.try_take_at(t0 + Duration::from_millis(400)));
        assert!(b.try_take_at(t0 + Duration::from_millis(500)));
        assert!(!b.try_take_at(t0 + Duration::from_millis(500)));
    }

    #[test]
    fn conn_guard_decrements_on_unwind() {
        let metrics = Arc::new(Metrics::default());
        let sem = Arc::new(tokio::sync::Semaphore::new(1));
        let permit = sem.clone().try_acquire_owned().unwrap();
        let m = metrics.clone();
        let m_chk = metrics.clone();
        let sem_chk = sem.clone();
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let _g = ConnGuard::new(m, Some(permit));
            assert_eq!(m_chk.connections_open.load(Relaxed), 1);
            assert!(sem_chk.try_acquire_owned().is_err());
            panic!("simulated session panic");
        }));
        assert!(res.is_err());
        assert_eq!(metrics.connections_open.load(Relaxed), 0);
        assert!(sem.try_acquire_owned().is_ok());
    }
}
