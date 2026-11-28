//! Itaverso pyramid builder. Placeholder for #36 (rayon, AVIF/WebP, incremental upload to R2).
//! Today it prints the pyramid layout from docs/grid.md, computed by `itaverso-shared`.

use itaverso_shared::pyramid::{self, MAX_LEVEL};

fn main() {
    println!(
        "Pyramid layout ({} px tiles); the builder itself is #36.",
        pyramid::TILE_PX
    );
    println!(
        "{:>2}  {:>15}  {:>6}  {:>6}",
        "z", "size px", "m/px", "tiles"
    );
    for z in (0..=MAX_LEVEL).rev() {
        let (w, h) = pyramid::level_size(z);
        let (c, r) = pyramid::level_tiles(z);
        let mpp = pyramid::level_metres_per_px(z);
        println!(
            "{z:>2}  {:>15}  {mpp:>6}  {:>6}",
            format!("{w} x {h}"),
            c * r
        );
    }
}
