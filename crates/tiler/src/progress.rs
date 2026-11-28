//! Public progress page (#37): which cells of the city are drawn, per area and overall.
//!
//! Inputs: `pipeline/cells.json` (every planned cell, per area) and `tiles/coverage.json`
//! (status of each generated cell). Output: `index.html` (self-contained, inline SVG map) and
//! `progress.json`.
//!
//! Only counts and cell positions are published. Costs, request ids, prompt hashes and check
//! scores in `coverage.json` stay in the private repository, and no images are used.

use std::collections::BTreeMap;

use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    Drawn,
    Review,
    ToGo,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    pub key: String,
    pub name: String,
    pub phase: u64,
    pub cells: Vec<(i32, i32, Status)>,
}

impl Area {
    pub fn count(&self, s: Status) -> usize {
        self.cells.iter().filter(|c| c.2 == s).count()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    pub updated: String,
    pub areas: Vec<Area>,
}

impl Progress {
    pub fn from_json(cells: &Value, coverage: &Value) -> Result<Self, String> {
        let mut status: BTreeMap<(i64, i64), Status> = BTreeMap::new();
        if let Some(cs) = coverage["cells"].as_object() {
            for c in cs.values() {
                let (Some(i), Some(j)) = (c["i"].as_i64(), c["j"].as_i64()) else {
                    continue;
                };
                let s = match c["status"].as_str() {
                    Some("done") => Status::Drawn,
                    Some("flagged") => Status::Review,
                    _ => Status::ToGo,
                };
                status.insert((i, j), s);
            }
        }
        let mut areas = Vec::new();
        for a in cells["areas"]
            .as_array()
            .ok_or("cells.json has no `areas`")?
        {
            let key = a["key"].as_str().ok_or("area without key")?.to_string();
            let mut list = Vec::new();
            for c in a["cells"].as_array().ok_or("area without cells")? {
                let (Some(i), Some(j)) = (c[0].as_i64(), c[1].as_i64()) else {
                    return Err(format!("area {key}: bad cell {c}"));
                };
                let s = status.get(&(i, j)).copied().unwrap_or(Status::ToGo);
                list.push((i as i32, j as i32, s));
            }
            areas.push(Area {
                name: a["name"].as_str().unwrap_or(&key).to_string(),
                phase: a["phase"].as_u64().unwrap_or(0),
                key,
                cells: list,
            });
        }
        Ok(Self {
            updated: coverage["updated"].as_str().unwrap_or("").to_string(),
            areas,
        })
    }

    fn totals(&self) -> (usize, usize, usize) {
        let n = |s| self.areas.iter().map(|a| a.count(s)).sum::<usize>();
        (n(Status::Drawn), n(Status::Review), n(Status::ToGo))
    }

    /// Public JSON: counts per area plus each cell's status. Nothing else.
    pub fn to_json(&self) -> Value {
        let (d, r, t) = self.totals();
        json!({
            "updated": self.updated,
            "cells": d + r + t,
            "drawn": d + r,
            "in_review": r,
            "to_go": t,
            "percent": pct(d + r, d + r + t),
            "areas": self.areas.iter().map(|a| {
                let (d, r, t) = (a.count(Status::Drawn), a.count(Status::Review), a.count(Status::ToGo));
                json!({
                    "key": a.key, "name": a.name, "phase": a.phase,
                    "cells": a.cells.len(), "drawn": d + r, "in_review": r, "to_go": t,
                    "percent": pct(d + r, a.cells.len()),
                })
            }).collect::<Vec<_>>(),
            "grid": "docs/grid.md: square cells of 224 m in the camera's image plane, cell (0, 0) on the Igreja Matriz",
        })
    }

    pub fn to_html(&self) -> String {
        let (d, r, t) = self.totals();
        let total = d + r + t;
        let all = self.areas.iter().flat_map(|a| a.cells.iter());
        let (mut i0, mut i1, mut j0, mut j1) = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
        for c in all.clone() {
            (i0, i1, j0, j1) = (i0.min(c.0), i1.max(c.0), j0.min(c.1), j1.max(c.1));
        }
        if total == 0 {
            (i0, i1, j0, j1) = (0, 0, 0, 0);
        }
        let mut rects = String::new();
        for (i, j, s) in all {
            let class = match s {
                Status::Drawn => "d",
                Status::Review => "r",
                Status::ToGo => "t",
            };
            rects.push_str(&format!(
                "<rect class=\"{class}\" x=\"{}\" y=\"{}\" width=\"1\" height=\"1\"/>",
                i - i0,
                j - j0
            ));
        }
        // cells span 0..=i1-i0; the view box adds half a cell of margin on every side
        let (w, h) = (i1 - i0 + 2, j1 - j0 + 2);
        let (mx, my) = (f64::from(-i0) + 0.5, f64::from(-j0) + 0.5);
        let mut rows = String::new();
        for a in &self.areas {
            let drawn = a.count(Status::Drawn) + a.count(Status::Review);
            let p = pct(drawn, a.cells.len());
            rows.push_str(&format!(
                "<tr><td>{}</td><td class=\"n\">{}</td><td class=\"n\">{drawn} / {}</td>\
                 <td><div class=\"bar\" role=\"img\" aria-label=\"{p} % drawn\"><i style=\"width:{p}%\"></i></div></td>\
                 <td class=\"n\">{p} %</td></tr>",
                esc(&a.name),
                a.phase,
                a.cells.len(),
            ));
        }
        let date = self.updated.get(..10).unwrap_or("");
        TEMPLATE
            .replace("{PCT}", &pct(d + r, total).to_string())
            .replace("{DRAWN}", &(d + r).to_string())
            .replace("{TOTAL}", &total.to_string())
            .replace("{TOGO}", &t.to_string())
            .replace("{REVIEW}", &r.to_string())
            .replace("{UPDATED}", &esc(date))
            .replace("{W}", &w.to_string())
            .replace("{H}", &h.to_string())
            .replace("{MX}", &mx.to_string())
            .replace("{MY}", &my.to_string())
            .replace("{RECTS}", &rects)
            .replace("{ROWS}", &rows)
    }
}

/// Percentage with one decimal, rounded down so 100 % means every cell.
fn pct(n: usize, of: usize) -> f64 {
    if of == 0 {
        return 0.0;
    }
    (n as f64 * 1000.0 / of as f64).floor() / 10.0
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const TEMPLATE: &str = r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Itaverso progress</title>
<meta name="description" content="How much of the Itaverso map of Itanhaém is drawn so far.">
<link rel="icon" href="data:,">
<style>
  :root {
    --bg: #f6f4ef; --fg: #1f2328; --muted: #5d636b; --line: #d9d4c9;
    --drawn: #2f7d5b; --review: #d79a2b; --togo: #e4dfd4; --accent: #2a6df4;
  }
  @media (prefers-color-scheme: dark) {
    :root { --bg: #16181c; --fg: #e8e6e1; --muted: #a3a8ae; --line: #33373e;
      --drawn: #4fb387; --review: #e0ac4a; --togo: #2a2e35; --accent: #7aa7ff; }
  }
  * { box-sizing: border-box; }
  body { margin: 0; background: var(--bg); color: var(--fg); font: 16px/1.5 system-ui, -apple-system, "Segoe UI", sans-serif; }
  main { max-width: 960px; margin: 0 auto; padding: 24px 16px 48px; }
  h1 { font-size: 1.5rem; margin: 0 0 4px; }
  .lede { color: var(--muted); margin: 0 0 24px; }
  .big { font-size: 2.5rem; font-weight: 700; line-height: 1.1; font-variant-numeric: tabular-nums; }
  .sub { color: var(--muted); }
  figure { margin: 24px 0; }
  svg { width: 100%; height: auto; display: block; }
  svg .d { fill: var(--drawn); } svg .r { fill: var(--review); } svg .t { fill: var(--togo); }
  svg rect { stroke: var(--bg); stroke-width: .08; }
  svg circle { fill: none; stroke: var(--fg); stroke-width: .18; }
  figcaption { color: var(--muted); font-size: .875rem; display: flex; flex-wrap: wrap; gap: 4px 16px; margin-top: 8px; }
  .k { display: inline-block; width: .8em; height: .8em; border-radius: 2px; vertical-align: -.05em; margin-right: 4px; }
  table { width: 100%; border-collapse: collapse; font-size: .95rem; }
  th, td { text-align: left; padding: 8px 6px; border-bottom: 1px solid var(--line); vertical-align: middle; }
  th { color: var(--muted); font-weight: 600; font-size: .8rem; text-transform: uppercase; letter-spacing: .04em; }
  td.n { font-variant-numeric: tabular-nums; white-space: nowrap; }
  .bar { width: 100%; min-width: 60px; height: 8px; background: var(--togo); border-radius: 4px; overflow: hidden; }
  .bar i { display: block; height: 100%; background: var(--drawn); }
  .scroll { overflow-x: auto; }
  a { color: var(--accent); }
  footer { margin-top: 32px; color: var(--muted); font-size: .85rem; }
</style>
</head>
<body>
<main>
  <h1>Itaverso progress</h1>
  <p class="lede">An illustrated map of Itanhaém, drawn cell by cell. Each square below is one cell of 224 m across. <a href="../">Open the map</a></p>
  <div class="big">{PCT} %</div>
  <div class="sub">{DRAWN} of {TOTAL} cells drawn, {TOGO} to go ({REVIEW} drawn cells are waiting for a quality check). Updated {UPDATED}.</div>
  <figure>
    <svg viewBox="-0.5 -0.5 {W}.0 {H}.0" role="img" aria-label="Map of cells: drawn, waiting for a check, and to go. West is left, the sea is at the bottom.">{RECTS}<circle cx="{MX}" cy="{MY}" r="0.9"/></svg>
    <figcaption><span><span class="k" style="background:var(--drawn)"></span>drawn</span><span><span class="k" style="background:var(--review)"></span>drawn, waiting for a check</span><span><span class="k" style="background:var(--togo)"></span>to go</span><span>Circle: Igreja Matriz de Sant'Ana, where drawing started. West (Peruíbe) is left, the sea is at the bottom.</span></figcaption>
  </figure>
  <div class="scroll">
  <table>
    <thead><tr><th>Area</th><th>Phase</th><th>Cells drawn</th><th style="width:30%">Progress</th><th></th></tr></thead>
    <tbody>{ROWS}</tbody>
  </table>
  </div>
  <footer>3D base data: Google · Image: xAI Grok Imagine · Map data © OpenStreetMap contributors. Area boundaries are the project's own cut lines, not official limits.</footer>
</main>
</body>
</html>
"##;

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Progress {
        let cells = json!({"areas": [
            {"key": "centro", "name": "Centro", "phase": 2, "cells": [[0, 0], [1, 0], [0, 1]]},
            {"key": "far", "name": "Far <away>", "phase": 6, "cells": [[5, -2]]},
        ]});
        let cov = json!({"updated": "2026-11-28T04:51:26Z", "totals": {"xai_usd": 12.44},
        "cells": {
            "x0_y0": {"i": 0, "j": 0, "status": "done", "cost_usd": 0.08, "request_id": "secret-ish"},
            "x1_y0": {"i": 1, "j": 0, "status": "flagged", "cost_usd": 0.08},
        }});
        Progress::from_json(&cells, &cov).unwrap()
    }

    #[test]
    fn counts_per_area() {
        let p = sample();
        let j = p.to_json();
        assert_eq!(j["cells"], 4);
        assert_eq!(j["drawn"], 2);
        assert_eq!(j["in_review"], 1);
        assert_eq!(j["percent"], 50.0);
        assert_eq!(j["areas"][0]["percent"], 66.6);
        assert_eq!(j["areas"][1]["to_go"], 1);
    }

    #[test]
    fn publishes_no_costs_or_ids() {
        let p = sample();
        for out in [p.to_json().to_string(), p.to_html()] {
            for word in ["cost", "usd", "12.44", "request", "secret", "$"] {
                assert!(!out.contains(word), "{word} leaked");
            }
        }
        let html = p.to_html();
        assert!(html.contains("Far &lt;away&gt;"));
        assert!(html.contains("2026-11-28"));
        // 4 cells drawn as rects, grid 6 x 4 (i 0..5, j -2..1) plus half a cell each side
        assert_eq!(html.matches("<rect ").count(), 4);
        assert!(html.contains("viewBox=\"-0.5 -0.5 7.0 5.0\""));
    }
}
