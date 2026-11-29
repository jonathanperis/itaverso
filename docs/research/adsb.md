# ADS-B planes: adsb.fi coverage over Itanhaém (SDIM) and GRU / CGH / Santos traffic

Spike for #21 (epic #19). Recording started 2026-11-28 00:46 UTC (restarted 00:55 UTC to change the User-Agent; ~30 s gap) and ran until 15:38 UTC. Scripts: [`tools/live-survey/adsb/`](../../tools/live-survey/adsb/).

> **Coverage.** The recorder was meant to run 24 h but stopped early, when the session that started it ended. It covered **2026-11-28 00:46 → 15:38 UTC (14.9 h, 21:46 Friday → 12:38 Saturday BRT)** with **1,786 polls** every 30 s and no gaps. That includes the quiet night and the Saturday-morning peak, but **not** the afternoon and early evening (13h–20h BRT), and only a weekend morning, not a weekday.

## Summary

| Question | Answer (14.9 h, night + Saturday morning) |
|---|---|
| Does adsb.fi see traffic here? | Yes. **563 unique aircraft** in the 60 NM circle, 21 per poll on average (max 50). Positions are fresh (median age 0.3 s, p95 26 s); 99 % direct ADS-B, 1 % MLAT |
| Aircraft by hour | 9–36 per hour in the 60 NM circle from 02h to 04h BRT, rising to 132–170 per hour from 06h to 10h. Inside the Itanhaém box: 0–5 per hour at night, **12–24 per hour in the morning** (113 unique in total) |
| Traffic inside the Itanhaém map box | 113 aircraft: about 90 airliners (LATAM, GOL, Azul, a few long-haul) and about 20 business jets and turboprops (private PP-/PR-/PS-/PT- registrations), all **in cruise, climb or descent at 8,900–45,000 ft**. Lowest in the box: AZU2609 at 8,900 ft and TAM3715 at 9,650 ft |
| Low-altitude coverage near SDIM | **None seen.** No aircraft on the ground or below ~7,400 ft within 30 km of SDIM, and **nothing airborne below 3,000 ft anywhere on the coast south of the Serra do Mar** (178 aircraft seen there; the lowest was PSFVF at 3,300 ft near Santos). This includes a Saturday morning with daylight, when general aviation would fly. Either nothing low flew, or (more likely) no feeder receives low traffic behind the Serra do Mar. We can't tell which from this data |
| GRU / CGH | Very good: **253 aircraft on the ground at GRU, 94 at CGH**, and 273 / 126 aircraft seen airborne less than 1,500 ft above the field (approaches and departures). Their corridors are 40–80 km NE of Itanhaém, outside the map box |
| Santos (SBST) | 40 aircraft within 15 km, none on the ground; lowest 3,300 ft |
| API health / rate limits | **1,786 polls, 0 errors, 0 HTTP 429s** at 1 request / 30 s; the interval never slipped (max 30.1 s) |
| Licence | **Personal, non-commercial use only**, attribution "adsb.fi" + link required, no data licence stated |

## Method

- Endpoint: `GET https://opendata.adsb.fi/api/v3/lat/-23.85/lon/-46.65/dist/60` (aircraft within 60 NM). One circle covers the Itanhaém map box, SDIM, Santos/Guarujá (SBST), Congonhas (CGH/SBSP) and Guarulhos (GRU/SBGR).
- One request every **30 s** (limit is 1 req/s), with User-Agent `itaverso-research (github.com/jonathanperis)`. On HTTP 429 the recorder backs off (60 s doubling to 10 min). Positions older than 60 s (`seen_pos`) are ignored in the stats.
- Each poll keeps a compact subset of fields (hex, callsign, registration, type, altitudes, speed, track, position, source type, RSSI) as one JSONL line (~10 KB per poll, ~28 MB/day). The file is in `recordings/` (gitignored); only summaries are committed.
- "Itanhaém box" = the map bounding box −24.35…−23.95, −47.10…−46.55. Airport coordinates and elevations come from OurAirports (public domain); SDIM = −24.1597, −46.7906, 13 ft.
- Altitudes are barometric (`alt_baro`, pressure altitude in ft, not QNH-corrected, so values can be a few dozen ft below field elevation on the ground). `ground` counts as 0.

## Results (14.9 h recording)

Output of `finalize.py` on the whole recording (the first-hour numbers that were here before are superseded).

### Recording

| Item | Value |
|---|---|
| Window | 2026-11-28 00:46 UTC → 2026-11-28 15:38 UTC (14.9 h) |
| Polls / errors | 1786 / 0 |
| Aircraft per poll (60 nm circle) | mean 21.1, max 50 |
| Unique aircraft, 60 nm circle | 563 |
| Unique aircraft, Itanhaém box | 113 |
| Position age (s), median / p95 | 0.3 / 25.6 |
| Aircraft seen south of lat −23.90 (coast + sea, below the Serra do Mar) | 178; airborne below 3,000 ft: 0 |
| Lowest 5 there (callsign baro ft) | GLO1250 7400; AZU2609 7900; TAM3715 8625; PRSAD 9000; GLO1104 9450 |
| Source mix (position reports) | adsb_icao 99%, mlat 1%, mode_s 0% |

### Unique aircraft per local hour (BRT)

| Hour | 60 nm circle | Itanhaém box |
|---|---|---|
| 00h | 58 | 5 |
| 01h | 28 | 4 |
| 02h | 9 | 0 |
| 03h | 12 | 1 |
| 04h | 36 | 0 |
| 05h | 73 | 5 |
| 06h | 132 | 12 |
| 07h | 146 | 15 |
| 08h | 170 | 24 |
| 09h | 158 | 20 |
| 10h | 156 | 24 |
| 11h | 122 | 12 |
| 12h | 101 | 5 |
| 21h | 65 | 0 |
| 22h | 126 | 10 |
| 23h | 95 | 7 |

### Altitude profile (lowest altitude per aircraft)

| Band (baro ft) | 60 nm circle | Itanhaém box |
|---|---|---|
| ground | 377 | 0 |
| 1–1,000 ft | 0 | 0 |
| 1,000–3,000 | 87 | 0 |
| 3,000–6,000 | 54 | 0 |
| 6,000–10,000 | 7 | 2 |
| 10,000–20,000 | 4 | 45 |
| 20,000–30,000 | 2 | 47 |
| ≥ 30,000 | 32 | 19 |

### Low-altitude coverage near airports (within 15 km unless noted)

Altitudes are barometric (ft above MSL, 0 = on the ground); 'airborne < 1,500 ft above field' subtracts field elevation.

| Airport | Aircraft seen | On ground | Airborne < 1,500 ft above field | Lowest airborne height above field (ft) | Lowest 5 airborne (callsign, baro ft @ km from field) |
|---|---|---|---|---|---|
| SDIM Itanhaém | 47 | 0 | 0 | 8887 | AZU2609 8900 @ 13.8; GLO1214 12650 @ 13.7; GLO1271 12975 @ 9.6; GLO1274 13425 @ 14.4; TAM3991 13875 @ 13.6 |
| SDIM Itanhaém (30 km) | 105 | 0 | 0 | 7387 | GLO1250 7400 @ 24.1; AZU2609 7900 @ 25.6; PRSAD 9000 @ 27.8; GLO1214 9450 @ 27.3; GLO1104 9450 @ 29.9 |
| SBST Santos/Guarujá | 40 | 0 | 0 | 3287 | PSFVF 3300 @ 5.9; PTMMJ 4800 @ 13.3; PPLYG 9200 @ 13.2; TAM3715 9650 @ 13.5; GLO1349 11175 @ 14.7 |
| SBSP Congonhas (CGH) | 219 | 94 | 126 | -431 | PPSLT 2200 @ 12.3; PPYSF 2225 @ 12.3; PROMH 2225 @ 12.3; PSFVF 2250 @ 12.3; PSJER 2275 @ 12.8 |
| SBGR Guarulhos (GRU) | 301 | 253 | 273 | -211 | QTR8826 2250 @ 0.8; GLO9686 2275 @ 0.9; GLO1181 2275 @ 1.7; TAM8149 2275 @ 1.7; ETH3807 2300 @ 0.2 |

Reading:
- The hourly curve is what you'd expect for São Paulo airspace: very quiet 02h–04h BRT, a jump at 05h–06h and a peak at 08h–10h. Afternoon and evening hours are missing, so the daily total is unknown; the 21h–23h hours on Friday (65–126 per hour) suggest the evening is busier than the night but below the morning peak.
- The "ground" row (377 aircraft) is almost entirely GRU and CGH. Below 6,000 ft, everything seen was on approach or departure there.
- In the Itanhaém box the lowest aircraft were AZU2609 (8,900 ft) and TAM3715 (9,650 ft); within 30 km of SDIM but outside the box, GLO1250 (7,400 ft) and AZU2609 (7,900 ft, before it crossed into the box). These are airliners descending towards Congonhas/Guarulhos or climbing out. The box will show planes passing high overhead, not take-offs and landings.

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
- **Query:** one circle around the map, e.g. center Itanhaém, 25–30 NM, every **10–15 s** while someone is watching (≤ 0.1 req/s, far below 1 req/s; 30 s polling for 14.9 h never hit a 429). Run the request server-side or in an edge function and fan it out to clients, so viewers don't each hit adsb.fi.
- **Rendering:** interpolate between polls using `gs`/`track` (positions are usually < 1 s old at poll time). Drop positions with `seen_pos` > 60 s. Use `alt_baro` / `ground` to choose between ground, low and high sprites.
- **Expectations:** over the box, about 0–5 aircraft per hour at night and 12–24 per hour on a weekend morning, all above 8,900 ft. Don't promise planes taking off from or landing at SDIM: nothing below 3,000 ft was ever seen on the coast. A wider "context" view could show the GRU/CGH corridors, where low and ground traffic is plentiful.
- **Licence gate:** this is fine only while Itaverso is personal and non-commercial. Otherwise talk to adsb.fi or switch to a source with an open licence.

## Verdict for Phase 3

**Use it, with caveats.** adsb.fi was reliable (0 errors in 1,786 polls) and sees every airliner over Itanhaém with sub-second positions, so #52 can build on it as planned. Caveats for #52: (1) planes over the box are high-altitude overflights only, so the "planes" layer is sky decoration, not SDIM airport activity; (2) the free data is personal/non-commercial with no licence, so keep adsb.lol (ODbL, not verified) as the fallback and revisit if Itaverso goes commercial; (3) the afternoon/evening and weekday traffic were not measured, so size any "busy sky" effects from the morning peak (~24 per hour in the box) as an upper estimate, not a typical value.

## Reproduce

```sh
nohup python3 tools/live-survey/adsb/record.py --out recordings/adsb.jsonl > recordings/adsb.log 2>&1 &   # 24 h, self-stopping (keep the shell alive)
python3 tools/live-survey/adsb/finalize.py recordings/adsb.jsonl                                       # tables above
```

A small sample ([`adsb/adsb-sample.jsonl`](adsb/adsb-sample.jsonl): 6 polls, one every 10 min of the first hour, 44 KB) is committed to show the format.
