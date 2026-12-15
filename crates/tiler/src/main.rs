//! Itaverso pyramid builder (#36) and public progress page (#37).
//!
//! ```text
//! itaverso-tiler build    --tiles <tiles dir> --out <dir> [--quality 85] [--filter lanczos3] [--sharpen 0.2]
//!                         [--source auto] [--base auto|on|off]
//! itaverso-tiler depth    --tiles <tiles dir> --out <dir> [--places <places dir>]
//! itaverso-tiler layers   --layer aux|night|fg --tiles <tiles dir> --out <dir>
//! itaverso-tiler progress --cells pipeline/cells.json --coverage <tiles dir>/coverage.json --out <dir>
//! itaverso-tiler atlas    --tiles <tiles dir> --out <dir> [--cells pipeline/cells.json] [--quality 85]
//!                         [--filter lanczos3] [--sharpen 0.2] [--source auto] [--base auto]
//! itaverso-tiler layout
//! ```
//!
//! `build` reads the `tiles/` folder of the `tiles` branch: the seam stitcher's cores
//! (`stitched/`, #35) if present, else the stored frames stitched with the v0 feather
//! (`--source auto|stitched|frames`, see `source.rs`). It writes the 512 px WebP pyramid of
//! docs/grid.md to `<dir>/z/x/y.webp` plus `<dir>/manifest.txt`.
//! Run it again on the same `<dir>` and it only rewrites tiles whose inputs changed.
//! Sharpness (#164): `--quality` is libwebp's lossy quality (default 85), `--filter
//! lanczos3|catmull-rom|box` how each level is halved from the one below (default lanczos3),
//! `--sharpen` an unsharp-mask amount on z <= 7 (default 0.2; 0 is off). All three are tile inputs:
//! changing one rewrites the pyramid.
//! `--base` (#137, `base.rs`): put the low-zoom base layer (`stitched/index.json` → `base`)
//! under the detail, with z 5 and up written over the whole rectangle. `auto` (the default)
//! uses it when the index has one, `on` requires it, `off` ignores it.
//!
//! `atlas` (#148) writes `<dir>/atlas.gpkg` and `<dir>/atlas.geojson`: every cell and pyramid
//! tile as a WGS84 ground footprint with its generation and QA metadata (`atlas.rs`). It hashes
//! tiles exactly like `build` (same `--source`, `--base`, `--quality`, `--filter` and
//! `--sharpen`), so its hashes match
//! `manifest.txt` and the R2 keys.

mod atlas;
mod base;
mod build;
mod depth;
mod gpkg;
mod hash;
mod img;
mod layers;
mod progress;
mod source;
mod tone;

use std::path::PathBuf;
use std::time::Instant;

use itaverso_shared::pyramid::{self, MAX_LEVEL, WORLD_LEVEL};

/// Background for areas with no drawn cell, sRGB. The viewer clears to the same colour.
const BACKGROUND: [u8; 3] = [232, 228, 220];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let res = match args.first().map(String::as_str) {
        Some("build") => cmd_build(&args[1..]),
        Some("depth") => cmd_depth(&args[1..]),
        Some("layers") => cmd_layers(&args[1..]),
        Some("progress") => cmd_progress(&args[1..]),
        Some("atlas") => cmd_atlas(&args[1..]),
        Some("layout") => {
            layout();
            Ok(())
        }
        _ => Err(
            "usage: itaverso-tiler build|depth|layers|progress|atlas|layout [options] (see src/main.rs)"
                .into(),
        ),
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

/// Encoder and downsampling settings shared by `build` and `atlas`, so their hashes agree.
fn build_options(args: &[String], out: PathBuf) -> Result<build::Options, String> {
    let num = |name: &str, d: f32, max: f32| -> Result<f32, String> {
        let v = opt(args, name)
            .map(|q| q.parse::<f32>().map_err(|_| format!("bad {name}")))
            .transpose()?
            .unwrap_or(d);
        if (0.0..=max).contains(&v) {
            Ok(v)
        } else {
            Err(format!("{name} {v}: out of 0..{max}"))
        }
    };
    Ok(build::Options {
        out,
        quality: num("--quality", build::DEFAULT_QUALITY, 100.0)?,
        background: BACKGROUND,
        filter: opt(args, "--filter")
            .map(|f| img::Filter::parse(&f))
            .transpose()?
            .unwrap_or_default(),
        sharpen: num("--sharpen", build::DEFAULT_SHARPEN, 2.0)?,
    })
}

/// The pyramid's input, chosen by `--source auto|stitched|frames` (see `source.rs`) and
/// `--base auto|on|off` (`base.rs`). Shared by `build` and `atlas`, so their hashes agree.
fn load_source(
    tiles: &std::path::Path,
    args: &[String],
) -> Result<Box<dyn source::Source>, String> {
    let mut shared_tones = None;
    let src: Box<dyn source::Source> = match opt(args, "--source").as_deref() {
        Some("frames") => Box::new(source::CellFrames::load(tiles)?),
        Some("stitched") => {
            let s = source::StitchedCores::load(tiles)?.ok_or("no stitched/index.json")?;
            shared_tones = Some(std::sync::Arc::clone(s.tones()));
            Box::new(s)
        }
        None | Some("auto") => match source::StitchedCores::load(tiles)? {
            Some(s) => {
                shared_tones = Some(std::sync::Arc::clone(s.tones()));
                Box::new(s)
            }
            None => Box::new(source::CellFrames::load(tiles)?),
        },
        Some(o) => return Err(format!("--source {o}: use auto, stitched or frames")),
    };
    let base_src = match opt(args, "--base").as_deref() {
        Some("off") => src,
        mode @ (None | Some("auto") | Some("on")) => match base::BaseLayer::load(tiles)? {
            Some(b) => Box::new(base::WithBase::new(src, b)),
            None if mode == Some("on") => {
                return Err("--base on: no base layer in stitched/index.json".into());
            }
            None => src,
        },
        Some(o) => return Err(format!("--base {o}: use auto, on or off")),
    };
    let hires = match shared_tones {
        Some(t) => source::HiResCores::load_with_tones(tiles, Some(t))?,
        None => source::HiResCores::load(tiles)?,
    };
    Ok(match hires {
        Some(h) => Box::new(source::WithHiRes::new(base_src, h)),
        None => base_src,
    })
}

fn cmd_build(args: &[String]) -> Result<(), String> {
    let tiles = PathBuf::from(need(args, "--tiles")?);
    let out = PathBuf::from(need(args, "--out")?);
    let opts = build_options(args, out.clone())?;
    let t0 = Instant::now();
    let src = load_source(&tiles, args)?;
    let name = src.name();
    println!(
        "source: {name} from {} (webp q {}, {} downsampling, sharpen {})",
        tiles.display(),
        opts.quality,
        opts.filter.name(),
        opts.sharpen
    );
    let reports = build::build(src.as_ref(), &opts)?;
    println!(
        "{:>2}  {:>6}  {:>7}  {:>10}",
        "z", "tiles", "written", "bytes"
    );
    let (mut n, mut w, mut b) = (0, 0, 0);
    for (z, r) in reports.iter().enumerate().rev() {
        if z == usize::from(MAX_LEVEL) && r.tiles == 0 {
            continue;
        }
        println!("{z:>2}  {:>6}  {:>7}  {:>10}", r.tiles, r.written, r.bytes);
        (n, w, b) = (n + r.tiles, w + r.written, b + r.bytes);
    }
    println!("all {n:>6}  {w:>7}  {b:>10}");
    let summary = serde_json::json!({
        "tile_px": pyramid::TILE_PX,
        "world_level": WORLD_LEVEL,
        "max_level": MAX_LEVEL,
        "origin_canvas_px": pyramid::ORIGIN_PX,
        "format": "webp",
        "quality": opts.quality,
        "filter": opts.filter.name(),
        "sharpen": opts.sharpen,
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

fn cmd_depth(args: &[String]) -> Result<(), String> {
    let tiles = PathBuf::from(need(args, "--tiles")?);
    let out = PathBuf::from(need(args, "--out")?);
    let places = opt(args, "--places").map(PathBuf::from);
    let t0 = Instant::now();
    let s = depth::build(&tiles, &out, places.as_deref())?;
    println!(
        "{:>2}  {:>6}  {:>7}  {:>10}",
        "z", "tiles", "written", "bytes"
    );
    for &(z, ref r) in s.reports.iter().rev() {
        println!("{z:>2}  {:>6}  {:>7}  {:>10}", r.tiles, r.written, r.bytes);
    }
    println!(
        "all {:>6}  {:>7}  {:>10} -> {} in {:.1} s",
        s.total_tiles,
        s.total_written,
        s.total_bytes,
        out.display(),
        t0.elapsed().as_secs_f64()
    );
    Ok(())
}

fn cmd_layers(args: &[String]) -> Result<(), String> {
    let kind = layers::LayerKind::parse(&need(args, "--layer")?)?;
    let tiles = PathBuf::from(need(args, "--tiles")?);
    let out = PathBuf::from(need(args, "--out")?);
    let t0 = Instant::now();
    let s = layers::build(kind, &tiles, &out)?;
    println!(
        "{:>2}  {:>6}  {:>7}  {:>10}",
        "z", "tiles", "written", "bytes"
    );
    for &(z, ref r) in s.reports.iter().rev() {
        println!("{z:>2}  {:>6}  {:>7}  {:>10}", r.tiles, r.written, r.bytes);
    }
    println!(
        "{} {:>5}  {:>7}  {:>10} -> {} in {:.1} s",
        kind.name(),
        s.total_tiles,
        s.total_written,
        s.total_bytes,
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

fn cmd_atlas(args: &[String]) -> Result<(), String> {
    let tiles = PathBuf::from(need(args, "--tiles")?);
    let out = PathBuf::from(need(args, "--out")?);
    let cells = opt(args, "--cells").map(PathBuf::from);
    let t0 = Instant::now();
    let src = load_source(&tiles, args)?;
    let inp = atlas::Inputs::load(&tiles, cells.as_deref())?;
    let opts = build_options(args, out.clone())?;
    let a = atlas::build(&inp, src.as_ref(), &opts)?;
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let gpkg = out.join("atlas.gpkg");
    gpkg::write(&gpkg, &a.layers, &a.updated)?;
    let meta = serde_json::json!({
        "name": "itaverso-atlas",
        "description": "Itaverso tile atlas (#148, docs/stitched-tiles.md): ground footprints (h = 0) of cells and pyramid tiles, WGS84",
        "updated": a.updated,
        "source": src.name(),
        "attribution": inp.coverage["attribution"],
    });
    let gj = out.join("atlas.geojson");
    // cell_tiles repeats `cells.tiles_z8`; GeoJSON readers cannot join tables anyway
    let geojson_layers: Vec<_> = a
        .layers
        .iter()
        .filter(|l| l.name != "cell_tiles")
        .cloned()
        .collect();
    let mut text = serde_json::to_string(&gpkg::geojson(&geojson_layers, meta)).expect("json");
    text.push('\n');
    std::fs::write(&gj, text).map_err(|e| format!("{}: {e}", gj.display()))?;
    let size = |p: &std::path::Path| std::fs::metadata(p).map_or(0, |m| m.len());
    for l in &a.layers {
        println!("{:<10} {:>6} rows", l.name, l.rows.len());
    }
    println!(
        "wrote {} ({} B) and {} ({} B) in {:.1} s",
        gpkg.display(),
        size(&gpkg),
        gj.display(),
        size(&gj),
        t0.elapsed().as_secs_f64()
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
