//! A minimal GeoPackage 1.4 writer (OGC 12-128r18) and a GeoJSON writer for the same layers.
//!
//! Only what the tile atlas (#148) needs: WGS84 (EPSG:4326) polygon feature tables and plain
//! attribute tables. Geometries are GeoPackage binary: the `GP` header with an xy envelope,
//! then little-endian WKB. No spatial index (a few thousand features; QGIS and GDAL scan them
//! instantly), no extensions.

use std::path::Path;

use rusqlite::types::{ToSql, ToSqlOutput};
use rusqlite::{Connection, params};

/// A closed polygon ring, (lon, lat) degrees, counter-clockwise, first point repeated last.
pub type Ring = Vec<[f64; 2]>;

/// EPSG:4326, the only spatial reference system used.
pub const SRS_ID: i32 = 4326;

/// Column type, as a GeoPackage data type name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColType {
    Int,
    Real,
    Text,
    Bool,
    DateTime,
}

impl ColType {
    fn sql(self) -> &'static str {
        match self {
            Self::Int => "INTEGER",
            Self::Real => "REAL",
            Self::Text => "TEXT",
            Self::Bool => "BOOLEAN",
            Self::DateTime => "DATETIME",
        }
    }
}

/// One attribute value.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
    Bool(bool),
}

impl ToSql for Val {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(match self {
            Self::Null => ToSqlOutput::from(rusqlite::types::Null),
            Self::Int(v) => ToSqlOutput::from(*v),
            Self::Real(v) if v.is_finite() => ToSqlOutput::from(*v),
            Self::Real(_) => ToSqlOutput::from(rusqlite::types::Null),
            Self::Text(s) => ToSqlOutput::from(s.as_str()),
            Self::Bool(b) => ToSqlOutput::from(i64::from(*b)),
        })
    }
}

impl Val {
    fn json(&self) -> serde_json::Value {
        match self {
            Self::Null => serde_json::Value::Null,
            Self::Int(v) => (*v).into(),
            Self::Real(v) => {
                serde_json::Number::from_f64(*v).map_or(serde_json::Value::Null, Into::into)
            }
            Self::Text(s) => s.as_str().into(),
            Self::Bool(b) => (*b).into(),
        }
    }
}

/// One feature (with a polygon) or attribute row (without).
#[derive(Clone, Debug)]
pub struct Row {
    pub geom: Option<Ring>,
    pub vals: Vec<Val>,
}

/// A table: polygon features when `geometry`, plain attributes otherwise.
#[derive(Clone, Debug)]
pub struct Layer {
    pub name: &'static str,
    pub description: String,
    pub geometry: bool,
    pub columns: Vec<(&'static str, ColType)>,
    pub rows: Vec<Row>,
}

impl Layer {
    /// Bounding box (min lon, min lat, max lon, max lat) of every geometry.
    pub fn bbox(&self) -> Option<[f64; 4]> {
        let mut b: Option<[f64; 4]> = None;
        for p in self.rows.iter().filter_map(|r| r.geom.as_ref()).flatten() {
            let e = b.get_or_insert([p[0], p[1], p[0], p[1]]);
            *e = [
                e[0].min(p[0]),
                e[1].min(p[1]),
                e[2].max(p[0]),
                e[3].max(p[1]),
            ];
        }
        b
    }
}

/// GeoPackage binary of a polygon with one ring: `GP` header (version 0, little endian, xy
/// envelope), srs id, envelope `[minx, maxx, miny, maxy]`, then WKB Polygon (type 3).
pub fn gp_polygon(ring: &[[f64; 2]]) -> Vec<u8> {
    let mut b = Vec::with_capacity(8 + 32 + 13 + ring.len() * 16);
    b.extend_from_slice(b"GP");
    b.push(0); // version 1 of the binary format
    b.push(0b0000_0011); // little endian (bit 0), envelope kind 1 = [minx, maxx, miny, maxy]
    b.extend_from_slice(&SRS_ID.to_le_bytes());
    let fold =
        |k: usize, f: fn(f64, f64) -> f64, init: f64| ring.iter().map(|p| p[k]).fold(init, f);
    for v in [
        fold(0, f64::min, f64::INFINITY),
        fold(0, f64::max, f64::NEG_INFINITY),
        fold(1, f64::min, f64::INFINITY),
        fold(1, f64::max, f64::NEG_INFINITY),
    ] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.push(1); // WKB little endian
    b.extend_from_slice(&3u32.to_le_bytes()); // Polygon
    b.extend_from_slice(&1u32.to_le_bytes()); // one ring
    b.extend_from_slice(&(ring.len() as u32).to_le_bytes());
    for p in ring {
        b.extend_from_slice(&p[0].to_le_bytes());
        b.extend_from_slice(&p[1].to_le_bytes());
    }
    b
}

const WGS84_WKT: &str = r#"GEOGCS["WGS 84",DATUM["WGS_1984",SPHEROID["WGS 84",6378137,298.257223563,AUTHORITY["EPSG","7030"]],AUTHORITY["EPSG","6326"]],PRIMEM["Greenwich",0,AUTHORITY["EPSG","8901"]],UNIT["degree",0.0174532925199433,AUTHORITY["EPSG","9122"]],AXIS["Latitude",NORTH],AXIS["Longitude",EAST],AUTHORITY["EPSG","4326"]]"#;

/// Writes `layers` to a new GeoPackage at `path` (replacing it). `last_change` is the
/// ISO 8601 timestamp recorded in `gpkg_contents` (pass the input's date so that the same
/// input gives the same file).
pub fn write(path: &Path, layers: &[Layer], last_change: &str) -> Result<(), String> {
    let tmp = path.with_extension("gpkg.tmp");
    let _ = std::fs::remove_file(&tmp);
    let e = |e: rusqlite::Error| format!("{}: {e}", tmp.display());
    let mut db = Connection::open(&tmp).map_err(e)?;
    // 'GPKG' and version 1.4.0 (Requirement 2)
    db.execute_batch("PRAGMA application_id = 1196444487; PRAGMA user_version = 10400;")
        .map_err(e)?;
    let tx = db.transaction().map_err(e)?;
    tx.execute_batch(
        "CREATE TABLE gpkg_spatial_ref_sys (
           srs_name TEXT NOT NULL, srs_id INTEGER PRIMARY KEY, organization TEXT NOT NULL,
           organization_coordsys_id INTEGER NOT NULL, definition TEXT NOT NULL, description TEXT);
         CREATE TABLE gpkg_contents (
           table_name TEXT NOT NULL PRIMARY KEY, data_type TEXT NOT NULL, identifier TEXT UNIQUE,
           description TEXT DEFAULT '', last_change DATETIME NOT NULL
             DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
           min_x DOUBLE, min_y DOUBLE, max_x DOUBLE, max_y DOUBLE, srs_id INTEGER,
           CONSTRAINT fk_gc_r_srs_id FOREIGN KEY (srs_id) REFERENCES gpkg_spatial_ref_sys(srs_id));
         CREATE TABLE gpkg_geometry_columns (
           table_name TEXT NOT NULL, column_name TEXT NOT NULL, geometry_type_name TEXT NOT NULL,
           srs_id INTEGER NOT NULL, z TINYINT NOT NULL, m TINYINT NOT NULL,
           CONSTRAINT pk_geom_cols PRIMARY KEY (table_name, column_name),
           CONSTRAINT uk_gc_table_name UNIQUE (table_name),
           CONSTRAINT fk_gc_tn FOREIGN KEY (table_name) REFERENCES gpkg_contents(table_name),
           CONSTRAINT fk_gc_srs FOREIGN KEY (srs_id) REFERENCES gpkg_spatial_ref_sys(srs_id));",
    )
    .map_err(e)?;
    let srs = "INSERT INTO gpkg_spatial_ref_sys VALUES (?1, ?2, ?3, ?4, ?5, ?6)";
    tx.execute(
        srs,
        params![
            "WGS 84 geodetic",
            4326,
            "EPSG",
            4326,
            WGS84_WKT,
            "longitude/latitude coordinates in decimal degrees on the WGS 84 spheroid"
        ],
    )
    .map_err(e)?;
    tx.execute(
        srs,
        params![
            "Undefined cartesian SRS",
            -1,
            "NONE",
            -1,
            "undefined",
            "undefined cartesian coordinate reference system"
        ],
    )
    .map_err(e)?;
    tx.execute(
        srs,
        params![
            "Undefined geographic SRS",
            0,
            "NONE",
            0,
            "undefined",
            "undefined geographic coordinate reference system"
        ],
    )
    .map_err(e)?;

    for l in layers {
        let mut cols = vec!["fid INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL".to_string()];
        if l.geometry {
            cols.push("geom POLYGON".into());
        }
        cols.extend(
            l.columns
                .iter()
                .map(|(n, t)| format!("\"{n}\" {}", t.sql())),
        );
        tx.execute_batch(&format!(
            "CREATE TABLE \"{}\" ({});",
            l.name,
            cols.join(", ")
        ))
        .map_err(e)?;
        let (data_type, srs, bbox) = if l.geometry {
            ("features", Some(SRS_ID), l.bbox())
        } else {
            ("attributes", None, None)
        };
        let bb = |k: usize| bbox.map(|b| b[k]);
        tx.execute(
            "INSERT INTO gpkg_contents VALUES (?1, ?2, ?1, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                l.name,
                data_type,
                l.description,
                last_change,
                bb(0),
                bb(1),
                bb(2),
                bb(3),
                srs
            ],
        )
        .map_err(e)?;
        if l.geometry {
            tx.execute(
                "INSERT INTO gpkg_geometry_columns VALUES (?1, 'geom', 'POLYGON', ?2, 0, 0)",
                params![l.name, SRS_ID],
            )
            .map_err(e)?;
        }
        let names: Vec<String> = l
            .geometry
            .then(|| "geom".to_string())
            .into_iter()
            .chain(l.columns.iter().map(|(n, _)| format!("\"{n}\"")))
            .collect();
        let marks: Vec<String> = (1..=names.len()).map(|k| format!("?{k}")).collect();
        let mut st = tx
            .prepare(&format!(
                "INSERT INTO \"{}\" ({}) VALUES ({})",
                l.name,
                names.join(", "),
                marks.join(", ")
            ))
            .map_err(e)?;
        for r in &l.rows {
            if r.vals.len() != l.columns.len() {
                return Err(format!(
                    "{}: row has {} values for {} columns",
                    l.name,
                    r.vals.len(),
                    l.columns.len()
                ));
            }
            let geom = r.geom.as_deref().map(gp_polygon);
            let mut ps: Vec<&dyn ToSql> = Vec::with_capacity(names.len());
            if l.geometry {
                ps.push(&geom);
            }
            ps.extend(r.vals.iter().map(|v| v as &dyn ToSql));
            st.execute(ps.as_slice()).map_err(e)?;
        }
    }
    tx.commit().map_err(e)?;
    db.close().map_err(|(_, err)| e(err))?;
    std::fs::rename(&tmp, path).map_err(|err| format!("{}: {err}", path.display()))
}

/// Rounds a GeoJSON coordinate to 1e-6 degree (about 0.1 m; the GeoPackage keeps full
/// precision). Keeps the file small enough to commit (#148).
fn round6(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

/// The same layers as one GeoJSON FeatureCollection: every feature has a `layer` property;
/// attribute tables go into a top-level member of their own name (GeoJSON foreign members,
/// ignored by tools that do not know them). Null values are left out.
pub fn geojson(layers: &[Layer], meta: serde_json::Value) -> serde_json::Value {
    let mut features = Vec::new();
    let mut out = serde_json::Map::new();
    out.insert("type".into(), "FeatureCollection".into());
    if let serde_json::Value::Object(m) = meta {
        out.extend(m);
    }
    for l in layers {
        let props = |r: &Row| {
            let mut p = serde_json::Map::new();
            if l.geometry {
                p.insert("layer".into(), l.name.into());
            }
            for ((n, _), v) in l.columns.iter().zip(&r.vals) {
                if *v != Val::Null {
                    p.insert((*n).into(), v.json());
                }
            }
            p
        };
        if l.geometry {
            for r in &l.rows {
                let coords: Vec<[f64; 2]> = r
                    .geom
                    .iter()
                    .flatten()
                    .map(|p| [round6(p[0]), round6(p[1])])
                    .collect();
                features.push(serde_json::json!({
                    "type": "Feature",
                    "geometry": {"type": "Polygon", "coordinates": [coords]},
                    "properties": props(r),
                }));
            }
        } else {
            out.insert(
                l.name.into(),
                l.rows
                    .iter()
                    .map(|r| serde_json::Value::Object(props(r)))
                    .collect(),
            );
        }
    }
    out.insert("features".into(), features.into());
    serde_json::Value::Object(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gp_header_and_wkb() {
        let ring = vec![[1.0, 2.0], [3.0, 2.0], [3.0, 5.0], [1.0, 2.0]];
        let b = gp_polygon(&ring);
        assert_eq!(&b[..4], b"GP\x00\x03");
        assert_eq!(i32::from_le_bytes(b[4..8].try_into().unwrap()), 4326);
        let env: Vec<f64> = (0..4)
            .map(|k| f64::from_le_bytes(b[8 + 8 * k..16 + 8 * k].try_into().unwrap()))
            .collect();
        assert_eq!(env, [1.0, 3.0, 2.0, 5.0]);
        // WKB: byte order, type 3, 1 ring, 4 points, 16 bytes each
        assert_eq!(b[40], 1);
        assert_eq!(u32::from_le_bytes(b[41..45].try_into().unwrap()), 3);
        assert_eq!(u32::from_le_bytes(b[49..53].try_into().unwrap()), 4);
        assert_eq!(b.len(), 53 + 4 * 16);
    }
}
