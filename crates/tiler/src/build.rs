//! Builds the WebP pyramid from a [`Source`], incrementally.
//!
//! 1. Hash every tile: a z 8 tile hashes its input frames, a tile further up hashes its
//!    children. Encoder settings go into every hash.
//! 2. A tile is *dirty* if its hash differs from `manifest.txt` of the previous build (or its
//!    file is missing). Only dirty tiles are painted and encoded.
//! 3. Levels go from z 8 up to z 0. A dirty parent is made from its four children at full
//!    resolution (a 1024 px mosaic over its base layer, so the filter sees across the
//!    children's shared edges) halved with [`Options::filter`] (Lanczos3 by default, #164),
//!    plus an optional light unsharp mask; a clean child of a dirty parent is read back from
//!    its WebP file. The parent depends only on its children and its base, which its hash
//!    already covers.
//! 4. Tiles that no longer exist are deleted; `manifest.txt` lists every tile and its hash.
//!
//! Tiles with no content are never written: the viewer draws the background colour there.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use itaverso_shared::pyramid::{MAX_LEVEL, TILE_PX, TileId};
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

/// Hashes of every tile at every level, from the z 8 hashes up.
pub fn hash_pyramid(src: &dyn Source, opt: &Options) -> Hashes {
    let mut settings = Fnv::new();
    settings.str("webp-m5");
    settings.u64(u64::from(opt.quality.to_bits()));
    // #164: the downsampling filter and sharpening are part of every tile's inputs (a box
    // filter build hashes "down-box-v2", so the first build after #164 rewrites every tile)
    settings.str(&format!("down-{}-v2", opt.filter.name()));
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
    for z in (0..MAX_LEVEL).rev() {
        let mut parents: BTreeMap<TileId, Fnv> = BTreeMap::new();
        // tiles that exist with or without children: the base layer's z 5 tiles (#137)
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
        all.extend(parents.into_iter().map(|(t, mut f)| {
            // detail-only sources keep their hashes (0 = no base)
            let b = src.base_hash(t);
            if b != 0 {
                f.u64(b);
            }
            (t, f.finish())
        }));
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
    for z in (0..=MAX_LEVEL).rev() {
        let level: Vec<TileId> = new
            .range(TileId::new(z, 0, 0)..TileId::new(z + 1, 0, 0))
            .map(|(t, _)| *t)
            .collect();
        let parent_dirty = |t: TileId| t.parent().is_some_and(|p| dirty[&p]);
        // the tiles to touch, grouped by parent (one group per tile at z 0)
        let mut groups: BTreeMap<TileId, Vec<(TileId, Option<Rgb>)>> = BTreeMap::new();
        for &t in level.iter().filter(|t| dirty[t] || parent_dirty(**t)) {
            groups
                .entry(t.parent().unwrap_or(t))
                .or_default()
                .push((t, made.remove(&t)));
        }
        let results: Vec<Result<(usize, Option<(TileId, Rgb)>), String>> = groups
            .into_par_iter()
            .map(|(p, kids)| {
                let mut written = 0;
                let mut imgs = Vec::with_capacity(kids.len());
                for (t, pre) in kids {
                    let path = file(t);
                    let img = if dirty[&t] {
                        let img = match pre {
                            Some(img) => img,
                            None if z == MAX_LEVEL => src.render(t, opt.background)?,
                            // a dirty tile with no child to make it from: its base, or nothing
                            None => src
                                .render_base(t, opt.background)?
                                .unwrap_or_else(|| Rgb::filled(TILE_PX, opt.background)),
                        };
                        let bytes = encode_webp(&img, opt.quality)?;
                        if let Some(dir) = path.parent() {
                            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                        }
                        std::fs::write(&path, bytes)
                            .map_err(|e| format!("{}: {e}", path.display()))?;
                        written += 1;
                        img
                    } else {
                        let bytes =
                            std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                        decode_webp(&bytes).map_err(|e| format!("{}: {e}", path.display()))?
                    };
                    imgs.push((t, img));
                }
                if z == 0 || !dirty[&p] {
                    return Ok((written, None));
                }
                Ok((written, Some((p, make_parent(src, opt, p, &imgs)?))))
            })
            .collect();
        let r = &mut reports[usize::from(z)];
        for res in results {
            let (written, parent) = res?;
            r.written += written;
            if let Some((p, img)) = parent {
                made.insert(p, img);
            }
        }
        r.tiles = level.len();
        r.bytes = level
            .iter()
            .map(|t| std::fs::metadata(file(*t)).map_or(0, |m| m.len()))
            .sum();
    }
    write_manifest(&manifest, &new, src.coverage().as_ref()).map_err(|e| e.to_string())?;
    Ok(reports)
}

/// Parent `p` from its children `kids` (each a full-size image at `p.z + 1`): the children
/// laid out in a 2x mosaic over the parent's base (doubled, or the background), halved with
/// the filter (and sharpened, if asked); then only the quadrants that have a child are pasted
/// over the base, so the base stays exact where there is no child.
fn make_parent(
    src: &dyn Source,
    opt: &Options,
    p: TileId,
    kids: &[(TileId, Rgb)],
) -> Result<Rgb, String> {
    let mut img = src
        .render_base(p, opt.background)?
        .unwrap_or_else(|| Rgb::filled(TILE_PX, opt.background));
    let quadrant = |t: TileId| (t.x % 2, t.y % 2);
    let half = if opt.filter == Filter::Box {
        // the box filter never reads across a child's edge: halve each child on its own
        let mut out = Rgb::filled(TILE_PX, opt.background);
        for (t, k) in kids {
            let (qx, qy) = quadrant(*t);
            out.paste(&k.half(), qx * TILE_PX / 2, qy * TILE_PX / 2);
        }
        out
    } else {
        let mut mosaic = if kids.len() == 4 {
            Rgb::filled(2 * TILE_PX, opt.background)
        } else {
            double(&img)
        };
        for (t, k) in kids {
            let (qx, qy) = quadrant(*t);
            mosaic.paste(k, qx * TILE_PX, qy * TILE_PX);
        }
        downsample(&mosaic, opt.filter)
    };
    let half = unsharp(&half, opt.sharpen);
    let h = TILE_PX / 2;
    for (t, _) in kids {
        let (qx, qy) = quadrant(*t);
        let (ox, oy) = (qx * h, qy * h);
        let n = TILE_PX as usize;
        for y in oy as usize..(oy + h) as usize {
            let a = (y * n + ox as usize) * 3;
            img.data[a..a + h as usize * 3].copy_from_slice(&half.data[a..a + h as usize * 3]);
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
}
