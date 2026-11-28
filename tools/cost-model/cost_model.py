#!/usr/bin/env python3
"""Itaverso cost model (#17). Python 3 stdlib only, no network, no API keys.

Turns tools/cost-model/params.json into the tables quoted in
docs/research/cost-model.md.

Usage:
  python3 tools/cost-model/cost_model.py                       # all tables (Markdown)
  python3 tools/cost-model/cost_model.py --json                # the same numbers as JSON
  python3 tools/cost-model/cost_model.py --set retries.styleRetryRate=0.5
  python3 tools/cost-model/cost_model.py --params other.json

Every figure is a range [low, high]:
  low  = warm browser session, half of the retries re-render, the cheaper fit
  high = cold session per frame, every retry re-renders, the dearer fit
Google is shown twice: best-case billing ($0, only root requests billed) and
worst-case billing (every tile request billed at the published tiers).
"""
import argparse
import json
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))


# ---------------------------------------------------------------- inputs

def load(path, overrides):
    with open(path, encoding="utf-8") as f:
        p = json.load(f)
    for item in overrides:
        key, _, raw = item.partition("=")
        node = p
        parts = key.split(".")
        for k in parts[:-1]:
            node = node[k]
        node[parts[-1]] = json.loads(raw)
    return p


# ---------------------------------------------------------------- Google

def google_fit(p):
    """Split requests per cold view into fixed + per-m2, from views rendered at
    two frame sizes at the 2 m level. Returns a list of (fixed, perM2)."""
    g = p["google"]
    fits = []
    for ids in g["pairs"]:
        for vid in ids:
            rows = [m for m in g["measured"] if m["id"] == vid and m["minGeM"] == 2 and not m.get("warm")]
            big = max(rows, key=lambda m: m["frameM"])
            small = min(rows, key=lambda m: m["frameM"])
            a_big, a_small = big["frameM"] ** 2, small["frameM"] ** 2
            per_m2 = (big["requests"] - small["requests"]) / (a_big - a_small)
            fixed = small["requests"] - per_m2 * a_small
            fits.append({"view": vid, "fixed": fixed, "perM2": per_m2})
    return fits


def requests_per_render(p, frame_m, core_m, lod):
    """[low, high] Google requests for one base render."""
    g = p["google"]
    lod_f = 1.0 if lod == 2 else g["lod4Factor"]
    warm, cold = [], []
    for fit in google_fit(p):
        warm.append(fit["fixed"] / g["warmBatchSize"] + fit["perM2"] * core_m ** 2 * g["warmEdgeFactor"])
        cold.append(fit["fixed"] + fit["perM2"] * frame_m ** 2)
    return min(warm) * lod_f, max(cold) * lod_f


def google_usd_worst(requests, p, free=True):
    """Tiered price for one month's requests (worst-case billing)."""
    g = p["google"]
    left = max(0.0, requests - (g["freePerMonth"] if free else 0))
    usd, prev = 0.0, g["freePerMonth"] if free else 0
    for upto, price in g["tiers"]:
        if left <= 0:
            break
        width = (upto - prev) if upto is not None else left
        take = min(left, width)
        usd += take / 1000.0 * price
        left -= take
        prev = upto if upto is not None else prev
    return usd


# ---------------------------------------------------------------- scenario

BASELINE = {"mpp": 0.25, "output": "1k", "neighbours": False, "lod": 2}


def geometry(p, s):
    """Cells per area, frame width and core width (metres of image plane)."""
    grid = p["grid"]
    mpp = s["mpp"]
    if s["output"] == "2k-wide":
        # 2048 px frame, 1792 px core at the same m/px: the same ground per
        # cell as the 1k grid at twice the m/px.
        key = format(mpp * 2, "g")
        frame_m, core_m = 2 * grid["framePx"] * mpp, 2 * grid["cellPx"] * mpp
    else:
        key = format(mpp, "g")
        frame_m, core_m = grid["framePx"] * mpp, grid["cellPx"] * mpp
    if key not in grid["cellsByMpp"]:
        raise SystemExit(f"no cell counts for {key} m/px in params.json (run count_tiles.py --mpp={key})")
    return grid["cellsByMpp"][key], frame_m, core_m


def usd_per_call(p, s):
    x = p["xai"]
    base = x["usdPerCall"]["1k_2inputs"]  # base render + style reference
    if s["output"] in ("2k-wide", "2k-detail"):
        base += x["twoKSurchargeUsd"]
    if s["neighbours"]:
        n = x["neighbourInputsAvg"]
        return base + n * x["extraInputUsdLow"], base + n * x["extraInputUsdHigh"]
    return base, base


def area_costs(p, s, cells):
    r = p["retries"]
    calls = cells * (1 + r["styleRetryRate"])
    renders_lo = cells * (1 + r["renderFailRate"] + r["styleRetryRate"] * r["rerenderShareLow"])
    renders_hi = cells * (1 + r["renderFailRate"] + r["styleRetryRate"] * r["rerenderShareHigh"])
    return calls, renders_lo, renders_hi


def run(p, s):
    cells_by_area, frame_m, core_m = geometry(p, s)
    req_lo, req_hi = requests_per_render(p, frame_m, core_m, s["lod"])
    call_lo, call_hi = usd_per_call(p, s)
    flat = p["google"]["tiers"][0][1]
    rows = []
    for a in p["grid"]["areas"]:
        cells = cells_by_area[a["key"]]
        calls, rl, rh = area_costs(p, s, cells)
        g_lo, g_hi = rl * req_lo, rh * req_hi
        rows.append({
            "key": a["key"], "name": a["name"], "phase": a["phase"], "issue": a["issue"],
            "cells": cells, "calls": calls, "renders": [rl, rh],
            "xaiUsd": [calls * call_lo, calls * call_hi],
            "googleRequests": [g_lo, g_hi],
            # per area: first paid tier, no free allowance (areas share a month)
            "googleWorstUsd": [g_lo / 1000 * flat, g_hi / 1000 * flat],
        })

    def total(sel):
        rs = [r for r in rows if sel(r)]
        t = {k: sum(r[k] for r in rs) for k in ("cells", "calls")}
        for k in ("renders", "xaiUsd", "googleRequests"):
            t[k] = [sum(r[k][0] for r in rs), sum(r[k][1] for r in rs)]
        return t

    phases = sorted({r["phase"] for r in rows})
    per_phase = {ph: total(lambda r, ph=ph: r["phase"] == ph) for ph in phases}
    # Worst-case billing: each phase priced as its own month (tiers + free 1,000).
    for t in per_phase.values():
        t["googleWorstUsd"] = [google_usd_worst(t["googleRequests"][0], p), google_usd_worst(t["googleRequests"][1], p)]
    tot = total(lambda r: True)
    tot["googleWorstUsd"] = [sum(per_phase[ph]["googleWorstUsd"][i] for ph in phases) for i in (0, 1)]
    for t in list(per_phase.values()) + [tot]:
        t["totalWorstUsd"] = [t["xaiUsd"][0] + t["googleWorstUsd"][0], t["xaiUsd"][1] + t["googleWorstUsd"][1]]
        t["totalBestUsd"] = t["xaiUsd"]          # Google best case = $0
        t["totalWorstXaiCoveredUsd"] = t["googleWorstUsd"]
        t["actionsMinutes"] = actions_minutes(p, t, frame_m)
    return {"scenario": s, "frameM": frame_m, "coreM": core_m,
            "requestsPerRender": [req_lo, req_hi], "usdPerCall": [call_lo, call_hi],
            "areas": rows, "phases": per_phase, "total": tot}


def actions_minutes(p, t, frame_m):
    """Runner minutes. Render time scales with frame area (renderSeconds is for a 256 m frame)."""
    a = p["actions"]
    render_s = a["renderSeconds"] * (frame_m / 256.0) ** 2
    jobs = math.ceil(t["calls"] / p["google"]["warmBatchSize"])
    out = []
    for renders in t["renders"]:
        m = renders * render_s / 60 + t["calls"] * a["xaiSeconds"] / a["xaiParallel"] / 60 + jobs * a["jobOverheadMinutes"]
        out.append(m)
    return out


SCENARIOS = [
    ("Baseline: 0.25 m/px, 1k, reference, no neighbours, 2 m detail", {}),
    ("0.35 m/px", {"mpp": 0.35}),
    ("0.5 m/px, 2 m detail (SSE 4)", {"mpp": 0.5}),
    ("0.5 m/px, 4 m detail (SSE 8)", {"mpp": 0.5, "lod": 4}),
    ("2k wide: 0.25 m/px, 512 m frame", {"output": "2k-wide"}),
    ("2k detail: 256 m frame drawn at 2048 px", {"output": "2k-detail"}),
    ("Baseline + neighbour conditioning", {"neighbours": True}),
    ("Baseline at 4 m detail", {"lod": 4}),
    ("2k wide + neighbours", {"output": "2k-wide", "neighbours": True}),
    ("Dearest: 2k detail + neighbours", {"output": "2k-detail", "neighbours": True}),
]


# ---------------------------------------------------------------- output

def usd(v):
    return f"${v:,.0f}" if v >= 10 else f"${v:,.2f}"


def rng(pair, fmt=usd):
    lo, hi = pair
    return fmt(lo) if abs(hi - lo) < 0.005 else f"{fmt(lo)}–{fmt(hi)}"


def num(v):
    return f"{v:,.0f}"


def trial(p, results):
    t = p["trial"]
    used_worst = google_usd_worst(t["googleRequestsAlreadyUsed"], p)
    left = t["googleTrialUsd"] - used_worst
    return used_worst, left


def markdown(p, base, results):
    out = []
    w = out.append
    fits = google_fit(p)
    w("## Google requests per base render (derived)\n")
    w("| Fit from view | Fixed per cold view | Per m² of image plane |")
    w("|---|---|---|")
    for f in fits:
        w(f"| {f['view']} | {f['fixed']:.0f} | {f['perM2']:.5f} |")
    w("")
    w("| Scenario | Frame (m) | Core (m) | Requests per render (warm–cold) | $ per xAI call |")
    w("|---|---|---|---|---|")
    for label, r in results:
        w(f"| {label} | {r['frameM']:.0f} | {r['coreM']:.0f} | {rng(r['requestsPerRender'], num)} | {rng(r['usdPerCall'], lambda v: f'${v:.2f}')} |")
    w("")

    w("## Baseline per phase area\n")
    w("| Area | Phase | Issue | Cells | xAI calls | Google requests | xAI $ | Google $ best | Google $ worst |")
    w("|---|---|---|---|---|---|---|---|---|")
    for a in base["areas"]:
        w(f"| {a['name']} | {a['phase']} | #{a['issue']} | {a['cells']} | {num(a['calls'])} | {rng(a['googleRequests'], num)} | "
          f"{rng(a['xaiUsd'])} | $0 | {rng(a['googleWorstUsd'])} |")
    for ph, t in base["phases"].items():
        w(f"| **Phase {ph}** | {ph} | | **{t['cells']}** | **{num(t['calls'])}** | **{rng(t['googleRequests'], num)}** | "
          f"**{rng(t['xaiUsd'])}** | **$0** | **{rng(t['googleWorstUsd'])}** |")
    t = base["total"]
    w(f"| **Total** | | | **{t['cells']}** | **{num(t['calls'])}** | **{rng(t['googleRequests'], num)}** | "
      f"**{rng(t['xaiUsd'])}** | **$0** | **{rng(t['googleWorstUsd'])}** |")
    w("")
    w("Per-area Google worst case uses the first paid tier ($%.2f per 1,000) with no free allowance; "
      "phase rows and the total price each phase as its own month with the free 1,000 and the tiers." % p["google"]["tiers"][0][1])
    w("")

    w("## Options, whole city\n")
    w("| Option | Cells | xAI calls | xAI $ | Google requests | Google $ worst | Total, Google best | Total, Google worst | Total worst if xAI is covered | Actions min |")
    w("|---|---|---|---|---|---|---|---|---|---|")
    for label, r in results:
        t = r["total"]
        w(f"| {label} | {t['cells']} | {num(t['calls'])} | {rng(t['xaiUsd'])} | {rng(t['googleRequests'], num)} | {rng(t['googleWorstUsd'])} | "
          f"{rng(t['totalBestUsd'])} | {rng(t['totalWorstUsd'])} | {rng(t['totalWorstXaiCoveredUsd'])} | {rng(t['actionsMinutes'], num)} |")
    w("")

    w("## Options, Phase 2 only (#46 + #47)\n")
    w("| Option | Cells | xAI calls | xAI $ | Google requests | Google $ worst | Total, Google best | Total, Google worst | Actions min |")
    w("|---|---|---|---|---|---|---|---|---|")
    for label, r in results:
        t = r["phases"][2]
        w(f"| {label} | {t['cells']} | {num(t['calls'])} | {rng(t['xaiUsd'])} | {rng(t['googleRequests'], num)} | {rng(t['googleWorstUsd'])} | "
          f"{rng(t['totalBestUsd'])} | {rng(t['totalWorstUsd'])} | {rng(t['actionsMinutes'], num)} |")
    w("")

    used, left = trial(p, results)
    tr = p["trial"]
    w("## Google free-trial fit (worst-case billing)\n")
    w(f"- Trial credit: R$ {tr['googleTrialBrl']:,.2f} ≈ US$ {tr['googleTrialUsd']}.")
    w(f"- Already used, worst case: {num(tr['googleRequestsAlreadyUsed'])} requests ≈ {usd(used)}. Left: ≈ {usd(left)}.")
    w("")
    w("| Option | Phase 2 Google $ worst | Fits what is left? | Whole city Google $ worst | Fits? | Cells the credit left would buy (warm–cold) |")
    w("|---|---|---|---|---|---|")
    flat = p["google"]["tiers"][0][1]
    for label, r in results:
        ph2 = r["phases"][2]["googleWorstUsd"]
        tot = r["total"]["googleWorstUsd"]
        fit = lambda pair: "yes" if pair[1] <= left else ("only warm" if pair[0] <= left else "no")
        per_cell = [r["total"]["googleRequests"][i] / r["total"]["cells"] / 1000 * flat for i in (0, 1)]
        cells_lo = left / per_cell[1]
        cells_hi = left / per_cell[0]
        w(f"| {label} | {rng(ph2)} | {fit(ph2)} | {rng(tot)} | {fit(tot)} | {num(cells_hi)}–{num(cells_lo)} |")
    w("")
    return "\n".join(out)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--params", default=os.path.join(HERE, "params.json"))
    ap.add_argument("--set", action="append", default=[], metavar="path=value",
                    help="override a parameter, e.g. retries.styleRetryRate=0.5")
    ap.add_argument("--json", action="store_true")
    args = ap.parse_args()
    p = load(args.params, args.set)
    results = [(label, run(p, {**BASELINE, **over})) for label, over in SCENARIOS]
    base = results[0][1]
    if args.json:
        json.dump({"googleFit": google_fit(p), "trialUsedWorstUsd": trial(p, results)[0],
                   "results": [{"label": l, **r} for l, r in results]}, sys.stdout, indent=1)
        print()
    else:
        r = p["retries"]
        print(f"Parameters: retry rate {r['styleRetryRate']:.0%}, re-render share {r['rerenderShareLow']:.0%}–{r['rerenderShareHigh']:.0%}, "
              f"render failures {r['renderFailRate']:.0%}; {p['xai']['neighbourInputsAvg']} neighbour inputs on average when conditioning.\n")
        print(markdown(p, base, results))


if __name__ == "__main__":
    main()
