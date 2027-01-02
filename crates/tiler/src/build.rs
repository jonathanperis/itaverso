//! Builds the WebP pyramid from a [`Source`], incrementally.
//!
//! 1. Hash every tile: a z 8 tile hashes its input frames, a tile further up hashes its
//!    children. Encoder settings go into every hash.
//! 2. A tile is *dirty* if its hash differs from `manifest.txt` of the previous build (or its
//!    file is missing). Only dirty tiles are painted and encoded.
//! 3. Levels go from z 8 up to z 0. A dirty parent is made from its four children at full
//!    resolution (a 1024 px mosaic over its base layer, so the filter sees across the
//!    children's shared edges, plus [`MARGIN`] px of the twelve children around the block, so
//!    neighbouring parents agree along their shared edge) halved with [`Options::filter`]
//!    (Lanczos3 by default, #164), plus an optional light unsharp mask. Each level is done in
//!    two passes: write the level's dirty tiles and keep the edges of every tile a dirty parent
//!    reads, then make the dirty parents. A clean child of a dirty parent, and every z 8 child,
//!    is read back from its WebP file. A parent's hash covers its children, the children
//!    around its block and its base.
//! 4. Tiles that no longer exist are deleted; `manifest.txt` lists every tile and its hash.
//!
//! Tiles with no content are never written: the viewer draws the background colour there.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use itaverso_shared::pyramid::{MAX_LEVEL, TILE_PX, TileId, WORLD_LEVEL};
use rayon::prelude::*;

use crate::hash::Fnv;
use crate::img::{Filter, Rgb, decode_webp, double, downsample, encode_webp, unsharp};
use crate::source::{Coverage, Source};

pub struct Options {
    pub out: PathBuf,
    /// libwebp quality, 0-100 (`--quality`).
    pub quality: f32,
    pub background: [u8; 3],
    /// How each level is halved from the one below (`--filter`).
    pub filter: Filter,
    /// Unsharp-mask amount on the downsampled levels, z <= 7 (`--sharpen`; 0 = off).
    pub sharpen: f32,
}

/// The tiler's default WebP quality (#164: was 70).
pub const DEFAULT_QUALITY: f32 = 85.0;
/// The tiler's default unsharp-mask amount on z <= 7 (#164; `docs/perf/164-sharpness.md`).
pub const DEFAULT_SHARPEN: f32 = 0.2;

impl Default for Options {
    fn default() -> Self {
        Self {
            out: PathBuf::new(),
            quality: DEFAULT_QUALITY,
            background: [232, 228, 220],
            filter: Filter::default(),
            sharpen: DEFAULT_SHARPEN,
        }
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct LevelReport {
    pub tiles: usize,
    pub written: usize,
    pub bytes: u64,
}

pub type Hashes = BTreeMap<TileId, u64>;

/// Child px read past each side of a parent's 2 x 2 block (#164): Lanczos3 reads 6 source px
/// past an output edge, and the unsharp mask at half size one more (2 source px).
pub const MARGIN: u32 = 8;

/// The twelve children around a parent's block, as (dx, dy) in child tiles from the block's
/// top-left child.
fn ring() -> impl Iterator<Item = (i64, i64)> {
    (-1..=2i64)
        .flat_map(|dy| (-1..=2i64).map(move |dx| (dx, dy)))
        .filter(|&(dx, dy)| !((0..=1).contains(&dx) && (0..=1).contains(&dy)))
}

/// The child at (dx, dy) around parent `p`'s block, if its coordinates are not negative.
fn ring_tile(p: TileId, dx: i64, dy: i64) -> Option<TileId> {
    let (x, y) = (2 * i64::from(p.x) + dx, 2 * i64::from(p.y) + dy);
    (x >= 0 && y >= 0).then(|| TileId::new(p.z + 1, x as u32, y as u32))
}

/// The outer [`MARGIN`] px of a tile on each side: rows top and bottom, columns left and right.
struct Edges {
    top: Vec<u8>,
    bottom: Vec<u8>,
    left: Vec<u8>,
    right: Vec<u8>,
}

impl Edges {
    fn of(img: &Rgb) -> Self {
        let (n, m) = (img.size as usize, MARGIN as usize);
        let rows = |y0: usize| img.data[y0 * n * 3..(y0 + m) * n * 3].to_vec();
        let cols = |x0: usize| {
            let mut v = Vec::with_capacity(n * m * 3);
            for y in 0..n {
                v.extend_from_slice(&img.data[(y * n + x0) * 3..(y * n + x0 + m) * 3]);
            }
            v
        };
        Self {
            top: rows(0),
            bottom: rows(n - m),
            left: cols(0),
            right: cols(n - m),
        }
    }

    /// Contiguous row slice `x0..x1` at row `y`, which must lie within one of the strips.
    fn row_slice(&self, x0: usize, x1: usize, y: usize) -> &[u8] {
        let (n, m) = (TILE_PX as usize, MARGIN as usize);
        if y < m {
            &self.top[(y * n + x0) * 3..(y * n + x1) * 3]
        } else if y >= n - m {
            let ry = y - (n - m);
            &self.bottom[(ry * n + x0) * 3..(ry * n + x1) * 3]
        } else if x1 <= m {
            &self.left[(y * m + x0) * 3..(y * m + x1) * 3]
        } else {
            &self.right[(y * m + x0 - (n - m)) * 3..(y * m + x1 - (n - m)) * 3]
        }
    }
}

/// Hashes of every tile at every level, from the z 8 hashes up.
pub fn hash_pyramid(src: &dyn Source, opt: &Options) -> Hashes {
    let mut settings = Fnv::new();
    settings.str("webp-m5");
    settings.u64(u64::from(opt.quality.to_bits()));
    // #164: the downsampling filter and sharpening are part of every tile's inputs (a box
    // filter build hashes "down-box-v2", so the first build after #164 rewrites every tile)
    // (v3: parents also read MARGIN px of the children around their block)
    settings.str(&format!("down-{}-v3", opt.filter.name()));
    settings.u64(u64::from(opt.sharpen.to_bits()));
    settings.bytes(&opt.background);
    let settings = settings.finish();

    let mut all = Hashes::new();
    for t in src.tiles() {
        let mut h = Fnv::new();
        h.u64(settings);
        h.u64(src.tile_hash(t));
        all.insert(t, h.finish());
    }
    let base_tiles = src.base_tiles();
    for z in (0..WORLD_LEVEL).rev() {
        let mut parents: BTreeMap<TileId, Fnv> = BTreeMap::new();
        // tiles that exist with or without children: the base layer's base-level tiles (#137, #260)
        for &t in base_tiles.iter().filter(|t| t.z == z) {
            parents.entry(t).or_insert_with(|| {
                let mut f = Fnv::new();
                f.u64(settings);
                f
            });
        }
        for (t, h) in all.range(TileId::new(z + 1, 0, 0)..TileId::new(z + 2, 0, 0)) {
            let p = parents
                .entry(t.parent().expect("z > 0"))
                .or_insert_with(|| {
                    let mut f = Fnv::new();
                    f.u64(settings);
                    f
                });
            p.u64(u64::from(t.x % 2) | u64::from(t.y % 2) << 1);
            p.u64(*h);
        }
        // the edges of the children around the block (make_parent reads MARGIN px of them)
        for (p, f) in &mut parents {
            for (k, (dx, dy)) in ring().enumerate() {
                if let Some(h) = ring_tile(*p, dx, dy).and_then(|n| all.get(&n)) {
                    f.u64(16 + k as u64);
                    f.u64(*h);
                }
            }
        }
        all.extend(parents.into_iter().map(|(t, mut f)| {
            // detail-only sources keep their hashes (0 = no base)
            let b = src.base_hash(t);
            if b != 0 {
                f.u64(b);
            }
            (t, f.finish())
        }));
    }
    // Selective z 9 super-resolution tiles are hashed independently so z 0..=8 stay invariant.
    for t in src.hires_tiles() {
        let mut h = Fnv::new();
        h.u64(settings);
        h.u64(src.hires_tile_hash(t));
        all.insert(t, h.finish());
    }
    all
}

pub fn read_manifest(path: &Path) -> Hashes {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Hashes::new();
    };
    text.lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let z = it.next()?.parse().ok()?;
            let x = it.next()?.parse().ok()?;
            let y = it.next()?.parse().ok()?;
            let h = u64::from_str_radix(it.next()?, 16).ok()?;
            Some((TileId::new(z, x, y), h))
        })
        .collect()
}

/// `manifest.txt`: one `z x y hash` line per tile. With a base layer (#137), comment lines at
/// the top also tell the viewer the map rectangle and which cells the base covers, in grid
/// cells from the pyramid origin (half-open `x0 y0 x1 y1`): `# rect ...` once and `# base ...`
/// per base frame in the map. Every reader of the tile lines skips `#` lines.
fn write_manifest(path: &Path, hashes: &Hashes, cov: Option<&Coverage>) -> std::io::Result<()> {
    let mut s = String::from("# z x y input-hash; one line per WebP tile at tiles/z/x/y.webp\n");
    if let Some(c) = cov {
        s.push_str("# coverage in grid cells from the pyramid origin: x0 y0 x1 y1, half-open\n");
        let line = |k: &str, r: &[i64; 4]| format!("# {k} {} {} {} {}\n", r[0], r[1], r[2], r[3]);
        s.push_str(&line("rect", &c.rect));
        for b in &c.base {
            s.push_str(&line("base", b));
        }
    }
    for (t, h) in hashes {
        s.push_str(&format!("{} {} {} {h:016x}\n", t.z, t.x, t.y));
    }
    std::fs::write(path, s)
}

pub fn build(src: &dyn Source, opt: &Options) -> Result<Vec<LevelReport>, String> {
    let manifest = opt.out.join("manifest.txt");
    let old = read_manifest(&manifest);
    let new = hash_pyramid(src, opt);
    let file = |t: TileId| opt.out.join(t.path("webp"));
    let dirty: HashMap<TileId, bool> = new
        .iter()
        .map(|(&t, h)| (t, old.get(&t) != Some(h) || !file(t).exists()))
        .collect();

    // Remove tiles that are gone. Clear the manifest first so an interrupted build is
    // simply rebuilt from scratch next time.
    let _ = std::fs::remove_file(&manifest);
    for t in old.keys().filter(|t| !new.contains_key(t)) {
        let _ = std::fs::remove_file(file(*t));
    }

    let mut reports = vec![LevelReport::default(); usize::from(MAX_LEVEL) + 1];
    // finished images of the current level's dirty tiles, made from their children
    let mut made: HashMap<TileId, Rgb> = HashMap::new();
    for z in (0..=WORLD_LEVEL).rev() {
        let level: Vec<TileId> = new
            .range(TileId::new(z, 0, 0)..TileId::new(z + 1, 0, 0))
            .map(|(t, _)| *t)
            .collect();
        // a dirty parent reads its children and MARGIN px of the children around its block
        let near_dirty_parent = |t: TileId| {
            t.parent().is_some_and(|p| {
                (-1..=1i64).any(|b| {
                    (-1..=1i64).any(|a| {
                        let (x, y) = (i64::from(p.x) + a, i64::from(p.y) + b);
                        x >= 0
                            && y >= 0
                            && dirty
                                .get(&TileId::new(p.z, x as u32, y as u32))
                                .copied()
                                .unwrap_or(false)
                    })
                })
            })
        };
        let touch: Vec<(TileId, Option<Rgb>)> = level
            .iter()
            .filter(|t| dirty[t] || near_dirty_parent(**t))
            .map(|&t| (t, made.remove(&t)))
            .collect();

        if z == WORLD_LEVEL {
            // Strip-wise z 8 -> z 7: keep at most 2 rows of decoded z 8 images and <= 4 rows of
            // Edges live, reusing decoded WebP pixels/edges directly for z 7 without re-reading
            // or re-decoding 7,254 z 8 tiles in Pass 2.
            let mut touch_by_ry: BTreeMap<u32, Vec<TileId>> = BTreeMap::new();
            for (t, _) in touch {
                touch_by_ry.entry(t.y).or_default().push(t);
            }
            let mut parents_by_py: BTreeMap<u32, BTreeSet<TileId>> = BTreeMap::new();
            for p in level.iter().filter_map(|t| t.parent()).filter(|p| dirty[p]) {
                parents_by_py.entry(p.y).or_default().insert(p);
            }

            let min_ry = touch_by_ry.keys().next().copied();
            let max_ry = touch_by_ry.keys().next_back().copied();
            let mut edges: HashMap<TileId, Edges> = HashMap::new();
            let mut raw_by_ry: HashMap<u32, HashMap<TileId, Rgb>> = HashMap::new();
            let mut written = 0usize;

            if let (Some(lo), Some(hi)) = (min_ry, max_ry) {
                for ry in lo..=hi + 2 {
                    if let Some(row_tiles) = touch_by_ry.remove(&ry) {
                        type Pass1Z8 = (TileId, bool, Option<Edges>, Option<Rgb>);
                        let results: Vec<Result<Pass1Z8, String>> = row_tiles
                            .into_par_iter()
                            .map(|t| {
                                let path = file(t);
                                let parent_dirty = t.parent().is_some_and(|p| dirty[&p]);
                                let keep_edges = parent_dirty || near_dirty_parent(t);
                                if !dirty[&t] {
                                    let bytes = std::fs::read(&path)
                                        .map_err(|e| format!("{}: {e}", path.display()))?;
                                    let img = decode_webp(&bytes)
                                        .map_err(|e| format!("{}: {e}", path.display()))?;
                                    let e = keep_edges.then(|| Edges::of(&img));
                                    return Ok((t, false, e, parent_dirty.then_some(img)));
                                }
                                let img = src.render(t, opt.background)?;
                                let bytes = encode_webp(&img, opt.quality)?;
                                if let Some(dir) = path.parent() {
                                    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                                }
                                let (e, kept) = if keep_edges {
                                    // Read back from WebP bytes once so edges & z 7 children match
                                    // the exact quantized pixels stored on disk.
                                    let dec = decode_webp(&bytes)
                                        .map_err(|e| format!("{}: {e}", path.display()))?;
                                    let e = Edges::of(&dec);
                                    (Some(e), parent_dirty.then_some(dec))
                                } else {
                                    (None, None)
                                };
                                std::fs::write(&path, bytes)
                                    .map_err(|e| format!("{}: {e}", path.display()))?;
                                Ok((t, true, e, kept))
                            })
                            .collect();
                        let mut row_raw = HashMap::new();
                        for res in results {
                            let (t, w, e, img) = res?;
                            written += usize::from(w);
                            if let Some(e) = e {
                                edges.insert(t, e);
                            }
                            if let Some(img) = img {
                                row_raw.insert(t, img);
                            }
                        }
                        if !row_raw.is_empty() {
                            raw_by_ry.insert(ry, row_raw);
                        }
                    }

                    if ry >= 2 && (ry - 2).is_multiple_of(2) {
                        let py = (ry - 2) / 2;
                        if let Some(parents) = parents_by_py.remove(&py) {
                            let mut jobs: Vec<(TileId, Vec<(TileId, Rgb)>)> =
                                Vec::with_capacity(parents.len());
                            for p in parents {
                                let mut kids = Vec::with_capacity(4);
                                for (c, _, _) in p.children() {
                                    if !new.contains_key(&c) {
                                        continue;
                                    }
                                    let img = match raw_by_ry
                                        .get_mut(&c.y)
                                        .and_then(|m| m.remove(&c))
                                    {
                                        Some(img) => img,
                                        None => {
                                            let path = file(c);
                                            let bytes = std::fs::read(&path)
                                                .map_err(|e| format!("{}: {e}", path.display()))?;
                                            decode_webp(&bytes)
                                                .map_err(|e| format!("{}: {e}", path.display()))?
                                        }
                                    };
                                    kids.push((c, img));
                                }
                                jobs.push((p, kids));
                            }
                            let out: Vec<Result<(TileId, Rgb), String>> = jobs
                                .into_par_iter()
                                .map(|(p, kids)| Ok((p, make_parent(src, opt, p, &kids, &edges)?)))
                                .collect();
                            for res in out {
                                let (p, img) = res?;
                                made.insert(p, img);
                            }
                        }
                        raw_by_ry.remove(&(2 * py));
                        raw_by_ry.remove(&(2 * py + 1));
                        if let Some(prev_odd) = (2 * py).checked_sub(1) {
                            edges.retain(|t, _| t.y != prev_odd && t.y != 2 * py);
                        } else {
                            edges.retain(|t, _| t.y != 2 * py);
                        }
                    }
                }
            }

            let r = &mut reports[usize::from(z)];
            r.written = written;
            r.tiles = level.len();
            r.bytes = level
                .iter()
                .map(|t| std::fs::metadata(file(*t)).map_or(0, |m| m.len()))
                .sum();
            continue;
        }

        // pass 1 (z < 8): paint and write the dirty tiles; keep every touched tile's edges and
        // images needed by dirty parents so Pass 2 avoids re-decoding clean children too.
        type Pass1 = (TileId, bool, Edges, Option<Rgb>);
        let results: Vec<Result<Pass1, String>> = touch
            .into_par_iter()
            .map(|(t, pre)| {
                let path = file(t);
                let parent_dirty = t
                    .parent()
                    .is_some_and(|p| dirty.get(&p).copied().unwrap_or(false));
                if !dirty[&t] {
                    let bytes =
                        std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                    let img =
                        decode_webp(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
                    return Ok((t, false, Edges::of(&img), parent_dirty.then_some(img)));
                }
                let img = match pre {
                    Some(img) => img,
                    // a dirty tile with no child to make it from: its base, or nothing
                    None => src
                        .render_base(t, opt.background)?
                        .unwrap_or_else(|| Rgb::filled(TILE_PX, opt.background)),
                };
                let bytes = encode_webp(&img, opt.quality)?;
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                }
                let e = Edges::of(&img);
                std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
                Ok((t, true, e, Some(img)))
            })
            .collect();
        let mut edges: HashMap<TileId, Edges> = HashMap::new();
        let mut raw: HashMap<TileId, Rgb> = HashMap::new();
        let mut written = 0;
        for res in results {
            let (t, w, e, img) = res?;
            written += usize::from(w);
            edges.insert(t, e);
            if let Some(img) = img {
                raw.insert(t, img);
            }
        }
        // pass 2: the dirty parents, from their children and the edges around their block
        if z > 0 {
            let parents: BTreeSet<TileId> = level
                .iter()
                .filter_map(|t| t.parent())
                .filter(|p| dirty[p])
                .collect();
            let mut jobs: Vec<(TileId, Vec<(TileId, Rgb)>)> = Vec::with_capacity(parents.len());
            for p in parents {
                let mut kids = Vec::with_capacity(4);
                for (c, _, _) in p.children() {
                    if !new.contains_key(&c) {
                        continue;
                    }
                    let img = match raw.remove(&c) {
                        Some(img) => img,
                        None => {
                            let path = file(c);
                            let bytes = std::fs::read(&path)
                                .map_err(|e| format!("{}: {e}", path.display()))?;
                            decode_webp(&bytes).map_err(|e| format!("{}: {e}", path.display()))?
                        }
                    };
                    kids.push((c, img));
                }
                jobs.push((p, kids));
            }
            let out: Vec<Result<(TileId, Rgb), String>> = jobs
                .into_par_iter()
                .map(|(p, kids)| Ok((p, make_parent(src, opt, p, &kids, &edges)?)))
                .collect();
            for res in out {
                let (p, img) = res?;
                made.insert(p, img);
            }
        }
        let r = &mut reports[usize::from(z)];
        r.written = written;
        r.tiles = level.len();
        r.bytes = level
            .iter()
            .map(|t| std::fs::metadata(file(*t)).map_or(0, |m| m.len()))
            .sum();
    }
    let hires_level: Vec<TileId> = new
        .range(TileId::new(MAX_LEVEL, 0, 0)..TileId::new(MAX_LEVEL + 1, 0, 0))
        .map(|(t, _)| *t)
        .collect();
    if !hires_level.is_empty() {
        let dirty_hires: Vec<TileId> = hires_level.iter().copied().filter(|t| dirty[t]).collect();
        dirty_hires
            .par_iter()
            .try_for_each(|&t| -> Result<(), String> {
                let path = file(t);
                let img = src.render_hires(t, opt.background)?;
                let bytes = encode_webp(&img, opt.quality)?;
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                }
                std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))
            })?;
        let hr = &mut reports[usize::from(MAX_LEVEL)];
        hr.tiles = hires_level.len();
        hr.written = dirty_hires.len();
        hr.bytes = hires_level
            .iter()
            .map(|t| std::fs::metadata(file(*t)).map_or(0, |m| m.len()))
            .sum();
    }
    write_manifest(&manifest, &new, src.coverage().as_ref()).map_err(|e| e.to_string())?;
    Ok(reports)
}

/// Parent `p` from its children `kids` (each a full-size image at `p.z + 1`): the children
/// laid out in a 2x mosaic over the parent's base (doubled, or the background), framed by
/// [`MARGIN`] px of the children around the block (`edges`; the mosaic's own edge, repeated,
/// where there is none), halved with the filter and sharpened, if asked; then only the
/// quadrants that have a child are pasted over the base, so the base stays exact where there
/// is no child. With the margin, two neighbouring parents see the same pixels across their
/// shared edge, so the filter and the unsharp mask agree there (no tile grid at z <= 7).
fn make_parent(
    src: &dyn Source,
    opt: &Options,
    p: TileId,
    kids: &[(TileId, Rgb)],
    edges: &HashMap<TileId, Edges>,
) -> Result<Rgb, String> {
    let quadrant = |t: TileId| (t.x % 2, t.y % 2);
    let (t, m) = (TILE_PX as usize, MARGIN as usize);
    let s = 2 * t + 2 * m;
    let mut mosaic = Rgb {
        size: s as u32,
        data: vec![0u8; s * s * 3],
    };
    let mut img = if kids.len() == 4 {
        Rgb {
            size: TILE_PX,
            data: vec![0u8; t * t * 3],
        }
    } else {
        let base = src
            .render_base(p, opt.background)?
            .unwrap_or_else(|| Rgb::filled(TILE_PX, opt.background));
        let inner = double(&base);
        mosaic.paste(&inner, MARGIN, MARGIN);
        base
    };
    for (c, k) in kids {
        let (qx, qy) = quadrant(*c);
        mosaic.paste(k, MARGIN + qx * TILE_PX, MARGIN + qy * TILE_PX);
    }
    // the frame: fill only the 4 border strips (left/right edges of interior rows, then copy
    // the top and bottom interior rows across the top/bottom strips)
    let row_bytes = s * 3;
    let right_edge_src = (m + 2 * t - 1) * 3;
    for y in m..m + 2 * t {
        let row_off = y * row_bytes;
        let lpx = [
            mosaic.data[row_off + m * 3],
            mosaic.data[row_off + m * 3 + 1],
            mosaic.data[row_off + m * 3 + 2],
        ];
        for x in 0..m {
            let d = row_off + x * 3;
            mosaic.data[d..d + 3].copy_from_slice(&lpx);
        }
        let rpx = [
            mosaic.data[row_off + right_edge_src],
            mosaic.data[row_off + right_edge_src + 1],
            mosaic.data[row_off + right_edge_src + 2],
        ];
        for x in m + 2 * t..s {
            let d = row_off + x * 3;
            mosaic.data[d..d + 3].copy_from_slice(&rpx);
        }
    }
    let first_inner_row = m * row_bytes;
    for y in 0..m {
        mosaic
            .data
            .copy_within(first_inner_row..first_inner_row + row_bytes, y * row_bytes);
    }
    let last_inner_row = (m + 2 * t - 1) * row_bytes;
    for y in m + 2 * t..s {
        mosaic
            .data
            .copy_within(last_inner_row..last_inner_row + row_bytes, y * row_bytes);
    }
    for (dx, dy) in ring() {
        let Some(e) = ring_tile(p, dx, dy).and_then(|n| edges.get(&n)) else {
            continue;
        };
        // the part of that child inside the frame, in child px, and where it goes
        let span = |d: i64| match d {
            -1 => (t - m, t, 0),
            2 => (0, m, m + 2 * t),
            d => (0, t, m + d as usize * t),
        };
        let ((x0, x1, ox), (y0, y1, oy)) = (span(dx), span(dy));
        let span_bytes = (x1 - x0) * 3;
        for y in y0..y1 {
            let a = ((oy + y - y0) * s + ox) * 3;
            mosaic.data[a..a + span_bytes].copy_from_slice(e.row_slice(x0, x1, y));
        }
    }
    let half = unsharp(&downsample(&mosaic, opt.filter), opt.sharpen);
    // the half-size frame is MARGIN / 2 px wide
    let (h, off, hs) = (t / 2, m / 2, t + m);
    for (c, _) in kids {
        let (qx, qy) = quadrant(*c);
        let (ox, oy) = (qx as usize * h, qy as usize * h);
        for y in oy..oy + h {
            let a = (y * t + ox) * 3;
            let b = ((y + off) * hs + ox + off) * 3;
            img.data[a..a + h * 3].copy_from_slice(&half.data[b..b + h * 3]);
        }
    }
    Ok(img)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Two z 8 tiles of flat colour; `version` changes the second one.
    struct Fake {
        version: u64,
        renders: AtomicUsize,
    }

    impl Source for Fake {
        fn name(&self) -> String {
            "fake".into()
        }
        fn tiles(&self) -> Vec<TileId> {
            vec![TileId::new(8, 112, 30), TileId::new(8, 113, 30)]
        }
        fn tile_hash(&self, t: TileId) -> u64 {
            u64::from(t.x) * 10 + if t.x == 113 { self.version } else { 0 }
        }
        fn render(&self, t: TileId, _bg: [u8; 3]) -> Result<Rgb, String> {
            self.renders.fetch_add(1, Ordering::Relaxed);
            let v = if t.x == 113 {
                100 + self.version as u8
            } else {
                50
            };
            Ok(Rgb::filled(TILE_PX, [v, v, v]))
        }
    }

    #[test]
    fn builds_every_level_and_rebuilds_only_what_changed() {
        let dir = std::env::temp_dir().join(format!("itaverso-tiler-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let opt = Options {
            out: dir.clone(),
            quality: 70.0,
            ..Options::default()
        };
        let src = Fake {
            version: 0,
            renders: AtomicUsize::new(0),
        };
        let rep = build(&src, &opt).unwrap();
        // 2 tiles at z 8, then one parent per level: (56, 15) at z 7 … (0, 0) at z 0
        assert_eq!(rep[8].tiles, 2);
        for r in &rep[..8] {
            assert_eq!(r.tiles, 1);
        }
        assert!(dir.join("0/0/0.webp").exists());
        assert!(dir.join("7/56/15.webp").exists());
        assert_eq!(src.renders.load(Ordering::Relaxed), 2);

        // same input: nothing written
        let rep = build(&src, &opt).unwrap();
        assert!(rep.iter().all(|r| r.written == 0));

        // one z 8 tile changes: it and its ancestors are rewritten, its sibling is not
        let src2 = Fake {
            version: 1,
            renders: AtomicUsize::new(0),
        };
        let rep = build(&src2, &opt).unwrap();
        assert_eq!(src2.renders.load(Ordering::Relaxed), 1);
        assert_eq!(rep[8].written, 1);
        assert!(rep[..8].iter().all(|r| r.written == 1));
        // the z 7 parent holds both children: left half grey 50, right half grey 101
        let p = decode_webp(&std::fs::read(dir.join("7/56/15.webp")).unwrap()).unwrap();
        let px = |x: usize, y: usize| p.data[(y * 512 + x) * 3];
        // children (112, 30) and (113, 30) fill the top half; the bottom half has none
        assert!(px(100, 400).abs_diff(232) < 6, "background where no child");
        let (l, r) = (px(100, 100), px(400, 100));
        assert!(l.abs_diff(50) < 6 && r.abs_diff(101) < 6, "{l} {r}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Four z 8 tiles in a row: 100 grey on the left two, black on the right two but for a 4 px
    /// white stripe right after the edge between them, which is the edge between the z 7
    /// parents (56, 15) and (57, 15).
    struct Step;

    impl Source for Step {
        fn name(&self) -> String {
            "step".into()
        }
        fn tiles(&self) -> Vec<TileId> {
            (112..116).map(|x| TileId::new(8, x, 30)).collect()
        }
        fn tile_hash(&self, t: TileId) -> u64 {
            u64::from(t.x)
        }
        fn render(&self, t: TileId, _bg: [u8; 3]) -> Result<Rgb, String> {
            Ok(step_tile(t.x))
        }
    }

    fn step_tile(x: u32) -> Rgb {
        let v = if x < 114 { 100 } else { 0 };
        let mut img = Rgb::filled(TILE_PX, [v, v, v]);
        if x == 114 {
            let n = TILE_PX as usize;
            for y in 0..n {
                img.data[y * n * 3..(y * n + 4) * 3].fill(255);
            }
        }
        img
    }

    #[test]
    fn neighbouring_parents_agree_across_their_edge() {
        let dir = std::env::temp_dir().join(format!("itaverso-tiler-edge-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let opt = Options {
            out: dir.clone(),
            quality: 100.0,
            ..Options::default()
        };
        build(&Step, &opt).unwrap();
        // what a downsample of the whole level gives on both sides of the edge
        let n = 4 * TILE_PX as usize;
        let mut whole = Rgb::filled(n as u32, [0, 0, 0]);
        for (k, x) in (112..116).enumerate() {
            let tile = step_tile(x);
            let m = TILE_PX as usize;
            for y in 0..m {
                let d = (y * n + k * m) * 3;
                whole.data[d..d + m * 3].copy_from_slice(&tile.data[y * m * 3..(y + 1) * m * 3]);
            }
        }
        let want = unsharp(&downsample(&whole, opt.filter), opt.sharpen);
        let w = |x: usize| want.data[(100 * 2 * TILE_PX as usize + x) * 3];
        let tile = |x: u32| {
            decode_webp(&std::fs::read(dir.join(format!("7/{x}/15.webp"))).unwrap()).unwrap()
        };
        let (l, r) = (tile(56), tile(57));
        let row = 100 * TILE_PX as usize;
        // the stripe reaches the left parent's last columns in a whole-level downsample, so
        // a parent that clamps at its own edge (flat 100 there) would not match it
        assert!(
            (500..512).any(|x| w(x) != 100),
            "the neighbour must matter at the edge"
        );
        for x in 500..512 {
            let got = l.data[(row + x) * 3];
            assert!(
                got.abs_diff(w(x)) <= 1,
                "left parent column {x}: {got}, whole level {}",
                w(x)
            );
        }
        for x in 0..12 {
            let got = r.data[(row + x) * 3];
            let want = w(TILE_PX as usize + x);
            assert!(
                got.abs_diff(want) <= 1,
                "right parent column {x}: {got}, whole level {want}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn selective_hires_z9_preserves_z0_to_z8_and_fills_boundary_from_z8() {
        use crate::source::{Frame, HIRES_CORE_PX, HiResCores, StitchedCores, WithHiRes};
        use itaverso_shared::grid::Cell;

        let dir = std::env::temp_dir().join(format!("itaverso-tiler-z9-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let p00 = dir.join("c0_0.webp");
        let p10 = dir.join("c1_0.webp");
        std::fs::write(
            &p00,
            encode_webp(&Rgb::filled(896, [80, 90, 100]), 95.0).unwrap(),
        )
        .unwrap();
        std::fs::write(
            &p10,
            encode_webp(&Rgb::filled(896, [120, 130, 140]), 95.0).unwrap(),
        )
        .unwrap();
        let detail = StitchedCores::from_frames(
            "t".into(),
            vec![
                Frame {
                    cell: Cell::new(0, 0),
                    path: p00,
                    hash: 1,
                },
                Frame {
                    cell: Cell::new(1, 0),
                    path: p10,
                    hash: 2,
                },
            ],
        );

        let opt = Options {
            out: dir.join("pyr"),
            quality: 90.0,
            ..Options::default()
        };
        let rep_base = build(&detail, &opt).unwrap();
        assert_eq!(rep_base[9].tiles, 0);
        let hashes_base = hash_pyramid(&detail, &opt);
        let z8_tile = TileId::new(8, 113, 30);
        let z8_bytes_before = std::fs::read(opt.out.join(z8_tile.path("webp"))).unwrap();

        // Now attach sparse HiResCores covering only cell (0, 0) (cell (1, 0) stays z8 only).
        let h00 = dir.join("h0_0.webp");
        std::fs::write(
            &h00,
            encode_webp(&Rgb::filled(HIRES_CORE_PX, [200, 40, 20]), 95.0).unwrap(),
        )
        .unwrap();
        let hires = HiResCores::from_frames(vec![Frame {
            cell: Cell::new(0, 0),
            path: h00,
            hash: 99,
        }]);
        let src_hi = WithHiRes::new(Box::new(detail), hires);
        let hashes_hi = hash_pyramid(&src_hi, &opt);
        for (t, h) in &hashes_base {
            assert_eq!(hashes_hi.get(t), Some(h), "hash changed at {t:?}");
        }
        let rep_hi = build(&src_hi, &opt).unwrap();
        assert!(
            rep_hi[..9].iter().all(|r| r.written == 0),
            "z0..=8 untouched"
        );
        assert!(rep_hi[9].tiles > 0 && rep_hi[9].written == rep_hi[9].tiles);
        assert_eq!(
            std::fs::read(opt.out.join(z8_tile.path("webp"))).unwrap(),
            z8_bytes_before,
            "sparse z9 must not overwrite z8 parents"
        );

        // Tile 9/227/60 spans canvas x 320..576: x 320..448 is hires (0, 0) [200,40,20],
        // x 448..576 is uncovered by hires and falls back to z8 cell (1, 0) [120,130,140].
        let boundary = decode_webp(&std::fs::read(opt.out.join("9/227/60.webp")).unwrap()).unwrap();
        let left_px = &boundary.data[(256 * 512 + 32) * 3..][..3];
        let right_px = &boundary.data[(256 * 512 + 480) * 3..][..3];
        assert!(left_px[0].abs_diff(200) <= 6, "hires half: {left_px:?}");
        assert!(
            right_px[0].abs_diff(120) <= 8,
            "z8 fallback half: {right_px:?}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
