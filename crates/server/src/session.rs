//! One WebSocket session: subscription, snapshot, coalesced deltas, heartbeats, backpressure.
//!
//! Life of a connection:
//!
//! 1. Nothing is sent until the client's first `Subscribe` (apart from answers to `Ping`).
//! 2. `Subscribe` → `Snapshot` of the area (viewport + margin). Re-sending `Subscribe` replaces
//!    the subscription and answers with a new `Snapshot`.
//! 3. World changes are collected per id and flushed every tick (5 Hz) as one `Delta`, filtered
//!    to the area. Quiet connections get a `Heartbeat` every `Config::heartbeat`.
//! 4. Backpressure: changes reach the session through a bounded broadcast channel. A session that
//!    falls behind (slow socket, so the channel overflows) skips what it missed and gets a fresh
//!    `Snapshot` instead of an ever-growing queue. A send stuck for `Config::send_timeout` closes
//!    the connection.
//! 5. Shutdown: `Error { Closing }`, then a close frame with code 1001 (going away).

use std::{
    collections::HashSet,
    sync::{Arc, atomic::Ordering::Relaxed},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::extract::ws::{CloseFrame, Message, WebSocket, close_code};
use futures_util::{SinkExt, StreamExt, stream::SplitSink};
use itaverso_proto::{
    PROTOCOL_VERSION, decode_client, encode_server,
    live::{
        ClientBody, Delta, Entity, Error, ErrorCode, Heartbeat, ServerBody, ServerMessage, Snapshot,
    },
};
use tokio::{
    sync::broadcast::{
        self,
        error::{RecvError, TryRecvError},
    },
    time::{Instant, MissedTickBehavior},
};
use tracing::{debug, info};

use crate::{
    AppState,
    coalesce::{DeltaParts, Pending},
    metrics::Sent,
    viewport::Area,
    world::Change,
};

/// Deadline for each send once shutdown has started (see `Session::send_frame`).
const SHUTDOWN_SEND_TIMEOUT: Duration = Duration::from_secs(1);
struct Subscription {
    area: Area,
    known: HashSet<u64>,
    pending: Pending,
    rx: broadcast::Receiver<Change>,
}

struct Session {
    sink: SplitSink<WebSocket, Message>,
    state: AppState,
    seq: u64,
    last_sent: Instant,
}

/// The session must end (socket closed, errored or stuck).
struct Closed;

pub async fn run(socket: WebSocket, state: AppState) {
    let m = state.metrics.clone();
    m.connections_open.fetch_add(1, Relaxed);
    m.connections_total.fetch_add(1, Relaxed);
    let (sink, mut stream) = socket.split();
    let mut session = Session {
        sink,
        state: state.clone(),
        seq: 0,
        last_sent: Instant::now(),
    };
    let mut sub: Option<Subscription> = None;
    let mut shutdown = state.shutdown_rx();
    let mut tick = tokio::time::interval(state.cfg.tick);
    tick.set_missed_tick_behavior(MissedTickBehavior::Skip);

    loop {
        if *shutdown.borrow() {
            let _ = session.close_going_away().await;
            break;
        }
        let ok = tokio::select! {
            // Err: the sender is gone, which only happens when the server is going down.
            r = shutdown.changed() => r.map_err(|_| Closed),
            frame = stream.next() => match frame {
                Some(Ok(Message::Binary(bytes))) => session.client_frame(&bytes, &mut sub).await,
                Some(Ok(Message::Text(_))) => {
                    m.bad_client_messages_total.fetch_add(1, Relaxed);
                    session
                        .error(ErrorCode::BadMessage, "text frames are not used: send a FlatBuffers ClientMessage as a binary frame")
                        .await
                }
                // axum answers pings itself.
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => Ok(()),
                Some(Ok(Message::Close(_)) | Err(_)) | None => Err(Closed),
            },
            change = recv(&mut sub) => match change {
                Ok(c) => {
                    let lagged = sub.as_mut().is_some_and(|s| s.absorb(c));
                    if lagged { session.resync(&mut sub).await } else { Ok(()) }
                }
                Err(RecvError::Lagged(n)) => {
                    debug!(missed = n, "session lagged, resyncing");
                    session.resync(&mut sub).await
                }
                Err(RecvError::Closed) => Err(Closed),
            },
            _ = tick.tick() => session.flush(&mut sub).await,
        };
        if ok.is_err() {
            break;
        }
    }
    m.connections_open.fetch_sub(1, Relaxed);
}

impl Subscription {
    /// Queues a change and everything else already waiting, without waking the session loop
    /// once per change. Returns true if the channel overflowed (the session must resync).
    fn absorb(&mut self, first: Change) -> bool {
        self.pending.push(first);
        loop {
            match self.rx.try_recv() {
                Ok(c) => self.pending.push(c),
                Err(TryRecvError::Lagged(_)) => return true,
                Err(TryRecvError::Empty | TryRecvError::Closed) => return false,
            }
        }
    }
}

/// The next change for the subscription, or never when there is none yet.
async fn recv(sub: &mut Option<Subscription>) -> Result<Change, RecvError> {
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

fn owned(entities: impl IntoIterator<Item = Arc<Entity>>) -> Vec<Entity> {
    entities.into_iter().map(Arc::unwrap_or_clone).collect()
}

impl Session {
    async fn client_frame(
        &mut self,
        bytes: &[u8],
        sub: &mut Option<Subscription>,
    ) -> Result<(), Closed> {
        let msg = match decode_client(bytes) {
            Ok(m) => m,
            Err(e) => {
                self.state
                    .metrics
                    .bad_client_messages_total
                    .fetch_add(1, Relaxed);
                return self
                    .error(ErrorCode::BadMessage, &format!("bad ClientMessage: {e}"))
                    .await;
            }
        };
        match msg.body {
            Some(ClientBody::Subscribe(s)) => {
                match Area::from_subscribe(&s, self.state.cfg.max_viewport_px) {
                    Ok(area) => self.subscribe(area, sub).await,
                    Err(why) => self.error(ErrorCode::BadViewport, &why).await,
                }
            }
            Some(ClientBody::Ping(p)) => self.heartbeat(Some(p.nonce)).await,
            None => {
                self.state
                    .metrics
                    .bad_client_messages_total
                    .fetch_add(1, Relaxed);
                self.error(ErrorCode::BadMessage, "ClientMessage has no body")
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
        let (entities, rx) = self.state.world.snapshot(&area);
        let known = entities.iter().map(|e| e.id).collect();
        *sub = Some(Subscription {
            area,
            known,
            pending: Pending::default(),
            rx,
        });
        self.send_snapshot(area, entities).await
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

    async fn send_snapshot(
        &mut self,
        area: Area,
        entities: Vec<Arc<Entity>>,
    ) -> Result<(), Closed> {
        self.seq += 1;
        let msg = ServerBody::Snapshot(Box::new(Snapshot {
            seq: self.seq,
            area: Some(area.rect),
            entities: Some(owned(entities)),
        }));
        self.send(Sent::Snapshot, msg).await
    }

    /// Sends this tick's Delta, or a Heartbeat if the connection has been quiet for too long.
    async fn flush(&mut self, sub: &mut Option<Subscription>) -> Result<(), Closed> {
        let parts = sub
            .as_mut()
            .and_then(|s| s.pending.flush(&s.area, &mut s.known));
        match parts {
            Some(DeltaParts { upserts, removals }) => {
                self.seq += 1;
                let msg = ServerBody::Delta(Box::new(Delta {
                    seq: self.seq,
                    upserts: Some(owned(upserts)),
                    removals: Some(removals),
                }));
                self.send(Sent::Delta, msg).await
            }
            None if self.last_sent.elapsed() >= self.state.cfg.heartbeat => {
                self.heartbeat(None).await
            }
            None => Ok(()),
        }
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
        let mut shutdown = self.state.shutdown_rx();
        let going = *shutdown.borrow();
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
                _ = shutdown.wait_for(|v| *v) => {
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
