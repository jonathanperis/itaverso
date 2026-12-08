# itaverso-server

The live data server of Phase 3 (epic #49, this skeleton is #50). It keeps an in-memory world of
live entities (ships, aircraft, weather/tide) and pushes them to viewers over one WebSocket per
viewer, in a compact binary FlatBuffers protocol.

Ingestors write into `World::upsert` / `World::remove`. AIS (#51, ships from aisstream.io),
ADS-B (#52, aircraft from adsb.fi), weather / sea state / tide (#53, Open-Meteo) and the
satellite cloud mask (#54, GOES-East via NASA GIBS) are here.
`--demo` runs a fake feed instead of the live ones.

## Run

```sh
cargo run -p itaverso-server -- --demo      # fake feed, ws://127.0.0.1:8080/ws
cargo run -p itaverso-server                # live feeds (ADS-B polls only while a viewer is connected)
cargo run -p itaverso-server -- --help
```

| Variable | Default | What |
|---|---|---|
| `ITAVERSO_ADDR` | `127.0.0.1:8080` | Listen address. Use `0.0.0.0:8080` in a container |
| `ITAVERSO_ALLOWED_ORIGINS` | `https://jonathanperis.dev,http://localhost,http://127.0.0.1` | Browser origins allowed on `/ws` and by CORS, comma separated. An entry without a port matches any port |
| `ITAVERSO_ADSB` | on | `off` (or `0`, `false`, `no`) disables the ADS-B feed |
| `ITAVERSO_AIS` | on | `off` (or `0`, `false`, `no`) disables the AIS feed |
| `AISSTREAM_API_KEY` | unset | aisstream.io key. Without it the AIS feed stays off (one info log line). Never logged |
| `ITAVERSO_WEATHER` | `on` | `off` disables the Open-Meteo weather feed (it never runs with `--demo`) |
| `ITAVERSO_CLOUDS` | on | `off` (or `0`, `false`, `no`) disables the NASA GIBS cloud mask feed (it never runs with `--demo`, which sends a fake mask) |
| `ITAVERSO_BUSES` | on | `off` (or `0`, `false`, `no`) disables the scheduled bus feed (`ARTESP` intercity + municipal schedules; runs under `--demo` too) |
| `ITAVERSO_BUSES_TIME` | unset | Fixed RFC 3339 / ISO-8601 timestamp or Unix s for scheduled buses (used by smoke tests and schedule checks) |
| `ITAVERSO_LOG_FORMAT` | `text` | `json` writes one JSON object per log line (fields flattened), for production; anything else but `text` exits with code 2 |
| `RUST_LOG` | `info` | Log filter (`tracing-subscriber` syntax) |

Ctrl-C or SIGTERM stops accepting connections, sends every session an `Error { Closing }` and a
close frame with code 1001 (going away), waits up to 5 s for them, and exits.

The demo feed is computed locally and makes no network request. The AIS feed keeps one
WebSocket to aisstream.io open (when a key is set); the ADS-B feed calls adsb.fi (see below), and
only while at least one viewer is connected; the weather feed calls Open-Meteo every 15 min; the
clouds feed calls NASA GIBS every 10 min (4 small requests).

## AIS feed (`src/ais.rs`, #51)

| Item | Value |
|---|---|
| Source | One server-side WebSocket to `wss://stream.aisstream.io/v0/stream` (browsers may not connect), permessage-deflate on (aisstream limits bandwidth on uncompressed connections). Key from `AISSTREAM_API_KEY` only |
| Subscription | Sent as the first frame, right after the upgrade (aisstream wants it within 3 s): box −24.45…−23.85, −47.15…−46.10 (Peruíbe → Santos/Guarujá), types `PositionReport`, `StandardClassBPositionReport`, `ExtendedClassBPositionReport`, `ShipStaticData`, `StaticDataReport` |
| Mapping | `UserID` → MMSI and id `entity_id(Vessel, mmsi)`; latitude/longitude → `pos` (lat 91 / lon 181 dropped); SOG kt → m/s (102.3 = n/a); true heading, else COG → `heading_deg` (511 / 360 = n/a); navigational status (class A; 15 for class B); name and ship type from `ShipStaticData`, message 24 parts A/B and extended class B, merged per MMSI (aisstream's `MetaData.ShipName` until then). `updated_ms` is the reception time |
| Expiry | Last known positions are kept across reconnects (aisstream has no replay). A vessel is removed 30 min after its last position report, 6 h if at anchor (status 1) or moored (5) |
| Reconnects | One connection at a time (aisstream allows 3 per IP). After a connection ends: 5 s, doubling per failed connection to 5 min. A connection is healthy (resets the doubling) only if it delivered data and stayed open 60 s. A connection silent for 10 min is replaced |

Feed state is in `/metrics` as `itaverso_ais_*` (enabled, connected, connection attempts,
reconnects, consecutive failures, current backoff, last message time, messages, vessels) and as
`itaverso_feed_*{feed="aisstream"}` (one request per connection attempt, one success per
message, one error per failed connection; see [Feed health](#feed-health-srcfeedrs-55)).

The #20 survey (`docs/research/ais.md`) found aisstream dropping every connection ~0.8 s after
the subscription with no data. With that behaviour the feed settles at one attempt every 5 min,
holds no vessels and leaves the rest of the server alone (`tests/ais.rs` checks this against a
local fake). aisstream.io states no data licence; the About-sheet credit ("Navios:
aisstream.io") is added with the ship layer (#57).

## ADS-B feed (`src/adsb.rs`, #52)

| Item | Value |
|---|---|
| Source | `GET https://opendata.adsb.fi/api/v3/lat/-24.18321/lon/-46.78859/dist/25`: every aircraft within 25 NM of the Igreja Matriz (the map box reaches ~21 NM at its corners). No key |
| Fallback | `https://api.adsb.lol/v2/point/{lat}/{lon}/{nm}` (same readsb JSON), used once adsb.fi has been failing for more than 10 min; adsb.fi is retried every 10 min and takes over again on success |
| Rate | One request every 12 s, **only while at least one WebSocket session is open**; none at all otherwise (≤ 300 requests per viewer-hour; adsb.fi allows 1/s) |
| Errors | Any failure (429, 5xx, other 4xx, network, bad body) backs that source off: 60 s, doubling to 10 min |
| User-Agent | `itaverso-server/<version> (live map of Itanhaem; +https://github.com/jonathanperis/itaverso)` |
| Mapping | `hex` → ICAO address and id (`~` non-ICAO addresses get bit 24), `flight` → callsign, `t` → type designator, `alt_baro` ft → `altitude_m` (`"ground"` or `ground: true` → on ground, no altitude), `gs` kt → m/s, `track` → heading, `now − seen_pos` → `updated_ms` |
| Staleness | Positions with `seen_pos` > 60 s are dropped; an aircraft is removed 60 s after its last fresh position (also while paused) |

Feed state is in `/metrics` as `itaverso_adsb_*`: enabled, polling, the current source,
requests by source and outcome, aircraft held, aircraft in the last answer, last success time
and the adsb.fi backoff; and as `itaverso_feed_*{feed="adsb"}` (both sources together).

adsb.fi data is for personal, non-commercial use and must be credited ("Aviões: adsb.fi" with a
link to https://adsb.fi, plus adsb.lol if the fallback is used); the credit goes in the About
sheet with the plane layer (#58).

## Weather, sea state, tide feed (`src/weather.rs`, #53)


`src/weather.rs` keeps one global `Weather` entity (id `entity_id(Weather, 1)`, at the town
centre; it passes every viewport) from [Open-Meteo](https://open-meteo.com/), as recommended by
the survey [`docs/research/weather-marine-tides.md`](../../docs/research/weather-marine-tides.md).
Every 15 min it makes one Forecast call (town, −24.183, −46.789: temperature, wind, cloud cover,
precipitation, visibility) and one Marine call (offshore, −24.22, −46.78, `cell_selection=sea`: wave height,
sea level vs MSL): about 200 calls a day of the free 10,000, no key.

- Units: wind km/h → m/s, precipitation mm per 15 min → mm/h. A missing, null or
  unexpected-unit field is sent as null.
- A failed call is retried once after 60 s. If both tries fail the previous values stay (the
  entity is not touched); a source's values older than 3 h are sent as null.
- `is_day` comes from the local NOAA solar formula in `itaverso_shared::sun` (also used by the
  viewer for #59), not from the API.
- Feed health is on `/metrics` as `itaverso_feed_*{feed="open_meteo_forecast"|"open_meteo_marine"}`
  (see [Feed health](#feed-health-srcfeedrs-55)).

Data: Open-Meteo.com (CC BY 4.0); waves and sea level generated using E.U. Copernicus Marine
Service information. The sea level is modelled (tide + surge) and **not for navigation**; label
it so wherever it is shown. The free tier is non-commercial only (#72).

## Clouds feed (`src/clouds.rs`, #54)

Adds a coarse cloud / fog mask to the same `Weather` entity (field `clouds`, a `CloudMask`), from
GOES-East (GOES-19) imagery that [NASA GIBS](https://www.earthdata.nasa.gov/engage/open-data-services-software/earthdata-developer-portal/gibs-api)
serves for free with no key, as recommended by the survey
[`docs/research/clouds-gibs.md`](../../docs/research/clouds-gibs.md) (#23). The server fetches,
not the browser: one fetch per 10 min serves every viewer, and GIBS sees one client.

| Item | Value |
|---|---|
| Layers | `GOES-East_ABI_Band13_Clean_Infrared` (10.3 µm, 2 km, day and night: the main source) and `GOES-East_ABI_GeoColor` (1 km: a low-cloud / fog hint, often older) |
| Every 10 min, per layer | One WMTS `DescribeDomains` (EPSG:4326, last 3 h of image times), then at most one WMS `GetMap` crop of the box −24.35…−23.95, −47.10…−46.55 at 50 × 40 px (0.5–5 KB) with an explicit `TIME`. At most 2 × 144 crops a day |
| Which time | The newest listed time that is newer than the image held, was already listed one cycle earlier (WMS serves a time minutes after WMTS lists it, and answers an 88-byte transparent PNG until then), and has not come back empty in the last 20 min; on the first cycle after start, a time ≥ 20 min older than the newest. Never GIBS' `default` time (not monotonic) and never an older image than the one held |
| Empty or failed | The previous image is kept. The mask is dropped when its Band 13 image is older than 3 h. With 20–50 min of GIBS latency the image held is ~30–70 min old |
| Pixels → mask | Band 13 colours → brightness temperature through GIBS' colormap (`Clean_Longwave_Infrared_Window_Band`). Cover: a top 4 °C colder than the Open-Meteo surface temperature (22 °C without one) starts to count, 14 °C is full. Low: a cloud with a top warmer than about −8…+2 °C, GeoColor white over a warm top by day, GeoColor light blue by night (not used in twilight), and Open-Meteo visibility under 3 km within 8–20 km of the town (a 1–2 km pixel misses shallow coastal fog) |
| Grid | Regular in lon/lat, row 0 to the north, row-major; `cover` and `low` are 0…255 per cell; `image_ms` is the Band 13 image time, which the viewer shows ("imagem de satélite das HH:MM", #60) |

Feed state is in `/metrics` as `itaverso_clouds_*` (image time and lag, DescribeDomains calls,
crops by outcome `image` / `empty` / `error`, per layer) and as
`itaverso_feed_*{feed="gibs_band13"|"gibs_geocolor"}` (an empty crop counts as a success: GIBS
answered).

Credit (About sheet, with the cloud layer #60): "Nuvens: NASA GIBS / NOAA GOES-19 (GeoColor:
NOAA/NESDIS/STAR)". NASA imagery is open; GOES ABI is NOAA (public domain); GeoColor is a
NOAA/NESDIS/STAR (CIRA) product that asks for credit.

## Feed health (`src/feed.rs`, #55)

Every running ingestor registers one feed and reports each upstream call into it. A feed that
is switched off (`ITAVERSO_ADSB=off`, no `AISSTREAM_API_KEY`, `--demo`, …) is not registered, so
`/metrics` has exactly one `itaverso_feed_up` series per enabled feed:

| Feed | Upstream | One request is | Goes down |
|---|---|---|---|
| `adsb` | adsb.fi, adsb.lol fallback | one HTTP poll (every 12 s, only with a viewer) | on the first failed poll, so ≤ 12 s + the 10 s timeout after the network goes. Without viewers there are no polls: the feed stays `starting` (0) until the first viewer, then keeps the last result. While adsb.fi is probed in fallback mode, the probe's failure shows as down until the next adsb.lol poll |
| `aisstream` | aisstream.io WebSocket | one connection attempt | as soon as the connection ends (any reason); a dead network that leaves the socket open is caught by the 10 min no-frame timeout |
| `open_meteo_forecast`, `open_meteo_marine` | Open-Meteo | one HTTP call (every 15 min, one retry after 60 s) | on the first failed call |

Health: `starting` (no call finished yet) → `up` (last call succeeded) ⇄ `backing_off` (last call
failed or the connection ended; the ingestor waits before the next try); `disabled` when the
ingestor cannot run at all (for example its HTTP client cannot be built) and stays so until a
restart. Each change is logged once (`feed up`, `feed down`, `feed disabled`, with the feed name
and the error).

| Metric | Type | What |
|---|---|---|
| `itaverso_feed_up{feed}` | gauge | 1 while the health is `up`, else 0 |
| `itaverso_feed_state{feed,state}` | gauge | 1 for the current health (`starting`, `up`, `backing_off`, `disabled`) |
| `itaverso_feed_last_success_seconds{feed}` | gauge | Unix time of the last success (0 = never) |
| `itaverso_feed_last_attempt_seconds{feed}` | gauge | Unix time of the last finished call (0 = never) |
| `itaverso_feed_requests_total{feed}` | counter | Upstream calls started: what upstream rate caps count (adsb.fi 1/s, Open-Meteo 10,000/day, aisstream 3 connections per IP) |
| `itaverso_feed_successes_total{feed}` | counter | Successful calls (aisstream: messages received) |
| `itaverso_feed_errors_total{feed}` | counter | Failed calls |
| `itaverso_feed_consecutive_errors{feed}` | gauge | Failed calls since the last success |

```sh
curl -s https://live.jonathanperis.dev/metrics | grep -E '^itaverso_feed_(up|requests_total)'
```

**Stale data never freezes on the map.** Each feed removes what it can no longer vouch for, and
the removals reach viewers as ordinary deltas: an aircraft 60 s after its last fresh position, a
vessel 30 min after its last report (6 h at anchor or moored), the weather entity once neither
Open-Meteo source has values younger than 3 h. A feed that is down therefore empties its layer on
its own.

**Logs.** `ITAVERSO_LOG_FORMAT=json` in production (`deploy/itaverso/compose.yml` sets it).
Nothing logs a key: the aisstream key only goes into the subscription frame, prints as `***`, and
every server message is passed through its redaction before it is logged or stored as a feed
error. The other upstream URLs carry no key.

**Uptime alert.** `/healthz` answers `200 ok` while the process serves HTTP. An outside check on
`https://live.jonathanperis.dev/healthz` reports an outage to the owner. It must run off the VPS
(a check on the same host cannot report the host being down) and be free. Options, each within
the 10 min target:

| Option | How | Notes |
|---|---|---|
| UptimeRobot free plan | HTTP(s) keyword monitor on `/healthz`, keyword `ok`, 5 min interval, email alert | 50 monitors free, no card needed; nothing on the VPS |
| Healthchecks.io free plan | VPS cron every 5 min: `curl -fsS …/healthz && curl -fsS <ping URL>`; alert when a ping is 5 min late | 20 checks free; also catches a dead cron/VPS; the ping URL stays in the VPS crontab, not the repo |
| The owner's n8n | Schedule (5 min) → HTTP Request → on error, email/Telegram | Only valid if n8n does not run on the same VPS |

No paid plan. Which one runs is the owner's choice (#55).

## Scheduled buses (`src/buses.rs`, #66)

Buses are simulated deterministically from published timetables — **never** live GPS telemetry — and every entity carries `scheduled = true`:

| Feed | Source | What runs |
|---|---|---|
| Intercity (`ARTESP`, CC BY) | `tools/buses/build_artesp_gtfs.py` → `data/buses_artesp.bin` | Five ARTESP lines serving Itanhaém (`905`, `910`, `921`, `921VP1`, `955`; 199 weekday trips) clipped to their filtered GTFS `shapes.txt` and stops |
| Municipal (`Prefeitura de Itanhaém`) | `tools/buses/build_municipal_gtfs.py` → `data/buses_municipal.bin` | 16 line codes (13 lines + variants, ~21 vehicles) from the 01 Dec 2025 timetable routed over `roads.bin` with OSM `bus_stop` nodes and ~300 m stops |

The server evaluates active trips as a pure function of wall-clock (or `ITAVERSO_BUSES_TIME`), applies a small deterministic per-trip delay (`-35..=+75 s` using SplitMix64 on trip/service date), updates `World::upsert` every 2 s, and exposes `itaverso_buses_enabled`, `itaverso_buses_active{feed="intercity"|"municipal"}`, `itaverso_buses_updates_total`, and `itaverso_buses_last_update_ms` in `/metrics`.

## Endpoints

| Path | What |
|---|---|
| `GET /healthz` | `200 ok` |
| `GET /metrics` | Prometheus text: open / total sessions, refused origins, resyncs, bad client frames, messages and bytes sent per type, entities per kind, AIS and ADS-B feed state, upstream feed health, and anonymous client errors / load timings (`itaverso_client_*`) |
| `POST /report` | Cookieless, zero-PII client error and load-timing beacon (`backend_init_failure`, `wasm_panic`, `webgl_context_loss`, `tile_fetch_failure`, `first_tile`, `viewport_complete`), tagged only with coarse browser family, backend, and app version. Rejects query strings and unknown fields (`400`) and foreign origins (`403`) |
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
callsign, type designator for sprite selection, on ground), `Weather` (temperature, wind,
cloud cover, rain, wave height, sea level vs MSL, day/night, and the satellite `clouds` mask
of #54: a lon/lat box, `cols` × `rows`, `cover` and `low` bytes and the image time; every field
optional), or `Bus` (kind `Intercity` / `Municipal`, line, route name, headsign, direction,
deterministic `delay_s`, and `scheduled = true`). The weather mask was appended to `Weather`, so no
`PROTOCOL_VERSION` bump: older viewers ignore it.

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
| `src/ais.rs` | AIS feed: aisstream JSON parsing, static/position merge per MMSI, expiry, reconnect backoff, feed metrics |
| `src/adsb.rs` | ADS-B feed: readsb parsing and mapping, scheduler (interval, backoff, fallback), expiry, feed metrics |
| `src/buses.rs` | Scheduled bus feeds: embedded `buses_artesp.bin` / `buses_municipal.bin` GTFS binaries, deterministic timetable interpolation, `/metrics` |
| `src/demo.rs` | `--demo` paths (pure functions of time) |
| `src/metrics.rs` | Counters and the Prometheus text |
| `src/feed.rs` | Feed health shared by every ingestor (#55) and its `itaverso_feed_*` metrics |
| `tests/ws.rs` | End-to-end tests on an ephemeral port with a real WebSocket client |
| `tests/ais.rs` | The AIS feed against a fake aisstream that drops every connection after 0.8 s |


Hosting is #30; observability (logs, feed health) is #55.
