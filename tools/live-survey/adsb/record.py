#!/usr/bin/env python3
"""Poll the adsb.fi open data API around Itanhaém and append snapshots to JSONL.

Stdlib only. Stops by itself after --hours (default 24).
adsb.fi terms: personal, non-commercial use, 1 request/second max,
attribution "adsb.fi" with a link to https://adsb.fi.

Usage:
  nohup python3 tools/live-survey/adsb/record.py --out recordings/adsb.jsonl &
"""
import argparse, json, time, urllib.request, urllib.error

UA = "itaverso-research (github.com/jonathanperis)"
# One wide circle: covers the Itanhaém coast (SDIM) plus Santos, CGH and GRU approaches.
CENTER = (-23.85, -46.65)
DIST_NM = 60
KEEP = ("hex", "type", "flight", "r", "t", "category", "alt_baro", "alt_geom",
        "gs", "track", "baro_rate", "geom_rate", "squawk", "lat", "lon",
        "seen_pos", "seen", "rssi", "dst", "mlat", "tisb")


def poll():
    url = f"https://opendata.adsb.fi/api/v3/lat/{CENTER[0]}/lon/{CENTER[1]}/dist/{DIST_NM}"
    req = urllib.request.Request(url, headers={"User-Agent": UA})
    with urllib.request.urlopen(req, timeout=20) as r:
        return json.load(r)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--interval", type=float, default=30.0)
    ap.add_argument("--hours", type=float, default=24.0)
    a = ap.parse_args()
    end = time.time() + a.hours * 3600
    backoff = 0
    while time.time() < end:
        t0 = time.time()
        rec = {"t": round(t0, 1)}
        try:
            d = poll()
            rec["now"] = d.get("now")
            rec["ac"] = [{k: x[k] for k in KEEP if k in x and x[k] not in ([], None)}
                         for x in d.get("ac") or []]
            backoff = 0
        except urllib.error.HTTPError as e:
            rec["err"] = f"HTTP {e.code}"
            backoff = min(backoff * 2 or 60, 600) if e.code == 429 else 0
        except Exception as e:  # network hiccups: log and continue
            rec["err"] = repr(e)[:200]
        with open(a.out, "a") as f:
            f.write(json.dumps(rec, separators=(",", ":")) + "\n")
        time.sleep(max(1.0, a.interval - (time.time() - t0)) + backoff)


if __name__ == "__main__":
    main()
