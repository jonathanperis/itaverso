//! End to end: a real server on an ephemeral port and a real WebSocket client.

use std::{collections::HashSet, sync::Arc, time::Duration};

use futures_util::{SinkExt, StreamExt};
use itaverso_proto::{
    Kind, decode_server, encode_client, entity_id,
    live::{
        Aircraft, ClientBody, ClientMessage, Delta, Entity, ErrorCode, Payload, Ping, Rect,
        ServerBody, Snapshot, Subscribe, Vec2,
    },
};
use itaverso_server::{AppState, Config, SessionConfig, serve, world::World};
use tokio::{net::TcpStream, sync::oneshot, task::JoinHandle, time::timeout};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Message, client::IntoClientRequest, http::HeaderValue},
};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

const A: u64 = entity_id(Kind::Aircraft, 1);
const B: u64 = entity_id(Kind::Aircraft, 2);
const C: u64 = entity_id(Kind::Aircraft, 3);

fn plane(id: u64, x: f32, y: f32) -> Entity {
    Entity {
        id,
        pos: Some(Vec2 { x, y }),
        heading_deg: Some(90.0),
        speed_ms: Some(200.0),
        altitude_m: Some(10_000.0),
        updated_ms: 0,
        payload: Some(Payload::Aircraft(Box::new(Aircraft {
            icao24: id as u32,
            callsign: Some(format!("T{id}")),
            type_code: None,
            on_ground: false,
        }))),
    }
}

struct Server {
    addr: std::net::SocketAddr,
    world: Arc<World>,
    stop: Option<oneshot::Sender<()>>,
    task: JoinHandle<std::io::Result<()>>,
}

async fn start(capacity: usize) -> Server {
    start_with_config(
        capacity,
        Config {
            tick: Duration::from_millis(20),
            heartbeat: Duration::from_secs(60),
            ..Config::default()
        },
    )
    .await
}

async fn start_with_config(capacity: usize, cfg: Config) -> Server {
    let world = Arc::new(World::new(capacity));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = oneshot::channel();
    let state = AppState::new(world.clone(), cfg);
    let task = tokio::spawn(serve(listener, state, async {
        let _ = stopped.await;
    }));
    Server {
        addr,
        world,
        stop: Some(stop),
        task,
    }
}

async fn connect(addr: std::net::SocketAddr) -> Ws {
    connect_async(format!("ws://{addr}/ws")).await.unwrap().0
}

async fn send(ws: &mut Ws, body: ClientBody) {
    let bytes = encode_client(&ClientMessage { body: Some(body) });
    ws.send(Message::Binary(bytes.into())).await.unwrap();
}

async fn subscribe(ws: &mut Ws, min_x: f32, min_y: f32, max_x: f32, max_y: f32) {
    let viewport = Some(Rect {
        min_x,
        min_y,
        max_x,
        max_y,
    });
    send(
        ws,
        ClientBody::Subscribe(Box::new(Subscribe {
            viewport,
            zoom: 7.0,
        })),
    )
    .await;
}

/// The next server message that is not a Heartbeat.
async fn next(ws: &mut Ws) -> ServerBody {
    loop {
        let frame = timeout(Duration::from_secs(5), ws.next())
            .await
            .expect("server message within 5 s")
            .expect("socket open")
            .unwrap();
        let Message::Binary(bytes) = frame else {
            panic!("expected a binary frame, got {frame:?}")
        };
        match decode_server(&bytes).unwrap().body.unwrap() {
            ServerBody::Heartbeat(h) if h.nonce.is_none() => continue,
            body => return body,
        }
    }
}

async fn snapshot(ws: &mut Ws) -> Snapshot {
    match next(ws).await {
        ServerBody::Snapshot(s) => *s,
        other => panic!("expected Snapshot, got {other:?}"),
    }
}

async fn delta(ws: &mut Ws) -> Delta {
    match next(ws).await {
        ServerBody::Delta(d) => *d,
        other => panic!("expected Delta, got {other:?}"),
    }
}

fn ids(entities: &Option<Vec<Entity>>) -> Vec<u64> {
    entities.iter().flatten().map(|e| e.id).collect()
}

#[tokio::test]
async fn snapshot_then_filtered_deltas() {
    let srv = start(1024).await;
    srv.world.upsert(plane(A, 0.0, 0.0));
    srv.world.upsert(plane(B, 50_000.0, 0.0)); // far outside the viewport

    let mut ws = connect(srv.addr).await;
    subscribe(&mut ws, -1000.0, -1000.0, 1000.0, 1000.0).await;

    // 1. Snapshot first, with only what is in view (+ margin).
    let snap = snapshot(&mut ws).await;
    assert_eq!(snap.seq, 1);
    assert_eq!(ids(&snap.entities), [A]);
    let area = snap.area.unwrap();
    assert!(
        area.min_x < -1000.0 && area.max_x > 1000.0,
        "margin applied: {area:?}"
    );

    // 2. Changes arrive as deltas, in order, never mentioning B.
    srv.world.upsert(plane(A, 10.0, 10.0));
    srv.world.upsert(plane(B, 50_100.0, 0.0));
    srv.world.upsert(plane(C, 100.0, 100.0));
    let mut seq = snap.seq;
    let mut seen = HashSet::new();
    while !(seen.contains(&A) && seen.contains(&C)) {
        let d = delta(&mut ws).await;
        seq += 1;
        assert_eq!(d.seq, seq, "seq increases by one");
        assert!(d.removals.iter().flatten().next().is_none());
        for e in d.upserts.iter().flatten() {
            assert_ne!(e.id, B, "out-of-viewport entity was sent");
            seen.insert(e.id);
        }
    }

    // 3. Leaving the area and leaving the world are both removals.
    srv.world.upsert(plane(A, 40_000.0, 0.0));
    let d = delta(&mut ws).await;
    assert_eq!(d.seq, seq + 1);
    assert_eq!(d.removals.as_deref(), Some(&[A][..]));
    srv.world.remove(C);
    srv.world.remove(B); // never sent: no removal for it
    let d = delta(&mut ws).await;
    assert_eq!(d.seq, seq + 2);
    assert_eq!(d.removals.as_deref(), Some(&[C][..]));
    assert!(ids(&d.upserts).is_empty());

    // 4. Ping is answered with a Heartbeat echoing the nonce.
    send(&mut ws, ClientBody::Ping(Box::new(Ping { nonce: 77 }))).await;
    match next(&mut ws).await {
        ServerBody::Heartbeat(h) => {
            assert_eq!(h.nonce, Some(77));
            assert_eq!(h.protocol_version, itaverso_proto::PROTOCOL_VERSION);
        }
        other => panic!("expected Heartbeat, got {other:?}"),
    }

    // 5. Resubscribing elsewhere answers with a new snapshot of that area.
    subscribe(&mut ws, 49_000.0, -1000.0, 51_000.0, 1000.0).await;
    let snap = snapshot(&mut ws).await;
    assert_eq!(snap.seq, seq + 3);
    assert!(ids(&snap.entities).is_empty(), "B was removed");
    srv.world.upsert(plane(B, 50_000.0, 0.0));
    assert_eq!(ids(&delta(&mut ws).await.upserts), [B]);

    shutdown(srv, &mut ws).await;
}

/// A client that falls behind the change stream gets a fresh Snapshot, not a backlog.
/// current_thread: the upserts below run without yielding, so the session cannot keep up.
#[tokio::test(flavor = "current_thread")]
async fn lagging_client_is_resynced_with_a_snapshot() {
    let srv = start(4).await;
    let mut ws = connect(srv.addr).await;
    subscribe(&mut ws, -1000.0, -1000.0, 1000.0, 1000.0).await;
    let snap = snapshot(&mut ws).await;
    assert!(ids(&snap.entities).is_empty());

    for i in 0..20 {
        srv.world
            .upsert(plane(entity_id(Kind::Aircraft, 100 + i), i as f32, 0.0));
    }
    let resync = snapshot(&mut ws).await;
    assert_eq!(resync.seq, snap.seq + 1);
    assert_eq!(ids(&resync.entities).len(), 20);

    shutdown(srv, &mut ws).await;
}

#[tokio::test]
async fn bad_input_gets_an_error_and_the_session_survives() {
    let srv = start(16).await;
    let mut ws = connect(srv.addr).await;

    ws.send(Message::Binary(vec![1, 2, 3].into()))
        .await
        .unwrap();
    match next(&mut ws).await {
        ServerBody::Error(e) => assert_eq!(e.code, ErrorCode::BadMessage),
        other => panic!("expected Error, got {other:?}"),
    }
    subscribe(&mut ws, 10.0, 0.0, 0.0, 10.0).await; // inverted
    match next(&mut ws).await {
        ServerBody::Error(e) => assert_eq!(e.code, ErrorCode::BadViewport),
        other => panic!("expected Error, got {other:?}"),
    }
    subscribe(&mut ws, 0.0, 0.0, 10.0, 10.0).await;
    assert_eq!(snapshot(&mut ws).await.seq, 1);

    shutdown(srv, &mut ws).await;
}

#[tokio::test]
async fn foreign_origins_are_refused() {
    let srv = start(16).await;
    let url = format!("ws://{}/ws", srv.addr);

    let mut req = url.as_str().into_client_request().unwrap();
    req.headers_mut()
        .insert("origin", HeaderValue::from_static("https://evil.example"));
    let err = connect_async(req).await.unwrap_err();
    assert!(err.to_string().contains("403"), "{err}");

    let mut req = url.as_str().into_client_request().unwrap();
    req.headers_mut()
        .insert("origin", HeaderValue::from_static("http://localhost:5173"));
    let (mut ws, _) = connect_async(req).await.unwrap();

    shutdown(srv, &mut ws).await;
}

#[tokio::test]
async fn healthz_and_metrics() {
    let srv = start(16).await;
    let mut ws = connect(srv.addr).await;
    subscribe(&mut ws, 0.0, 0.0, 10.0, 10.0).await;
    snapshot(&mut ws).await;

    let get = |path: &'static str| async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut s = TcpStream::connect(srv.addr).await.unwrap();
        let req = format!("GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n");
        s.write_all(req.as_bytes()).await.unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).await.unwrap();
        out
    };
    let health = get("/healthz").await;
    assert!(
        health.starts_with("HTTP/1.1 200") && health.ends_with("ok"),
        "{health}"
    );
    let post_report = |body: &str| {
        let addr = srv.addr;
        let body = body.to_owned();
        async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let mut s = TcpStream::connect(addr).await.unwrap();
            let req = format!(
                "POST /report HTTP/1.1\r\nHost: x\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            s.write_all(req.as_bytes()).await.unwrap();
            let mut out = String::new();
            s.read_to_string(&mut out).await.unwrap();
            out
        }
    };
    let r = post_report(
        r#"{"kind":"first_tile","browser":"chrome","backend":"webgpu","version":"0.1.0","ms":420}"#,
    )
    .await;
    assert!(r.starts_with("HTTP/1.1 204"), "{r}");
    assert!(!r.to_ascii_lowercase().contains("set-cookie:"), "{r}");

    let metrics = get("/metrics").await;
    assert!(metrics.contains("itaverso_ws_connections 1\n"), "{metrics}");
    assert!(metrics.contains("itaverso_ws_sent_messages_total{type=\"snapshot\"} 1\n"));
    assert!(metrics.contains("itaverso_world_entities{kind=\"aircraft\"} 0\n"));
    assert!(metrics.contains(
        "itaverso_client_load_seconds_count{mark=\"first_tile\",browser=\"chrome\",backend=\"webgpu\",version=\"0.1.0\"} 1\n"
    ), "{metrics}");

    shutdown(srv, &mut ws).await;
}

/// Graceful shutdown: the client is told (Error Closing, then close 1001) and serve() returns.
async fn shutdown(mut srv: Server, ws: &mut Ws) {
    srv.stop.take().unwrap().send(()).unwrap();
    let mut got_closing = false;
    loop {
        match timeout(Duration::from_secs(5), ws.next()).await.unwrap() {
            Some(Ok(Message::Binary(b))) => {
                if let Some(ServerBody::Error(e)) = decode_server(&b).unwrap().body {
                    got_closing |= e.code == ErrorCode::Closing;
                }
            }
            Some(Ok(Message::Close(Some(f)))) => {
                assert_eq!(u16::from(f.code), 1001);
                break;
            }
            other => panic!("expected a close frame, got {other:?}"),
        }
    }
    assert!(got_closing);
    timeout(Duration::from_secs(5), srv.task)
        .await
        .expect("serve returns after shutdown")
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn high_fanout_coalesced_broadcast_delivers_exact_filtered_deltas() {
    use itaverso_proto::live::Weather;

    let srv = start(1024).await;
    let w_id = entity_id(Kind::Weather, 1);
    srv.world.upsert(plane(A, 0.0, 0.0));
    srv.world.upsert(plane(B, 50_000.0, 0.0));

    // Connect 64 concurrent clients: 48 watching viewport A ([-1000..1000]), 16 watching viewport B
    // ([49000..51000]).
    let mut clients = Vec::with_capacity(64);
    for i in 0..64 {
        let mut ws = connect(srv.addr).await;
        if i < 48 {
            subscribe(&mut ws, -1000.0, -1000.0, 1000.0, 1000.0).await;
        } else {
            subscribe(&mut ws, 49_000.0, -1000.0, 51_000.0, 1000.0).await;
        }
        let snap = snapshot(&mut ws).await;
        assert_eq!(snap.seq, 1);
        let want = if i < 48 { [A] } else { [B] };
        assert_eq!(ids(&snap.entities), want);
        clients.push(ws);
    }

    // Multiple rapid mutations in one tick: A moves multiple times (last wins), C enters A,
    // global Weather appears (passes EVERY viewport).
    srv.world.upsert(plane(A, 5.0, 5.0));
    srv.world.upsert(plane(A, 25.0, 35.0));
    srv.world.upsert(plane(C, 200.0, 200.0));
    srv.world.upsert(Entity {
        id: w_id,
        pos: Some(Vec2 { x: 0.0, y: 0.0 }),
        heading_deg: None,
        speed_ms: None,
        altitude_m: None,
        updated_ms: 1_700_000_000_000,
        payload: Some(Payload::Weather(Box::new(Weather {
            temperature_c: Some(25.0),
            ..Weather::default()
        }))),
    });

    let mut seqs = vec![1u64; 64];
    for (idx, ws) in clients.iter_mut().enumerate() {
        let mut got = HashSet::new();
        while !got.contains(&w_id) || (idx < 48 && (!got.contains(&A) || !got.contains(&C))) {
            let d = delta(ws).await;
            seqs[idx] += 1;
            assert_eq!(d.seq, seqs[idx]);
            for e in d.upserts.iter().flatten() {
                if idx < 48 {
                    assert_ne!(e.id, B);
                    if e.id == A {
                        // Latest coalesced position (25.0, 35.0) wins if in final tick
                        assert!(e.pos.unwrap().x >= 5.0);
                    }
                } else {
                    assert!(e.id == w_id || e.id == B);
                }
                got.insert(e.id);
            }
        }
    }

    // Pure global Weather update reaches all 64 clients with sequential seqs.
    srv.world.upsert(Entity {
        id: w_id,
        pos: Some(Vec2 { x: 0.0, y: 0.0 }),
        heading_deg: None,
        speed_ms: None,
        altitude_m: None,
        updated_ms: 1_700_000_001_000,
        payload: Some(Payload::Weather(Box::new(Weather {
            temperature_c: Some(26.5),
            ..Weather::default()
        }))),
    });
    for (idx, ws) in clients.iter_mut().enumerate() {
        let d = delta(ws).await;
        seqs[idx] += 1;
        assert_eq!(d.seq, seqs[idx]);
        assert_eq!(ids(&d.upserts), [w_id]);
    }

    // Graceful shutdown notifies every client.
    srv.stop.unwrap().send(()).unwrap();
    for ws in &mut clients {
        let mut got_closing = false;
        loop {
            match timeout(Duration::from_secs(5), ws.next()).await.unwrap() {
                Some(Ok(Message::Binary(b))) => {
                    if let Some(ServerBody::Error(e)) = decode_server(&b).unwrap().body {
                        got_closing |= e.code == ErrorCode::Closing;
                    }
                }
                Some(Ok(Message::Close(Some(f)))) => {
                    assert_eq!(u16::from(f.code), 1001);
                    break;
                }
                other => panic!("expected close frame, got {other:?}"),
            }
        }
        assert!(got_closing);
    }
    timeout(Duration::from_secs(5), srv.task)
        .await
        .expect("serve returns after shutdown")
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn connection_limit_returns_503_and_recovers_on_close() {
    let mut srv = start_with_config(
        64,
        Config {
            tick: Duration::from_millis(20),
            heartbeat: Duration::from_secs(60),
            max_connections: 2,
            ..Config::default()
        },
    )
    .await;

    let mut ws1 = connect(srv.addr).await;
    let mut ws2 = connect(srv.addr).await;
    subscribe(&mut ws1, 0.0, 0.0, 100.0, 100.0).await;
    subscribe(&mut ws2, 0.0, 0.0, 100.0, 100.0).await;
    let _ = snapshot(&mut ws1).await;
    let _ = snapshot(&mut ws2).await;

    // 3rd connection must be rejected with 503 Service Unavailable.
    let err = connect_async(format!("ws://{}/ws", srv.addr))
        .await
        .unwrap_err();
    assert!(err.to_string().contains("503"), "expected 503, got {err}");

    // Closing one connection frees its semaphore permit so a new client can connect.
    let _ = ws2.close(None).await;
    drop(ws2);
    let mut ws3 = None;
    for _ in 0..40 {
        if let Ok((s, _)) = connect_async(format!("ws://{}/ws", srv.addr)).await {
            ws3 = Some(s);
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let mut ws3 = ws3.expect("permit released after ws2 closed");
    subscribe(&mut ws3, 0.0, 0.0, 100.0, 100.0).await;
    let _ = snapshot(&mut ws3).await;

    srv.stop.take().unwrap().send(()).unwrap();
    for ws in [&mut ws1, &mut ws3] {
        let _ = ws.close(None).await;
    }
    timeout(Duration::from_secs(5), srv.task)
        .await
        .expect("serve returns after shutdown")
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn repeated_bad_frames_disconnect_session() {
    let mut srv = start(64).await;
    let mut ws = connect(srv.addr).await;

    let max_bad = SessionConfig::default().max_consecutive_bad_frames;
    for _ in 0..max_bad {
        ws.send(Message::Binary(vec![1, 2, 3].into()))
            .await
            .unwrap();
        match next(&mut ws).await {
            ServerBody::Error(e) => assert_eq!(e.code, ErrorCode::BadMessage),
            other => panic!("expected BadMessage, got {other:?}"),
        }
    }

    // After 16 consecutive invalid frames, the server closes the connection.
    let closed = timeout(Duration::from_secs(2), ws.next())
        .await
        .expect("disconnect within 2 s");
    assert!(
        matches!(closed, None | Some(Ok(Message::Close(_))) | Some(Err(_))),
        "expected closed socket, got {closed:?}"
    );

    srv.stop.take().unwrap().send(()).unwrap();
    timeout(Duration::from_secs(5), srv.task)
        .await
        .expect("serve returns")
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn subscribe_flood_is_rate_limited_without_breaking_session() {
    let mut srv = start_with_config(
        64,
        Config {
            tick: Duration::from_millis(20),
            heartbeat: Duration::from_secs(60),
            session: SessionConfig {
                subscribe_burst: 4,
                subscribe_refill_per_sec: 0.0,
                ..SessionConfig::default()
            },
            ..Config::default()
        },
    )
    .await;
    let mut ws = connect(srv.addr).await;

    // Send 12 rapid Subscribes (burst is 4, refill is 0) followed by a Ping sentinel.
    for i in 0..12 {
        let x = (i as f32) * 10.0;
        subscribe(&mut ws, x, 0.0, x + 100.0, 100.0).await;
    }
    send(&mut ws, ClientBody::Ping(Box::new(Ping { nonce: 4242 }))).await;

    let mut snaps = 0usize;
    loop {
        match next(&mut ws).await {
            ServerBody::Snapshot(_) => snaps += 1,
            ServerBody::Heartbeat(h) if h.nonce == Some(4242) => break,
            other => panic!("unexpected message {other:?}"),
        }
    }
    assert_eq!(snaps, 4, "burst=4 must drop excess Subscribes");

    srv.stop.take().unwrap().send(()).unwrap();
    let _ = ws.close(None).await;
    timeout(Duration::from_secs(5), srv.task)
        .await
        .expect("serve returns")
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn subscribe_timeout_and_idle_timeout_disconnect_silent_clients() {
    let mut srv = start_with_config(
        64,
        Config {
            tick: Duration::from_millis(20),
            heartbeat: Duration::from_secs(60),
            session: SessionConfig {
                subscribe_timeout: Duration::from_millis(120),
                idle_timeout: Duration::from_millis(200),
                ..SessionConfig::default()
            },
            ..Config::default()
        },
    )
    .await;

    // 1. Unsubscribed client is disconnected after subscribe_timeout.
    let mut ws_unsub = connect(srv.addr).await;
    let res = timeout(Duration::from_secs(2), ws_unsub.next())
        .await
        .expect("unsubscribed client disconnects");
    assert!(
        matches!(res, None | Some(Ok(Message::Close(_))) | Some(Err(_))),
        "expected close, got {res:?}"
    );

    // 2. Subscribed client that stops reading/responding is disconnected after idle_timeout.
    let mut ws_idle = connect(srv.addr).await;
    subscribe(&mut ws_idle, 0.0, 0.0, 100.0, 100.0).await;
    let _ = snapshot(&mut ws_idle).await;
    // Sleep past idle_timeout without driving ws_idle (so tungstenite never sends Pong).
    tokio::time::sleep(Duration::from_millis(350)).await;
    let mut closed = false;
    for _ in 0..8 {
        match timeout(Duration::from_millis(500), ws_idle.next()).await {
            Ok(Some(Ok(Message::Ping(_)))) => continue,
            Ok(None | Some(Ok(Message::Close(_))) | Some(Err(_))) => {
                closed = true;
                break;
            }
            other => panic!("unexpected after idle_timeout: {other:?}"),
        }
    }
    assert!(closed, "idle client must be closed after idle_timeout");

    srv.stop.take().unwrap().send(()).unwrap();
    timeout(Duration::from_secs(5), srv.task)
        .await
        .expect("serve returns")
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn slowloris_incomplete_http_headers_time_out() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let mut srv = start_with_config(
        64,
        Config {
            http_header_timeout: Duration::from_millis(150),
            ..Config::default()
        },
    )
    .await;

    let mut s = TcpStream::connect(srv.addr).await.unwrap();
    // Send partial HTTP headers and stall forever.
    s.write_all(b"GET /healthz HTTP/1.1\r\nHost: slow")
        .await
        .unwrap();
    let mut buf = [0u8; 64];
    let n = timeout(Duration::from_secs(2), s.read(&mut buf))
        .await
        .expect("slowloris connection must be dropped promptly")
        .unwrap_or(0);
    assert_eq!(n, 0, "expected EOF on timed-out incomplete headers");

    srv.stop.take().unwrap().send(()).unwrap();
    timeout(Duration::from_secs(5), srv.task)
        .await
        .expect("serve returns")
        .unwrap()
        .unwrap();
}
