//! Itaverso pyramid builder (#36) and public progress page (#37).
//!
//! ```text
//! itaverso-tiler build    --tiles <tiles dir> --out <dir> [--quality 70] [--source auto] [--base auto|on|off]
//! itaverso-tiler progress --cells pipeline/cells.json --coverage <tiles dir>/coverage.json --out <dir>
//! itaverso-tiler layout
//! ```
//!
//! `build` reads the `tiles/` folder of the `tiles` branch: the seam stitcher's cores
//! (`stitched/`, #35) if present, else the stored frames stitched with the v0 feather
//! (`--source auto|stitched|frames`, see `source.rs`). It writes the 512 px WebP pyramid of
//! docs/grid.md to `<dir>/z/x/y.webp` plus `<dir>/manifest.txt`.
//! Run it again on the same `<dir>` and it only rewrites tiles whose inputs changed.
//! `--base` (#137, `base.rs`): put the low-zoom base layer (`stitched/index.json` → `base`)
//! under the detail, with z 5 and up written over the whole rectangle. `auto` (the default)
//! uses it when the index has one, `on` requires it, `off` ignores it.

mod base;
mod build;
mod hash;
mod img;
mod progress;
mod source;

use std::path::PathBuf;
use std::time::Instant;

use itaverso_shared::pyramid::{self, MAX_LEVEL};

/// Background for areas with no drawn cell, sRGB. The viewer clears to the same colour.
const BACKGROUND: [u8; 3] = [232, 228, 220];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let res = match args.first().map(String::as_str) {
        Some("build") => cmd_build(&args[1..]),
        Some("progress") => cmd_progress(&args[1..]),
        Some("layout") => {
            layout();
            Ok(())
        }
        _ => Err("usage: itaverso-tiler build|progress|layout [options] (see src/main.rs)".into()),
    };
    if let Err(e) = res {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn opt(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|k| args.get(k + 1).cloned())
}

fn need(args: &[String], name: &str) -> Result<String, String> {
    opt(args, name).ok_or_else(|| format!("missing {name}"))
}

fn cmd_build(args: &[String]) -> Result<(), String> {
    let tiles = PathBuf::from(need(args, "--tiles")?);
    let out = PathBuf::from(need(args, "--out")?);
    let quality: f32 = opt(args, "--quality")
        .map(|q| q.parse().map_err(|_| "bad --quality"))
        .transpose()?
        .unwrap_or(70.0);
    let t0 = Instant::now();
    let src: Box<dyn source::Source> = match opt(args, "--source").as_deref() {
        Some("frames") => Box::new(source::CellFrames::load(&tiles)?),
        Some("stitched") => {
            Box::new(source::StitchedCores::load(&tiles)?.ok_or("no stitched/index.json")?)
        }
        None | Some("auto") => match source::StitchedCores::load(&tiles)? {
            Some(s) => Box::new(s),
            None => Box::new(source::CellFrames::load(&tiles)?),
        },
        Some(o) => return Err(format!("--source {o}: use auto, stitched or frames")),
    };
    let src: Box<dyn source::Source> = match opt(args, "--base").as_deref() {
        Some("off") => src,
        mode @ (None | Some("auto") | Some("on")) => match base::BaseLayer::load(&tiles)? {
            Some(b) => Box::new(base::WithBase::new(src, b)),
            None if mode == Some("on") => {
                return Err("--base on: no base layer in stitched/index.json".into());
            }
            None => src,
        },
        Some(o) => return Err(format!("--base {o}: use auto, on or off")),
    };
    let name = src.name();
    println!("source: {name} from {}", tiles.display());
    let reports = build::build(
        src.as_ref(),
        &build::Options {
            out: out.clone(),
            quality,
            background: BACKGROUND,
        },
    )?;
    println!(
        "{:>2}  {:>6}  {:>7}  {:>10}",
        "z", "tiles", "written", "bytes"
    );
    let (mut n, mut w, mut b) = (0, 0, 0);
    for (z, r) in reports.iter().enumerate().rev() {
        println!("{z:>2}  {:>6}  {:>7}  {:>10}", r.tiles, r.written, r.bytes);
        (n, w, b) = (n + r.tiles, w + r.written, b + r.bytes);
    }
    println!("all {n:>6}  {w:>7}  {b:>10}");
    let summary = serde_json::json!({
        "tile_px": pyramid::TILE_PX,
        "max_level": MAX_LEVEL,
        "origin_canvas_px": pyramid::ORIGIN_PX,
        "format": "webp",
        "quality": quality,
        "background": BACKGROUND,
        "source": name,
        "tiles": n,
        "bytes": b,
        "levels": reports.iter().map(|r| serde_json::json!({"tiles": r.tiles, "bytes": r.bytes})).collect::<Vec<_>>(),
    });
    std::fs::write(
        out.join("pyramid.json"),
        serde_json::to_string_pretty(&summary).expect("json"),
    )
    .map_err(|e| e.to_string())?;
    println!(
        "wrote {} ({w} tiles encoded) in {:.1} s",
        out.display(),
        t0.elapsed().as_secs_f64()
    );
    Ok(())
}

fn cmd_progress(args: &[String]) -> Result<(), String> {
    let read = |p: String| -> Result<serde_json::Value, String> {
        let t = std::fs::read_to_string(&p).map_err(|e| format!("{p}: {e}"))?;
        serde_json::from_str(&t).map_err(|e| format!("{p}: {e}"))
    };
    let cells = read(need(args, "--cells")?)?;
    let coverage = read(need(args, "--coverage")?)?;
    let out = PathBuf::from(need(args, "--out")?);
    let p = progress::Progress::from_json(&cells, &coverage)?;
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let j = p.to_json();
    std::fs::write(
        out.join("progress.json"),
        serde_json::to_string_pretty(&j).expect("json"),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(out.join("index.html"), p.to_html()).map_err(|e| e.to_string())?;
    println!(
        "progress: {} of {} cells drawn ({} %) -> {}",
        j["drawn"],
        j["cells"],
        j["percent"],
        out.display()
    );
    Ok(())
}

fn layout() {
    println!("Pyramid layout ({} px tiles)", pyramid::TILE_PX);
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
