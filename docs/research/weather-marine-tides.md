# Weather, marine & tides for Itanhaém: Open-Meteo + Marinha (CHM)

Spike for #22 (epic #19). Surveyed 2026-11-27/28. Scripts: [`tools/live-survey/weather/`](../../tools/live-survey/weather/).

## Summary

| Need | Source | Works for Itanhaém? | Free tier | Licence | Update cadence |
|---|---|---|---|---|---|
| Weather (temp, wind, rain, cloud, visibility, day/night) | Open-Meteo Forecast API (`best_match` = GFS / ICON / ECMWF blend) | Yes. Grid cell −24.15, −46.77 (town) | 10,000 calls/day, 5,000/h, 600/min, **non-commercial only** | Data CC BY 4.0, attribution required | "current" is 15-min interpolated; models run every 6 h (see below) |
| Waves, swell, sea-surface temperature, currents | Open-Meteo Marine API (MeteoFrance MFWAM + SMOC, ECMWF WAM, NCEP GFS Wave) | Yes. Sea cell −24.21, −46.79, about 3 km off Praia dos Sonhos | same limits (shared) | CC BY 4.0 + Copernicus Marine / ECMWF / NOAA credit | MFWAM 12 h, SMOC 24 h, ECMWF WAM / GFS Wave 6 h |
| Water level (tide + surge) | Open-Meteo Marine `sea_level_height_msl` (SMOC, 0.08°) | Yes: within ~0.1–0.2 m of the DHN table at Santos (see comparison) | same | same | 1 run/day, hourly values |
| Official tide prediction | Marinha / CHM "Tábuas das Marés" (DHN) | Nearest table ports: **Santos (Torre Grande)** ~50 km NE and Cananéia ~140 km SW. No Itanhaém station found (not verified, site blocked) | CHM website returns **HTTP 403** to every automated client we tried; the annual book is sold (EMGEPRON) | **Not verified.** No reuse licence found | Yearly tables |
| Sunrise / sunset | Open-Meteo `daily=sunrise,sunset` or compute locally | Yes (27 Nov: 05:10 / 18:39 BRT) | same | same | static |

**Recommendation for #53 (weather/marine/tide/sun ingestor):** use Open-Meteo only, one forecast call and one marine call per point every 15 min (~200 calls/day, 2 % of the free daily limit). Use `sea_level_height_msl` for the animated water line and label it "modelled, not for navigation". Compute the sun position and sunrise/sunset locally (a NOAA/SPA formula: no API, no rate limit). Do not depend on CHM until the owner decides on reuse (see open questions). Keep the free tier only while Itaverso stays non-commercial (no ads, no subscriptions).

## Open-Meteo

### Endpoints used

```
https://api.open-meteo.com/v1/forecast?latitude=-24.183&longitude=-46.789&current=temperature_2m,...,is_day&daily=sunrise,sunset&timezone=America/Sao_Paulo
https://marine-api.open-meteo.com/v1/marine?latitude=-24.22&longitude=-46.78&current=wave_height,...,sea_level_height_msl&cell_selection=sea
https://api.open-meteo.com/data/<model>/static/meta.json   # model-run metadata (init and availability time)
```

No API key needed. The response headers carry `X-RateLimit-Limit: 600`, `X-RateLimit-Window: 60` and `X-RateLimit-Cost: 1.0` per call.

### Sample snapshot (2026-11-27 21:45 BRT)

| Variable | Value |
|---|---|
| Temperature / RH | 23.5 °C / 72 % |
| Cloud cover (total / low) | 99 % / 69 % |
| Visibility | 27.4 km |
| Wind / gusts | 12.2 km/h from 62° / 28.1 km/h |
| Wave height / period / direction | 1.88 m / 9.1 s / 148° |
| Swell height | 1.42 m |
| Sea level vs MSL | −0.51 m |
| Sea-surface temperature | 26.8 °C |
| Sunrise / sunset | 05:10 / 18:39 BRT |

### Model cadence and latency (from `meta.json`, 2026-11-28 00:50 UTC)

| Model | Used for | Run every | Time step | Last run init (UTC) | Available (UTC) | Init → available |
|---|---|---|---|---|---|---|
| NCEP GFS 0.25° | weather | 6 h | 1 h | 11-27 18:00 | 11-28 00:11 | 6.2 h |
| DWD ICON | weather | 6 h | 1 h | 11-27 18:00 | 11-27 21:20 | 3.3 h |
| ECMWF IFS 0.25° | weather | 6 h | 3 h | 11-27 12:00 | 11-27 20:12 | 8.2 h |
| MeteoFrance MFWAM | waves | 12 h | 3 h | 11-27 12:00 | 11-28 00:05 | 12.1 h |
| MeteoFrance SMOC | currents, sea level | 24 h | 1 h | 11-27 00:00 | 11-27 12:07 | 12.1 h |
| ECMWF WAM 0.25° | waves | 6 h | 3 h | 11-27 12:00 | 11-27 19:36 | 7.6 h |
| NCEP GFS Wave 0.25° | waves | 6 h | 1 h | 11-27 18:00 | 11-27 23:15 | 5.3 h |

So "live" weather is really a forecast that is 3–12 h old and interpolated to 15 min. That is fine for a stylised map (sky, rain, wind, sea state), but it is not an observation. The local recorder (`sample.py`, every 15 min) logs the current values and the model runs to confirm this cadence.

### Recording results (14.5 h)

The recorder was meant to run 24 h but stopped early, when the session that started it ended. Covered window: **2026-11-28 00:54 → 15:25 UTC (14.5 h, 21:54 Friday → 12:25 Saturday BRT)**, **60 snapshots** every 15 min (forecast + marine + model metadata each), **1 error** (a forecast read timeout at 09:10 UTC; the marine call in the same snapshot worked). It covers the night, sunrise and the morning; not the afternoon or sunset.

| Model | Runs seen | Run init → available (h), each run |
|---|---|---|
| ncep_gfs025 | 3 | 11-27 18:00→6.2, 11-28 00:00→5.7, 11-28 06:00→5.6 |
| ecmwf_ifs025 | 4 | 11-27 12:00→8.2, 11-27 18:00→7.1, 11-28 00:00→8.0, 11-28 06:00→7.1 |
| dwd_icon | 3 | 11-27 18:00→3.3, 11-28 00:00→4.2, 11-28 06:00→3.4 |
| meteofrance_wave | 2 | 11-27 12:00→12.1, 11-28 00:00→12.1 |
| meteofrance_currents | 2 | 11-27 00:00→12.1, 11-28 00:00→12.1 |

| Variable | Min | Max |
|---|---|---|
| forecast.temperature_2m | 21.1 | 23.6 |
| forecast.cloud_cover | 87 | 100 |
| forecast.cloud_cover_low | 10 | 100 |
| forecast.visibility | 1800.0 | 27400.0 |
| forecast.wind_speed_10m | 2.9 | 12.2 |
| forecast.precipitation | 0.0 | 1.7 |
| marine.wave_height | 1.66 | 1.88 |
| marine.swell_wave_height | 1.22 | 1.42 |
| marine.sea_level_height_msl | -0.61 | 0.41 |
| marine.sea_surface_temperature | 26.6 | 26.8 |

What this shows:
- **Refresh cadence confirmed.** Every 6-hourly weather run arrived (GFS 5.6–6.2 h after init, ICON 3.3–4.2 h, ECMWF 7.1–8.2 h). MFWAM waves and SMOC currents/sea level each published one new run in the window, both **12.1 h** after init (≈ 12:07 UTC). So at any moment the weather is 3–8 h old and the sea level up to ~36 h old (24 h cycle + 12 h latency).
- **"current" changes every 15 min,** but it is interpolated: the timestamp advanced every snapshot, temperature changed in 38 of 59 steps, sea level in 48, wave height in only 16, sea-surface temperature in 2.
- **Run switches are visible but small.** When the new MFWAM/SMOC run landed (09:00 BRT), the falling sea level ticked *up* by about 5 cm (0.30 → 0.31 m while it had been dropping 4 cm per 15 min) and wave height stepped from 1.72 to 1.68 m. An animated water line should ease over such steps instead of snapping.
- **Tide in the recording (Itanhaém sea cell):** low −0.61 m at 22:45–23:00 BRT, high +0.41 m at 03:30–04:00, a long flat stand at +0.36…+0.40 m until about 08:00 (the double-high shape typical of this coast, which the July Santos comparison also showed), then low −0.06 m at 11:15–11:30. That is a ~1 m range with a clear in/out rhythm, enough for the map's water line. There is no DHN table for these dates in our data, so the accuracy numbers come from the July comparison below.
- **Weather was dull:** an overcast, drizzly Saturday morning (cloud 87–100 %, visibility down to 1.8 km at times, up to 1.7 mm/15 min). Good for checking fog/low cloud inputs, but no sun, wind or storm extremes were recorded.

### Terms (checked 2026-11-28)

- Free API: "Less than 10'000 API calls per day, 5'000 per hour and 600 per minute", **non-commercial only**. Non-commercial follows the Creative Commons interpretation: no ads and no subscriptions. Limits are per IP address. https://open-meteo.com/en/terms
- Data licence: **CC BY 4.0**. Required attribution: `<a href="https://open-meteo.com/">Weather data by Open-Meteo.com</a>` ([source](https://github.com/open-meteo/open-meteo-website/blob/main/src/lib/components/code/licence/attribution.svx)), plus credit for the model providers. https://open-meteo.com/en/license
- Marine credits (from the [Marine API docs](https://open-meteo.com/en/docs/marine-weather-api)): MFWAM / SMOC / SST "generated using E.U. Copernicus Marine Service Information" (DOI 10.48670/moi-00017, 10.48670/moi-00016); ECMWF WAM → ECMWF; GFS Wave → NOAA NCEP.
- Commercial use needs a paid API key (Standard, Professional or Enterprise; prices on https://open-meteo.com/en/pricing, not checked). Self-hosting the open-source server is another option.
- The docs say `sea_level_height_msl` includes tides, the inverted-barometer effect and steric terms; its datum is mean sea level; "accuracy at coastal areas is limited" and it is "not suitable for coastal navigation".

## Tides: CHM / DHN

- `https://www.marinha.mil.br/chm/...`, including the tide-table pages, returned **HTTP 403** for curl (descriptive UA and default UA) and for our web fetcher, from a Brazilian IP. We did not try to get around the block, so the CHM tables, station list and reuse terms are **not verified** first-hand.
- A web search shows the 2026 "Tábuas das Marés" (63rd edition) covers 44 ports and is sold through EMGEPRON. CHM also posts per-port predictions on its site (not verified).
- The IO-USP free tables for Ubatuba, Santos and Cananéia 2026–2027 (Harari; Santos = Torre Grande) moved during an IO-USP site migration: the old URL redirects to the homepage, and `www3.io.usp.br` has a certificate for another host. **Not retrievable** right now.
- **Usable public copy of the DHN Santos table:** the "Previsões Meteoceanográficas" bulletins of Praticagem de São Paulo (SP Pilots, hosted on acs.org.br) quote "Previsão DHN-CHM para o Porto de Santos" high/low water times and heights, plus a Delft3D meteorological surge. We transcribed 26 extremes from three July 2026 bulletins into [`dhn_santos_2026-07.csv`](../../tools/live-survey/weather/dhn_santos_2026-07.csv), for this research comparison only.
- **Reuse:** no licence for CHM tide predictions was found. The published book is sold, and the SP Pilots bulletins are a third-party republication. Treat both as **not licensed for reuse in Itaverso** until the owner or the lead decides (see open questions).

### Open-Meteo sea level vs DHN table, Porto de Santos, 13–17 and 21–22 July 2026

`compare_tide.py` fetches Open-Meteo's hourly `sea_level_height_msl` for the Santos sea cell (−24.04, −46.29). For each DHN high or low it finds the nearest model extreme of the same kind within ±3 h (parabolic interpolation) and removes the datum offset (DHN chart datum vs MSL: **+0.77 m**).

| Metric | Value |
|---|---|
| DHN extremes matched | 24 / 26 |
| Height RMS error vs DHN tábua (astronomical only) | **0.17 m** |
| Height RMS error vs DHN tábua + Delft3D surge | **0.11 m** |
| Timing, high waters (12) | model **50 min early** on average (mean abs 68 min, worst 108 min) |
| Timing, low waters (12) | mean −2 min (mean abs 20 min) |
| Same comparison at the Itanhaém sea cell (−24.21, −46.79) | RMS 0.17 / 0.10 m, mean abs timing 39 min |

<details><summary>Per-extreme table</summary>

| DHN time | kind | DHN tábua (m) | DHN+surge (m) | OM time | dt (min) | OM+offset (m) | err vs tábua (m) | err vs total (m) |
|---|---|---|---|---|---|---|---|---|
| 07-13 08:02 | low | 0.10 | 0.42 | 07-13 07:45 | -17 | 0.30 | +0.20 | -0.08 |
| 07-13 15:12 | high | 1.47 | 1.77 | 07-13 14:39 | -33 | 1.78 | +0.31 | +0.05 |
| 07-13 21:14 | low | 0.40 | 0.79 | 07-13 20:47 | -27 | 0.70 | +0.30 | -0.05 |
| 07-14 02:21 | high | 1.16 | 1.46 | 07-14 01:37 | -44 | 1.33 | +0.17 | -0.09 |
| 07-14 08:44 | low | 0.05 | 0.26 | 07-14 08:44 | +0 | 0.07 | +0.02 | -0.15 |
| 07-14 15:53 | high | 1.47 | 1.52 | 07-14 15:07 | -46 | 1.49 | +0.02 | +0.00 |
| 07-14 21:38 | low | 0.43 | 0.56 | 07-14 21:24 | -14 | 0.40 | -0.03 | -0.12 |
| 07-15 02:36 | high | 1.21 | 1.23 | 07-15 01:48 | -48 | 1.19 | -0.02 | -0.00 |
| 07-15 09:27 | low | 0.03 | 0.02 | 07-15 09:30 | +3 | -0.18 | -0.21 | -0.16 |
| 07-15 16:27 | high | 1.42 | 1.33 | 07-15 15:16 | -70 | 1.25 | -0.17 | -0.04 |
| 07-15 22:01 | low | 0.45 | 0.40 | 07-15 22:02 | +2 | 0.27 | -0.18 | -0.10 |
| 07-16 03:06 | high | 1.25 | 1.13 | 07-16 02:12 | -54 | 1.18 | -0.07 | +0.09 |
| 07-16 10:10 | low | 0.05 | -0.08 | 07-16 10:13 | +3 | -0.26 | -0.31 | -0.14 |
| 07-16 17:01 | high | 1.34 | 1.16 | 07-16 15:13 | -108 | 1.15 | -0.19 | +0.03 |
| 07-16 22:21 | low | 0.46 | 0.34 | 07-16 22:41 | +21 | 0.28 | -0.18 | -0.02 |
| 07-17 03:38 | high | 1.27 | 1.13 | 07-17 02:46 | -52 | 1.25 | -0.02 | +0.16 |
| 07-17 10:51 | low | 0.12 | 0.02 | 07-17 10:53 | +2 | -0.13 | -0.25 | -0.11 |
| 07-21 06:46 | high | 1.08 | 1.04 | 07-21 05:26 | -80 | 1.17 | +0.09 | +0.17 |
| 07-21 12:55 | low | 0.61 | 0.65 | 07-21 13:35 | +40 | 0.67 | +0.06 | +0.05 |
| 07-21 18:51 | high | 0.83 | 0.84 | 07-21 17:42 | -69 | 1.07 | +0.24 | +0.27 |
| 07-22 02:51 | low | 0.52 | 0.59 | 07-22 01:38 | -72 | 0.58 | +0.06 | +0.03 |
| 07-22 08:02 | high | 1.02 | 0.97 | 07-22 06:18 | -104 | 1.00 | -0.02 | +0.07 |
| 07-22 13:25 | low | 0.73 | 0.80 | 07-22 14:00 | +35 | 0.75 | +0.02 | -0.02 |
| 07-22 16:46 | high | 0.82 | 0.85 | 07-22 18:30 | +104 | 0.99 | +0.17 | +0.18 |

</details>

Reading: the model's tidal range and the surge it carries (13 July: about +0.3 m) match the DHN table plus surge well. Highs come early, probably because a 0.08° global model doesn't resolve the shallow-water distortion around Santos Bay (Santos often shows double highs at neaps, as on 22 July). For a visual "the tide is coming in / going out" layer on the map, 0.1–0.2 m and under an hour is good enough. For anything people might use to make decisions (fishing, boat ramps), it is not.

## Sunrise / sunset

Open-Meteo `daily=sunrise,sunset,daylight_duration` works (27 Nov: 05:10 / 18:39 BRT, 13 h 28 min). For the viewer's lighting we need the sun's **position** every frame anyway, so compute it locally with the standard NOAA solar-position formula. That needs no network call, and sunrise/sunset follow from the same code. Keep Open-Meteo's values as a cross-check.

## Free-tier budget for the ingestor

| Call | Every | Calls/day |
|---|---|---|
| Forecast (1 point, town) | 15 min | 96 |
| Marine (1 point, offshore) | 15 min | 96 |
| Model meta (optional, for "data as of" labels) | 1 h × 2 | 48 |
| **Total** | | **~240 of 10,000** |

## Verdict for Phase 3

**Use it as planned, with labels.** Open-Meteo answered 119 of 120 forecast and marine calls over 14.5 h, refreshed on the documented 6 h / 12 h / 24 h cycles, and its modelled sea level tracks the DHN Santos table within 0.1–0.2 m (highs ~50 min early). For #53: poll forecast and marine every 15 min (~200 calls/day), read `meta.json` hourly for a "model run of HH:MM" label, ease the water line over run switches, label the tide "modelled, not for navigation", retry a timed-out call on the next tick and keep the last value meanwhile, and compute sun position locally. Don't use CHM/DHN tables (blocked, no reuse licence) unless the owner gets permission. Afternoon/evening hours weren't recorded, but nothing about the cadence depends on time of day.

## Open questions / owner decisions

1. **Non-commercial status.** Open-Meteo's free tier (and adsb.fi, see #21) require non-commercial use. If Itaverso ever has ads, sponsorship or subscriptions, a paid Open-Meteo key is needed.
2. **CHM tide tables.** Do we need official DHN predictions at all? If so, someone should contact CHM to ask for reuse permission (or for harmonic constants for Santos / Itanhaém). The website blocks automated access. Until then, use the modelled sea level.
3. **No observations.** Nothing here is a live measurement. INMET weather stations and SiMCosta / Praticagem tide gauges near Santos weren't in scope; a follow-up could check them if "live observed" matters.

## Reproduce

```sh
python3 tools/live-survey/weather/sample.py --out recordings/weather.jsonl --hours 0   # one snapshot
nohup python3 tools/live-survey/weather/sample.py --out recordings/weather.jsonl &     # 24 h, every 15 min, self-stopping (keep the shell alive)
python3 tools/live-survey/weather/compare_tide.py                                     # Santos comparison
python3 tools/live-survey/weather/finalize.py recordings/weather.jsonl               # summarize the 24 h recording
```
