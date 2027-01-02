//! Depth-tile streaming and off-screen `DepthCam` occlusion target (#68).
//!
//! * Streams `256 × 256` lossless WebP depth tiles from `depth/manifest.txt` when present; when
//!   absent (or when `?occlusion=0`), keeps `OcclusionState::active == false` and renders zero
//!   off-screen passes so live builds stay unaffected.
//! * Uses `ImageSampler::nearest()`, `Alpha = 1.0`, and `Msaa::Off` on `RenderLayers::layer(1)`
//!   so packed 12-bit surface heights `(R, G)` and 8-bit stripped ground heights `(B)` reach
//!   sprite shaders unchanged through `TextureFormat::Rgba8Unorm`.
//! * Shared [`OcclusionState`] exposes `target` and `sprite_above_ground_m(world_y, foot_y)`
//!   for all ground-anchored layers (`vehicles.rs` benchmark probes and `#67` beach life).
//!   Planes (`#58`) and ships (`#57`) pass `-1.0` and are never occluded.

use std::collections::{BTreeSet, HashMap, HashSet};

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ClearColorConfig, RenderTarget};
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::PrimaryWindow;
use itaverso_shared::depth::sprite_above_ground_m;

use crate::camera::{CamState, DepthCam};
use crate::platform::{Params, depth_manifest, depth_take, depth_want};
use crate::tiles::{TileCache, TileKey};
use crate::world::{TILE, WORLD_Z};

/// Deepest depth pyramid level (`#68` stops at `z 8`, keeping `z 9` colour aligned via `WORLD_Z`).
const DEPTH_MAX_Z: u32 = WORLD_Z;
/// Coarsest depth level kept pinned in GPU cache across pans/zooms.
const PINNED_DEPTH_Z: u32 = 3;

/// Available depth tiles parsed from `depth/manifest.txt`.
#[derive(Resource, Debug, Default)]
pub struct DepthSet {
    have: HashSet<TileKey>,
    levels: Vec<u32>,
    coarsest_tiles: Vec<TileKey>,
}

impl DepthSet {
    pub fn parse(text: &str) -> Self {
        let mut have = HashSet::new();
        let mut levels = BTreeSet::new();
        for line in text.lines() {
            if line.trim_start().starts_with('#') {
                continue;
            }
            let mut it = line.split_whitespace().map(|v| v.parse::<u32>());
            let (Some(Ok(z)), Some(Ok(x)), Some(Ok(y))) = (it.next(), it.next(), it.next()) else {
                continue;
            };
            if z > DEPTH_MAX_Z {
                continue;
            }
            have.insert(TileKey { z, x, y });
            levels.insert(z);
        }
        let levels: Vec<u32> = levels.into_iter().collect();
        let coarsest_tiles = if let Some(&coarsest) = levels.first()
            && coarsest <= PINNED_DEPTH_Z
        {
            let mut out: Vec<TileKey> = have.iter().copied().filter(|k| k.z == coarsest).collect();
            out.sort_by_key(|k| (k.y, k.x));
            out
        } else {
            Vec::new()
        };
        Self {
            have,
            levels,
            coarsest_tiles,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.have.is_empty()
    }

    pub fn has(&self, key: TileKey) -> bool {
        self.have.contains(&key)
    }

    /// Deepest available depth level `<= color_z`, falling back to the coarsest level available.
    pub fn target_level(&self, color_z: u32) -> Option<u32> {
        self.levels
            .iter()
            .copied()
            .rev()
            .find(|&z| z <= color_z)
            .or_else(|| self.levels.first().copied())
    }
}

/// Shared occlusion state consumed by ground sprite layers (`vehicles`, `beach`).
#[derive(Resource)]
pub struct OcclusionState {
    pub active: bool,
    pub target: Handle<Image>,
    blank: Handle<Image>,
    pub size: UVec2,
    pub level: u32,
    pub tiles_cached: usize,
    pub tiles_visible: usize,
    pub requested_total: u64,
    pub uploaded_bytes: u64,
}

impl OcclusionState {
    /// Returns the height budget above `h_ground` (metres) for fragment occlusion (`< 0` = skip).
    #[inline]
    pub fn sprite_above_ground_m(&self, world_y: f32, foot_y: f32) -> f32 {
        if self.active {
            sprite_above_ground_m(world_y, foot_y)
        } else {
            -1.0
        }
    }

    pub fn stats_json(&self) -> String {
        format!(
            "{{\"active\":{},\"level\":{},\"tiles\":{},\"visible\":{},\"requested\":{},\"uploaded_bytes\":{},\"target\":[{},{}]}}",
            self.active,
            self.level,
            self.tiles_cached,
            self.tiles_visible,
            self.requested_total,
            self.uploaded_bytes,
            self.size.x,
            self.size.y,
        )
    }
}

#[derive(Component)]
pub struct DepthTileSprite;

struct DepthEntry {
    _image: Handle<Image>,
    entity: Entity,
    last_used: u64,
    pinned: bool,
}

#[derive(Resource, Default)]
pub struct DepthCache {
    entries: HashMap<TileKey, DepthEntry>,
    sent: Vec<u32>,
    frame: u64,
    last_view: Option<(Vec2, Vec2, f32)>,
    last_stream_key: Option<(u32, Vec2, Vec2, f32)>,
}

#[derive(Default)]
pub struct DepthScratch {
    visible: Vec<TileKey>,
    padded: Vec<TileKey>,
    order: Vec<TileKey>,
    seen: HashSet<TileKey>,
    want: Vec<u32>,
    show: HashMap<TileKey, f32>,
    lru: Vec<(u64, TileKey)>,
}

fn tile_world_size(key: TileKey) -> f32 {
    (TILE << (DEPTH_MAX_Z - key.z)) as f32
}

fn tile_rect(key: TileKey) -> Rect {
    let s = tile_world_size(key);
    Rect::new(
        key.x as f32 * s,
        -(key.y as f32 + 1.0) * s,
        (key.x as f32 + 1.0) * s,
        -(key.y as f32) * s,
    )
}

fn tile_parent(key: TileKey) -> Option<TileKey> {
    (key.z > 0).then(|| TileKey {
        z: key.z - 1,
        x: key.x / 2,
        y: key.y / 2,
    })
}

/// Resolves visible depth tiles covering `rect` at up to `dz`, walking up across sparse depth levels.
fn cover_sparse_into(
    set: &DepthSet,
    dz: u32,
    rect: Rect,
    center: Vec2,
    seen: &mut HashSet<TileKey>,
    out: &mut Vec<TileKey>,
) {
    out.clear();
    if set.is_empty() {
        return;
    }
    let s = (TILE << (DEPTH_MAX_Z - dz)) as f32;
    let (cols, rows) = itaverso_shared::pyramid::level_tiles(dz as u8);
    let x0 = (rect.min.x / s).floor().max(0.0) as u32;
    let x1 = ((rect.max.x / s).ceil().max(0.0) as u32).min(cols);
    let y0 = (-rect.max.y / s).floor().max(0.0) as u32;
    let y1 = ((-rect.min.y / s).ceil().max(0.0) as u32).min(rows);

    seen.clear();
    for y in y0..y1 {
        for x in x0..x1 {
            let mut cur = Some(TileKey { z: dz, x, y });
            while let Some(k) = cur {
                if set.has(k) {
                    if seen.insert(k) {
                        out.push(k);
                    }
                    break;
                }
                cur = tile_parent(k);
            }
        }
    }
    out.sort_unstable_by(|a, b| {
        tile_rect(*a)
            .center()
            .distance_squared(center)
            .total_cmp(&tile_rect(*b).center().distance_squared(center))
    });
}

#[cfg(test)]
fn cover_sparse(set: &DepthSet, dz: u32, rect: Rect, center: Vec2) -> Vec<TileKey> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    cover_sparse_into(set, dz, rect, center, &mut seen, &mut out);
    out
}

pub fn setup(mut commands: Commands, params: Res<Params>, mut images: ResMut<Assets<Image>>) {
    let set = DepthSet::parse(&depth_manifest());
    // Keep `Rgba8UnormSrgb` (not `Rgba8Unorm`): Bevy 0.20's `prepare_view_targets` sets
    // `view_formats: &[Rgba8UnormSrgb]` on `Rgba8Unorm` targets, which requires
    // `DownlevelFlags::VIEW_FORMATS` and fails texture creation on WebGL2.
    let blank = images.add(Image::new_target_texture(
        1,
        1,
        TextureFormat::Rgba8UnormSrgb,
        None,
    ));
    let active = params.occlusion && !set.is_empty();
    commands.insert_resource(set);
    commands.init_resource::<DepthCache>();
    commands.insert_resource(OcclusionState {
        active,
        target: blank.clone(),
        blank,
        size: UVec2::ZERO,
        level: 0,
        tiles_cached: 0,
        tiles_visible: 0,
        requested_total: 0,
        uploaded_bytes: 0,
    });
}

#[allow(clippy::too_many_arguments)]
pub fn update(
    mut commands: Commands,
    params: Res<Params>,
    cam: Res<CamState>,
    color_cache: Res<TileCache>,
    set: Res<DepthSet>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut state: ResMut<OcclusionState>,
    mut cache: ResMut<DepthCache>,
    mut images: ResMut<Assets<Image>>,
    mut cams: Query<(Entity, &mut RenderTarget, &mut Camera), With<DepthCam>>,
    mut sprites: Query<(&mut Visibility, &mut Transform), With<DepthTileSprite>>,
    mut scratch: Local<DepthScratch>,
) {
    let should_run = params.occlusion && !set.is_empty();
    if state.active != should_run {
        state.active = should_run;
    }
    if !should_run {
        if state.target != state.blank {
            state.target = state.blank.clone();
        }
        state.size = UVec2::ZERO;
        state.tiles_visible = 0;
        cache.last_view = None;
        cache.last_stream_key = None;
        if let Ok((e, _, _)) = cams.single() {
            commands.entity(e).despawn();
        }
        for (mut vis, _) in &mut sprites {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
        }
        return;
    }

    // 1. Keep off-screen depth render target aligned with the viewport at `params.depth_scale`.
    let mut target_changed = false;
    if let Ok(win) = windows.single()
        && win.physical_width() > 0
    {
        let size = UVec2::new(
            ((win.physical_width() as f32 * params.depth_scale).round() as u32).max(1),
            ((win.physical_height() as f32 * params.depth_scale).round() as u32).max(1),
        );
        if size != state.size {
            let image = images.add(Image::new_target_texture(
                size.x,
                size.y,
                TextureFormat::Rgba8UnormSrgb,
                None,
            ));
            state.size = size;
            state.target = image.clone();
            target_changed = true;
            if let Ok((_, mut rt, _)) = cams.single_mut() {
                *rt = RenderTarget::Image(image.into());
            } else {
                commands.spawn((
                    Camera2d,
                    Camera {
                        order: -1,
                        clear_color: ClearColorConfig::Custom(Color::NONE),
                        ..default()
                    },
                    RenderTarget::Image(image.into()),
                    bevy::render::view::Msaa::Off,
                    bevy::render::view::Tonemapping::None,
                    bevy::render::view::DebandDither::Disabled,
                    RenderLayers::layer(1),
                    DepthCam,
                ));
            }
        }
    }

    cache.frame += 1;
    let frame = cache.frame;

    // 2. Upload newly decoded depth tiles with nearest filtering so packed bytes stay exact.
    let mut uploaded = false;
    for _ in 0..params.uploads {
        let Some(([z, x, y], w, h, px)) = depth_take() else {
            break;
        };
        let key = TileKey { z, x, y };
        if z > DEPTH_MAX_Z || cache.entries.contains_key(&key) {
            continue;
        }
        uploaded = true;
        state.uploaded_bytes += px.len() as u64;
        state.requested_total += 1;
        let mut img = Image::new(
            Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            px,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        );
        img.sampler = ImageSampler::nearest();
        let handle = images.add(img);
        let s = tile_world_size(key);
        let entity = commands
            .spawn((
                DepthTileSprite,
                Sprite {
                    image: handle.clone(),
                    custom_size: Some(Vec2::splat(s * 1.0002)),
                    color: Color::WHITE,
                    ..default()
                },
                Transform::from_translation(
                    tile_rect(key).center().extend(-100.0 + key.z as f32 * 0.01),
                ),
                Visibility::Hidden,
                RenderLayers::layer(1),
            ))
            .id();
        cache.entries.insert(
            key,
            DepthEntry {
                _image: handle,
                entity,
                last_used: frame,
                pinned: z <= PINNED_DEPTH_Z,
            },
        );
    }

    // 3. Determine wanted & visible depth tiles from the colour pyramid level (clamped to z 8).
    let dz = set
        .target_level(color_cache.level.min(DEPTH_MAX_Z))
        .unwrap_or_else(|| color_cache.level.min(DEPTH_MAX_Z));
    state.level = dz;
    let view_key = (cam.render_center(), cam.viewport, cam.scale);
    let stream_key = (dz, cam.center, cam.viewport, cam.scale);
    if !uploaded && !target_changed && cache.last_stream_key == Some(stream_key) {
        let dirty = cache.last_view != Some(view_key);
        cache.last_view = Some(view_key);
        if let Ok((_, _, mut depth_cam)) = cams.single_mut()
            && depth_cam.is_active != dirty
        {
            depth_cam.is_active = dirty;
        }
        return;
    }
    cache.last_stream_key = Some(stream_key);

    let view = cam.view_rect();
    let scratch = &mut *scratch;
    cover_sparse_into(
        &set,
        dz,
        view,
        cam.center,
        &mut scratch.seen,
        &mut scratch.visible,
    );
    let pad = (TILE << (DEPTH_MAX_Z - dz)) as f32;
    cover_sparse_into(
        &set,
        dz,
        view.inflate(pad),
        cam.center,
        &mut scratch.seen,
        &mut scratch.padded,
    );
    scratch.order.clear();
    scratch.order.extend_from_slice(&scratch.visible);
    scratch.order.extend_from_slice(&set.coarsest_tiles);
    scratch.order.extend_from_slice(&scratch.padded);

    scratch.seen.clear();
    scratch.want.clear();
    for &k in &scratch.order {
        if !scratch.seen.insert(k) {
            continue;
        }
        if let Some(e) = cache.entries.get_mut(&k) {
            e.last_used = frame;
        } else {
            scratch.want.extend([k.z, k.x, k.y]);
        }
    }
    if scratch.want != cache.sent {
        depth_want(&scratch.want);
        cache.sent.clear();
        cache.sent.extend_from_slice(&scratch.want);
    }

    // 4. Show loaded tiles cleanly with coarse fallbacks underneath (no fade, no blending).
    scratch.show.clear();
    for k in &scratch.visible {
        if cache.entries.contains_key(k) {
            scratch.show.insert(*k, -100.0);
            continue;
        }
        let mut cur = tile_parent(*k);
        while let Some(p) = cur {
            if cache.entries.contains_key(&p) {
                scratch
                    .show
                    .insert(p, -102.0 - k.z.saturating_sub(p.z) as f32);
                break;
            }
            cur = tile_parent(p);
        }
    }

    let mut sprites_changed = false;
    for (key, e) in cache.entries.iter_mut() {
        let Ok((cur_vis, cur_tf)) = sprites.get(e.entity) else {
            continue;
        };
        if let Some(&z_ord) = scratch.show.get(key) {
            e.last_used = frame;
            if *cur_vis != Visibility::Inherited || cur_tf.translation.z != z_ord {
                if let Ok((mut vis, mut tf)) = sprites.get_mut(e.entity) {
                    *vis = Visibility::Inherited;
                    tf.translation.z = z_ord;
                }
                sprites_changed = true;
            }
        } else if *cur_vis != Visibility::Hidden {
            if let Ok((mut vis, _)) = sprites.get_mut(e.entity) {
                *vis = Visibility::Hidden;
            }
            sprites_changed = true;
        }
    }
    state.tiles_visible = scratch.show.len();

    // Skip idle 60 Hz DepthCam off-screen re-renders when target, visible depth tiles, and view are unchanged.
    let dirty = target_changed || sprites_changed || cache.last_view != Some(view_key);
    cache.last_view = Some(view_key);
    if let Ok((_, _, mut depth_cam)) = cams.single_mut()
        && depth_cam.is_active != dirty
    {
        depth_cam.is_active = dirty;
    }

    // 5. LRU eviction above cap (pinned coarse overview stays cached).
    let depth_cap = params.effective_depth_cache();
    if cache.entries.len() > depth_cap {
        scratch.lru.clear();
        scratch.lru.extend(
            cache
                .entries
                .iter()
                .filter(|(_, e)| e.last_used != frame && !e.pinned)
                .map(|(k, e)| (e.last_used, *k)),
        );
        scratch.lru.sort_unstable_by_key(|x| x.0);
        let excess = cache.entries.len() - depth_cap;
        for &(_, k) in scratch.lru.iter().take(excess) {
            if let Some(e) = cache.entries.remove(&k) {
                commands.entity(e.entity).despawn();
            }
        }
    }
    state.tiles_cached = cache.entries.len();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparse_depth_set_selects_expected_levels_and_falls_back_across_gaps() {
        let set = DepthSet::parse(
            "# depth-tile-px 256\n\
             3 1 0 deadbeef\n\
             5 7 1 cafe0001\n\
             8 112 30 baddcafe\n",
        );
        assert!(!set.is_empty());
        assert_eq!(set.target_level(9), Some(8));
        assert_eq!(set.target_level(8), Some(8));
        assert_eq!(
            tile_world_size(TileKey {
                z: 8,
                x: 112,
                y: 30
            }),
            512.0
        );
        assert_eq!(set.target_level(7), Some(5));
        assert_eq!(set.target_level(4), Some(3));
        assert_eq!(set.target_level(1), Some(3));

        // Tile (8, 112, 30) hits exact z=8; neighbour (8, 113, 30) walks 8->7->6->5 to (5, 14, 3).
        let rect = tile_rect(TileKey {
            z: 8,
            x: 112,
            y: 30,
        });
        let cov = cover_sparse(&set, 8, rect, rect.center());
        assert_eq!(
            cov,
            vec![TileKey {
                z: 8,
                x: 112,
                y: 30
            }]
        );

        let base_rect = tile_rect(TileKey { z: 8, x: 56, y: 8 });
        let cov_base = cover_sparse(&set, 8, base_rect, base_rect.center());
        assert_eq!(cov_base, vec![TileKey { z: 5, x: 7, y: 1 }]);

        assert!(DepthSet::parse("# empty manifest\n").is_empty());
    }

    #[test]
    fn occluded_shaders_match_depth_constants() {
        let min_s = format!("{:.1}", itaverso_shared::depth::Z_MIN_M);
        let step_s = format!("{:.2}", itaverso_shared::depth::Z_STEP_M);
        let g_step_s = format!("{:.1}", itaverso_shared::depth::G_STEP_M);
        for (name, src) in [
            (
                "vehicles.wesl",
                include_str!("../web/assets/shaders/vehicles.wesl"),
            ),
            (
                "beach.wesl",
                include_str!("../web/assets/shaders/beach.wesl"),
            ),
        ] {
            assert!(src.contains(&min_s), "{name} missing Z_MIN_M ({min_s})");
            assert!(src.contains(&step_s), "{name} missing Z_STEP_M ({step_s})");
            assert!(
                src.contains(&g_step_s),
                "{name} missing G_STEP_M ({g_step_s})"
            );
            assert!(
                src.contains("depth_occludes("),
                "{name} missing depth_occludes"
            );
        }
    }
}
