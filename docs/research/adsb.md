# ADS-B planes: adsb.fi coverage over Itanhaém (SDIM) and GRU / CGH / Santos traffic

Spike for #21 (epic #19). Recording started 2026-11-28 00:46 UTC (restarted 00:55 UTC to change the User-Agent; ~30 s gap). Scripts: [`tools/live-survey/adsb/`](../../tools/live-survey/adsb/).

> **Preliminary.** The numbers below come from the first ~1 h (00:46–01:48 UTC) of a 24 h local recording (night, Friday→Saturday). The recorder stops itself at about 2026-11-29 00:55 UTC. `finalize.py` recomputes every table from the full file, and the 24 h numbers will be added to this PR or a follow-up.

## Summary

| Question | First-hour answer (night, 21:46–22:48 BRT, Friday) |
|---|---|
| Does adsb.fi see traffic here? | Yes. **145 unique aircraft** in the 60 NM circle in 1 h, 28 on screen per poll on average (max 38). Positions are fresh (median age 0.4 s); 99 % direct ADS-B, 1 % MLAT |
| Traffic inside the Itanhaém map box | **9 aircraft/h**, all airliners **in cruise or early descent at 10,000–36,000 ft** (probably São Paulo ↔ southern Brazil routes; not checked per flight). None below 10,000 ft |
| Low-altitude coverage near SDIM | **Not answered yet.** Nothing flew below ~11,000 ft within 30 km of SDIM in the first hour (night: no general aviation). The lowest aircraft seen anywhere on the coast below the Serra do Mar (lat ≤ −23.90) was at 9,775 ft (PPLYG near Santos). Daytime data from the 24 h run is needed |
| GRU / CGH | Good: receivers see aircraft **on the ground** (48 at GRU, 17 at CGH in 1 h) and on short final a few hundred ft above the field. Their approach corridors are 40–80 km NE of Itanhaém, outside the map box |
| Santos (SBST) | Only overflights at 9,000–36,000 ft in the first hour |
| API health | 125 polls, **0 errors**, no 429s at 1 request/30 s |
| Licence | **Personal, non-commercial use only**, attribution "adsb.fi" + link required, no data licence stated |

## Method

- Endpoint: `GET https://opendata.adsb.fi/api/v3/lat/-23.85/lon/-46.65/dist/60` (aircraft within 60 NM). One circle covers the Itanhaém map box, SDIM, Santos/Guarujá (SBST), Congonhas (CGH/SBSP) and Guarulhos (GRU/SBGR).
- One request every **30 s** (limit is 1 req/s), with User-Agent `itaverso-research (github.com/jonathanperis)`. On HTTP 429 the recorder backs off (60 s doubling to 10 min). Positions older than 60 s (`seen_pos`) are ignored in the stats.
- Each poll keeps a compact subset of fields (hex, callsign, registration, type, altitudes, speed, track, position, source type, RSSI) as one JSONL line (~10 KB per poll, ~28 MB/day). The file is in `recordings/` (gitignored); only summaries are committed.
- "Itanhaém box" = the map bounding box −24.35…−23.95, −47.10…−46.55. Airport coordinates and elevations come from OurAirports (public domain); SDIM = −24.1597, −46.7906, 13 ft.
- Altitudes are barometric (`alt_baro`, pressure altitude in ft, not QNH-corrected, so values can be a few dozen ft below field elevation on the ground). `ground` counts as 0.

## Results (preliminary, first hour)

Output of `finalize.py` on the first hour of the recording.

### Recording

| Item | Value |
|---|---|
| Window | 2026-11-28 00:46 UTC → 2026-11-28 01:48 UTC (1.0 h) |
| Polls / errors | 125 / 0 |
| Aircraft per poll (60 nm circle) | mean 28.3, max 38 |
| Unique aircraft, 60 nm circle | 145 |
| Unique aircraft, Itanhaém box | 9 |
| Position age (s), median / p95 | 0.4 / 31.5 |
| Aircraft seen south of lat −23.90 (coast + sea, below the Serra do Mar) | 18; airborne below 3,000 ft: 0 |
| Lowest 5 there (callsign baro ft) | PPLYG 9775; TAM3164 11000; TAM4539 11875; GLO1220 12175; GLO1286 13350 |
| Source mix (position reports) | adsb_icao 99%, mlat 1% |

### Unique aircraft per local hour (BRT)

| Hour | 60 nm circle | Itanhaém box |
|---|---|---|
| 21h | 65 | 0 |
| 22h | 117 | 9 |

### Altitude profile (lowest altitude per aircraft)

| Band (baro ft) | 60 nm circle | Itanhaém box |
|---|---|---|
| ground | 70 | 0 |
| 1–1,000 ft | 0 | 0 |
| 1,000–3,000 | 26 | 0 |
| 3,000–6,000 | 28 | 0 |
| 6,000–10,000 | 5 | 0 |
| 10,000–20,000 | 4 | 5 |
| 20,000–30,000 | 4 | 1 |
| ≥ 30,000 | 8 | 3 |

### Low-altitude coverage near airports (within 15 km unless noted)

Altitudes are barometric (ft above MSL, 0 = on the ground); 'airborne < 1,500 ft above field' subtracts field elevation.

| Airport | Aircraft seen | On ground | Airborne < 1,500 ft above field | Lowest airborne height above field (ft) | Lowest 5 airborne (callsign, baro ft @ km from field) |
|---|---|---|---|---|---|
| SDIM Itanhaém | 4 | 0 | 0 | 15162 | TAM4539 15175 @ 12.9; GLO1220 16075 @ 14.2; TAM3304 25200 @ 9.4; GLO2048 36000 @ 12.2 |
| SDIM Itanhaém (30 km) | 8 | 0 | 0 | 10987 | TAM3164 11000 @ 28.2; TAM4539 11875 @ 28.6; GLO1220 12175 @ 29.1; GLO1230 19950 @ 24.7; TAM3304 22800 @ 26.7 |
| SBST Santos/Guarujá | 5 | 0 | 0 | 9187 | PPLYG 9200 @ 13.2; TAM3957 13050 @ 14.3; TAM3943 13075 @ 14.1; GLO1451 13225 @ 13.3; GLO2048 36000 @ 11.6 |
| SBSP Congonhas (CGH) | 44 | 17 | 18 | 69 | TAM4694 2700 @ 0.9; TAM3164 2850 @ 1.1; GLO1286 2900 @ 1.5; TAM3942 2925 @ 1.1; GLO1320 2975 @ 1.5 |
| SBGR Guarulhos (GRU) | 64 | 48 | 7 | -136 | TAM3270 2325 @ 0.8; GLO1544 2600 @ 2.1; GLO1230 2775 @ 2.5; TAM8152 2950 @ 1.9; TAM3826 3000 @ 2.5 |

## adsb.fi terms and limits (checked 2026-11-28, https://github.com/adsbfi/opendata)

| Item | Value |
|---|---|
| Use | "adsb.fi open data is for **personal, non-commercial use only**." No licensing, selling, renting or leasing of the data |
| Attribution | "You must cite adsb.fi and include a link to our home page" (https://adsb.fi) |
| Rate limit | Public endpoints **1 request/second**; 4xx responses also count; excessive invalid requests can get a temporary IP block |
| Endpoints | `/v3/lat/{lat}/lon/{lon}/dist/{nm}` (≤ 250 NM), `/v2/hex|callsign|registration|sqk/…`, `/v2/mil`. `/v2/snapshot` is for feeders only |
| Licence of the data | **Not stated** (no open-data licence) |
| Warranty / availability | As is; access can be suspended at any time |
| Commercial / higher rates | "Please contact us" |

Alternative checked once: **adsb.lol** (`https://api.adsb.lol/v2/point/{lat}/{lon}/{nm}`; data under ODbL according to its site, **not verified** here). A simultaneous snapshot of the same 60 NM circle gave 30 aircraft from adsb.lol and 29 from adsb.fi, 29 of them in both. Both aggregate the same kind of community feeders, so coverage is similar. adsb.lol's open licence may matter if Itaverso ever stops being non-commercial.

## Recommendation for #52 (ADS-B ingestor)

- **Source:** adsb.fi `/v3/lat/lon/dist` (no key), with adsb.lol as a drop-in fallback (same readsb JSON shape). Show "Aircraft data: adsb.fi" with a link on the map.
- **Query:** one circle around the map, e.g. center Itanhaém, 25–30 NM, every **10–15 s** while someone is watching (≤ 0.1 req/s, far below 1 req/s). Run the request server-side or in an edge function and fan it out to clients, so viewers don't each hit adsb.fi.
- **Rendering:** interpolate between polls using `gs`/`track` (positions are usually < 1 s old at poll time). Drop positions with `seen_pos` > 60 s. Use `alt_baro` / `ground` to choose between ground, low and high sprites.
- **Expectations:** from the first hour, the map box mostly shows airliners passing at altitude (about 9/h at night). Whether low general-aviation or helicopter traffic around SDIM is visible to the feeder network is still open (24 h data pending). Ground and approach traffic is plentiful only at GRU/CGH, outside the box. A wider "context" view could show those corridors.
- **Licence gate:** this is fine only while Itaverso is personal and non-commercial. Otherwise talk to adsb.fi or switch to a source with an open licence.

## Reproduce

```sh
nohup python3 tools/live-survey/adsb/record.py --out recordings/adsb.jsonl > recordings/adsb.log 2>&1 &   # 24 h, self-stopping
python3 tools/live-survey/adsb/finalize.py recordings/adsb.jsonl                                       # tables above
```

A small sample ([`adsb/adsb-sample.jsonl`](adsb/adsb-sample.jsonl): 6 polls, one every 10 min of the first hour, 44 KB) is committed to show the format.
