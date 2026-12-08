//! The Rust constants must match `tools/grid/params.json`, the single source of the grid
//! parameters (docs/grid.md: "Change the parameters there, not here").

use itaverso_shared::{grid, pyramid, season};
use serde_json::Value;

#[test]
fn constants_match_params_json() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/grid/params.json");
    let p: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let f = |v: &Value| v.as_f64().unwrap();

    assert_eq!(f(&p["origin"]["lon"]), grid::ORIGIN.lon);
    assert_eq!(f(&p["origin"]["lat"]), grid::ORIGIN.lat);
    assert_eq!(f(&p["origin"]["h"]), grid::ORIGIN.h);
    assert_eq!(p["camera"]["projection"], "orthographic");
    assert_eq!(f(&p["camera"]["headingDeg"]), grid::HEADING_DEG);
    assert_eq!(f(&p["camera"]["pitchDeg"]), grid::PITCH_DEG);
    assert_eq!(f(&p["tile"]["metresPerPx"]), grid::METRES_PER_PX);
    assert_eq!(f(&p["tile"]["cellPx"]), grid::CELL_PX);
    assert_eq!(f(&p["tile"]["framePx"]), grid::FRAME_PX);
    assert_eq!(f(&p["tile"]["overlapPx"]), grid::OVERLAP_PX);
    assert_eq!(f(&p["tile"]["featherPx"]), grid::FEATHER_PX);
    assert_eq!(f(&p["pyramid"]["tilePx"]), f64::from(pyramid::TILE_PX));
}

#[test]
fn centro_cells_match_cells_json() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../pipeline/cells.json");
    let doc: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let centro = doc["areas"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["key"] == "centro")
        .expect("centro area in pipeline/cells.json");
    let mut want: Vec<(i32, i32)> = centro["cells"]
        .as_array()
        .unwrap()
        .iter()
        .map(|pair| {
            let arr = pair.as_array().unwrap();
            (
                arr[0].as_i64().unwrap() as i32,
                arr[1].as_i64().unwrap() as i32,
            )
        })
        .collect();
    want.sort_unstable();
    assert_eq!(season::CENTRO_CELLS, want.as_slice());
}

#[test]
fn fixed_dates_table_is_valid_and_sorted() {
    for entry in season::FIXED_DATES {
        assert!(
            season::Date::validated(2026, entry.month, entry.day).is_some(),
            "invalid fixed date: {entry:?}"
        );
    }
    assert!(
        season::FIXED_DATES
            .windows(2)
            .all(|w| (w[0].month, w[0].day) < (w[1].month, w[1].day)),
        "FIXED_DATES must be strictly sorted without duplicates"
    );
}
