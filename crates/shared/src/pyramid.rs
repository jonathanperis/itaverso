//! Deep-zoom pyramid geometry (docs/grid.md, "Deep-zoom pyramid"; built by #36, read by #40).
//!
//! The pyramid is cut from the stitched canvas. Its origin is fixed to the top-left corner of the
//! cell bounding box of the whole coverage, so later phases fill in tiles instead of
//! re-indexing. Pyramid px = canvas px − [`ORIGIN_PX`].

/// Pyramid tile size, px (same as the viewer POC's `TILE`).
pub const TILE_PX: u32 = 512;
/// Deepest level; z = [`MAX_LEVEL`] is the full 0.25 m/px canvas, each level up halves it.
pub const MAX_LEVEL: u8 = 8;
/// Canvas px of the pyramid's top-left corner (from `tools/grid/count_tiles.py`).
pub const ORIGIN_PX: (i64, i64) = (-57_792, -15_680);
/// Size of the whole coverage's cell bounding box at the deepest level, px.
pub const CANVAS_PX: (u32, u32) = (94_976, 19_712);

/// Size in px of level `z` (each level up halves the previous one, rounding up).
pub fn level_size(z: u8) -> (u32, u32) {
    assert!(z <= MAX_LEVEL, "level {z} > {MAX_LEVEL}");
    let shift = u32::from(MAX_LEVEL - z);
    (
        CANVAS_PX.0.div_ceil(1 << shift),
        CANVAS_PX.1.div_ceil(1 << shift),
    )
}

/// Number of tile columns and rows at level `z`.
pub fn level_tiles(z: u8) -> (u32, u32) {
    let (w, h) = level_size(z);
    (w.div_ceil(TILE_PX), h.div_ceil(TILE_PX))
}

/// Metres of image plane per px at level `z`.
pub fn level_metres_per_px(z: u8) -> f64 {
    crate::grid::METRES_PER_PX * f64::from(1u32 << (MAX_LEVEL - z))
}

/// Deepest-level canvas px → pyramid px at the deepest level.
pub fn canvas_to_pyramid_px(px: f64, py: f64) -> (f64, f64) {
    (px - ORIGIN_PX.0 as f64, py - ORIGIN_PX.1 as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// docs/grid.md table: level, size px, m/px, tiles in the full grid.
    const LEVELS: [(u8, (u32, u32), f64, u32); 9] = [
        (8, (94_976, 19_712), 0.25, 7254),
        (7, (47_488, 9_856), 0.5, 1860),
        (6, (23_744, 4_928), 1.0, 470),
        (5, (11_872, 2_464), 2.0, 120),
        (4, (5_936, 1_232), 4.0, 36),
        (3, (2_968, 616), 8.0, 12),
        (2, (1_484, 308), 16.0, 3),
        (1, (742, 154), 32.0, 2),
        (0, (371, 77), 64.0, 1),
    ];

    #[test]
    fn levels_match_docs() {
        for (z, size, mpp, tiles) in LEVELS {
            assert_eq!(level_size(z), size, "z{z} size");
            let (c, r) = level_tiles(z);
            assert_eq!(c * r, tiles, "z{z} tiles");
            assert_eq!(level_metres_per_px(z), mpp, "z{z} m/px");
        }
        let total: u32 = (0..=MAX_LEVEL)
            .map(|z| level_tiles(z).0 * level_tiles(z).1)
            .sum();
        assert_eq!(total, 9758);
    }

    #[test]
    fn origin_is_a_cell_corner() {
        let c = crate::grid::CELL_PX;
        assert_eq!((ORIGIN_PX.0 as f64 / c + 0.5).fract(), 0.0);
        assert_eq!((ORIGIN_PX.1 as f64 / c + 0.5).fract(), 0.0);
        assert_eq!(canvas_to_pyramid_px(-57_792.0, -15_680.0), (0.0, 0.0));
        assert_eq!(canvas_to_pyramid_px(0.0, 0.0), (57_792.0, 15_680.0));
    }
}
