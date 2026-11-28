//! Builds the WebP pyramid from a [`Source`], incrementally.
//!
//! 1. Hash every tile: a z 8 tile hashes its input frames, a tile further up hashes its
//!    children. Encoder settings go into every hash.
//! 2. A tile is *dirty* if its hash differs from `manifest.txt` of the previous build (or its
//!    file is missing). Only dirty tiles are painted and encoded.
//! 3. Levels go from z 8 up to z 0. A dirty parent is assembled from its children at half
//!    size; a clean child of a dirty parent is read back from its WebP file.
//! 4. Tiles that no longer exist are deleted; `manifest.txt` lists every tile and its hash.
//!
//! Tiles with no content are never written: the viewer draws the background colour there.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use itaverso_shared::pyramid::{MAX_LEVEL, TILE_PX, TileId};
use rayon::prelude::*;

use crate::hash::Fnv;
use crate::img::{Rgb, decode_webp, encode_webp};
use crate::source::{Coverage, Source};

pub struct Options {
    pub out: PathBuf,
    pub quality: f32,
    pub background: [u8; 3],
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
    // half-size images of the previous (deeper) level, for dirty parents
    let mut halves: HashMap<TileId, Rgb> = HashMap::new();
    for z in (0..=MAX_LEVEL).rev() {
        let level: Vec<TileId> = new
            .range(TileId::new(z, 0, 0)..TileId::new(z + 1, 0, 0))
            .map(|(t, _)| *t)
            .collect();
        let parent_dirty = |t: TileId| t.parent().is_some_and(|p| dirty[&p]);
        let results: Vec<Result<(TileId, bool, Option<Rgb>), String>> = level
            .par_iter()
            .filter(|t| dirty[t] || parent_dirty(**t))
            .map(|&t| {
                let path = file(t);
                let img = if dirty[&t] {
                    let img = if z == MAX_LEVEL {
                        src.render(t, opt.background)?
                    } else {
                        let mut img = src
                            .render_base(t, opt.background)?
                            .unwrap_or_else(|| Rgb::filled(TILE_PX, opt.background));
                        for (c, dx, dy) in t.children() {
                            if let Some(h) = halves.get(&c) {
                                img.paste(h, dx * TILE_PX / 2, dy * TILE_PX / 2);
                            }
                        }
                        img
                    };
                    let bytes = encode_webp(&img, opt.quality)?;
                    if let Some(dir) = path.parent() {
                        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                    }
                    std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
                    img
                } else {
                    let bytes =
                        std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                    decode_webp(&bytes).map_err(|e| format!("{}: {e}", path.display()))?
                };
                Ok((t, dirty[&t], parent_dirty(t).then(|| img.half())))
            })
            .collect();
        let mut next = HashMap::new();
        let r = &mut reports[usize::from(z)];
        for res in results {
            let (t, written, half) = res?;
            r.written += usize::from(written);
            if let Some(h) = half {
                next.insert(t, h);
            }
        }
        halves = next;
        r.tiles = level.len();
        r.bytes = level
            .iter()
            .map(|t| std::fs::metadata(file(*t)).map_or(0, |m| m.len()))
            .sum();
    }
    write_manifest(&manifest, &new, src.coverage().as_ref()).map_err(|e| e.to_string())?;
    Ok(reports)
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
            background: [232, 228, 220],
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
