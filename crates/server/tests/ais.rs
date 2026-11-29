//! The AIS feed against a local fake aisstream.io that behaves as the #20 survey saw the real
//! one: it accepts the WebSocket, takes the subscription, then drops the connection ~0.8 s later
//! with no close frame. The server must stay healthy and the other feeds unaffected.

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering::SeqCst},
    },
    time::Duration,
};

use futures_util::{SinkExt, StreamExt};
use itaverso_proto::{Kind, entity_id};
use itaverso_server::{AppState, Config, adsb, ais, viewport::Area, world::World};
use tokio::{net::TcpListener, sync::oneshot, time::Instant};
use tokio_tungstenite::tungstenite::{
    Message,
    handshake::server::{Request, Response},
};

const KEY: &str = "test-key-0000000000000000000000000000000";
const DROP_AFTER: Duration = Duration::from_millis(800);
const SHIP: &str = r#"{"Message":{"PositionReport":{"Cog":90,"Latitude":-24.0,"Longitude":-46.3,"NavigationalStatus":1,"Sog":0.1,"TrueHeading":511,"UserID":710000001,"Valid":true}},"MessageType":"PositionReport","MetaData":{"MMSI":710000001,"ShipName":"NAVIO TESTE"}}"#;

/// What the fake server saw.
#[derive(Default)]
struct Seen {
    connections: AtomicUsize,
    open: AtomicUsize,
    max_open: AtomicUsize,
    /// Per connection: time from the upgrade to the subscription.
    subscribe_after: Mutex<Vec<Duration>>,
    subscriptions: Mutex<Vec<String>>,
    extensions: Mutex<Vec<String>>,
}

/// A fake aisstream on an ephemeral port. `first_frame` is sent on the first connection only.
async fn fake_aisstream(first_frame: Option<&'static str>) -> (String, Arc<Seen>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/v0/stream", listener.local_addr().unwrap());
    let seen = Arc::new(Seen::default());
    let s = seen.clone();
    tokio::spawn(async move {
        loop {
            let (tcp, _) = listener.accept().await.unwrap();
            let s = s.clone();
            tokio::spawn(async move {
                let n = s.connections.fetch_add(1, SeqCst);
                let open = s.open.fetch_add(1, SeqCst) + 1;
                s.max_open.fetch_max(open, SeqCst);
                let ext = s.clone();
                #[allow(clippy::result_large_err)] // tungstenite's callback signature
                let ws = tokio_tungstenite::accept_hdr_async(
                    tcp,
                    move |req: &Request, resp: Response| {
                        let v = req
                            .headers()
                            .get("sec-websocket-extensions")
                            .and_then(|v| v.to_str().ok())
                            .unwrap_or("")
                            .to_owned();
                        ext.extensions.lock().unwrap().push(v);
                        Ok(resp)
                    },
                )
                .await;
                if let Ok(mut ws) = ws {
                    let upgraded = Instant::now();
                    if let Ok(Some(Ok(Message::Text(sub)))) =
                        tokio::time::timeout(Duration::from_secs(5), ws.next()).await
                    {
                        s.subscribe_after.lock().unwrap().push(upgraded.elapsed());
                        s.subscriptions.lock().unwrap().push(sub.to_string());
                        if let (0, Some(f)) = (n, first_frame) {
                            let _ = ws.send(Message::Text(f.into())).await;
                        }
                        tokio::time::sleep(DROP_AFTER).await;
                    }
                    // Dropped without a close frame (code 1006 on the client side).
                    drop(ws);
                }
                s.open.fetch_sub(1, SeqCst);
            });
        }
    });
    (url, seen)
}

fn fast(url: String) -> ais::Settings {
    ais::Settings {
        url,
        backoff_start: Duration::from_millis(50),
        backoff_cap: Duration::from_millis(200),
        stable_after: Duration::from_secs(60),
        connect_timeout: Duration::from_secs(5),
        idle_timeout: Duration::from_secs(30),
        expire_every: Duration::from_millis(100),
    }
}

struct Server {
    addr: std::net::SocketAddr,
    state: AppState,
    stop: oneshot::Sender<()>,
}

async fn start_server(world: Arc<World>) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let state = AppState::new(world, Config::default());
    let (stop, stopped) = oneshot::channel();
    tokio::spawn(itaverso_server::serve(listener, state.clone(), async {
        let _ = stopped.await;
    }));
    Server { addr, state, stop }
}

async fn get(addr: std::net::SocketAddr, path: &str) -> (u16, String) {
    let resp = reqwest::get(format!("http://{addr}{path}")).await.unwrap();
    (resp.status().as_u16(), resp.text().await.unwrap())
}

fn metric(text: &str, line_start: &str) -> u64 {
    text.lines()
        .find_map(|l| l.strip_prefix(line_start)?.trim().parse().ok())
        .unwrap_or_else(|| panic!("no {line_start} in\n{text}"))
}

fn ids(world: &World) -> Vec<u64> {
    let all = Area {
        rect: itaverso_proto::live::Rect {
            min_x: f32::MIN,
            min_y: f32::MIN,
            max_x: f32::MAX,
            max_y: f32::MAX,
        },
    };
    world.snapshot(&all).0.iter().map(|e| e.id).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn dropping_feed_keeps_the_server_healthy_and_other_feeds_running() {
    let (url, seen) = fake_aisstream(None).await;
    let world = Arc::new(World::new(4096));
    let server = start_server(world.clone()).await;
    let state = server.state.clone();

    let feed = state.metrics.feeds.register(ais::FEED_NAME);
    let ais_task = tokio::spawn(ais::run_with(
        world.clone(),
        state.ais.clone(),
        feed,
        ais::ApiKey::new(KEY).unwrap(),
        fast(url),
        state.shutdown_rx(),
    ));
    // ADS-B runs next to it on a canned answer, as if a viewer were connected.
    let sample = include_str!("../../../docs/research/adsb/adsb-sample.jsonl")
        .lines()
        .next()
        .unwrap()
        .to_owned();
    let polls = Arc::new(AtomicUsize::new(0));
    let p = polls.clone();
    tokio::spawn(adsb::run_with(
        world.clone(),
        state.adsb.clone(),
        state.metrics.feeds.register(adsb::FEED_NAME),
        || 1,
        state.shutdown_rx(),
        move |_| {
            p.fetch_add(1, SeqCst);
            // The sample's `now` is in the past; rewrite it so its positions are fresh.
            let body = sample.clone();
            async move {
                let mut v: serde_json::Value = serde_json::from_str(&body).unwrap();
                v["now"] = serde_json::json!(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_millis() as f64
                );
                Ok(v.to_string())
            }
        },
    ));

    // ~0.8 s per connection plus 50/100/200 ms waits: at least 3 connections in 4 s.
    tokio::time::sleep(Duration::from_secs(4)).await;

    let conns = seen.connections.load(SeqCst);
    assert!(conns >= 3, "only {conns} connections");
    assert_eq!(
        seen.max_open.load(SeqCst),
        1,
        "more than one connection at a time"
    );
    for d in seen.subscribe_after.lock().unwrap().iter() {
        assert!(*d < Duration::from_secs(3), "subscription after {d:?}");
    }
    for ext in seen.extensions.lock().unwrap().iter() {
        assert!(
            ext.contains("permessage-deflate"),
            "extensions offered: {ext:?}"
        );
    }
    for sub in seen.subscriptions.lock().unwrap().iter() {
        let v: serde_json::Value = serde_json::from_str(sub).unwrap();
        assert_eq!(v["APIKey"], KEY);
        assert_eq!(v["FilterMessageTypes"].as_array().unwrap().len(), 5);
    }

    // The server answers, ADS-B keeps polling and its aircraft are in the world.
    assert_eq!(get(server.addr, "/healthz").await, (200, "ok".to_owned()));
    let (status, text) = get(server.addr, "/metrics").await;
    assert_eq!(status, 200);
    assert!(polls.load(SeqCst) >= 1);
    assert!(metric(&text, "itaverso_world_entities{kind=\"aircraft\"}") > 0);
    assert_eq!(metric(&text, "itaverso_world_entities{kind=\"vessel\"}"), 0);
    assert_eq!(metric(&text, "itaverso_ais_enabled"), 1);
    assert!(metric(&text, "itaverso_ais_reconnects_total") >= 2);
    assert!(metric(&text, "itaverso_ais_consecutive_failures") >= 2);
    assert_eq!(metric(&text, "itaverso_ais_messages_total"), 0);
    assert!(metric(&text, "itaverso_feed_errors_total{feed=\"aisstream\"}") >= 2);
    // One `itaverso_feed_up` per running feed: AIS down (no data), ADS-B up.
    assert_eq!(metric(&text, "itaverso_feed_up{feed=\"aisstream\"}"), 0);
    assert_eq!(metric(&text, "itaverso_feed_up{feed=\"adsb\"}"), 1);
    assert_eq!(text.matches("\nitaverso_feed_up{").count(), 2);
    assert_eq!(
        metric(&text, "itaverso_feed_requests_total{feed=\"aisstream\"}"),
        conns as u64
    );
    // The key never reaches /metrics.
    assert!(!text.contains(KEY));

    // Shutdown stops the AIS loop promptly, even mid-backoff or mid-connection.
    server.stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(3), ais_task)
        .await
        .expect("ais task did not stop")
        .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn last_known_position_survives_reconnects() {
    let (url, seen) = fake_aisstream(Some(SHIP)).await;
    let world = Arc::new(World::new(4096));
    let state = AppState::new(world.clone(), Config::default());
    let (tx, rx) = tokio::sync::watch::channel(false);
    let feed = state.metrics.feeds.register(ais::FEED_NAME);
    let task = tokio::spawn(ais::run_with(
        world.clone(),
        state.ais.clone(),
        feed,
        ais::ApiKey::new(KEY).unwrap(),
        fast(url),
        rx,
    ));
    tokio::time::sleep(Duration::from_secs(3)).await;
    // Only the first connection sent the ship; later ones gave nothing, and it is still there.
    assert!(seen.connections.load(SeqCst) >= 2);
    let ship = entity_id(Kind::Vessel, 710_000_001);
    assert_eq!(ids(&world), vec![ship]);
    assert_eq!(state.ais.messages_total.load(SeqCst), 1);
    assert_eq!(state.ais.vessels.load(SeqCst), 1);
    assert!(state.ais.last_message_ms.load(SeqCst) > 0);
    // One message and 0.8 s is not a healthy connection: the backoff still grows.
    assert!(state.ais.consecutive_failures.load(SeqCst) >= 2);
    tx.send(true).unwrap();
    tokio::time::timeout(Duration::from_secs(3), task)
        .await
        .unwrap()
        .unwrap();
}
