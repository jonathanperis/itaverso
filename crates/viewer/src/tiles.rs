//! Viewport-driven deep-zoom tile streaming (issues #9, #135).
//!
//! Every frame:
//! 1. take up to [`Params::uploads`] decoded tiles from the shell and turn them into GPU
//!    textures (a per-frame upload budget, so arrivals never spike a frame);
//! 2. pick the pyramid level whose texels best match the screen's physical pixels;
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
//! The pyramid is the real map from `crates/tiler` (#36): 512 px WebP tiles, z 0..8, only
//! where something is drawn. `assets/tiles/manifest.txt` lists the tiles that exist
//! ([`TileSet`]), so the viewer never asks for an empty one.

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

/// Tiles that exist, from `manifest.txt` (handed over by `web/loader.js`).
#[derive(Resource, Debug)]
pub struct TileSet {
    have: HashSet<TileKey>,
    /// World rectangle of the drawn area (union of the z 8 tiles), or the whole pyramid if
    /// the manifest is empty.
    pub bounds: Rect,
}

impl TileSet {
    pub fn has(&self, z: u32, x: u32, y: u32) -> bool {
        self.have.contains(&TileKey { z, x, y })
    }

    /// Whether grid cell (`cx`, `cy`) is drawn. Cells are [`CELL_PX`] square from the pyramid
    /// origin (`docs/grid.md`); 896 = 1.75 tiles, so every cell fully contains at least one
    /// deepest-level tile that no other cell touches, and that tile exists only if the cell
    /// has content.
    pub fn cell_drawn(&self, cx: i32, cy: i32) -> bool {
        if cx < 0 || cy < 0 {
            return false;
        }
        let (c, t) = (CELL_PX as u32, TILE);
        let inside = |c0: u32| (c0 * c).div_ceil(t)..((c0 + 1) * c) / t;
        inside(cx as u32).any(|x| inside(cy as u32).any(|y| self.has(MAX_Z, x, y)))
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

    /// Share of `r` covered by drawn deepest-level tiles, and the centre of that drawn part
    /// (`None` if nothing in `r` is drawn).
    pub fn drawn_in(&self, r: Rect) -> (f32, Option<Vec2>) {
        let t = TILE as f32;
        let (x0, x1) = (
            (r.min.x / t).floor().max(0.0) as u32,
            (r.max.x / t).ceil().max(0.0) as u32,
        );
        let (y0, y1) = (
            (-r.max.y / t).floor().max(0.0) as u32,
            (-r.min.y / t).ceil().max(0.0) as u32,
        );
        let (mut area, mut sum) = (0.0, Vec2::ZERO);
        for y in y0..y1 {
            for x in x0..x1 {
                if !self.has(MAX_Z, x, y) {
                    continue;
                }
                let o = TileKey { z: MAX_Z, x, y }.rect().intersect(r);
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
        let mut bounds: Option<Rect> = None;
        for line in text.lines() {
            let mut it = line.split_whitespace().map(|v| v.parse::<u32>());
            let (Some(Ok(z)), Some(Ok(x)), Some(Ok(y))) = (it.next(), it.next(), it.next()) else {
                continue;
            };
            if z > MAX_Z {
                continue;
            }
            let key = TileKey { z, x, y };
            have.insert(key);
            if z == MAX_Z {
                let r = key.rect();
                bounds = Some(bounds.map_or(r, |b| b.union(r)));
            }
        }
        Self {
            have,
            bounds: bounds.unwrap_or_else(pyramid_rect),
        }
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
        (TILE << (MAX_Z - self.z)) as f32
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
    first_full_sent: bool,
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

pub fn choose_level(cam: &CamState, bias: f32) -> u32 {
    // texel size at level z is 2^(MAX_Z - z) world px; match it to one physical px
    let k = (cam.world_per_physical_px().log2() - bias).round();
    (MAX_Z as i32 - k as i32).clamp(0, MAX_Z as i32) as u32
}

/// Existing tiles at level `z` touching `r`, nearest to `c` first.
fn tiles_in(set: &TileSet, z: u32, r: Rect, c: Vec2) -> Vec<TileKey> {
    let s = (TILE << (MAX_Z - z)) as f32;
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
    let z = choose_level(&cam, params.lod_bias);
    cache.level = z;
    let view = cam.view_rect();
    let c = cam.center;
    let visible = tiles_in(&set, z, view, c);

    // 3. request list, most urgent first
    let s = (TILE << (MAX_Z - z)) as f32;
    let mut order: Vec<TileKey> = visible.clone();
    for cz in 0..=COARSE_Z.min(z) {
        order.extend(tiles_in(&set, cz, set.bounds, c));
    }
    order.extend(tiles_in(&set, z, view.inflate(s), c));
    if cam.moving && cache.velocity.length() > cam.scale * 30.0 {
        let ahead =
            Rect::from_center_size(view.center() + cache.velocity * LOOKAHEAD_SECS, view.size());
        order.extend(tiles_in(&set, z, ahead.inflate(s * 0.5), ahead.center()));
    }
    if cache.zoom_rate > 0.2 && z > 0 {
        order.extend(tiles_in(&set, z - 1, view.inflate(s), c));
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
    let auto = if cam.viewport.min_element() < 600.0 {
        64
    } else {
        96
    };
    let cap = if params.cache > 0 { params.cache } else { auto };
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
