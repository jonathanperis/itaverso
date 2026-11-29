#!/usr/bin/env python3
"""Snapshot Open-Meteo forecast + marine "current" values for Itanhaém.

Every --interval seconds (default 15 min) appends one JSON line with the
forecast API's current weather, the Marine API's current sea state, today's
sunrise/sunset and the model-run metadata (init time / availability time).
Stdlib only; stops after --hours (0 = one snapshot then exit).

Usage:
  python3 tools/live-survey/weather/sample.py --out recordings/weather.jsonl --hours 0
  nohup python3 tools/live-survey/weather/sample.py --out recordings/weather.jsonl &
"""
import argparse, json, time, urllib.request

UA = "itaverso-research (github.com/jonathanperis)"
TOWN = (-24.183, -46.789)   # Itanhaém centre
SEA = (-24.22, -46.78)      # just offshore of Praia dos Sonhos
TZ = "America%2FSao_Paulo"
FORECAST = ("https://api.open-meteo.com/v1/forecast?latitude={0}&longitude={1}"
            "&current=temperature_2m,relative_humidity_2m,precipitation,rain,weather_code,"
            "cloud_cover,cloud_cover_low,visibility,wind_speed_10m,wind_direction_10m,wind_gusts_10m,is_day"
            "&daily=sunrise,sunset,daylight_duration&forecast_days=1&timezone=" + TZ)
MARINE = ("https://marine-api.open-meteo.com/v1/marine?latitude={0}&longitude={1}"
          "&current=wave_height,wave_direction,wave_period,swell_wave_height,"
          "sea_level_height_msl,sea_surface_temperature,ocean_current_velocity"
          "&cell_selection=sea&timezone=" + TZ)
META = ["ncep_gfs025", "ecmwf_ifs025", "dwd_icon", "meteofrance_wave", "meteofrance_currents"]


def get(url):
    req = urllib.request.Request(url, headers={"User-Agent": UA})
    with urllib.request.urlopen(req, timeout=30) as r:
        return json.load(r)


def snapshot():
    rec = {"t": round(time.time(), 1)}
    for key, url in (("forecast", FORECAST.format(*TOWN)), ("marine", MARINE.format(*SEA))):
        try:
            d = get(url)
            rec[key] = {"current": d.get("current"), "daily": d.get("daily"),
                        "cell": [d.get("latitude"), d.get("longitude")]}
        except Exception as e:
            rec[key] = {"err": repr(e)[:200]}
        time.sleep(1)
    rec["meta"] = {}
    for m in META:
        try:
            d = get(f"https://api.open-meteo.com/data/{m}/static/meta.json")
            rec["meta"][m] = {k: d.get(k) for k in ("last_run_initialisation_time",
                              "last_run_availability_time", "update_interval_seconds",
                              "temporal_resolution_seconds")}
        except Exception as e:
            rec["meta"][m] = {"err": repr(e)[:200]}
        time.sleep(0.5)
    return rec


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--interval", type=float, default=900)
    ap.add_argument("--hours", type=float, default=24)
    a = ap.parse_args()
    end = time.time() + a.hours * 3600
    while True:
        t0 = time.time()
        with open(a.out, "a") as f:
            f.write(json.dumps(snapshot(), separators=(",", ":")) + "\n")
        if time.time() >= end:
            break
        time.sleep(max(1, a.interval - (time.time() - t0)))


if __name__ == "__main__":
    main()
