# itaverso-server

The live data server of Phase 3 (epic #49, this skeleton is #50). It keeps an in-memory world of
live entities (ships, aircraft, weather/tide) and pushes them to viewers over one WebSocket per
viewer, in a compact binary FlatBuffers protocol.

Ingestors are not here yet: AIS #51, ADS-B #52 and weather/tides #53 will write into
`World::upsert` / `World::remove`. Until then, `--demo` runs a fake feed.

## Run

```sh
cargo run -p itaverso-server -- --demo      # fake feed, ws://127.0.0.1:8080/ws
cargo run -p itaverso-server                # empty world
cargo run -p itaverso-server -- --help
```

| Variable | Default | What |
|---|---|---|
| `ITAVERSO_ADDR` | `127.0.0.1:8080` | Listen address. Use `0.0.0.0:8080` in a container |
| `ITAVERSO_ALLOWED_ORIGINS` | `https://jonathanperis.dev,http://localhost,http://127.0.0.1` | Browser origins allowed on `/ws` and by CORS, comma separated. An entry without a port matches any port |
| `RUST_LOG` | `info` | Log filter (`tracing-subscriber` syntax) |

Ctrl-C or SIGTERM stops accepting connections, sends every session an `Error { Closing }` and a
close frame with code 1001 (going away), waits up to 5 s for them, and exits.

The server never calls an external service; the demo feed is computed locally.

## Endpoints

| Path | What |
|---|---|
| `GET /healthz` | `200 ok` |
| `GET /metrics` | Prometheus text: open / total sessions, refused origins, resyncs, bad client frames, messages and bytes sent per type, entities per kind |
| `GET /ws` | WebSocket upgrade. A browser `Origin` not in the allow list gets `403`. A missing `Origin` (CLI tools) is accepted |

## Protocol

The schema is [`crates/proto/schema/live.fbs`](../proto/schema/live.fbs); the Rust code is
generated from it at build time (crate `itaverso-proto`, shared with the viewer and built for
wasm32). Every WebSocket **binary** frame holds exactly one finished FlatBuffer: a
`ClientMessage` from the viewer, a `ServerMessage` from the server. Text frames are answered with
an `Error`.

### Coordinates

Positions are **canvas px** of [`docs/grid.md`](../../docs/grid.md): the deepest pyramid level
(0.25 m per px), origin at the Igreja Matriz, x to the right, y down the screen. The server
projects each entity's **ground point** (height 0) with `itaverso_shared::grid::lonlat_to_px`
(`itaverso_proto::pos_from_lonlat`). Altitude travels separately in `altitude_m`; a viewer that
draws an aircraft above its ground track shifts it up the screen by
`altitude_m / 0.25 × sin 45°` px (2.83 px per metre). Headings are degrees clockwise from true
north and speeds m/s, as the sources give them.

To go from pyramid px (what the viewer's camera uses) to canvas px, subtract
`itaverso_shared::pyramid::MATRIZ_PYRAMID_PX`.

### Messages

| Direction | Message | Fields | When |
|---|---|---|---|
| client → server | `Subscribe` | `viewport` (canvas px rect), `zoom` (pyramid level, fractional) | On connect and whenever the view moves. Replaces the previous subscription |
| client → server | `Ping` | `nonce` | Any time |
| server → client | `Snapshot` | `seq`, `area` (the filter rect actually used), `entities` | Answer to every `Subscribe`, and after a resync |
| server → client | `Delta` | `seq`, `upserts` (full entities), `removals` (ids) | At most once per tick (200 ms), only when something changed for this client |
| server → client | `Heartbeat` | `server_time_ms`, `nonce` (when answering a `Ping`), `protocol_version` | Answer to `Ping`; otherwise after 15 s without any other message |
| server → client | `Error` | `code` (`BadMessage`, `BadViewport`, `Closing`), `message` | Bad input (the session stays open), or shutdown (the socket closes next) |

An `Entity` has a stable `id` (kind in the top byte, the source id such as the MMSI or ICAO
address in the low 56 bits: `itaverso_proto::entity_id`), `pos`, optional `heading_deg`,
`speed_ms` and `altitude_m`, `updated_ms` (Unix ms of the source report) and a `payload`:
`Vessel` (MMSI, name, AIS ship type and navigational status), `Aircraft` (ICAO address,
callsign, type designator for sprite selection, on ground) or `Weather` (temperature, wind,
cloud cover, rain, wave height, sea level vs MSL, day/night; every field optional).

### Session rules

1. Before the first `Subscribe` the server sends only `Heartbeat`s (answers to `Ping`, and the
   15 s keep-alive) and `Error`s.
2. `Subscribe` is answered with a `Snapshot` of everything inside the viewport grown by a
   margin of 10 % of its larger side (at least 256 px) on each side, so entities just off screen
   are already there when the user pans. `Snapshot.area` is that grown rect. A viewport that is
   empty, inverted, not finite or wider than 200,000 px gets `Error { BadViewport }`.
3. A `Snapshot` **replaces** the client's state. After it, `Delta`s bring it up to date:
   `upserts` are entities that entered the area or changed (full state, not patches),
   `removals` are ids the client holds that left the area or the world. An entity outside the
   area is never sent, and the client is never told about removing something it does not have.
4. Several changes to one entity within a tick are coalesced: the client gets only the latest.
5. `seq` counts this connection's `Snapshot`s and `Delta`s: every one is the previous + 1.
6. Weather/tide entities are global (one value for the whole town): they are sent whatever the
   viewport.
7. **Backpressure.** World changes reach each session through a bounded channel (4,096
   changes). A client that cannot keep up (slow network, so the session blocks on sending and the
   channel overflows) does not get a growing backlog: the server drops what it missed and sends
   a fresh `Snapshot` (`itaverso_ws_resyncs_total`). A send stuck for 10 s closes the
   connection.

### Compatibility

Only append fields at the end of a table; never reorder, retype or remove them. A breaking
change bumps `itaverso_proto::PROTOCOL_VERSION` (sent in every `Heartbeat`).

## Code

| File | What |
|---|---|
| `src/world.rs` | Entity map + change broadcast; snapshot and subscribe under one lock, so nothing is missed or doubled |
| `src/viewport.rs` | Subscription validation, margin and the filter |
| `src/coalesce.rs` | Per-tick delta: latest change per id, filtered, with the set of ids the client holds |
| `src/session.rs` | One WebSocket: the select loop (client frames, world changes, tick, shutdown) |
| `src/demo.rs` | `--demo` paths (pure functions of time) |
| `src/metrics.rs` | Counters and the Prometheus text |
| `tests/ws.rs` | End-to-end tests on an ephemeral port with a real WebSocket client |

Hosting is #30; full observability (logs, feed health) is #55.
