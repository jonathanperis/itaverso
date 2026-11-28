//! Viewport-driven deep-zoom tile streaming with an LRU cache (issue #9).
//!
//! Every frame:
//! 1. pick the pyramid level whose texels best match the screen's physical pixels;
//! 2. compute the set of tiles at that level covering the view (plus a small margin);
//! 3. spawn missing tiles (colour sprite on render layer 0, depth sprite on layer 1);
//! 4. while any wanted tile is still loading, keep already-loaded tiles from *other*
//!    levels visible underneath it, so zooming never shows holes;
//! 5. evict least-recently-wanted tiles beyond the cache capacity (drops the handles,
//!    which frees the GPU textures).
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
use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;

use crate::camera::CamState;
use crate::platform::{Params, send_event};
use crate::world::*;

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

    /// World y range (bottom, top) that is drawn in *every* deepest-level tile column touching
    /// `x0..x1` (world x), or `None` if one of them has nothing drawn. Used to keep the starting
    /// view inside the drawing on tall phone screens.
    pub fn drawn_y_range(&self, x0: f32, x1: f32) -> Option<(f32, f32)> {
        let s = TILE as f32;
        let (c0, c1) = (
            (x0 / s).floor().max(0.0) as u32,
            (x1 / s).ceil().max(0.0) as u32,
        );
        let (mut top, mut bottom) = (u32::MIN, u32::MAX);
        for x in c0..c1 {
            let ys = self
                .have
                .iter()
                .filter(|k| k.z == MAX_Z && k.x == x)
                .map(|k| k.y);
            let (lo, hi) = ys.fold((u32::MAX, 0), |(lo, hi), y| (lo.min(y), hi.max(y)));
            if lo == u32::MAX {
                return None;
            }
            top = top.max(lo);
            bottom = bottom.min(hi + 1);
        }
        (top < bottom).then(|| (-(bottom as f32) * s, -(top as f32) * s))
    }

    /// Parses `z x y [hash]` lines; `#` lines and junk are skipped.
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
    color: Handle<Image>,
    depth: Option<Handle<Image>>,
    color_entity: Entity,
    depth_entity: Option<Entity>,
    last_wanted: u64,
}

#[derive(Resource, Default)]
pub struct TileCache {
    entries: HashMap<TileKey, Entry>,
    frame: u64,
    pub level: u32,
    pub wanted: usize,
    pub loaded_wanted: usize,
    pub visible: usize,
    pub evicted_total: u64,
    pub requested_total: u64,
    first_tile_sent: bool,
    first_full_sent: bool,
}

impl TileCache {
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

pub fn choose_level(cam: &CamState, bias: f32) -> u32 {
    // texel size at level z is 2^(MAX_Z - z) world px; match it to one physical px
    let k = (cam.world_per_physical_px().log2() - bias).round();
    (MAX_Z as i32 - k as i32).clamp(0, MAX_Z as i32) as u32
}

fn wanted_tiles(cam: &CamState, set: &TileSet, z: u32) -> Vec<TileKey> {
    let s = (TILE << (MAX_Z - z)) as f32;
    let (cols, rows) = itaverso_shared::pyramid::level_tiles(z as u8);
    let r = cam.view_rect().inflate(s * 0.15);
    let x0 = (r.min.x / s).floor().max(0.0) as u32;
    let x1 = ((r.max.x / s).ceil().max(0.0) as u32).min(cols);
    let y0 = (-r.max.y / s).floor().max(0.0) as u32;
    let y1 = ((-r.min.y / s).ceil().max(0.0) as u32).min(rows);
    let mut out = Vec::new();
    for y in y0..y1 {
        for x in x0..x1 {
            let key = TileKey { z, x, y };
            if set.have.contains(&key) {
                out.push(key);
            }
        }
    }
    // load the centre first
    let c = cam.center;
    out.sort_by(|a, b| {
        a.rect()
            .center()
            .distance_squared(c)
            .total_cmp(&b.rect().center().distance_squared(c))
    });
    out
}

fn spawn_sprite(
    commands: &mut Commands,
    key: TileKey,
    image: Handle<Image>,
    layer: usize,
) -> Entity {
    let s = key.world_size();
    // ~0.02% overlap hides any sub-pixel crack between neighbours without visible doubling
    let size = Vec2::splat(s * 1.0002);
    commands
        .spawn((
            Sprite {
                image,
                custom_size: Some(size),
                ..default()
            },
            Transform::from_translation(key.rect().center().extend(-100.0)),
            Visibility::Hidden,
            RenderLayers::layer(layer),
        ))
        .id()
}

#[allow(clippy::too_many_arguments)]
pub fn stream_tiles(
    mut commands: Commands,
    cam: Res<CamState>,
    params: Res<Params>,
    set: Res<TileSet>,
    assets: Res<AssetServer>,
    time: Res<Time<Real>>,
    mut cache: ResMut<TileCache>,
    mut q: Query<(&mut Visibility, &mut Transform), With<Sprite>>,
) {
    cache.frame += 1;
    let frame = cache.frame;
    let z = choose_level(&cam, params.lod_bias);
    cache.level = z;
    let wanted = wanted_tiles(&cam, &set, z);
    let view = cam.view_rect();

    for &key in &wanted {
        if let Some(e) = cache.entries.get_mut(&key) {
            e.last_wanted = frame;
            continue;
        }
        let color: Handle<Image> = assets
            .load_builder()
            .with_settings(|s: &mut ImageLoaderSettings| {
                s.asset_usage = RenderAssetUsages::RENDER_WORLD;
            })
            .load(format!("tiles/{}/{}/{}.webp", key.z, key.x, key.y));
        let color_entity = spawn_sprite(&mut commands, key, color.clone(), 0);
        let (depth, depth_entity) = if params.occlusion {
            let d: Handle<Image> = assets
                .load_builder()
                .with_settings(|s: &mut ImageLoaderSettings| {
                    s.asset_usage = RenderAssetUsages::RENDER_WORLD;
                    // encoded data must never be filtered
                    s.sampler = ImageSampler::nearest();
                })
                .load(format!("depth/{}/{}/{}.png", key.z, key.x, key.y));
            let e = spawn_sprite(&mut commands, key, d.clone(), 1);
            (Some(d), Some(e))
        } else {
            (None, None)
        };
        cache.requested_total += 1;
        cache.entries.insert(
            key,
            Entry {
                color,
                depth,
                color_entity,
                depth_entity,
                last_wanted: frame,
            },
        );
    }

    let loaded = |h: &Handle<Image>| assets.is_loaded(h.id());
    let loaded_wanted = wanted
        .iter()
        .filter(|k| {
            let e = &cache.entries[k];
            loaded(&e.color) && e.depth.as_ref().is_none_or(loaded)
        })
        .count();
    let all_loaded = loaded_wanted == wanted.len();
    cache.wanted = wanted.len();
    cache.loaded_wanted = loaded_wanted;

    if !cache.first_tile_sent && loaded_wanted > 0 {
        cache.first_tile_sent = true;
        send_event(
            "first_tile",
            &format!("{{\"t\":{:.3}}}", time.elapsed_secs_f64()),
        );
    }
    // also sent when the view starts over undrawn paper only (no tiles wanted), so the
    // shell's splash still fades to the map
    if !cache.first_full_sent && all_loaded {
        cache.first_full_sent = true;
        send_event(
            "viewport_complete",
            &format!(
                "{{\"t\":{:.3},\"tiles\":{}}}",
                time.elapsed_secs_f64(),
                wanted.len()
            ),
        );
    }

    // visibility + draw order: current level on top, then nearest levels
    let mut visible = 0;
    for (key, e) in cache.entries.iter() {
        let current = key.z == z && e.last_wanted == frame;
        let fallback = !all_loaded
            && key.z != z
            && key.rect().intersect(view).width() > 0.0
            && loaded(&e.color);
        let show = current || fallback;
        let order = -100.0 - (key.z as f32 - z as f32).abs() - if key.z > z { 0.5 } else { 0.0 };
        for ent in std::iter::once(e.color_entity).chain(e.depth_entity) {
            if let Ok((mut vis, mut tf)) = q.get_mut(ent) {
                let v = if show {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                if *vis != v {
                    *vis = v;
                }
                if tf.translation.z != order {
                    tf.translation.z = order;
                }
            }
        }
        visible += show as usize;
    }
    cache.visible = visible;

    // LRU eviction
    let cap = params.cache.max(wanted.len() + wanted.len() / 2);
    if cache.entries.len() > cap {
        let mut lru: Vec<(u64, TileKey)> = cache
            .entries
            .iter()
            .filter(|(_, e)| e.last_wanted != frame)
            .map(|(k, e)| (e.last_wanted, *k))
            .collect();
        lru.sort_unstable_by_key(|x| x.0);
        let excess = cache.entries.len() - cap;
        for (_, k) in lru.into_iter().take(excess) {
            if let Some(e) = cache.entries.remove(&k) {
                commands.entity(e.color_entity).despawn();
                if let Some(d) = e.depth_entity {
                    commands.entity(d).despawn();
                }
                cache.evicted_total += 1;
            }
        }
    }
}
