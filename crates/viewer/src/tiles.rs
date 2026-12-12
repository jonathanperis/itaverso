//! Viewport-driven deep-zoom tile streaming (issues #9, #135).
//!
//! Every frame:
//! 1. take up to [`Params::uploads`] decoded tiles from the shell and turn them into GPU
//!    textures (a per-frame upload budget, so arrivals never spike a frame);
//! 2. pick the pyramid level whose texels best match the screen's physical pixels, biased to
//!    the finer level once the first view is complete, so a texel covers at most about one
//!    physical pixel ([`auto_lod_bias`], #164);
//! 3. send the shell the tiles still missing, most urgent first: the tiles on screen (nearest
//!    the centre first), the coarse levels (z <= [`COARSE_Z`], loaded at start and never
//!    evicted, so there is always something to draw), a one-tile ring around the view, the
//!    view ahead in the direction of a pan or fling, and the next level out while zooming
//!    out. The shell fetches with bounded concurrency and cancels requests that drop out
//!    of the list (`web/tiles.js`);
//! 4. draw each on-screen tile; where one is missing or still fading in, draw its nearest
//!    loaded ancestor (upscaled) underneath, and its loaded children above that, so the map
//!    is never blank. New tiles cross-fade in over [`FADE_SECS`] (instant under
//!    `prefers-reduced-motion`);
//! 5. evict least-recently-used tiles beyond the cache cap (1 MiB of GPU memory per tile).
//!
//! Seams: tiles share exact edges, the pyramid is downsampled from one full-resolution
//! image before slicing, samplers clamp to edge, and quads overlap by a hair.
//!
//! The pyramid is the real map from `crates/tiler` (#36, #260): 512 px WebP tiles, z 0..8
//! (plus selective z 9 where hi-res detail exists), only where something is drawn.
//! `assets/tiles/manifest.txt` lists the tiles that exist ([`TileSet`]), so the viewer never asks
//! for an empty one.

use std::collections::{HashMap, HashSet};

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::camera::CamState;
use crate::platform::{Params, reduced_motion, send_event, tile_take, tile_want};
use crate::world::*;

/// Levels 0..=COARSE_Z are loaded at start and kept: 18 tiles (18 MiB) cover the whole map,
/// so every on-screen tile always has an ancestor to fall back on.
pub const COARSE_Z: u32 = 3;
/// Cross-fade of a newly arrived tile over its fallback.
pub const FADE_SECS: f32 = 0.15;
/// How far ahead (seconds of the current pan velocity) to prefetch.
const LOOKAHEAD_SECS: f32 = 0.6;
/// At most this many tiles in one request list.
const MAX_WANT: usize = 96;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TileKey {
    pub z: u32,
    pub x: u32,
    pub y: u32,
}

/// Tiles that exist, from `manifest.txt` (handed over by `web/loader.js`), and which grid
/// cells have a drawing: detail (a z 8 tile) or the low-zoom base layer (#137, the `# base`
/// comment lines the tiler writes at the top of the manifest).
#[derive(Resource, Debug)]
pub struct TileSet {
    have: HashSet<TileKey>,
    /// The map rectangle (world coordinates; the manifest's `# rect` line, or the whole
    /// pyramid): pan and zoom limits, and where the frame starts (`paper.rs`).
    pub bounds: Rect,
    /// Grid cells over the pyramid, [`CELL_PX`] square from its origin.
    pub cols: u32,
    pub rows: u32,
    /// Per cell: bit 0 detail, bit 1 base.
    cells: Vec<u8>,
    /// `sat[y * (cols + 1) + x]` = drawn cells in columns `< x`, rows `< y`.
    sat: Vec<u32>,
}

impl TileSet {
    pub fn has(&self, z: u32, x: u32, y: u32) -> bool {
        self.have.contains(&TileKey { z, x, y })
    }

    /// Whether grid cell (`cx`, `cy`) has detail. Cells are [`CELL_PX`] square from the
    /// pyramid origin (`docs/grid.md`); 896 = 1.75 tiles, so every cell fully contains at least
    /// one deepest-level tile that no other cell touches, and that tile exists only if the cell
    /// has content.
    fn cell_detail(&self, cx: u32, cy: u32) -> bool {
        let (c, t) = (CELL_PX as u32, TILE);
        let inside = |c0: u32| (c0 * c).div_ceil(t)..((c0 + 1) * c) / t;
        inside(cx).any(|x| inside(cy).any(|y| self.has(WORLD_Z, x, y)))
    }

    /// Whether grid cell (`cx`, `cy`) is drawn: detail or base. The feather, the paper and the
    /// drift back towards the drawing all go by this.
    pub fn cell_drawn(&self, cx: i32, cy: i32) -> bool {
        self.cell_bits(cx, cy) != 0
    }

    /// Whether cell (`cx`, `cy`) lies inside the map rectangle.
    pub fn cell_in_rect(&self, cx: i32, cy: i32) -> bool {
        let p = Vec2::new(cx as f32 + 0.5, -(cy as f32 + 0.5)) * CELL_PX;
        self.bounds.contains(p)
    }

    fn cell_bits(&self, cx: i32, cy: i32) -> u8 {
        if cx < 0 || cy < 0 || cx as u32 >= self.cols || cy as u32 >= self.rows {
            return 0;
        }
        self.cells[(cy as u32 * self.cols + cx as u32) as usize]
    }

    /// Drawn cells in columns `x0..x1`, rows `y0..y1` (clamped to the grid), in O(1).
    pub fn drawn_cells(&self, x0: i32, y0: i32, x1: i32, y1: i32) -> u32 {
        let cx = |v: i32| v.clamp(0, self.cols as i32) as usize;
        let cy = |v: i32| v.clamp(0, self.rows as i32) as usize;
        let (x0, x1, y0, y1) = (cx(x0), cx(x1), cy(y0), cy(y1));
        if x1 <= x0 || y1 <= y0 {
            return 0;
        }
        let w = self.cols as usize + 1;
        let at = |x: usize, y: usize| self.sat[y * w + x];
        at(x1, y1) + at(x0, y0) - at(x0, y1) - at(x1, y0)
    }

    /// Whether any drawn cell touches a world rectangle (sharing more than an edge).
    pub fn any_drawn(&self, r: Rect) -> bool {
        let c = CELL_PX;
        let x0 = (r.min.x / c).floor() as i32;
        let x1 = (r.max.x / c).ceil() as i32;
        let y0 = (-r.max.y / c).floor() as i32;
        let y1 = (-r.min.y / c).ceil() as i32;
        self.drawn_cells(x0, y0, x1, y1) > 0
    }

    /// Whether every cell under a world rectangle is drawn.
    pub fn rect_drawn(&self, r: Rect) -> bool {
        let c = CELL_PX;
        let (x0, x1) = (
            (r.min.x / c).floor() as i32,
            ((r.max.x / c).ceil() as i32) - 1,
        );
        let (y0, y1) = (
            (-r.max.y / c).floor() as i32,
            ((-r.min.y / c).ceil() as i32) - 1,
        );
        (y0..=y1).all(|y| (x0..=x1).all(|x| self.cell_drawn(x, y)))
    }

    /// Share of `r` covered by drawn cells (detail or base), and the centre of that drawn
    /// part (`None` if nothing in `r` is drawn).
    pub fn drawn_in(&self, r: Rect) -> (f32, Option<Vec2>) {
        let c = CELL_PX;
        let (x0, x1) = (
            (r.min.x / c).floor().max(0.0) as i32,
            ((r.max.x / c).ceil().max(0.0) as i32).min(self.cols as i32),
        );
        let (y0, y1) = (
            (-r.max.y / c).floor().max(0.0) as i32,
            ((-r.min.y / c).ceil().max(0.0) as i32).min(self.rows as i32),
        );
        let (mut area, mut sum) = (0.0, Vec2::ZERO);
        for y in y0..y1 {
            for x in x0..x1 {
                if !self.cell_drawn(x, y) {
                    continue;
                }
                let cell = Rect::new(
                    x as f32 * c,
                    -(y as f32 + 1.0) * c,
                    (x as f32 + 1.0) * c,
                    -(y as f32) * c,
                );
                let o = cell.intersect(r);
                let s = o.size();
                if s.x > 0.0 && s.y > 0.0 {
                    area += s.x * s.y;
                    sum += o.center() * s.x * s.y;
                }
            }
        }
        let total = (r.width() * r.height()).max(1.0);
        (area / total, (area > 0.0).then(|| sum / area))
    }

    pub fn parse(text: &str) -> Self {
        let mut have = HashSet::new();
        let mut rect: Option<[i64; 4]> = None;
        let mut base: Vec<[i64; 4]> = Vec::new();
        for line in text.lines() {
            // coverage comment lines from the tiler (#137): `# rect|base x0 y0 x1 y1`, cells
            if let Some(rest) = line.strip_prefix('#') {
                let mut it = rest.split_whitespace();
                let kind = it.next();
                let v: Vec<i64> = it.filter_map(|v| v.parse().ok()).collect();
                if let (Some(k @ ("rect" | "base")), &[x0, y0, x1, y1]) = (kind, v.as_slice()) {
                    if k == "rect" {
                        rect = Some([x0, y0, x1, y1]);
                    } else {
                        base.push([x0, y0, x1, y1]);
                    }
                }
                continue;
            }
            let mut it = line.split_whitespace().map(|v| v.parse::<u32>());
            let (Some(Ok(z)), Some(Ok(x)), Some(Ok(y))) = (it.next(), it.next(), it.next()) else {
                continue;
            };
            if z > MAX_Z {
                continue;
            }
            have.insert(TileKey { z, x, y });
        }
        let (w, h) = itaverso_shared::pyramid::CANVAS_PX;
        let (cols, rows) = (
            (w as f32 / CELL_PX).ceil() as u32,
            (h as f32 / CELL_PX).ceil() as u32,
        );
        let bounds = rect.map_or_else(pyramid_rect, |[x0, y0, x1, y1]| {
            let c = CELL_PX;
            Rect::new(
                x0 as f32 * c,
                -(y1 as f32) * c,
                x1 as f32 * c,
                -(y0 as f32) * c,
            )
        });
        let mut set = Self {
            have,
            bounds,
            cols,
            rows,
            cells: vec![0; (cols * rows) as usize],
            sat: Vec::new(),
        };
        for cy in 0..rows {
            for cx in 0..cols {
                if set.cell_detail(cx, cy) {
                    set.cells[(cy * cols + cx) as usize] |= 1;
                }
            }
        }
        for [x0, y0, x1, y1] in base {
            for cy in y0.max(0)..y1.min(rows as i64) {
                for cx in x0.max(0)..x1.min(cols as i64) {
                    set.cells[(cy as u32 * cols + cx as u32) as usize] |= 2;
                }
            }
        }
        let w = cols as usize + 1;
        let mut sat = vec![0u32; w * (rows as usize + 1)];
        for y in 0..rows as usize {
            for x in 0..cols as usize {
                let d = (set.cells[y * cols as usize + x] != 0) as u32;
                sat[(y + 1) * w + x + 1] =
                    d + sat[y * w + x + 1] + sat[(y + 1) * w + x] - sat[y * w + x];
            }
        }
        set.sat = sat;
        set
    }
}

impl TileKey {
    fn parent(self) -> Option<TileKey> {
        (self.z > 0).then(|| TileKey {
            z: self.z - 1,
            x: self.x / 2,
            y: self.y / 2,
        })
    }
    fn children(self) -> impl Iterator<Item = TileKey> {
        (0..4u32)
            .filter(move |_| self.z < MAX_Z)
            .map(move |i| TileKey {
                z: self.z + 1,
                x: self.x * 2 + i % 2,
                y: self.y * 2 + i / 2,
            })
    }
    fn world_size(self) -> f32 {
        tile_world_size(self.z)
    }
    fn rect(self) -> Rect {
        let s = self.world_size();
        Rect::new(
            self.x as f32 * s,
            -(self.y as f32 + 1.0) * s,
            (self.x as f32 + 1.0) * s,
            -(self.y as f32) * s,
        )
    }
}

struct Entry {
    _image: Handle<Image>,
    entity: Entity,
    /// When the texture arrived (seconds), for the fade.
    arrived: f64,
    last_used: u64,
    /// Coarse levels are never evicted.
    pinned: bool,
}

#[derive(Resource, Default)]
pub struct TileCache {
    entries: HashMap<TileKey, Entry>,
    frame: u64,
    /// Request list last sent to the shell.
    sent: Vec<u32>,
    last_center: Option<Vec2>,
    last_scale: f32,
    /// Smoothed camera velocity (world px / s) and zoom rate (d ln scale / s).
    velocity: Vec2,
    zoom_rate: f32,
    pub level: u32,
    pub wanted: usize,
    pub loaded_wanted: usize,
    pub visible: usize,
    pub evicted_total: u64,
    /// Tiles received from the shell and uploaded.
    pub requested_total: u64,
    pub uploaded_bytes: u64,
    first_tile_sent: bool,
    pub first_full_sent: bool,
    /// Bench metric (#135): frames with a blank tile, after the first full view / in total.
    pub blank_frames: u64,
    pub blank_frames_total: u64,
    pub frames_after_full: u64,
    /// Requests the shell still has to serve (last list length).
    pub pending: usize,
}

impl TileCache {
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    fn loaded(&self, k: &TileKey) -> bool {
        self.entries.contains_key(k)
    }
}

/// Level-of-detail bias when `?lodbias=` is not given (#164), once the first view is complete
/// (before that the level is rounded, bias 0, so the first view loads as fast as before and
/// then sharpens). Bias 0 rounds to the nearest level, so a texel can cover up to 1.41
/// physical px (magnified, soft). 0.45 takes the finer level unless the texel would be at
/// most 2^0.05 = 1.035 px (so a view a hair off a power of two, like the home view at scale
/// 3.98 on a 2x screen, does not fetch 4x the tiles for a 0.5 % gain): a texel covers 0.52 to
/// 1.035 physical px. Screens at 3x and above (phones) have very small pixels and many of
/// them, so they are capped at 0.2: at most 2^0.3 = 1.23 px, for fewer extra tiles.
pub fn auto_lod_bias(dpr: f32) -> f32 {
    if dpr >= 2.5 { 0.2 } else { 0.45 }
}

pub fn choose_level(cam: &CamState, bias: f32) -> u32 {
    // texel size at level z is 2^(WORLD_Z - z) world px; match it to one physical px, biased
    // to the finer level by `bias` (0 = nearest, 0.5 = always the finer one)
    let k = (cam.world_per_physical_px().log2() - bias + 0.5).floor();
    (WORLD_Z as i32 - k as i32).clamp(0, MAX_Z as i32) as u32
}

/// Existing tiles at level `z` touching `r`, nearest to `c` first.
fn tiles_in(set: &TileSet, z: u32, r: Rect, c: Vec2) -> Vec<TileKey> {
    let s = tile_world_size(z);
    let (cols, rows) = itaverso_shared::pyramid::level_tiles(z as u8);
    let x0 = (r.min.x / s).floor().max(0.0) as u32;
    let x1 = ((r.max.x / s).ceil().max(0.0) as u32).min(cols);
    let y0 = (-r.max.y / s).floor().max(0.0) as u32;
    let y1 = ((-r.min.y / s).ceil().max(0.0) as u32).min(rows);
    let mut out = Vec::new();
    for y in y0..y1 {
        for x in x0..x1 {
            let key = TileKey { z, x, y };
            if set.have.contains(&key) && overlaps(key.rect(), r) {
                out.push(key);
            }
        }
    }
    out.sort_by(|a, b| {
        a.rect()
            .center()
            .distance_squared(c)
            .total_cmp(&b.rect().center().distance_squared(c))
    });
    out
}

/// Tiles to draw for a view at level `z`: the existing level-`z` tiles, plus, where the
/// pyramid stops above `z` over drawn cells (the base layer exists only up to z 5, #137), the
/// deepest existing tile there, drawn under its children. Nearest to `c` first.
fn cover(set: &TileSet, z: u32, r: Rect, c: Vec2) -> Vec<TileKey> {
    fn walk(set: &TileSet, t: TileKey, z: u32, r: Rect, out: &mut Vec<TileKey>) {
        if t.z == z {
            out.push(t);
            return;
        }
        let mut gap = false;
        for ch in t.children() {
            let cr = ch.rect();
            if !overlaps(cr, r) {
                continue;
            }
            if set.have.contains(&ch) {
                walk(set, ch, z, r, out);
            } else if !gap && set.any_drawn(cr.intersect(r)) {
                gap = true;
            }
        }
        if gap {
            out.push(t);
        }
    }
    let mut out = Vec::new();
    for t in tiles_in(set, 0, r, c) {
        walk(set, t, z, r, &mut out);
    }
    out.sort_by(|a, b| {
        a.rect()
            .center()
            .distance_squared(c)
            .total_cmp(&b.rect().center().distance_squared(c))
    });
    out
}

/// Whether two rectangles share some area (not just an edge).
fn overlaps(a: Rect, b: Rect) -> bool {
    a.min.x < b.max.x && b.min.x < a.max.x && a.min.y < b.max.y && b.min.y < a.max.y
}

fn spawn_sprite(commands: &mut Commands, key: TileKey, image: Handle<Image>) -> Entity {
    let s = key.world_size();
    // ~0.02% overlap hides any sub-pixel crack between neighbours without visible doubling
    let size = Vec2::splat(s * 1.0002);
    commands
        .spawn((
            Sprite {
                image,
                custom_size: Some(size),
                color: Color::srgba(1.0, 1.0, 1.0, 0.0),
                ..default()
            },
            Transform::from_translation(key.rect().center().extend(-100.0)),
            Visibility::Hidden,
            RenderLayers::layer(0),
        ))
        .id()
}

/// Smoothstep fade-in for a tile that arrived at `arrived`.
fn fade(now: f64, arrived: f64) -> f32 {
    if reduced_motion() {
        return 1.0;
    }
    let k = (((now - arrived) as f32) / FADE_SECS).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

#[allow(clippy::too_many_arguments)]
pub fn stream_tiles(
    mut commands: Commands,
    cam: Res<CamState>,
    params: Res<Params>,
    set: Res<TileSet>,
    time: Res<Time<Real>>,
    mut images: ResMut<Assets<Image>>,
    mut cache: ResMut<TileCache>,
    mut q: Query<(&mut Visibility, &mut Transform, &mut Sprite)>,
) {
    cache.frame += 1;
    let frame = cache.frame;
    let now = time.elapsed_secs_f64();
    let dt = time.delta_secs().max(1e-4);

    // 1. arrivals, within the per-frame upload budget
    for _ in 0..params.uploads {
        let Some(([z, x, y], w, h, px)) = tile_take() else {
            break;
        };
        let key = TileKey { z, x, y };
        if z > MAX_Z || cache.entries.contains_key(&key) {
            continue;
        }
        cache.uploaded_bytes += px.len() as u64;
        let image = images.add(Image::new(
            Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            px,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        ));
        let entity = spawn_sprite(&mut commands, key, image.clone());
        cache.requested_total += 1;
        cache.entries.insert(
            key,
            Entry {
                _image: image,
                entity,
                arrived: now,
                last_used: frame,
                pinned: z <= COARSE_Z,
            },
        );
    }

    // camera motion, smoothed, for the look-ahead
    if let Some(c) = cache.last_center {
        let v = (cam.center - c) / dt;
        let zr = (cam.scale / cache.last_scale.max(1e-6)).ln() / dt;
        let a = (dt * 8.0).min(1.0);
        cache.velocity = cache.velocity.lerp(v, a);
        cache.zoom_rate += (zr - cache.zoom_rate) * a;
    }
    cache.last_center = Some(cam.center);
    cache.last_scale = cam.scale;

    // 2. level and on-screen tiles
    let bias = params.lod_bias.unwrap_or(if cache.first_full_sent {
        auto_lod_bias(cam.dpr)
    } else {
        0.0
    });
    let z = choose_level(&cam, bias);
    cache.level = z;
    let view = cam.view_rect();
    let c = cam.center;
    let visible = cover(&set, z, view, c);

    // 3. request list, most urgent first
    let s = tile_world_size(z);
    let mut order: Vec<TileKey> = visible.clone();
    for cz in 0..=COARSE_Z.min(z) {
        order.extend(tiles_in(&set, cz, set.bounds, c));
    }
    order.extend(cover(&set, z, view.inflate(s), c));
    if cam.moving && cache.velocity.length() > cam.scale * 30.0 {
        let ahead =
            Rect::from_center_size(view.center() + cache.velocity * LOOKAHEAD_SECS, view.size());
        // cover(), not tiles_in(): over base-only cells the pyramid stops at z 5, so the
        // look-ahead must ask for that deepest tile too (Bugbot on #159)
        order.extend(cover(&set, z, ahead.inflate(s * 0.5), ahead.center()));
    }
    if cache.zoom_rate > 0.2 && z > 0 {
        order.extend(cover(&set, z - 1, view.inflate(s), c));
    }
    let mut seen = HashSet::new();
    let mut want: Vec<u32> = Vec::new();
    for k in order {
        if !seen.insert(k) {
            continue;
        }
        if let Some(e) = cache.entries.get_mut(&k) {
            e.last_used = frame;
        } else if want.len() < MAX_WANT * 3 {
            want.extend([k.z, k.x, k.y]);
        }
    }
    if want != cache.sent {
        tile_want(&want);
        cache.pending = want.len() / 3;
        cache.sent = want;
    }

    // 4. what to draw: on-screen tiles, plus fallbacks under the missing / fading ones
    let mut show: HashMap<TileKey, f32> = HashMap::new(); // key -> alpha
    let mut loaded_wanted = 0;
    let mut blank = 0;
    for k in &visible {
        let mut covered = false;
        if let Some(e) = cache.entries.get(k) {
            loaded_wanted += 1;
            let a = fade(now, e.arrived);
            show.insert(*k, a);
            if a >= 1.0 {
                continue;
            }
            covered = true;
        }
        let mut a = k.parent();
        let mut found = false;
        while let Some(p) = a {
            if cache.loaded(&p) {
                show.insert(p, 1.0);
                found = true;
                break;
            }
            a = p.parent();
        }
        let mut kids = 0;
        let mut kids_loaded = 0;
        for ch in k.children().filter(|ch| set.has(ch.z, ch.x, ch.y)) {
            kids += 1;
            if let Some(e) = cache.entries.get(&ch) {
                kids_loaded += 1;
                show.entry(ch).or_insert(fade(now, e.arrived));
            }
        }
        if !covered && !found && (kids == 0 || kids_loaded < kids) {
            blank += 1;
        }
    }
    let all_loaded = loaded_wanted == visible.len();
    cache.wanted = visible.len();
    cache.loaded_wanted = loaded_wanted;
    if blank > 0 {
        cache.blank_frames_total += 1;
    }
    if cache.first_full_sent {
        cache.frames_after_full += 1;
        if blank > 0 {
            cache.blank_frames += 1;
        }
    }

    if !cache.first_tile_sent && loaded_wanted > 0 {
        cache.first_tile_sent = true;
        send_event("first_tile", &format!("{{\"t\":{now:.3}}}"));
    }
    // also sent when the view starts over undrawn paper only (no tiles wanted), so the
    // shell's splash still fades to the map
    if !cache.first_full_sent && all_loaded {
        cache.first_full_sent = true;
        send_event(
            "viewport_complete",
            &format!("{{\"t\":{now:.3},\"tiles\":{}}}", visible.len()),
        );
    }

    // draw order: the current level on top, then its children, then ancestors nearest first
    for (key, e) in cache.entries.iter_mut() {
        let Ok((mut vis, mut tf, mut sprite)) = q.get_mut(e.entity) else {
            continue;
        };
        let alpha = show.get(key).copied();
        if alpha.is_some() {
            e.last_used = frame;
        }
        let v = if alpha.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != v {
            *vis = v;
        }
        if let Some(a) = alpha {
            if sprite.color.alpha() != a {
                sprite.color.set_alpha(a);
            }
            let order = match key.z.cmp(&z) {
                std::cmp::Ordering::Equal => -100.0,
                std::cmp::Ordering::Greater => -101.0,
                std::cmp::Ordering::Less => -102.0 - (z - key.z) as f32,
            };
            if tf.translation.z != order {
                tf.translation.z = order;
            }
        }
    }
    cache.visible = show.len();

    // 5. LRU eviction above the memory cap (never what is in use this frame, never coarse)
    let cap = params.effective_tile_cache(cam.viewport.min_element());
    if cache.entries.len() > cap {
        let mut lru: Vec<(u64, TileKey)> = cache
            .entries
            .iter()
            .filter(|(_, e)| e.last_used != frame && !e.pinned)
            .map(|(k, e)| (e.last_used, *k))
            .collect();
        lru.sort_unstable_by_key(|x| x.0);
        let excess = cache.entries.len() - cap;
        for (_, k) in lru.into_iter().take(excess) {
            if let Some(e) = cache.entries.remove(&k) {
                commands.entity(e.entity).despawn();
                cache.evicted_total += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparse_z9_streams_over_z8_detail_without_breaking_cells() {
        // z8 tile (112, 30) covers canvas 0.. (cell 112/113 area in pyramid coords for x>0).
        // Cell (cx=64, cy=17) spans x=57344..58240 -> inside z8 x=112..113; full inside z8 tile is x=112..113.
        let man = "# rect 0 0 128 32\n\
                   0 0 0 a0\n\
                   6 28 7 b0\n\
                   7 56 15 c0\n\
                   8 112 30 d0\n\
                   8 113 30 d1\n\
                   9 224 60 e0\n";
        let set = TileSet::parse(man);
        // cell_detail stays pinned to WORLD_Z=8; (64, 17) lies inside (112..113, 30)
        assert!(set.has(WORLD_Z, 112, 30));
        assert!(set.has(MAX_Z, 224, 60));
        assert_eq!(
            TileKey {
                z: 9,
                x: 224,
                y: 60
            }
            .world_size(),
            256.0
        );
        assert_eq!(
            TileKey {
                z: 8,
                x: 112,
                y: 30
            }
            .world_size(),
            512.0
        );

        let mut cam = CamState::new(set.bounds);
        cam.dpr = 1.0;
        cam.scale = 0.25;
        assert_eq!(choose_level(&cam, 0.45), 9);
        cam.scale = 1.0;
        assert_eq!(choose_level(&cam, 0.0), 8);

        // Sparse cover at z=9: quadrant (224, 60) uses z9, adjacent uncovered quadrants of z8 (112, 30) fall back to z8.
        let r = TileKey {
            z: 8,
            x: 112,
            y: 30,
        }
        .rect();
        // Walk from root manually only needs intermediate nodes present: add full chain 0..=8 above 112,30.
        let mut full_man = String::from("# rect 0 0 128 32\n8 112 30 a\n9 224 60 b\n");
        let mut cur = TileKey {
            z: 8,
            x: 112,
            y: 30,
        };
        while let Some(p) = cur.parent() {
            full_man.push_str(&format!("{} {} {} x\n", p.z, p.x, p.y));
            cur = p;
        }
        let set_full = TileSet::parse(&full_man);
        let cov = cover(&set_full, 9, r, r.center());
        assert!(cov.contains(&TileKey {
            z: 9,
            x: 224,
            y: 60
        }));
        assert!(cov.contains(&TileKey {
            z: 8,
            x: 112,
            y: 30
        }));
    }
}
