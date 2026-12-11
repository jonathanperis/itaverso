//! Tile atlas (#148): every cell and every pyramid tile as a WGS84 polygon with its
//! generation and QA metadata, for audits. Written as `atlas.gpkg` (GeoPackage) and
//! `atlas.geojson` next to `coverage.json`.
//!
//! Inputs, all from the `tiles/` folder of the `tiles` branch (plus `pipeline/cells.json` for
//! cells not drawn yet): `coverage.json`, `runs/*.json`, `ledger.jsonl`, `stitched/index.json`
//! and, when they have run, the land/water audit `qa/audit.json` and the photo audit
//! `qa/photo-audit.json` (#149). Only geometry and metadata: no pixels (ADR-001).
//!
//! Footprints are at ground level (h = 0): the four core corners of a cell (or a tile's
//! corners) through [`px_to_lonlat`]. A tall object drawn in a cell can stand on the ground of
//! the cell below it on screen, because the camera is tilted 45° (1 m of height is 2.83 px up
//! the screen, docs/grid.md).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use itaverso_shared::grid::{CELL_PX, Cell, PxRect, cell_core_px, px_to_lonlat};
use itaverso_shared::pyramid::{MAX_LEVEL, TileId, WORLD_LEVEL};
use serde_json::Value;

use crate::build::{self, Hashes};
use crate::gpkg::{ColType as T, Layer, Ring, Row, Val};
use crate::source::Source;

/// `x<i>_y<j>`, the cell id used everywhere in the pipeline.
pub fn cell_id(c: Cell) -> String {
    format!("x{}_y{}", c.i, c.j)
}

/// Ground footprint (h = 0) of a canvas-px rectangle: closed, counter-clockwise ring of
/// (lon, lat), as GeoJSON (RFC 7946) and most tools expect.
pub fn footprint(r: PxRect) -> Ring {
    let corners = [(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)];
    let mut ring: Ring = corners
        .iter()
        .map(|&(x, y)| {
            let p = px_to_lonlat(x, y, 0.0);
            [p.lon, p.lat]
        })
        .collect();
    ring.push(ring[0]);
    if signed_area(&ring) < 0.0 {
        ring.reverse();
    }
    ring
}

/// Twice the signed area of a closed ring (positive = counter-clockwise).
pub fn signed_area(ring: &[[f64; 2]]) -> f64 {
    ring.windows(2)
        .map(|w| w[0][0] * w[1][1] - w[1][0] * w[0][1])
        .sum()
}

/// Even-odd point in polygon test.
#[cfg(test)]
pub fn contains(ring: &[[f64; 2]], p: [f64; 2]) -> bool {
    let mut inside = false;
    for w in ring.windows(2) {
        let (a, b) = (w[0], w[1]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
        {
            inside = !inside;
        }
    }
    inside
}

/// Everything the atlas is built from.
pub struct Inputs {
    pub coverage: Value,
    /// `pipeline/cells.json`, for cells not in coverage.json yet.
    pub cells: Option<Value>,
    pub runs: Vec<Value>,
    pub ledger: Vec<Value>,
    pub stitched: Option<Value>,
    pub audit: Option<Value>,
    /// `qa/photo-audit.json` (#149): each cell against its Google photo, satellite and OSM roads.
    pub photo_audit: Option<Value>,
}

impl Inputs {
    /// Reads the inputs from a `tiles/` folder. Only `coverage.json` is required.
    pub fn load(tiles_dir: &Path, cells_json: Option<&Path>) -> Result<Self, String> {
        let read = |p: &Path| -> Result<Option<Value>, String> {
            match std::fs::read_to_string(p) {
                Ok(t) => serde_json::from_str(&t)
                    .map(Some)
                    .map_err(|e| format!("{}: {e}", p.display())),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(format!("{}: {e}", p.display())),
            }
        };
        let coverage = read(&tiles_dir.join("coverage.json"))?
            .ok_or_else(|| format!("{}: no coverage.json", tiles_dir.display()))?;
        let cells = match cells_json {
            Some(p) => Some(read(p)?.ok_or_else(|| format!("{}: not found", p.display()))?),
            None => None,
        };
        let mut runs = Vec::new();
        if let Ok(dir) = std::fs::read_dir(tiles_dir.join("runs")) {
            let mut paths: Vec<_> = dir
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "json"))
                .collect();
            paths.sort();
            for p in paths {
                runs.extend(read(&p)?);
            }
        }
        let ledger = match std::fs::read_to_string(tiles_dir.join("ledger.jsonl")) {
            Ok(t) => t
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| serde_json::from_str(l).map_err(|e| format!("ledger.jsonl: {e}")))
                .collect::<Result<_, _>>()?,
            Err(_) => Vec::new(),
        };
        Ok(Self {
            coverage,
            cells,
            runs,
            ledger,
            stitched: read(&tiles_dir.join("stitched/index.json"))?,
            audit: read(&tiles_dir.join("qa/audit.json"))?,
            photo_audit: read(&tiles_dir.join("qa/photo-audit.json"))?,
        })
    }
}

/// The atlas: `cells`, `tiles`, `runs`, `areas` and `cell_tiles` (one row per cell and z 8
/// tile it is drawn into).
pub struct Atlas {
    pub layers: Vec<Layer>,
    /// `coverage.json`'s `updated`, used as the GeoPackage `last_change`.
    pub updated: String,
}

impl Atlas {
    #[cfg(test)]
    pub fn layer(&self, name: &str) -> &Layer {
        self.layers
            .iter()
            .find(|l| l.name == name)
            .expect("known layer")
    }
}

fn text(v: &Value) -> Val {
    match v {
        Value::String(s) => Val::Text(s.clone()),
        Value::Null => Val::Null,
        Value::Array(a) if a.is_empty() => Val::Null,
        Value::Array(a) => Val::Text(
            a.iter()
                .map(|x| x.as_str().map_or_else(|| x.to_string(), str::to_string))
                .collect::<Vec<_>>()
                .join(","),
        ),
        other => Val::Text(other.to_string()),
    }
}
fn int(v: &Value) -> Val {
    v.as_i64().map_or(Val::Null, Val::Int)
}
fn real(v: &Value) -> Val {
    v.as_f64().map_or(Val::Null, Val::Real)
}
fn boolean(v: &Value) -> Val {
    v.as_bool().map_or(Val::Null, Val::Bool)
}
fn hex(h: u64) -> String {
    format!("{h:016x}")
}

const CELL_COLUMNS: [(&str, T); 63] = [
    ("id", T::Text),
    ("i", T::Int),
    ("j", T::Int),
    ("area", T::Text),
    ("phase", T::Int),
    ("issue", T::Int),
    ("status", T::Text),
    ("qa_mark", T::Text),
    ("qa_note", T::Text),
    ("qa_at", T::DateTime),
    ("qa_run", T::Text),
    ("file", T::Text),
    ("model", T::Text),
    ("prompt_version", T::Text),
    ("prompt_sha256", T::Text),
    ("reference_sha256", T::Text),
    ("request_id", T::Text),
    ("run_id", T::Text),
    ("run_url", T::Text),
    ("attempt", T::Int),
    ("attempts", T::Int),
    ("rerolls", T::Int),
    ("cost_usd", T::Real),
    ("xai_usd_total", T::Real),
    ("xai_calls_total", T::Int),
    ("flag_reasons", T::Text),
    ("geometry_score", T::Real),
    ("sea_share", T::Real),
    ("seam_mad_after", T::Real),
    ("google_requests", T::Int),
    ("zdr_confirmed", T::Bool),
    ("updated", T::DateTime),
    ("audit_score", T::Real),
    ("audit_suspect", T::Bool),
    ("audit_reasons", T::Text),
    ("audit_land_offshore", T::Real),
    ("audit_water_on_land", T::Real),
    ("audit_dark", T::Real),
    ("audit_rock", T::Real),
    ("osm_water_share", T::Real),
    ("photo_score", T::Real),
    ("photo_suspect", T::Bool),
    ("photo_reasons", T::Text),
    ("photo_structure", T::Real),
    ("photo_shift_px", T::Text),
    ("photo_land_water", T::Real),
    ("photo_class_agreement", T::Real),
    ("photo_invented", T::Real),
    ("photo_missing", T::Real),
    ("photo_dark", T::Real),
    ("photo_road_drawing", T::Real),
    ("photo_sat_land_water", T::Real),
    ("photo_sat_vegetation", T::Real),
    ("photo_run_id", T::Text),
    ("photo_audited", T::DateTime),
    ("core_hash", T::Text),
    ("source_sha256", T::Text),
    ("procedural_sea", T::Bool),
    ("core_x0", T::Int),
    ("core_y0", T::Int),
    ("centre_lon", T::Real),
    ("centre_lat", T::Real),
    ("tiles_z8", T::Text),
];

const TILE_COLUMNS: [(&str, T); 8] = [
    ("z", T::Int),
    ("x", T::Int),
    ("y", T::Int),
    ("hash", T::Text),
    ("r2_key", T::Text),
    ("n_cells", T::Int),
    ("cells", T::Text),
    ("base_cells", T::Text),
];

const RUN_COLUMNS: [(&str, T); 18] = [
    ("run_id", T::Text),
    ("url", T::Text),
    ("started", T::DateTime),
    ("finished", T::DateTime),
    ("area", T::Text),
    ("prompt_version", T::Text),
    ("batch", T::Int),
    ("done", T::Int),
    ("flagged", T::Int),
    ("stop_reason", T::Text),
    ("xai_calls", T::Int),
    ("xai_images", T::Int),
    ("xai_usd", T::Real),
    ("google_requests", T::Int),
    ("google_root_requests", T::Int),
    ("google_usd", T::Real),
    ("google_worst_usd", T::Real),
    ("zdr_confirmed", T::Bool),
];

/// Cells that paint some of each pyramid tile, at every level (a parent has the union of its
/// children's cells).
pub fn tile_cells(src: &dyn Source, hashes: &Hashes) -> BTreeMap<TileId, BTreeSet<Cell>> {
    let mut out: BTreeMap<TileId, BTreeSet<Cell>> = BTreeMap::new();
    for t in hashes.keys().filter(|t| t.z == WORLD_LEVEL) {
        out.insert(*t, src.tile_cells(*t).into_iter().collect());
    }
    for z in (0..WORLD_LEVEL).rev() {
        let level: Vec<(TileId, BTreeSet<Cell>)> = out
            .range(TileId::new(z + 1, 0, 0)..TileId::new(z + 2, 0, 0))
            .map(|(t, c)| (*t, c.clone()))
            .collect();
        for (t, cells) in level {
            out.entry(t.parent().expect("z > 0"))
                .or_default()
                .extend(cells);
        }
    }
    for t in hashes.keys().filter(|t| t.z == MAX_LEVEL) {
        out.insert(*t, src.hires_tile_cells(*t).into_iter().collect());
    }
    out
}

/// Builds the atlas. `opt` must carry the same encoder settings as the pyramid build, so tile
/// hashes match `manifest.txt` and the R2 keys.
pub fn build(inp: &Inputs, src: &dyn Source, opt: &build::Options) -> Result<Atlas, String> {
    let hashes = build::hash_pyramid(src, opt);
    let by_tile = tile_cells(src, &hashes);
    let mut tiles_of: HashMap<Cell, Vec<TileId>> = HashMap::new();
    for (t, cells) in &by_tile {
        for c in cells {
            tiles_of.entry(*c).or_default().push(*t);
        }
    }
    let core_hash: HashMap<Cell, u64> = src.cell_hashes().into_iter().collect();

    // Areas: name, phase, issue; and every cell of the plan.
    let mut areas: HashMap<String, (Value, Value, Value)> = HashMap::new();
    let mut planned: BTreeMap<Cell, String> = BTreeMap::new();
    if let Some(cj) = &inp.cells {
        for a in cj["areas"].as_array().into_iter().flatten() {
            let key = a["key"].as_str().unwrap_or_default().to_string();
            for c in a["cells"].as_array().into_iter().flatten() {
                if let (Some(i), Some(j)) = (c[0].as_i64(), c[1].as_i64()) {
                    planned.insert(Cell::new(i as i32, j as i32), key.clone());
                }
            }
            areas.insert(
                key,
                (a["name"].clone(), a["phase"].clone(), a["issue"].clone()),
            );
        }
    }
    for (k, a) in inp.coverage["areas"].as_object().into_iter().flatten() {
        areas.insert(
            k.clone(),
            (a["name"].clone(), a["phase"].clone(), a["issue"].clone()),
        );
    }

    let empty = serde_json::Map::new();
    let cov = inp.coverage["cells"].as_object().unwrap_or(&empty);
    let mut cells: BTreeMap<Cell, (String, Value)> = BTreeMap::new();
    for (id, c) in cov {
        let (Some(i), Some(j)) = (c["i"].as_i64(), c["j"].as_i64()) else {
            return Err(format!("coverage.json cell {id}: no i/j"));
        };
        cells.insert(Cell::new(i as i32, j as i32), (id.clone(), c.clone()));
    }
    for (c, area) in &planned {
        cells.entry(*c).or_insert_with(|| {
            (
                cell_id(*c),
                serde_json::json!({"i": c.i, "j": c.j, "area": area, "status": "todo"}),
            )
        });
    }

    // cells the stitcher draws with no stored tile (open sea outside the plan, #137)
    if let Some(st) = &inp.stitched {
        for (id, e) in st["cells"].as_object().into_iter().flatten() {
            if let (Some(i), Some(j)) = (e["i"].as_i64(), e["j"].as_i64()) {
                let c = Cell::new(i as i32, j as i32);
                cells.entry(c).or_insert_with(|| {
                    let mut v = serde_json::json!({"i": i, "j": j, "area": e["area"],
                        "status": e["status"], "model": e["model"],
                        "prompt_version": e["prompt_version"]});
                    if v["status"].is_null() {
                        v["status"] = "done".into();
                    }
                    (id.clone(), v)
                });
            }
        }
    }

    let run_url: HashMap<&str, &str> = inp
        .runs
        .iter()
        .filter_map(|r| Some((r["run_id"].as_str()?, r["url"].as_str()?)))
        .collect();
    let mut spend: HashMap<&str, (f64, i64)> = HashMap::new();
    for l in &inp.ledger {
        // xAI calls: `kind: "call"` (a failed request may have no cost), or the first run's
        // rows, written before `kind` existed. Not `procedural` sea rows (no call, $0).
        let call = match l["kind"].as_str() {
            Some(k) => k == "call",
            None => l["cost_usd"].is_number(),
        };
        if let (true, Some(c)) = (call, l["cell"].as_str()) {
            let e = spend.entry(c).or_default();
            e.0 += l["cost_usd"].as_f64().unwrap_or(0.0);
            e.1 += 1;
        }
    }
    let null = Value::Null;
    let stitched = |id: &str| {
        inp.stitched
            .as_ref()
            .map_or(&null, |s| &s["cells"][id])
            .clone()
    };
    let audit = |id: &str| inp.audit.as_ref().map_or(&null, |a| &a["cells"][id]);
    let photo = |id: &str| inp.photo_audit.as_ref().map_or(&null, |a| &a["cells"][id]);

    let mut cell_rows = Vec::new();
    let mut link_rows = Vec::new();
    for (cell, (id, c)) in &cells {
        let area = c["area"].as_str().unwrap_or_default();
        let (_, phase, issue) = areas.get(area).cloned().unwrap_or_default();
        let st = stitched(id);
        let au = audit(id);
        let ph = photo(id);
        let pm = &ph["metrics"];
        let ring = footprint(cell_core_px(*cell));
        let centre = px_to_lonlat(
            f64::from(cell.i) * CELL_PX,
            f64::from(cell.j) * CELL_PX,
            0.0,
        );
        let z8: Vec<TileId> = tiles_of
            .get(cell)
            .into_iter()
            .flatten()
            .filter(|t| t.z == WORLD_LEVEL)
            .copied()
            .collect();
        for t in &z8 {
            link_rows.push(Row {
                geom: None,
                vals: vec![
                    Val::Text(id.clone()),
                    Val::Int(t.x.into()),
                    Val::Int(t.y.into()),
                ],
            });
        }
        let z8: Vec<String> = z8.iter().map(|t| format!("{}/{}", t.x, t.y)).collect();
        let run_id = c["run_id"].as_str();
        let (usd, calls) = spend.get(id.as_str()).copied().unwrap_or_default();
        let core = cell_core_px(*cell);
        let vals = vec![
            Val::Text(id.clone()),
            Val::Int(cell.i.into()),
            Val::Int(cell.j.into()),
            Val::Text(area.to_string()),
            int(&phase),
            if c["issue"].is_null() {
                int(&issue)
            } else {
                int(&c["issue"])
            },
            text(&c["status"]),
            text(&c["review"]["mark"]),
            text(&c["review"]["note"]),
            text(&c["review"]["ts"]),
            text(&c["review"]["qa_run"]),
            text(&c["file"]),
            text(&c["model"]),
            text(&c["prompt_version"]),
            text(&c["prompt_sha256"]),
            text(&c["reference_sha256"]),
            text(&c["request_id"]),
            run_id.map_or(Val::Null, |r| Val::Text(r.into())),
            run_id
                .and_then(|r| run_url.get(r))
                .map_or(Val::Null, |u| Val::Text((*u).into())),
            int(&c["attempt"]),
            int(&c["attempts"]),
            int(&c["rerolls"]),
            real(&c["cost_usd"]),
            if calls > 0 {
                Val::Real((usd * 1e4).round() / 1e4)
            } else {
                Val::Null
            },
            if calls > 0 {
                Val::Int(calls)
            } else {
                Val::Null
            },
            text(&c["reasons"]),
            real(&c["checks"]["geometry"]),
            real(&c["checks"]["sea_share"]),
            real(&c["seam"]["mad_after"]),
            int(&c["render"]["google_requests"]),
            boolean(&c["zdr_confirmed"]),
            text(&c["updated"]),
            real(&au["score"]),
            boolean(&au["suspect"]),
            text(&au["reasons"]),
            real(&au["metrics"]["land_offshore"]),
            real(&au["metrics"]["water_on_land"]),
            real(&au["metrics"]["dark"]),
            real(&au["metrics"]["rock"]),
            real(&au["osm_water_share"]),
            real(&ph["score"]),
            boolean(&ph["suspect"]),
            text(&ph["reasons"]),
            real(&pm["structure"]),
            text(&pm["shift_px"]),
            real(&pm["land_water"]),
            real(&pm["class_agreement"]),
            real(&pm["invented"]),
            real(&pm["missing"]),
            real(&pm["dark"]),
            real(&pm["roads"]["drawing"]),
            real(&pm["satellite"]["land_water"]),
            real(&pm["satellite"]["vegetation"]),
            text(&ph["run_id"]),
            text(&ph["audited"]),
            core_hash
                .get(cell)
                .map_or(Val::Null, |h| Val::Text(hex(*h))),
            text(&st["source_sha256"]),
            boolean(&st["procedural_sea"]),
            Val::Int(core.x0 as i64),
            Val::Int(core.y0 as i64),
            Val::Real(centre.lon),
            Val::Real(centre.lat),
            if z8.is_empty() {
                Val::Null
            } else {
                Val::Text(z8.join(" "))
            },
        ];
        cell_rows.push(Row {
            geom: Some(ring),
            vals,
        });
    }

    let mut area_keys: Vec<&String> = areas.keys().collect();
    area_keys.sort();
    let area_rows = area_keys
        .into_iter()
        .map(|k| {
            let (name, phase, issue) = &areas[k];
            Row {
                geom: None,
                vals: vec![Val::Text(k.clone()), text(name), int(phase), int(issue)],
            }
        })
        .collect();

    let tile_rows = hashes
        .iter()
        .map(|(t, h)| {
            let cs = by_tile.get(t).cloned().unwrap_or_default();
            let ids: Vec<String> = cs.iter().map(|c| cell_id(*c)).collect();
            Row {
                geom: Some(footprint(t.canvas_rect())),
                vals: vec![
                    Val::Int(t.z.into()),
                    Val::Int(t.x.into()),
                    Val::Int(t.y.into()),
                    Val::Text(hex(*h)),
                    Val::Text(format!("t/{}/{}/{}-{}.webp", t.z, t.x, t.y, hex(*h))),
                    Val::Int(ids.len() as i64),
                    if ids.is_empty() {
                        Val::Null
                    } else {
                        Val::Text(ids.join(" "))
                    },
                    {
                        let b = src.tile_base_cells(*t);
                        if b.is_empty() {
                            Val::Null
                        } else {
                            Val::Text(b.join(" "))
                        }
                    },
                ],
            }
        })
        .collect();

    let mut runs: Vec<&Value> = inp.runs.iter().collect();
    runs.sort_by(|a, b| {
        a["started"]
            .as_str()
            .cmp(&b["started"].as_str())
            .then(a["run_id"].as_str().cmp(&b["run_id"].as_str()))
    });
    let len = |v: &Value| v.as_array().map_or(Val::Null, |a| Val::Int(a.len() as i64));
    let run_rows = runs
        .iter()
        .map(|r| Row {
            geom: None,
            vals: vec![
                text(&r["run_id"]),
                text(&r["url"]),
                text(&r["started"]),
                text(&r["finished"]),
                text(&r["area"]),
                text(&r["prompt_version"]),
                len(&r["batch"]),
                len(&r["done"]),
                len(&r["flagged"]),
                text(&r["stop_reason"]),
                int(&r["xai"]["calls"]),
                int(&r["xai"]["images"]),
                real(&r["xai"]["cost_usd"]),
                int(&r["google"]["requests"]),
                int(&r["google"]["root_requests"]),
                // `est_usd` (root requests x 0.006, as coverage.json); early runs: `best_usd`
                real(if r["google"]["est_usd"].is_number() {
                    &r["google"]["est_usd"]
                } else {
                    &r["google"]["best_usd"]
                }),
                real(&r["google"]["worst_usd"]),
                boolean(&r["zdr_confirmed"]),
            ],
        })
        .collect();

    let mut osm = if inp.audit.is_some() {
        " audit_* scores compare the stitched core with OpenStreetMap water (© OpenStreetMap contributors, ODbL)."
    } else {
        ""
    }
    .to_string();
    if inp.photo_audit.is_some() {
        osm.push_str(
            " photo_* scores compare the stitched core with the Google 3D render and 2D satellite \
             of the cell (used only inside the audit job, never stored) and OpenStreetMap roads (#149).",
        );
    }
    let layers = vec![
        Layer {
            name: "cells",
            description: format!(
                "Itaverso generation cells (#148): ground footprint (h = 0) of each 896 px core, \
                 with generation and QA metadata. Tall objects drawn in a cell can stand on the \
                 ground of the cell below it (45° camera).{osm}"
            ),
            geometry: true,
            columns: CELL_COLUMNS.to_vec(),
            rows: cell_rows,
        },
        Layer {
            name: "tiles",
            description: "Itaverso deep-zoom pyramid tiles (z 0-9, 512 px): ground footprint, \
                          input hash (manifest.txt) and R2 key t/z/x/y-<hash>.webp."
                .into(),
            geometry: true,
            columns: TILE_COLUMNS.to_vec(),
            rows: tile_rows,
        },
        Layer {
            name: "runs",
            description: "Generation runs (tiles/runs/*.json): date, area, prompt and spend."
                .into(),
            geometry: false,
            columns: RUN_COLUMNS.to_vec(),
            rows: run_rows,
        },
        Layer {
            name: "areas",
            description: "Neighbourhoods (pipeline/cells.json, coverage.json): name, phase, issue."
                .into(),
            geometry: false,
            columns: vec![
                ("area", T::Text),
                ("name", T::Text),
                ("phase", T::Int),
                ("issue", T::Int),
            ],
            rows: area_rows,
        },
        Layer {
            name: "cell_tiles",
            description: "The z 8 pyramid tiles each cell is drawn into. At level z the tile is \
                          (x >> (8 - z), y >> (8 - z))."
                .into(),
            geometry: false,
            columns: vec![("cell_id", T::Text), ("x", T::Int), ("y", T::Int)],
            rows: link_rows,
        },
    ];
    Ok(Atlas {
        layers,
        updated: inp.coverage["updated"]
            .as_str()
            .unwrap_or("1970-01-01T00:00:00.000Z")
            .to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use itaverso_shared::grid::{LonLat, ORIGIN, geodetic_to_ecef, lonlat_to_cell, lonlat_to_px};

    #[test]
    fn igreja_matriz_is_in_cell_0_0() {
        assert_eq!(lonlat_to_cell(ORIGIN), Cell::new(0, 0));
        // the documented constants (docs/grid.md, OSM way 444654386)
        assert_eq!((ORIGIN.lon, ORIGIN.lat), (-46.78859, -24.18321));
        let ring = footprint(cell_core_px(Cell::new(0, 0)));
        assert!(contains(&ring, [ORIGIN.lon, ORIGIN.lat]));
        assert!(!contains(
            &footprint(cell_core_px(Cell::new(1, 0))),
            [ORIGIN.lon, ORIGIN.lat]
        ));
    }

    #[test]
    fn lonlat_px_round_trip_within_a_centimetre() {
        for (lon, lat) in [
            (-46.78859, -24.18321),
            (-46.8024, -24.19757),
            (-46.82454, -24.20494),
            (-46.75329, -24.16198),
            (-46.95, -24.3),
            (-46.62, -24.1),
        ] {
            let p = LonLat::new(lon, lat, 0.0);
            let (px, py) = lonlat_to_px(p);
            let back = px_to_lonlat(px, py, 0.0);
            let (a, b) = (geodetic_to_ecef(p), geodetic_to_ecef(back));
            let d = ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
            assert!(d < 0.01, "({lon}, {lat}): {d} m");
        }
    }

    #[test]
    fn cell_polygon_contains_its_centre_and_is_ccw() {
        for c in [
            Cell::new(0, 0),
            Cell::new(-19, 1),
            Cell::new(19, -1),
            Cell::new(-9, 2),
        ] {
            let ring = footprint(cell_core_px(c));
            assert_eq!(ring.len(), 5);
            assert_eq!(ring[0], ring[4]);
            assert!(signed_area(&ring) > 0.0, "{c:?} counter-clockwise");
            let centre = px_to_lonlat(f64::from(c.i) * CELL_PX, f64::from(c.j) * CELL_PX, 0.0);
            assert!(contains(&ring, [centre.lon, centre.lat]), "{c:?}");
            // 224 m across the screen x 317 m of ground up it (docs/grid.md)
            let ecef = |p: [f64; 2]| geodetic_to_ecef(LonLat::new(p[0], p[1], 0.0));
            let d = |a: [f64; 2], b: [f64; 2]| {
                let (a, b) = (ecef(a), ecef(b));
                ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
            };
            let mut sides = [d(ring[0], ring[1]), d(ring[1], ring[2])];
            sides.sort_by(f64::total_cmp);
            assert!((sides[0] - 224.0).abs() < 0.05, "{sides:?}");
            assert!(
                (sides[1] - 224.0 * std::f64::consts::SQRT_2).abs() < 0.05,
                "{sides:?}"
            );
        }
    }

    #[test]
    fn writes_a_geopackage_with_the_standard_tables() {
        use crate::source::{Frame, StitchedCores};
        let frames = [(0, 0, 1u64), (1, 0, 2), (0, 1, 3)]
            .map(|(i, j, hash)| Frame {
                cell: Cell::new(i, j),
                path: std::path::PathBuf::new(),
                hash,
            })
            .to_vec();
        let src = StitchedCores::from_frames("test".into(), frames);
        let inp = Inputs {
            coverage: serde_json::json!({
                "updated": "2026-11-28T00:00:00.000Z",
                "areas": {"centro": {"name": "Centro", "phase": 2, "issue": 46}},
                "cells": {
                    "x0_y0": {"i": 0, "j": 0, "area": "centro", "status": "done", "run_id": "1",
                              "cost_usd": 0.08, "review": {"mark": "accept", "note": "ok"}},
                    "x1_y0": {"i": 1, "j": 0, "area": "centro", "status": "flagged", "reasons": ["seam"]},
                    "x0_y1": {"i": 0, "j": 1, "area": "centro", "status": "done"},
                }
            }),
            cells: Some(serde_json::json!({"areas": [
                {"key": "centro", "name": "Centro", "phase": 2, "issue": 46, "cells": [[0, 0], [2, 2]]}
            ]})),
            runs: vec![
                serde_json::json!({"run_id": "1", "url": "https://example.invalid/1",
                "started": "2026-11-28T00:00:00.000Z", "area": "centro",
                "xai": {"cost_usd": 0.08}, "google": {"est_usd": 0.006, "root_requests": 1}}),
            ],
            ledger: vec![
                serde_json::json!({"cell": "x0_y0", "cost_usd": 0.08}),
                serde_json::json!({"kind": "call", "cell": "x0_y0", "cost_usd": 0.08}),
                serde_json::json!({"kind": "call", "cell": "x0_y0", "cost_usd": null}),
                serde_json::json!({"kind": "procedural", "cell": "x0_y0", "cost_usd": 0}),
                serde_json::json!({"kind": "checks", "cell": "x0_y0"}),
            ],
            stitched: None,
            audit: Some(
                serde_json::json!({"cells": {"x1_y0": {"score": 0.5, "suspect": true,
                "reasons": ["dark"], "metrics": {"dark": 0.2}}}}),
            ),
            photo_audit: Some(
                serde_json::json!({"cells": {"x0_y0": {"score": 1.2, "suspect": true,
                "reasons": ["invented"], "run_id": "9-1", "audited": "2026-11-29T00:00:00.000Z",
                "metrics": {"structure": 0.4, "shift_px": [-8, 4], "invented": 0.12,
                    "roads": {"drawing": 0.7}, "satellite": {"land_water": 0.95}}}}}),
            ),
        };
        let opt = build::Options {
            out: std::path::PathBuf::new(),
            quality: 70.0,
            ..Default::default()
        };
        let a = build(&inp, &src, &opt).unwrap();
        // the three drawn cells plus the planned, undrawn (2, 2)
        assert_eq!(a.layer("cells").rows.len(), 4);
        // hashes are the pyramid builder's: same keys, same values
        let hashes = build::hash_pyramid(&src, &opt);
        let tiles = a.layer("tiles");
        assert_eq!(tiles.rows.len(), hashes.len());
        for r in &tiles.rows {
            let (Val::Int(z), Val::Int(x), Val::Int(y), Val::Text(h), Val::Text(k)) =
                (&r.vals[0], &r.vals[1], &r.vals[2], &r.vals[3], &r.vals[4])
            else {
                panic!("tile row {:?}", r.vals);
            };
            let t = TileId::new(*z as u8, *x as u32, *y as u32);
            assert_eq!(h, &format!("{:016x}", hashes[&t]));
            assert_eq!(k, &format!("t/{z}/{x}/{y}-{h}.webp"));
        }

        let dir = std::env::temp_dir().join(format!("itaverso-atlas-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("atlas.gpkg");
        crate::gpkg::write(&path, &a.layers, &a.updated).unwrap();
        let db = rusqlite::Connection::open(&path).unwrap();
        let q = |sql: &str| -> i64 { db.query_row(sql, [], |r| r.get(0)).unwrap() };
        assert_eq!(q("PRAGMA application_id"), 0x4750_4B47);
        assert_eq!(q("PRAGMA user_version"), 10400);
        for t in [
            "gpkg_spatial_ref_sys",
            "gpkg_contents",
            "gpkg_geometry_columns",
        ] {
            assert_eq!(
                q(&format!(
                    "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = '{t}'"
                )),
                1,
                "{t}"
            );
        }
        assert_eq!(
            q("SELECT count(*) FROM gpkg_spatial_ref_sys WHERE srs_id IN (4326, 0, -1)"),
            3
        );
        assert_eq!(
            q("SELECT count(*) FROM gpkg_contents WHERE data_type = 'features' AND srs_id = 4326"),
            2
        );
        assert_eq!(
            q("SELECT count(*) FROM gpkg_geometry_columns WHERE geometry_type_name = 'POLYGON'"),
            2
        );
        assert_eq!(q("SELECT count(*) FROM cells"), 4);
        assert_eq!(q("SELECT count(*) FROM tiles"), hashes.len() as i64);
        assert_eq!(q("SELECT count(*) FROM runs"), 1);
        assert_eq!(
            q("SELECT CAST(round(google_usd * 1000) AS INTEGER) FROM runs"),
            6
        );
        assert_eq!(q("SELECT xai_calls_total FROM cells WHERE id = 'x0_y0'"), 3);
        assert_eq!(
            q("SELECT count(*) FROM cells WHERE status = 'flagged' AND audit_suspect"),
            1
        );
        assert_eq!(
            q(
                "SELECT count(*) FROM cells WHERE photo_suspect AND photo_reasons = 'invented' \
               AND photo_shift_px = '-8,4' AND photo_sat_land_water > 0.9 AND photo_road_drawing = 0.7"
            ),
            1
        );
        assert_eq!(q("SELECT count(*) FROM cells WHERE photo_score IS NULL"), 3);
        assert_eq!(
            q("SELECT CAST(round(xai_usd_total * 100) AS INTEGER) FROM cells WHERE id = 'x0_y0'"),
            16
        );
        assert_eq!(
            q("SELECT count(*) FROM cells WHERE id = 'x0_y0' AND run_url IS NOT NULL"),
            1
        );
        assert_eq!(
            q("SELECT count(*) FROM cells WHERE status = 'todo' AND tiles_z8 IS NULL"),
            1
        );
        assert_eq!(q("SELECT count(*) FROM areas"), 1);
        let geom: Vec<u8> = db
            .query_row("SELECT geom FROM cells WHERE id = 'x0_y0'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(&geom[..4], b"GP\x00\x03");
        // every cell_tiles row is a real z 8 tile
        assert_eq!(
            q(
                "SELECT count(*) FROM cell_tiles ct LEFT JOIN tiles t ON t.z = 8 AND t.x = ct.x AND t.y = ct.y WHERE t.fid IS NULL"
            ),
            0
        );
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
