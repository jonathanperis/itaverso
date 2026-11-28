# AIS ships: aisstream.io coverage off Itanhaém and the Santos anchorage

Spike for #20 (epic #19). Scripts: [`tools/live-survey/ais/`](../../tools/live-survey/ais/).

> **Preliminary / blocked.** The 24 h local recorder started 2026-11-28 01:15 UTC (restarted 01:18 UTC). So far (to 01:49 UTC) **every connection attempt failed (14 of 14)** and no AIS message has been received. The recorder keeps retrying (backoff 5 s doubling to 5 min) and stops itself at about 2026-11-29 01:18 UTC. `finalize.py` produces the tables below from whatever it captured. **24 h numbers pending.**

## Summary

| Item | Value |
|---|---|
| Service | aisstream.io WebSocket `wss://stream.aisstream.io/v0/stream`, free, API key (repo secret `AISSTREAM_API_KEY`; local runs read it from a file outside the repo, never logged) |
| Area subscribed | one box −24.45…−23.85, −47.15…−46.10: Peruíbe → Santos/Guarujá, including the Santos anchorage and channel approach |
| Messages subscribed | PositionReport (class A), Standard/Extended Class B position, ShipStaticData, StaticDataReport |
| Connection result so far | **0 messages**: 14 of 14 connections were dropped by the server about 0.8 s after the subscription (code 1006), up to 01:49 UTC |
| Coverage numbers | Pending: unique vessels, update rate and anchorage counts come from `finalize.py` once data arrives |

## What we saw connecting

- The WebSocket upgrade (HTTP 101) took **2–17 s** (a raw stdlib client measured 17.5 s). Some attempts timed out.
- After the subscription was sent, the server closed the socket within about **0.7–0.8 s** with no close frame (code 1006), no `SubscriptionConfirmation`, no error message and no data. It made no difference whether we used Node 25's built-in WebSocket, Bun or a raw Python client, with a whole-world box or our box, with or without `FilterMessageTypes`.
- The first key file we got held a placeholder (not a 40-hex key). After the real key arrived, the behaviour was identical, so it is **not** a key-format problem on our side.
- This matches many open public reports in the aisstream support tracker, some with an active key: [#361](https://github.com/aisstream/issues/issues/361) (19 Nov 2026), [#321](https://github.com/aisstream/issues/issues/321), [#291](https://github.com/aisstream/issues/issues/291) ("Instant 1006 close on every connection attempt"), a 27 Nov 2026 report of the same two failure modes, and recurring HTTP 429s on the handshake. One user reports the stream worked again after months: "AISStream is being hammered".

## aisstream.io terms and limits (checked 2026-11-28)

| Item | Value | Source |
|---|---|---|
| Cost | Free ("in real-time and for free") | https://aisstream.io/ |
| Connections | ≤ 3 open per originating IP (counted before auth), ≤ 3 subscribed per account | https://aisstream.io/documentation |
| Subscription | Must be sent within 3 s of opening; updates ≤ 1/s; ≤ 200 MMSI filters | docs |
| Bandwidth | From Sept 2026, uncompressed connections have per-user bandwidth limits and excess messages are dropped, so use permessage-deflate | docs |
| Browser use | "Direct browser connections are not permitted". Connect from a server and proxy | homepage |
| SLA | "The service currently provides no SLA or uptime guarantee"; no replay | docs |
| Data licence / commercial use / attribution | **Not stated** (no terms page found: /terms, /terms-of-service, /tos are 404). Commercial-use questions are asked publicly in the tracker without answers. **Not verified** | |

## Recommendation for the AIS ingestor (Phase 3)

- Do **not** make aisstream.io the only ship source. It has no SLA, its WebSocket currently fails for many users (us included), and its reuse terms are unstated.
- If it works again: one server-side connection (never from the browser), one bounding box for the map + Santos anchorage, permessage-deflate on, persist the last known position per MMSI (no replay after a disconnect), and reconnect with capped exponential backoff.
- Design the map so ships are a "nice to have": fall back to a static or simulated anchorage scene when the feed is down.
- Alternatives to check in a follow-up (not tested here): AISHub (data-sharing exchange; needs your own receiver feeding it), MarineTraffic / VesselFinder APIs (paid), a local RTL-SDR AIS receiver on the Itanhaém coast (hardware, ~US$30–60 estimate, typical range 20–40 km line of sight; not verified).

## Reproduce

```sh
nohup node tools/live-survey/ais/record.mjs --key-file /path/outside/repo/aisstream.key --out recordings/ais.jsonl > recordings/ais.log 2>&1 &
python3 tools/live-survey/ais/finalize.py recordings/ais.jsonl
```
