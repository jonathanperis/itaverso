//! The Rust constants must match `tools/grid/params.json`, the single source of the grid
//! parameters (docs/grid.md: "Change the parameters there, not here").

use itaverso_shared::{grid, pyramid};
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
