//! Minimal Prometheus counters, rendered by hand as text exposition format 0.0.4 (no client
//! library: a handful of atomics is all #50 needs; #55 owns the full observability story).

use std::{
    fmt::Write as _,
    sync::atomic::{AtomicI64, AtomicU64, Ordering::Relaxed},
};

use itaverso_proto::Kind;

use crate::{feed::Feeds, report::ClientReports, world::World};

/// Server→client message types, as the `type` label.
#[derive(Clone, Copy, Debug)]
pub enum Sent {
    Snapshot = 0,
    Delta = 1,
    Heartbeat = 2,
    Error = 3,
}

const SENT_LABELS: [&str; 4] = ["snapshot", "delta", "heartbeat", "error"];

#[derive(Default)]
pub struct Metrics {
    pub connections_open: AtomicI64,
    pub connections_total: AtomicU64,
    pub rejected_origin_total: AtomicU64,
    pub rejected_capacity_total: AtomicU64,
    pub rate_limited_total: AtomicU64,
    pub resyncs_total: AtomicU64,
    pub bad_client_messages_total: AtomicU64,
    sent_messages: [AtomicU64; 4],
    sent_bytes: [AtomicU64; 4],
    /// Upstream feeds (ingestors) register here; rendered as `itaverso_feed_*`.
    pub feeds: Feeds,
    /// Anonymous client error counters and load-timing histograms (`POST /report`, #73).
    pub reports: ClientReports,
}

impl Metrics {
    pub fn sent(&self, kind: Sent, bytes: usize) {
        self.sent_messages[kind as usize].fetch_add(1, Relaxed);
        self.sent_bytes[kind as usize].fetch_add(bytes as u64, Relaxed);
    }

    pub fn render(&self, world: &World) -> String {
        let mut s = String::with_capacity(4096);
        let mut metric = |name: &str, kind: &str, help: &str, rows: &[(String, u64)]| {
            let _ = writeln!(s, "# HELP {name} {help}\n# TYPE {name} {kind}");
            for (labels, v) in rows {
                let _ = writeln!(s, "{name}{labels} {v}");
            }
        };
        let one = |v: u64| [(String::new(), v)];
        metric(
            "itaverso_ws_connections",
            "gauge",
            "Open WebSocket sessions.",
            &one(self.connections_open.load(Relaxed).max(0) as u64),
        );
        metric(
            "itaverso_ws_connections_total",
            "counter",
            "WebSocket sessions accepted.",
            &one(self.connections_total.load(Relaxed)),
        );
        metric(
            "itaverso_ws_rejected_origin_total",
            "counter",
            "WebSocket upgrades refused because of the Origin header.",
            &one(self.rejected_origin_total.load(Relaxed)),
        );
        metric(
            "itaverso_ws_rejected_capacity_total",
            "counter",
            "WebSocket upgrades refused because max_connections was reached.",
            &one(self.rejected_capacity_total.load(Relaxed)),
        );
        metric(
            "itaverso_ws_rate_limited_total",
            "counter",
            "Client WebSocket frames dropped by per-session rate limits.",
            &one(self.rate_limited_total.load(Relaxed)),
        );
        metric(
            "itaverso_ws_resyncs_total",
            "counter",
            "Snapshots sent because a session fell behind the change stream.",
            &one(self.resyncs_total.load(Relaxed)),
        );
        metric(
            "itaverso_ws_bad_client_messages_total",
            "counter",
            "Client frames that were not a valid ClientMessage.",
            &one(self.bad_client_messages_total.load(Relaxed)),
        );
        let by_type = |arr: &[AtomicU64; 4]| -> Vec<(String, u64)> {
            SENT_LABELS
                .iter()
                .zip(arr)
                .map(|(l, v)| (format!("{{type=\"{l}\"}}"), v.load(Relaxed)))
                .collect()
        };
        metric(
            "itaverso_ws_sent_messages_total",
            "counter",
            "Server messages sent, by type.",
            &by_type(&self.sent_messages),
        );
        metric(
            "itaverso_ws_sent_bytes_total",
            "counter",
            "Server message bytes sent (FlatBuffers payload), by type.",
            &by_type(&self.sent_bytes),
        );
        let entities: Vec<_> = world
            .counts()
            .iter()
            .map(|(k, n)| {
                let l = match k {
                    Kind::Vessel => "vessel",
                    Kind::Aircraft => "aircraft",
                    Kind::Weather => "weather",
                    Kind::Car => "car",
                    Kind::Bus => "bus",
                };
                (format!("{{kind=\"{l}\"}}"), *n as u64)
            })
            .collect();
        metric(
            "itaverso_world_entities",
            "gauge",
            "Entities in the world state, by kind.",
            &entities,
        );
        self.feeds.render(&mut s);
        self.reports.render(&mut s);
        s
    }
}
