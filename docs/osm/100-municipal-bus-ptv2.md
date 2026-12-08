# Municipal bus routes PTv2 & GTFS (#100, #97)

- **Generated:** 2026-12-08 from [`tools/buses/municipal_schedule.json`](../../tools/buses/municipal_schedule.json) (Prefeitura de Itanhaém Anexo II, effective `2025-12-01`) and offline OSM road graph [`crates/server/data/roads.bin`](../../crates/server/data/roads.bin).
- **Legal / ODbL gate:** [`tools/buses/export_osm_ptv2.py`](../../tools/buses/export_osm_ptv2.py) stamps `upload="never"` on the generated `.osm` XML by default. **Do not upload these relations to OpenStreetMap until `#97` e-SIC ODbL reuse permission is granted or verified by on-the-ground survey.**

## 1. Standard GTFS export

```sh
python3 -I tools/buses/build_municipal_gtfs.py \
  --out /tmp/buses_municipal.bin \
  --gtfs-zip /tmp/itanhaem_municipal_gtfs.zip
```

Verified `.zip` contents:
- `agency.txt` (`1` row), `calendar.txt` (`3` rows), `feed_info.txt` (`1` row)
- `routes.txt` (`16` rows covering the `13` numbered lines + sub-variants `10-1/2`, `12-1/2`, `14-1/2`)
- `stops.txt` (`1,433` rows, matching `15/15` existing OSM `highway=bus_stop` nodes)
- `trips.txt` (`855` rows), `stop_times.txt` (`63,671` rows), `shapes.txt` (`11,622` rows)

## 2. OSM PTv2 relations & continuity validation

```sh
python3 -I tools/buses/export_osm_ptv2.py --out /tmp/itanhaem_municipal_ptv2.osm
```

Summary: **13 `route_master` relations**, **33 `route=bus` (`public_transport:version=2`) variants**, **15/15 unique OSM `highway=bus_stop` nodes linked**, **31/33 variants at 100.0 % graph-edge continuity** (both `14-1 ida` and `14-1 volta` cross 1 rural disconnected road component edge near Fazenda Mambú at `99.3 %`, requiring manual way stitching/survey in JOSM before any future upload).

| Line | Variant | OSM ways | Matched OSM stops | Edge continuity | Gaps | Routed km | PDF km |
|---|---|---:|---:|---:|---:|---:|---:|
| 01 | ida | 67 | 5 | 289/289 (100.0%) | 0 | 22.43 km | 19.50 km |
| 01 | volta | 63 | 4 | 266/266 (100.0%) | 0 | 21.44 km | 19.17 km |
| 03 | ida | 69 | 12 | 265/265 (100.0%) | 0 | 22.42 km | 16.05 km |
| 03 | volta | 63 | 13 | 260/260 (100.0%) | 0 | 20.19 km | 14.55 km |
| 05 | circular | 88 | 2 | 329/329 (100.0%) | 0 | 39.49 km | 35.32 km |
| 06 | ida | 61 | 1 | 263/263 (100.0%) | 0 | 21.20 km | 21.57 km |
| 06 | volta | 85 | 2 | 303/303 (100.0%) | 0 | 23.96 km | 21.71 km |
| 10-1 | ida | 64 | 1 | 218/218 (100.0%) | 0 | 16.95 km | 15.20 km |
| 10-1 | volta | 59 | 2 | 209/209 (100.0%) | 0 | 16.87 km | 15.80 km |
| 10-2 | ida | 74 | 1 | 218/218 (100.0%) | 0 | 18.02 km | 15.53 km |
| 10-2 | volta | 63 | 2 | 209/209 (100.0%) | 0 | 16.64 km | 14.72 km |
| 12-1 | ida | 51 | 9 | 195/195 (100.0%) | 0 | 22.38 km | 13.87 km |
| 12-1 | volta | 39 | 9 | 199/199 (100.0%) | 0 | 22.51 km | 15.85 km |
| 12-2 | ida | 35 | 8 | 131/131 (100.0%) | 0 | 11.92 km | 10.53 km |
| 12-2 | volta | 20 | 8 | 111/111 (100.0%) | 0 | 9.20 km | 11.50 km |
| 13 | ida_am | 31 | 0 | 103/103 (100.0%) | 0 | 8.59 km | 9.05 km |
| 13 | ida_loty | 39 | 9 | 202/202 (100.0%) | 0 | 16.58 km | 16.00 km |
| 13 | volta_am | 17 | 3 | 101/101 (100.0%) | 0 | 7.22 km | 5.60 km |
| 13 | volta_pm | 23 | 1 | 84/84 (100.0%) | 0 | 7.16 km | 9.05 km |
| 13 | volta_loty | 28 | 9 | 168/168 (100.0%) | 0 | 14.12 km | 16.00 km |
| 13 | ida_pm | 23 | 3 | 125/125 (100.0%) | 0 | 8.40 km | 5.60 km |
| 14-1 | ida | 45 | 0 | 151/152 (99.3%) | 1 | 24.55 km | 19.60 km |
| 14-1 | volta | 35 | 0 | 135/136 (99.3%) | 1 | 23.48 km | 19.75 km |
| 14-2 | ida | 35 | 0 | 149/149 (100.0%) | 0 | 13.65 km | 12.12 km |
| 14-2 | volta | 26 | 0 | 130/130 (100.0%) | 0 | 12.62 km | 12.26 km |
| 15 | ida | 50 | 0 | 174/174 (100.0%) | 0 | 33.66 km | 28.89 km |
| 15 | volta | 48 | 1 | 170/170 (100.0%) | 0 | 33.59 km | 27.60 km |
| 19 | ida | 47 | 0 | 191/191 (100.0%) | 0 | 14.27 km | 15.57 km |
| 19 | volta | 58 | 1 | 196/196 (100.0%) | 0 | 14.87 km | 15.83 km |
| 29 | ida | 61 | 1 | 263/263 (100.0%) | 0 | 21.20 km | 21.57 km |
| 29 | volta | 85 | 2 | 303/303 (100.0%) | 0 | 23.96 km | 21.71 km |
| 31 | circular | 76 | 1 | 253/253 (100.0%) | 0 | 27.34 km | 15.20 km |
| 33 | circular | 118 | 1 | 339/339 (100.0%) | 0 | 24.59 km | 22.32 km |
