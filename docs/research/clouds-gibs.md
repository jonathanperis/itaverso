# Clouds / fog: GOES-East imagery via NASA GIBS

Spike for #23 (epic #19). Surveyed 2026-11-28. Scripts: [`tools/live-survey/clouds/`](../../tools/live-survey/clouds/). Sample tiles: [`clouds-gibs/`](clouds-gibs/).

## Summary

| Question | Answer |
|---|---|
| Which satellite covers Itanhaém? | **GOES-East = GOES-19**, centred on 75.2° W. Itanhaém (46.8° W, 24.2° S) is well inside its full disk. GOES-West and Himawari don't usefully cover Brazil |
| Layer names (GIBS WMTS / WMS) | `GOES-East_ABI_GeoColor`, `GOES-East_ABI_Band2_Red_Visible_1km`, `GOES-East_ABI_Band13_Clean_Infrared`, `GOES-East_ABI_Air_Mass` (also `_Dust`, `_FireTemp`) |
| Resolution | GeoColor and Band 2: **1 km** (EPSG:4326 matrix set `1km`, Web Mercator `GoogleMapsCompatible_Level7`, about 1.1 km/px at 24° S). Band 13 and Air Mass: **2 km** (`2km` / `Level6`) |
| Cadence | One full-disk image every **10 min** (144/day). 139–141 of 144 slots were present in the last 24 h |
| Latency over Itanhaém (image time → visible in GIBS) | Documented "approximately 40 minutes". Measured over 14.7 h: **20–115 min**; median **35 min (Band 13)**, 40 (Air Mass), 50 (Band 2), 60 (GeoColor); 99.7 % of requests succeeded (see below) |
| How big is the map box in pixels? | Box −24.35…−23.95, −47.10…−46.55 = **56 × 44 px** at 1 km, **28 × 22 px** at 2 km. The whole box fits in one z7 tile (`7/72/47`) |
| Cost / limits | Free, no key, no documented rate limit; CloudFront-served |
| Licence | NASA: open data, no licence restrictions (CC0 for NASA-led missions unless marked). GOES ABI is NOAA (US Government, public domain). GeoColor is a NOAA/NESDIS/STAR (CIRA algorithm) product: credit it. Acknowledgement text below |

**Recommendation for #54 (cloud ingestor):** every 10 min, fetch **one WMS GetMap crop** of the map box (a few KB) for `GOES-East_ABI_Band13_Clean_Infrared` (2 km, works day and night, so a consistent cloud-top signal) and for `GOES-East_ABI_GeoColor` (1 km; true colour by day, and by night separates low liquid clouds/fog (light blue) from high ice clouds). Turn the pixels into a coarse cloud-cover/low-cloud **mask** that drives stylised clouds and fog in the viewer. Don't show the imagery itself: at 1–2 km per pixel the whole map is only ~50 px wide. Show a "satellite image of HH:MM" label, because the data is 30–70 min old. Combine it with Open-Meteo `cloud_cover_low` and `visibility` (#22/#53) for fog, since a 1–2 km satellite pixel can miss shallow coastal fog.

## Layers checked (GetCapabilities, 2026-11-28 00:50 UTC)

| Layer id | Title | EPSG:4326 set | EPSG:3857 set | Format |
|---|---|---|---|---|
| GOES-East_ABI_GeoColor | Geo Color (ABI, GOES-East) | 1km | GoogleMapsCompatible_Level7 | PNG |
| GOES-East_ABI_Band2_Red_Visible_1km | Red Visible (0.64 µm, Band 2) | 1km | GoogleMapsCompatible_Level7 | PNG |
| GOES-East_ABI_Band13_Clean_Infrared | Clean Infrared (10.3 µm, Band 13) | 2km | GoogleMapsCompatible_Level6 | PNG |
| GOES-East_ABI_Air_Mass | Air Mass (ABI) | 2km | GoogleMapsCompatible_Level6 | PNG |

Worldview layer notes (nasa-gibs/worldview config): rolling **90-day** retention, 10-min interval, latency ≈ 40 min; GOES-East is "currently, GOES-19". The GIBS layer-metadata endpoint marks them `ongoing`, `Subdaily`, day and night.

## Freshness over Itanhaém (measured)

`freshness.py` sends a HEAD request every 5 min for the `default` (latest) tile over Itanhaém and reads the `layer-time-actual` response header. Lag = request time − image time.

Preliminary, first hour (night, 2026-11-28 00:53 UTC → 2026-11-28 01:45 UTC (0.9 h)):

| Layer | Samples | Errors | Lag min / median / p90 / max (min) | Distinct image times seen | New image every (min, median) | Older 'default' than previous sample |
|---|---|---|---|---|---|---|
| GOES-East_ABI_GeoColor | 12 | 0 | 25 / 55 / 70 / 75 | 4 | 20 | 2 |
| GOES-East_ABI_Band2_Red_Visible_1km | 12 | 0 | 30 / 54 / 65 / 70 | 5 | 20 | 3 |
| GOES-East_ABI_Band13_Clean_Infrared | 12 | 0 | 25 / 34 / 40 / 40 | 5 | 20 | 0 |
| GOES-East_ABI_Air_Mass | 12 | 0 | 25 / 35 / 55 / 64 | 5 | 20 | 1 |

Notes:
- GOES-East scans the full disk every 10 min, and GIBS publishes each image about 25–75 min later, so the newest tile is usually 3–7 slots behind real time. In the first hour the `default` tile advanced in **20-min steps** (two 10-min images appear together), even though every 10-min slot exists in DescribeDomains afterwards.
- Band 13 (IR) was the freshest and steadiest layer (median 34 min, max 40 min). GeoColor and Band 2 were slower (median ~55 min).
- The `default` time is not monotonic: a sample can return an **older** image than the previous one. The 3857 and 4326 endpoints, and different CloudFront edges, do not switch over at the same moment. Example: a WMS GetMap with `TIME=<the newest WMTS time>` came back fully transparent (89 bytes), while the same request without `TIME` worked. An ingestor should request an explicit `TIME` from DescribeDomains and keep the previous image if the new one is empty.
- DescribeDomains (`wmts.cgi?SERVICE=WMTS&REQUEST=DescribeDomains&LAYER=…&TILEMATRIXSET=…&TIME=start/end`) lists the available times compactly. In the last 24 h there were small gaps (largest 10–30 min, i.e. 1–3 missing slots).
- One tile is 37–117 KB and takes ~0.7 s; the native WMS crop of the box is 0.7–5.5 KB.

### Recording results (14.7 h, night and morning)

The freshness recorder was meant to run 24 h but stopped early, when the session that started it ended. Covered window: **2026-11-28 00:53 UTC → 15:35 UTC (14.7 h)**, i.e. 21:53 → 12:35 BRT: about 7.3 h of night and 7.4 h of daylight (sunrise 05:10 BRT). **712 HEAD requests** (178 per layer), one every 5 min. Not covered: the afternoon and the evening twilight (12:35–21:53 BRT), so GeoColor's switch from its day to its night rendering at dusk was not observed.

| Layer | Samples | Errors | Lag min / median / p90 / max (min) | Distinct image times seen | New image every (min, median) | Older 'default' than previous sample |
|---|---|---|---|---|---|---|
| GOES-East_ABI_GeoColor | 178 | 0 | 25 / 60 / 75 / 115 | 46 | 20 | 17 |
| GOES-East_ABI_Band2_Red_Visible_1km | 178 | 0 | 25 / 50 / 65 / 75 | 56 | 20 | 32 |
| GOES-East_ABI_Band13_Clean_Infrared | 177 | 1 | 20 / 35 / 40 / 50 | 58 | 20 | 5 |
| GOES-East_ABI_Air_Mass | 177 | 1 | 25 / 40 / 60 / 70 | 56 | 20 | 25 |

Day = sunrise to sunset, 05:10–18:40 BRT (08:10–21:40 UTC); night = the rest, which in this window means 21:53–05:10 BRT:

| Layer | Night samples | Night lag median / p90 / max (min) | Day samples | Day lag median / p90 / max (min) |
|---|---|---|---|---|
| GOES-East_ABI_GeoColor | 88 | 55 / 75 / 90 | 90 | 60 / 80 / 115 |
| GOES-East_ABI_Band2_Red_Visible_1km | 88 | 50 / 65 / 75 | 90 | 45 / 60 / 75 |
| GOES-East_ABI_Band13_Clean_Infrared | 87 | 35 / 40 / 50 | 90 | 35 / 40 / 50 |
| GOES-East_ABI_Air_Mass | 88 | 40 / 60 / 70 | 89 | 40 / 60 / 70 |

What this tells us:
- **Availability: 710 of 712 requests (99.7 %) returned a tile.** The two failures were single HTTP 404s on the `default` tile (Band 13 at 06:10 UTC, Air Mass at 13:00 UTC); the next sample 5 min later worked. No 429s or throttling at 4 requests / 5 min.
- **Latency doesn't depend on day or night** for Band 13 (median 35 min, never over 50 min) or Air Mass (median 40). GeoColor is the slowest layer and a little slower by day (median 60, worst 115 min) than at night (55 / 90).
- The `default` tile still advances in **20-min steps** (two 10-min images at a time) all through the window.
- **Going back in time is common:** the `default` tile was older than the previous sample 5–32 times per layer (3–18 % of samples). The ingestor must ask for an explicit `TIME` and never replace a newer image with an older one.
- The morning of 28 Nov was overcast (Open-Meteo cloud cover 87–100 %, #22), and the daytime GeoColor tile below shows the box fully clouded. That fits, but one overcast morning says nothing about how well the 1–2 km imagery picks up broken or shallow coastal fog.

## Sample tiles (committed, small)

| File | What |
|---|---|
| [`clouds-gibs/geocolor_z7_night_2026-11-28T0010Z.png`](clouds-gibs/geocolor_z7_night_2026-11-28T0010Z.png) | GeoColor z7 tile 7/72/47 at night: city lights of São Paulo / Baixada Santista, low clouds in light blue |
| [`clouds-gibs/geocolor_z7_day_2026-11-28T1500Z.png`](clouds-gibs/geocolor_z7_day_2026-11-28T1500Z.png) | GeoColor z7 tile 7/72/47 by day (12:00 BRT, fetched afterwards with an explicit `TIME`): the whole box under overcast stratus |
| [`clouds-gibs/band13_z6_2026-11-28T0030Z.png`](clouds-gibs/band13_z6_2026-11-28T0030Z.png) | Band 13 z6 tile 6/36/23: convection (colour-enhanced cold tops) offshore to the south |

## Verdict for Phase 3

**Use it, with caveats.** GIBS GOES-East is free, keyless and was 99.7 % available over 14.7 h, with Band 13 consistently 35–50 min old by day and by night. For #54: poll every 10 min, ask DescribeDomains for the newest `TIME` and request that time explicitly (never trust `default`, which went backwards in up to 18 % of samples); use **Band 13** as the main cloud mask (freshest, same latency day and night) and GeoColor only as a secondary low-cloud/fog hint (up to ~2 h old). Show the image time on the map and keep the last good mask when a request fails or comes back empty. Still unverified: the afternoon/dusk hours and how well 1–2 km pixels catch shallow coastal fog, so fog should keep leaning on Open-Meteo `cloud_cover_low` and `visibility` (#53).

## Terms and attribution

- GIBS acknowledgement (from the [GIBS API page](https://www.earthdata.nasa.gov/engage/open-data-services-software/earthdata-developer-portal/gibs-api)): "We acknowledge the use of imagery provided by services from NASA's Global Imagery Browse Services (GIBS), part of NASA's Earth Science Data and Information System (ESDIS)."
- NASA data use policy: full and open sharing, NASA doesn't license its materials, acknowledge NASA as the source; NASA-led mission data is CC0 unless marked ([Earthdata data use policy](https://www.earthdata.nasa.gov/earth-observation-data/data-use-policy)).
- GeoColor: "GeoColor Imagery provided by NOAA/NESDIS/STAR" (Worldview layer description). Algorithm: Miller et al. 2020, doi:10.1175/JTECH-D-19-0134.1.
- No rate limit is documented for GIBS. We kept to 4 HEAD requests every 5 min. **Not verified:** whether GIBS has an unpublished fair-use limit.
- Suggested on-map credit: "Clouds: NASA GIBS / NOAA GOES-19 (GeoColor: NOAA/NESDIS/STAR)".

## Reproduce

```sh
python3 tools/live-survey/clouds/probe.py --outdir recordings/gibs-tiles           # layers, 24 h availability, latest tiles + box crops
nohup python3 tools/live-survey/clouds/freshness.py --out recordings/gibs.jsonl &  # 24 h freshness sampler, self-stopping
python3 tools/live-survey/clouds/finalize.py recordings/gibs.jsonl                  # summary table
```
