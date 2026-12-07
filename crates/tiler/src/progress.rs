//! Public progress page (#37): which cells of the city are drawn, per area and overall.
//!
//! The page shares the map viewer's look (#129): paper, dark-brown ink, terracotta; Portuguese
//! by default and English by `navigator.language`.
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
                 <td><div class=\"bar\" aria-hidden=\"true\"><i style=\"width:{p}%\"></i></div></td>\
                 <td class=\"p\"><span class=\"num\" data-v=\"{p}\">{p}</span>%</td></tr>",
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
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<title>Itaverso · progresso</title>
<meta name="description" content="Quanto do mapa ilustrado de Itanhaém já foi desenhado, área por área. Itaverso, um projeto de Jonathan Peris.">
<meta name="author" content="Jonathan Peris">
<meta name="theme-color" content="#e8e4dc">
<link rel="canonical" href="https://jonathanperis.dev/itaverso/progress/">
<link rel="icon" href="../favicon.ico" sizes="48x48">
<link rel="icon" href="../favicon.svg" type="image/svg+xml">
<link rel="apple-touch-icon" href="../apple-touch-icon.png">
<link rel="manifest" href="../site.webmanifest">
<meta property="og:type" content="website">
<meta property="og:site_name" content="Itaverso">
<meta property="og:url" content="https://jonathanperis.dev/itaverso/progress/">
<meta property="og:title" content="Itaverso · progresso do mapa">
<meta property="og:description" content="Quanto do mapa ilustrado de Itanhaém já foi desenhado, área por área.">
<meta property="og:locale" content="pt_BR">
<meta property="og:locale:alternate" content="en_US">
<meta property="og:image" content="https://jonathanperis.dev/itaverso/og-image.jpg">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta name="twitter:card" content="summary_large_image">
<style>
  /* Same material as the map viewer (#129): paper, dark-brown ink, terracotta. */
  :root {
    color-scheme: light;
    --paper: #e8e4dc; --card: #faf6ee; --ink: #3b2a1e; --ink-2: #6b5545; --hair: rgba(59, 42, 30, .13);
    --accent: #b4532e; --accent-ink: #9c4524;
    --drawn: #b4532e; --review: #d9a54a; --togo: #d9d1c2;
    --shadow: 0 1px 2px rgba(59, 42, 30, .06), 0 10px 30px -14px rgba(59, 42, 30, .28);
    --s-1: 4px; --s-2: 8px; --s-3: 12px; --s-4: 16px; --s-5: 24px; --s-6: 32px; --s-7: 48px;
    --r-1: 8px; --r-2: 12px; --r-3: 20px;
    --sans: system-ui, -apple-system, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif;
    --serif: "Iowan Old Style", "Palatino Linotype", Palatino, "Book Antiqua", Georgia, serif;
  }
  * { box-sizing: border-box; }
  body { margin: 0; background: var(--paper); color: var(--ink); font: 15px/1.55 var(--sans); -webkit-font-smoothing: antialiased; }
  a { color: var(--accent-ink); text-underline-offset: 2px; text-decoration-thickness: 1px; }
  :focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; border-radius: 4px; }
  main { max-width: 880px; margin: 0 auto; padding: max(var(--s-4), env(safe-area-inset-top)) max(var(--s-4), env(safe-area-inset-right)) var(--s-7) max(var(--s-4), env(safe-area-inset-left)); }
  header { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: var(--s-3) var(--s-4); padding: var(--s-2) 0 var(--s-6); }
  .mark { color: inherit; text-decoration: none; }
  .mark b { display: block; font: 600 21px/1.1 var(--serif); }
  .mark small { display: block; margin-top: 2px; font-size: 10.5px; letter-spacing: .09em; text-transform: uppercase; color: var(--ink-2); }
  .open { display: inline-flex; align-items: center; min-height: 44px; padding: 0 var(--s-4); border-radius: 999px; background: var(--ink); color: var(--card); font-weight: 600; font-size: 14px; text-decoration: none; }
  .open:hover { background: #2b1e15; }
  .tools { display: flex; flex-wrap: wrap; align-items: center; justify-content: flex-end; gap: var(--s-2) var(--s-3); margin-left: auto; }
  @media (max-width: 380px) { .tools { gap: var(--s-2); } .open { padding: 0 var(--s-3); font-size: 13px; } }
  .lang { display: inline-flex; padding: 2px; border-radius: 999px; background: rgba(59,42,30,.07); }
  .lang a { min-width: 34px; padding: 6px 9px; border-radius: 999px; font-size: 12px; font-weight: 600; letter-spacing: .06em; line-height: 1; text-align: center; color: var(--ink-2); text-decoration: none; }
  .lang a:hover { color: var(--ink); }
  .lang a[aria-current] { background: var(--card); color: var(--ink); box-shadow: 0 1px 2px rgba(59,42,30,.18); }
  .hero { display: grid; gap: var(--s-2); }
  .eyebrow { margin: 0; font-size: 11px; font-weight: 600; letter-spacing: .09em; text-transform: uppercase; color: var(--ink-2); }
  h1 { margin: 0; font: 600 clamp(44px, 11vw, 64px)/1 var(--serif); letter-spacing: -.02em; font-variant-numeric: tabular-nums; }
  h1 .pc { font-size: .5em; letter-spacing: 0; }
  .of { font: 400 19px/1.3 var(--serif); }
  .meter { height: 6px; margin: var(--s-3) 0 var(--s-1); border-radius: 3px; background: rgba(59, 42, 30, .1); overflow: hidden; }
  .meter i { display: block; height: 100%; background: var(--accent); border-radius: 3px; }
  .sub { margin: 0; color: var(--ink-2); font-size: 14px; }
  .card { margin-top: var(--s-6); padding: var(--s-5); background: var(--card); border: 1px solid var(--hair); border-radius: var(--r-3); box-shadow: var(--shadow); }
  @media (max-width: 560px) { .card { padding: var(--s-4); border-radius: var(--r-2); } }
  h2 { margin: 0 0 var(--s-4); font-size: 11px; font-weight: 600; letter-spacing: .09em; text-transform: uppercase; color: var(--ink-2); }
  figure { margin: 0; }
  svg { width: 100%; height: auto; display: block; }
  svg .d { fill: var(--drawn); } svg .r { fill: var(--review); } svg .t { fill: var(--togo); }
  svg rect { stroke: var(--card); stroke-width: .1; }
  svg circle { fill: none; stroke: var(--ink); stroke-width: .16; }
  figcaption { color: var(--ink-2); font-size: 13px; display: flex; flex-wrap: wrap; gap: var(--s-1) var(--s-4); margin-top: var(--s-4); }
  .k { display: inline-block; width: 10px; height: 10px; border-radius: 3px; vertical-align: -1px; margin-right: 6px; }
  .note { flex-basis: 100%; }
  .scroll { overflow-x: auto; }
  table { width: 100%; border-collapse: collapse; font-size: 14px; }
  th, td { text-align: left; padding: 10px 8px; border-bottom: 1px solid var(--hair); vertical-align: middle; }
  th:first-child, td:first-child { padding-left: 0; } th:last-child, td:last-child { padding-right: 0; }
  tr:last-child td { border-bottom: 0; }
  th { color: var(--ink-2); font-weight: 600; font-size: 11px; text-transform: uppercase; letter-spacing: .09em; }
  td.n { font-variant-numeric: tabular-nums; white-space: nowrap; color: var(--ink-2); }
  td.p { font-variant-numeric: tabular-nums; white-space: nowrap; text-align: right; font-weight: 600; }
  @media (max-width: 560px) { th:nth-child(2), td:nth-child(2), th:nth-child(3), td:nth-child(3) { display: none; } }
  .bar { width: 100%; min-width: 64px; height: 6px; background: rgba(59, 42, 30, .1); border-radius: 3px; overflow: hidden; }
  .bar i { display: block; height: 100%; background: var(--accent); border-radius: 3px; }
  footer { margin-top: var(--s-6); color: var(--ink-2); font-size: 13px; }
  footer p { margin: 0 0 var(--s-2); }
</style>
</head>
<body>
<main>
  <header>
    <a class="mark" href="../"><b>Itaverso</b><small>Itanhaém · SP</small></a>
    <div class="tools">
      <nav class="lang" aria-label="Idioma" data-en-aria="Language"><a href="?lang=pt" hreflang="pt-BR" lang="pt-BR" data-lang="pt" aria-current="true">PT</a><a href="?lang=en" hreflang="en-US" lang="en-US" data-lang="en">EN</a></nav>
      <a class="open" href="../" data-en="Open the map">Abrir o mapa</a>
    </div>
  </header>
  <section class="hero" aria-labelledby="pct">
    <p class="eyebrow" data-en="Progress">Progresso</p>
    <h1 id="pct"><span class="num" data-v="{PCT}">{PCT}</span><span class="pc">%</span></h1>
    <div class="of" data-en="of the planned map drawn">do mapa planejado já desenhado</div>
    <div class="meter" aria-hidden="true"><i style="width:{PCT}%"></i></div>
    <p class="sub" data-en="{DRAWN} of {TOTAL} cells drawn, {TOGO} to go ({REVIEW} drawn cells are waiting for a quality check). Updated {UPDATED}.">{DRAWN} de {TOTAL} células desenhadas, faltam {TOGO} ({REVIEW} aguardam uma revisão de qualidade). Atualizado em {UPDATED}.</p>
  </section>
  <section class="card">
    <h2 data-en="Cells of 224 m">Células de 224 m</h2>
    <figure>
      <svg viewBox="-0.5 -0.5 {W}.0 {H}.0" role="img" aria-label="Mapa das células: desenhadas, aguardando revisão e a desenhar. O oeste fica à esquerda e o mar embaixo." data-en-aria="Map of cells: drawn, waiting for a check, and to go. West is left, the sea is at the bottom.">{RECTS}<circle cx="{MX}" cy="{MY}" r="0.9"/></svg>
      <figcaption><span><span class="k" style="background:var(--drawn)"></span><span data-en="drawn">desenhada</span></span><span><span class="k" style="background:var(--review)"></span><span data-en="drawn, waiting for a check">desenhada, aguardando revisão</span></span><span><span class="k" style="background:var(--togo)"></span><span data-en="to go">a desenhar</span></span><span class="note" data-en="Circle: Igreja Matriz de Sant'Ana, where drawing started. West (Peruíbe) is left, the sea is at the bottom.">Círculo: Igreja Matriz de Sant'Ana, onde o desenho começou. O oeste (Peruíbe) fica à esquerda e o mar embaixo.</span></figcaption>
    </figure>
  </section>
  <section class="card">
    <h2 data-en="By area">Por área</h2>
    <div class="scroll">
    <table>
      <thead><tr><th data-en="Area">Área</th><th data-en="Phase">Fase</th><th data-en="Cells">Células</th><th style="width:28%"><span class="sr" data-en="Progress">Progresso</span></th><th></th></tr></thead>
      <tbody>{ROWS}</tbody>
    </table>
    </div>
  </section>
  <footer>
    <p><span data-en="Made by">Feito por</span> <a href="https://jonathanperis.dev" target="_blank" rel="noopener">Jonathan Peris</a>.</p>
    <p data-en="3D base: Google · Illustration: xAI Grok Imagine, Google Gemini · Map data © OpenStreetMap contributors.">Base 3D: Google · Ilustração: xAI Grok Imagine, Google Gemini · Dados de mapa © colaboradores do OpenStreetMap.</p>
    <p data-en="Area boundaries are the project's own cut lines, not official limits.">Os limites das áreas são linhas de corte do projeto, não limites oficiais.</p>
  </footer>
</main>
<style>.sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }</style>
<script>
  // PT-BR is the main language and EN the second (#44): ?lang=pt|en, then the saved choice, else PT-BR.
  (function () {
    var KEY = 'itaverso.lang', q = new URLSearchParams(location.search), p = q.get('lang'), s = null;
    try { s = localStorage.getItem(KEY); } catch (e) {}
    var en = (p || s || 'pt').toLowerCase().indexOf('en') === 0;
    if (p) { try { localStorage.setItem(KEY, en ? 'en' : 'pt'); } catch (e) {} }
    document.querySelectorAll('[data-lang]').forEach(function (a) {
      var on = (a.getAttribute('data-lang') === 'en') === en;
      if (on) a.setAttribute('aria-current', 'true'); else a.removeAttribute('aria-current');
      a.addEventListener('click', function (ev) {
        ev.preventDefault(); if (on) return;
        var to = a.getAttribute('data-lang');
        try { localStorage.setItem(KEY, to); } catch (e) {}
        var parts = location.search.slice(1).split('&').filter(function (x) { return x && x.indexOf('lang=') !== 0; });
        if (to !== 'pt') parts.push('lang=' + to);
        location.replace(location.pathname + (parts.length ? '?' + parts.join('&') : '') + location.hash);
      });
    });
    if (en) {
      document.documentElement.lang = 'en-US';
      document.title = 'Itaverso · map progress';
      document.querySelectorAll('[data-en]').forEach(function (el) { el.textContent = el.getAttribute('data-en'); });
      document.querySelectorAll('[data-en-aria]').forEach(function (el) { el.setAttribute('aria-label', el.getAttribute('data-en-aria')); });
    }
    var fmt = new Intl.NumberFormat(en ? 'en' : 'pt-BR', { maximumFractionDigits: 1 });
    document.querySelectorAll('.num').forEach(function (el) { el.textContent = fmt.format(+el.getAttribute('data-v')); });
  })();
</script>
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
