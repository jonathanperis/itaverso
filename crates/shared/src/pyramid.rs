//! Deep-zoom pyramid geometry (docs/grid.md, "Deep-zoom pyramid"; built by #36, read by #40).
//!
//! The pyramid is cut from the stitched canvas. Its origin is fixed to the top-left corner of the
//! cell bounding box of the whole coverage, so later phases fill in tiles instead of
//! re-indexing. Pyramid px = canvas px − [`ORIGIN_PX`].

/// Pyramid tile size, px (same as the viewer POC's `TILE`).
pub const TILE_PX: u32 = 512;
/// Canonical world-space level; z = [`WORLD_LEVEL`] is the `0.25 m/px` canvas where
/// [`CANVAS_PX`] and [`ORIGIN_PX`] live, each level above it halves resolution.
pub const WORLD_LEVEL: u8 = 8;
/// Deepest supported pyramid level (`z 9` = `0.125 m/px` selective super-resolution).
pub const MAX_LEVEL: u8 = 9;
/// Canvas px of the pyramid's top-left corner at [`WORLD_LEVEL`] (from `tools/grid/count_tiles.py`).
pub const ORIGIN_PX: (i64, i64) = (-57_792, -15_680);
/// Size of the whole coverage's cell bounding box at [`WORLD_LEVEL`], px (`0.25 m/px`).
pub const CANVAS_PX: (u32, u32) = (94_976, 19_712);

use crate::grid::PxRect;

/// One pyramid tile: level `z`, column `x`, row `y` (row 0 at the top).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TileId {
    pub z: u8,
    pub x: u32,
    pub y: u32,
}

impl TileId {
    pub const fn new(z: u8, x: u32, y: u32) -> Self {
        Self { z, x, y }
    }

    /// The tile one level up that this tile is a quarter of. `None` at z 0.
    pub fn parent(self) -> Option<Self> {
        (self.z > 0).then(|| Self::new(self.z - 1, self.x / 2, self.y / 2))
    }

    /// The four tiles one level down, in row order (top-left, top-right, bottom-left,
    /// bottom-right), with their quadrant offsets. Children outside the level are left out.
    pub fn children(self) -> Vec<(Self, u32, u32)> {
        assert!(self.z < MAX_LEVEL, "z{} has no children", self.z);
        let (cols, rows) = level_tiles(self.z + 1);
        let mut out = Vec::with_capacity(4);
        for (dy, dx) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
            let (x, y) = (self.x * 2 + dx, self.y * 2 + dy);
            if x < cols && y < rows {
                out.push((Self::new(self.z + 1, x, y), dx, dy));
            }
        }
        out
    }

    /// Size of this tile in [`WORLD_LEVEL`] (`0.25 m/px`) canvas px (`512` at z 8, `256` at z 9,
    /// doubling each level up).
    pub fn span_px(self) -> u64 {
        level_span_px(self.z)
    }

    /// The area this tile covers, in [`WORLD_LEVEL`] (`0.25 m/px`) **canvas** px (see [`crate::grid`]).
    /// Tiles on the right and bottom edge of a level may reach past [`CANVAS_PX`].
    pub fn canvas_rect(self) -> PxRect {
        let s = self.span_px() as f64;
        let (x0, y0) = (
            self.x as f64 * s + ORIGIN_PX.0 as f64,
            self.y as f64 * s + ORIGIN_PX.1 as f64,
        );
        PxRect {
            x0,
            y0,
            x1: x0 + s,
            y1: y0 + s,
        }
    }

    /// Relative path of the tile file, `z/x/y.<ext>`.
    pub fn path(self, ext: &str) -> String {
        format!("{}/{}/{}.{ext}", self.z, self.x, self.y)
    }
}

/// Width of one level-`z` tile in [`WORLD_LEVEL`] (`0.25 m/px`) canvas px.
pub fn level_span_px(z: u8) -> u64 {
    assert!(z <= MAX_LEVEL, "level {z} > {MAX_LEVEL}");
    if z <= WORLD_LEVEL {
        u64::from(TILE_PX) << (WORLD_LEVEL - z)
    } else {
        u64::from(TILE_PX) >> (z - WORLD_LEVEL)
    }
}

/// Tiles of level `z` that a canvas-px rectangle touches (half-open ranges of columns, rows),
/// clipped to the level. Empty ranges if the rectangle misses the pyramid.
pub fn tiles_touching(z: u8, r: PxRect) -> (std::ops::Range<u32>, std::ops::Range<u32>) {
    let s = level_span_px(z) as f64;
    let (cols, rows) = level_tiles(z);
    let span = |a: f64, b: f64, o: i64, n: u32| {
        let lo = ((a - o as f64) / s).floor().max(0.0) as u32;
        let hi = ((b - o as f64) / s).ceil().clamp(0.0, f64::from(n)) as u32;
        lo.min(hi)..hi
    };
    (
        span(r.x0, r.x1, ORIGIN_PX.0, cols),
        span(r.y0, r.y1, ORIGIN_PX.1, rows),
    )
}

/// Pyramid px (at [`WORLD_LEVEL`], `0.25 m/px`) of the Igreja Matriz, cell (0, 0)'s centre: where
/// the viewer starts.
pub const MATRIZ_PYRAMID_PX: (f64, f64) = (-(ORIGIN_PX.0 as f64), -(ORIGIN_PX.1 as f64));

/// Size in px of level `z` (each level up halves [`CANVAS_PX`], levels below double it).
pub fn level_size(z: u8) -> (u32, u32) {
    assert!(z <= MAX_LEVEL, "level {z} > {MAX_LEVEL}");
    if z <= WORLD_LEVEL {
        let shift = u32::from(WORLD_LEVEL - z);
        (
            CANVAS_PX.0.div_ceil(1 << shift),
            CANVAS_PX.1.div_ceil(1 << shift),
        )
    } else {
        let up = u32::from(z - WORLD_LEVEL);
        (CANVAS_PX.0 << up, CANVAS_PX.1 << up)
    }
}

/// Number of tile columns and rows at level `z`.
pub fn level_tiles(z: u8) -> (u32, u32) {
    let (w, h) = level_size(z);
    (w.div_ceil(TILE_PX), h.div_ceil(TILE_PX))
}

/// Metres of image plane per px at level `z`.
pub fn level_metres_per_px(z: u8) -> f64 {
    assert!(z <= MAX_LEVEL, "level {z} > {MAX_LEVEL}");
    if z <= WORLD_LEVEL {
        crate::grid::METRES_PER_PX * f64::from(1u32 << (WORLD_LEVEL - z))
    } else {
        crate::grid::METRES_PER_PX / f64::from(1u32 << (z - WORLD_LEVEL))
    }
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
        let total: u32 = (0..=WORLD_LEVEL)
            .map(|z| level_tiles(z).0 * level_tiles(z).1)
            .sum();
        assert_eq!(total, 9758);
        // z 9 selective super-resolution level (0.125 m/px, 256 canvas-px span)
        assert_eq!(level_size(MAX_LEVEL), (189_952, 39_424));
        assert_eq!(level_tiles(MAX_LEVEL), (371, 77));
        assert_eq!(level_metres_per_px(MAX_LEVEL), 0.125);
        assert_eq!(TileId::new(MAX_LEVEL, 0, 0).span_px(), 256);
    }

    #[test]
    fn origin_is_a_cell_corner() {
        let c = crate::grid::CELL_PX;
        assert_eq!((ORIGIN_PX.0 as f64 / c + 0.5).fract(), 0.0);
        assert_eq!((ORIGIN_PX.1 as f64 / c + 0.5).fract(), 0.0);
        assert_eq!(canvas_to_pyramid_px(-57_792.0, -15_680.0), (0.0, 0.0));
        assert_eq!(canvas_to_pyramid_px(0.0, 0.0), (57_792.0, 15_680.0));
    }

    #[test]
    fn tile_canvas_rects() {
        // z 8 tile (0, 0) starts at the pyramid origin; each level up doubles the span.
        let t = TileId::new(WORLD_LEVEL, 0, 0).canvas_rect();
        assert_eq!(
            (t.x0, t.y0, t.x1, t.y1),
            (-57_792.0, -15_680.0, -57_280.0, -15_168.0)
        );
        // z 9 covers half of z 8 (256 world canvas px)
        let t9 = TileId::new(MAX_LEVEL, 0, 0).canvas_rect();
        assert_eq!(
            (t9.x0, t9.y0, t9.x1, t9.y1),
            (-57_792.0, -15_680.0, -57_536.0, -15_424.0)
        );
        let t = TileId::new(0, 0, 0).canvas_rect();
        assert_eq!(t.x1 - t.x0, 512.0 * 256.0);
        // the Matriz (canvas 0, 0) is inside z 8 tile (112, 30): 57 792 / 512 = 112.9
        let (cx, cy) = tiles_touching(
            WORLD_LEVEL,
            PxRect {
                x0: 0.0,
                y0: 0.0,
                x1: 1.0,
                y1: 1.0,
            },
        );
        assert_eq!((cx, cy), (112..113, 30..31));
        let (hx, hy) = tiles_touching(
            MAX_LEVEL,
            PxRect {
                x0: 0.0,
                y0: 0.0,
                x1: 1.0,
                y1: 1.0,
            },
        );
        assert_eq!((hx, hy), (225..226, 61..62));
        assert_eq!(MATRIZ_PYRAMID_PX, (57_792.0, 15_680.0));
    }

    #[test]
    fn parent_children_round_trip() {
        for z in 1..=MAX_LEVEL {
            let (cols, rows) = level_tiles(z);
            for (x, y) in [(0, 0), (cols - 1, rows - 1), (cols / 2, rows / 3)] {
                let t = TileId::new(z, x, y);
                let p = t.parent().unwrap();
                assert!(p.children().iter().any(|(c, _, _)| *c == t), "{t:?}");
                // a child covers a quarter of its parent, inside it
                let (pr, cr) = (p.canvas_rect(), t.canvas_rect());
                assert!(cr.x0 >= pr.x0 && cr.x1 <= pr.x1 && cr.y0 >= pr.y0 && cr.y1 <= pr.y1);
            }
        }
        assert_eq!(TileId::new(0, 0, 0).parent(), None);
        // z 0 is 1 x 1 but z 1 is 2 x 1: only the top row of children exists
        let kids: Vec<_> = TileId::new(0, 0, 0)
            .children()
            .into_iter()
            .map(|c| c.0)
            .collect();
        assert_eq!(kids, vec![TileId::new(1, 0, 0), TileId::new(1, 1, 0)]);
    }

    #[test]
    fn frame_touches_expected_tiles() {
        use crate::grid::{Cell, cell_frame_px};
        // the seed cell's 1024 px frame spans canvas -512..512, i.e. pyramid px 57 280..58 304
        // = z 8 columns 111..113 (57 280 / 512 = 111.9, 58 304 / 512 = 113.9)
        let (cx, cy) = tiles_touching(WORLD_LEVEL, cell_frame_px(Cell::new(0, 0)));
        assert_eq!(cx, 111..114);
        assert_eq!(cy, 29..32);
        // at z 9 each tile is half as wide (256 world px)
        let (hx, hy) = tiles_touching(MAX_LEVEL, cell_frame_px(Cell::new(0, 0)));
        assert_eq!(hx, 223..228);
        assert_eq!(hy, 59..64);
        // every cell of the coverage lands inside the pyramid at every level
        for (i, j) in [(-64, -17), (41, 4)] {
            for z in 0..=MAX_LEVEL {
                let (cx, cy) = tiles_touching(z, cell_frame_px(Cell::new(i, j)));
                assert!(!cx.is_empty() && !cy.is_empty(), "cell {i},{j} z{z}");
            }
        }
        // a rectangle left of the pyramid touches nothing
        let r = PxRect {
            x0: -70_000.0,
            y0: 0.0,
            x1: -60_000.0,
            y1: 10.0,
        };
        assert!(tiles_touching(WORLD_LEVEL, r).0.is_empty());
        assert!(tiles_touching(MAX_LEVEL, r).0.is_empty());
    }
}
