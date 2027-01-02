//! URL parameters and the tiny JS bridge between the wasm and the HTML shell.
//!
//! Rust never touches the DOM: it hands a JSON string to `window.itaverso.stats()` /
//! `window.itaverso.event()` / `window.itaverso.view()`, which `web/loader.js` defines before
//! the wasm starts. That keeps Bevy's UI/text stack (and its font) out of the bundle: the
//! chrome (zoom buttons, About sheet, splash) is HTML/CSS in `web/`.
//!
//! The other direction is three exported functions (`zoom_by`, `pan_by`, `go_home`) that
//! queue a [`Command`] for [`crate::camera::handle_input`] to apply on the next frame, plus
//! `set_reduced_motion` for `prefers-reduced-motion`, and `north_deg` for the compass (#41).
//! A single tap on the map goes out as `itaverso.tap(x, y, scale)` for the building info
//! panel (#42); the hit test and the highlight live in the shell (`web/places.js`).
//!
//! Map tiles (#135) are fetched and decoded by the shell (`web/tiles.js`, in a worker): the
//! wasm sends the tiles it wants in priority order with `itaverso.tileWant()` and takes
//! decoded RGBA pixels back with `itaverso.tileTake()` / `itaverso.tilePixels()`, a few per
//! frame. So the wasm carries no image decoder for tiles.
//!
//! Live layers (#155) follow the same pattern: the shell owns the WebSocket (`web/live.js`)
//! and queues its binary frames; the wasm reads `itaverso.liveConn()` (the open connection's
//! id, 0 when there is none), takes frames with `itaverso.liveTake()`, sends with
//! `itaverso.liveSend()` and asks for a close with `itaverso.liveClose()`. With no live server
//! configured, `liveConn()` is always 0 and nothing else is called.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::{Image, Resource};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DeviceTier {
    #[default]
    Standard,
    Low,
}

impl DeviceTier {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Low => "low",
        }
    }

    #[cfg_attr(not(target_arch = "wasm32"), expect(dead_code))]
    pub fn parse(s: &str) -> Self {
        if s.trim().eq_ignore_ascii_case("low") {
            Self::Low
        } else {
            Self::Standard
        }
    }
}

#[derive(Resource, Clone, Debug)]
pub struct Params {
    /// Number of moving benchmark sprites (`?n=`), 0 by default on the real map.
    pub sprites: usize,
    /// Detected or `?tier=` device tier (`standard` or `low`, #70).
    pub tier: DeviceTier,
    /// LRU capacity in tiles (`?cache=`); 0 = automatic (48 on low-end mobile, 64 on phones,
    /// 96 otherwise, at 1 MiB of GPU memory per 512 px RGBA tile).
    pub cache: usize,
    /// Depth occlusion (#68): defaults on whenever a depth pyramid is present in `manifest.txt`;
    /// `?occlusion=0` turns it off explicitly.
    pub occlusion: bool,
    /// Depth render-target resolution relative to the canvas (`?depthscale=`).
    pub depth_scale: f32,
    /// Optional debug probe car at pyramid px (`?probe=x,y`) to verify building occlusion (#68).
    pub occlusion_probe: Option<[f32; 2]>,
    /// Device-pixel-ratio override (`?dpr=`); `None` = the browser's.
    pub dpr: Option<f32>,
    /// Scripted benchmark duration in seconds (`?bench=`); 0 = interactive.
    pub bench_secs: f32,
    /// Level-of-detail bias in zoom levels (`?lodbias=`); positive = sharper, more tiles.
    /// `None` = [`crate::tiles::auto_lod_bias`] (#164).
    pub lod_bias: Option<f32>,
    /// Most decoded tiles turned into GPU textures per frame (`?uploads=`).
    pub uploads: usize,
    /// RNG seed for sprite paths (`?seed=`).
    pub seed: u64,
    /// Initial view `?view=X,Y,scale`: image-pixel centre and world px per CSS px.
    pub view: Option<[f32; 3]>,
    /// `?debug=1`: the stats HUD in the shell, and here the live-entity markers (#155).
    pub debug: bool,
    /// `?time=2026-12-24T19:30-03:00`: light the map for that moment instead of now (#59), Unix
    /// seconds. Without an offset the time is Itanhaém's (UTC−3).
    pub time: Option<f64>,
    /// `?weather=rain,wind,fog,clouds` (or `clear`): a fixed test sky instead of the live
    /// weather (#60), see [`crate::sky::Sky::from_override`].
    pub weather: Option<String>,
    /// `?tide=-0.6` or `?tide=-0.6,1.4`: a fixed sea level (and wave height), m, instead of the
    /// live ones (#61), see [`crate::tide::parse_override`].
    pub tide: Option<(f32, f32)>,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            sprites: 0,
            tier: DeviceTier::Standard,
            cache: 0,
            occlusion: true,
            depth_scale: 0.5,
            occlusion_probe: None,
            dpr: None,
            bench_secs: 0.0,
            lod_bias: None,
            uploads: 3,
            seed: 7,
            view: None,
            debug: false,
            time: None,
            weather: None,
            tide: None,
        }
    }
}

impl Params {
    pub fn effective_tile_cache(&self, viewport_min: f32) -> usize {
        if self.cache > 0 {
            return self.cache;
        }
        match self.tier {
            DeviceTier::Low => 48,
            DeviceTier::Standard if viewport_min < 600.0 => 64,
            DeviceTier::Standard => 96,
        }
    }

    /// Maximum cached `256 × 256` depth tiles (`32 × 256 KiB = 8 MiB` on low-end mobile,
    /// `48 × 256 KiB = 12 MiB` otherwise).
    pub fn effective_depth_cache(&self) -> usize {
        match self.tier {
            DeviceTier::Low => 32,
            DeviceTier::Standard => 48,
        }
    }

    pub fn from_query_with_env(
        q: &str,
        detected_tier: DeviceTier,
        browser_dpr: Option<f32>,
    ) -> Self {
        let mut p = Self {
            tier: detected_tier,
            ..Self::default()
        };
        let mut explicit_uploads = false;
        let mut explicit_dpr = false;
        for pair in q.trim_start_matches('?').split('&') {
            let mut it = pair.splitn(2, '=');
            let (k, v) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
            match k {
                "n" => {
                    p.sprites = v
                        .parse()
                        .map(|n: usize| n.min(200_000))
                        .unwrap_or(p.sprites)
                }
                "tier" => {
                    if v.eq_ignore_ascii_case("low") {
                        p.tier = DeviceTier::Low;
                    } else if v.eq_ignore_ascii_case("standard") {
                        p.tier = DeviceTier::Standard;
                    }
                }
                // 0 = automatic (48 low-end / 64 phone / 96 desktop); an explicit size keeps
                // room above the 18 pinned coarse tiles and stays within a safe upper bound
                "cache" => {
                    p.cache = v
                        .parse()
                        .map(|n: usize| if n == 0 { 0 } else { n.clamp(24, 256) })
                        .unwrap_or(p.cache)
                }
                "uploads" => {
                    if let Ok(n) = v.parse::<usize>() {
                        p.uploads = n.clamp(1, 32);
                        explicit_uploads = true;
                    }
                }
                "depthscale" => {
                    p.depth_scale = v
                        .parse::<f32>()
                        .ok()
                        .filter(|f| f.is_finite())
                        .map(|f| f.clamp(0.125, 1.0))
                        .unwrap_or(p.depth_scale)
                }
                "occlusion" => {
                    p.occlusion = v != "0" && !v.eq_ignore_ascii_case("false");
                }
                "probe" => {
                    let f: Vec<f32> = v
                        .split(',')
                        .filter_map(|x| x.parse::<f32>().ok().filter(|f| f.is_finite()))
                        .collect();
                    if let [x, y] = f[..] {
                        p.occlusion_probe = Some([x, y]);
                    }
                }
                "dpr" => {
                    if let Some(d) = v
                        .parse::<f32>()
                        .ok()
                        .filter(|f| f.is_finite() && *f > 0.1 && *f <= 4.0)
                    {
                        p.dpr = Some(d);
                        explicit_dpr = true;
                    }
                }
                "bench" => {
                    p.bench_secs = v
                        .parse::<f32>()
                        .ok()
                        .filter(|f| f.is_finite())
                        .map(|f| f.clamp(0.0, 3600.0))
                        .unwrap_or(30.0)
                }
                "lodbias" => {
                    p.lod_bias = v
                        .parse::<f32>()
                        .ok()
                        .filter(|f| f.is_finite())
                        .map(|f| f.clamp(-2.0, 2.0))
                }
                "seed" => p.seed = v.parse().unwrap_or(p.seed),
                "debug" => {
                    for part in v.split(',') {
                        if part.trim() == "1" {
                            p.debug = true;
                        }
                    }
                }
                "time" => p.time = itaverso_shared::daylight::parse_time(v),
                // a short list of known words: anything else is dropped by the parser
                "weather" => p.weather = Some(v.chars().take(64).collect()),
                "tide" => p.tide = crate::tide::parse_override(v),
                "view" => {
                    let f: Vec<f32> = v
                        .split(',')
                        .filter_map(|x| x.parse::<f32>().ok().filter(|f| f.is_finite()))
                        .collect();
                    if let [x, y, s] = f[..] {
                        p.view = Some([x, y, s.max(0.05)]);
                    }
                }
                _ => {}
            }
        }
        if !explicit_uploads {
            p.uploads = if p.tier == DeviceTier::Low { 2 } else { 3 };
        }
        if !explicit_dpr && p.tier == DeviceTier::Low && browser_dpr.is_some_and(|d| d > 2.0) {
            p.dpr = Some(2.0);
        }
        p
    }

    pub fn load() -> Self {
        #[cfg(target_arch = "wasm32")]
        {
            let w = web_sys::window();
            let q = w
                .as_ref()
                .and_then(|win| win.location().search().ok())
                .unwrap_or_default();
            let detected = DeviceTier::parse(&js::device_tier());
            let dpr = w
                .map(|win| win.device_pixel_ratio() as f32)
                .filter(|d| d.is_finite() && *d > 0.1);
            Self::from_query_with_env(&q, detected, dpr)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            Self::from_query_with_env(
                &std::env::args().nth(1).unwrap_or_default(),
                DeviceTier::Standard,
                None,
            )
        }
    }
}

pub const BACKEND: &str = if cfg!(feature = "webgpu") {
    "WebGPU"
} else {
    "WebGL2"
};

/// A camera command from the HTML chrome or the keyboard (see `web/loader.js`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    /// Multiply the scale (world px per CSS px) about the view centre: < 1 zooms in.
    Zoom { factor: f32, animate: bool },
    /// Move the view by this many CSS px (x right, y down).
    Pan { dx: f32, dy: f32, animate: bool },
    /// Back to the starting view on the Igreja Matriz (Centro).
    Home { animate: bool },
    /// Centre the view on pyramid px (x right, y down) at this scale, within the zoom and pan
    /// limits: a search result (#43). Absolute, so it lands right even while a move is easing.
    GoTo {
        x: f32,
        y: f32,
        scale: f32,
        animate: bool,
    },
}

const MAX_COMMANDS: usize = 64;
static COMMANDS: Mutex<Vec<Command>> = Mutex::new(Vec::new());
static REDUCED_MOTION: AtomicBool = AtomicBool::new(false);

/// `prefers-reduced-motion: reduce`, as last reported by the shell.
pub fn reduced_motion() -> bool {
    REDUCED_MOTION.load(Ordering::Relaxed)
}

pub fn push_command(c: Command) {
    if let Ok(mut q) = COMMANDS.lock()
        && q.len() < MAX_COMMANDS
    {
        q.push(c);
    }
}

/// Commands queued since the last call, oldest first.
pub fn take_commands() -> Vec<Command> {
    COMMANDS
        .lock()
        .map(|mut q| std::mem::take(&mut *q))
        .unwrap_or_default()
}

/// Exported to JS (`viewer.js`): the shell calls these on its own module object.
#[cfg(target_arch = "wasm32")]
mod exports {
    use super::{Command, push_command};
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    pub fn zoom_by(factor: f32, animate: bool) {
        if factor.is_finite() && factor > 0.0 {
            push_command(Command::Zoom { factor, animate });
        }
    }

    #[wasm_bindgen]
    pub fn pan_by(dx: f32, dy: f32, animate: bool) {
        if dx.is_finite() && dy.is_finite() {
            push_command(Command::Pan { dx, dy, animate });
        }
    }

    #[wasm_bindgen]
    pub fn go_to(x: f32, y: f32, scale: f32, animate: bool) {
        if x.is_finite() && y.is_finite() && scale.is_finite() && scale > 0.0 {
            push_command(Command::GoTo {
                x,
                y,
                scale,
                animate,
            });
        }
    }

    #[wasm_bindgen]
    pub fn go_home(animate: bool) {
        push_command(Command::Home { animate });
    }

    /// Where north points on the map, degrees clockwise from screen-up, from the grid's
    /// camera (`tools/grid/params.json`): the compass in the zoom cluster.
    #[wasm_bindgen]
    pub fn north_deg() -> f64 {
        itaverso_shared::grid::north_on_screen_deg()
    }

    /// Smoke test (#155): drop the next live `Delta` as if it were lost, so the one after it
    /// shows a `seq` gap and the viewer asks for a fresh `Snapshot`.
    #[wasm_bindgen]
    pub fn live_drop_next() {
        crate::live::drop_next_delta();
    }

    #[wasm_bindgen]
    pub fn set_reduced_motion(on: bool) {
        super::REDUCED_MOTION.store(on, super::Ordering::Relaxed);
    }
}

#[cfg(target_arch = "wasm32")]
mod js {
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = itaverso, js_name = stats)]
        pub fn stats(json: &str);
        #[wasm_bindgen(js_namespace = itaverso, js_name = deviceTier)]
        pub fn device_tier() -> String;
        #[wasm_bindgen(js_namespace = itaverso, js_name = event)]
        pub fn event(name: &str, json: &str);
        #[wasm_bindgen(js_namespace = itaverso, js_name = manifest)]
        pub fn manifest() -> String;
        #[wasm_bindgen(js_namespace = itaverso, js_name = view)]
        pub fn view(x: f32, y: f32, scale: f32, min: f32, max: f32);
        #[wasm_bindgen(js_namespace = itaverso, js_name = tap)]
        pub fn tap(x: f32, y: f32, scale: f32);
        #[wasm_bindgen(js_namespace = itaverso, js_name = aircraft)]
        pub fn aircraft(json: &str);
        #[wasm_bindgen(js_namespace = itaverso, js_name = ship)]
        pub fn ship(json: &str);
        #[wasm_bindgen(js_namespace = itaverso, js_name = landmark)]
        pub fn landmark(json: &str);
        #[wasm_bindgen(js_namespace = itaverso, js_name = sky)]
        pub fn sky(image_ms: f64);
        #[wasm_bindgen(js_namespace = itaverso, js_name = tide)]
        pub fn tide(json: &str);
        #[wasm_bindgen(js_namespace = itaverso, js_name = labelSize)]
        pub fn label_size() -> Vec<u32>;
        #[wasm_bindgen(js_namespace = itaverso, js_name = labelPixels)]
        pub fn label_pixels() -> Vec<u8>;
        #[wasm_bindgen(js_namespace = itaverso, js_name = tileWant)]
        pub fn tile_want(keys: &[u32]);
        #[wasm_bindgen(js_namespace = itaverso, js_name = tileTake)]
        pub fn tile_take() -> Vec<u32>;
        #[wasm_bindgen(js_namespace = itaverso, js_name = tilePixels)]
        pub fn tile_pixels() -> Vec<u8>;
        #[wasm_bindgen(js_namespace = itaverso, js_name = depthManifest)]
        pub fn depth_manifest() -> String;
        #[wasm_bindgen(js_namespace = itaverso, js_name = depthWant)]
        pub fn depth_want(keys: &[u32]);
        #[wasm_bindgen(js_namespace = itaverso, js_name = depthTake)]
        pub fn depth_take() -> Vec<u32>;
        #[wasm_bindgen(js_namespace = itaverso, js_name = depthPixels)]
        pub fn depth_pixels() -> Vec<u8>;
        #[wasm_bindgen(js_namespace = itaverso, js_name = auxManifest)]
        pub fn aux_manifest() -> String;
        #[wasm_bindgen(js_namespace = itaverso, js_name = auxWant)]
        pub fn aux_want(keys: &[u32]);
        #[wasm_bindgen(js_namespace = itaverso, js_name = auxTake)]
        pub fn aux_take() -> Vec<u32>;
        #[wasm_bindgen(js_namespace = itaverso, js_name = auxPixels)]
        pub fn aux_pixels() -> Vec<u8>;
        #[wasm_bindgen(js_namespace = itaverso, js_name = nightManifest)]
        pub fn night_manifest() -> String;
        #[wasm_bindgen(js_namespace = itaverso, js_name = nightWant)]
        pub fn night_want(keys: &[u32]);
        #[wasm_bindgen(js_namespace = itaverso, js_name = nightTake)]
        pub fn night_take() -> Vec<u32>;
        #[wasm_bindgen(js_namespace = itaverso, js_name = nightPixels)]
        pub fn night_pixels() -> Vec<u8>;
        #[wasm_bindgen(js_namespace = itaverso, js_name = fgManifest)]
        pub fn fg_manifest() -> String;
        #[wasm_bindgen(js_namespace = itaverso, js_name = fgWant)]
        pub fn fg_want(keys: &[u32]);
        #[wasm_bindgen(js_namespace = itaverso, js_name = fgTake)]
        pub fn fg_take() -> Vec<u32>;
        #[wasm_bindgen(js_namespace = itaverso, js_name = fgPixels)]
        pub fn fg_pixels() -> Vec<u8>;
        #[wasm_bindgen(js_namespace = itaverso, js_name = liveConn)]
        pub fn live_conn() -> u32;
        #[wasm_bindgen(js_namespace = itaverso, js_name = liveTake)]
        pub fn live_take() -> Vec<u8>;
        #[wasm_bindgen(js_namespace = itaverso, js_name = liveSend)]
        pub fn live_send(bytes: &[u8]);
        #[wasm_bindgen(js_namespace = itaverso, js_name = liveClose)]
        pub fn live_close();
    }
}

/// The open live connection's id (a new one after every reconnect), or 0 when there is none.
pub fn live_conn() -> u32 {
    #[cfg(target_arch = "wasm32")]
    return js::live_conn();
    #[cfg(not(target_arch = "wasm32"))]
    0
}

/// The next queued live frame (one `ServerMessage`), if any.
pub fn live_take() -> Option<Vec<u8>> {
    #[cfg(target_arch = "wasm32")]
    {
        let f = js::live_take();
        (!f.is_empty()).then_some(f)
    }
    #[cfg(not(target_arch = "wasm32"))]
    None
}

/// Sends one `ClientMessage` frame on the open live connection (dropped if there is none).
pub fn live_send(bytes: &[u8]) {
    #[cfg(target_arch = "wasm32")]
    js::live_send(bytes);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = bytes;
}

/// Closes the live connection (after `Error { Closing }`); the shell reconnects with backoff.
pub fn live_close() {
    #[cfg(target_arch = "wasm32")]
    js::live_close();
}

/// Tells the shell which tiles to fetch, most urgent first, as flat `[z, x, y, ...]`. Requests
/// for tiles no longer listed are cancelled.
pub fn tile_want(keys: &[u32]) {
    #[cfg(target_arch = "wasm32")]
    js::tile_want(keys);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = keys;
}

#[cfg(target_arch = "wasm32")]
fn take_tile_with(
    head: Vec<u32>,
    pixels: impl FnOnce() -> Vec<u8>,
) -> Option<([u32; 3], u32, u32, Vec<u8>)> {
    let [z, x, y, w, hh] = head[..] else {
        return None;
    };
    if w == 0 || hh == 0 || w > 2048 || hh > 2048 {
        return None;
    }
    let expected = w.checked_mul(hh).and_then(|n| n.checked_mul(4))? as usize;
    let px = pixels();
    (px.len() == expected).then_some(([z, x, y], w, hh, px))
}

/// The next decoded tile, if one is waiting: `([z, x, y], width, height, RGBA8 pixels)`.
pub fn tile_take() -> Option<([u32; 3], u32, u32, Vec<u8>)> {
    #[cfg(target_arch = "wasm32")]
    return take_tile_with(js::tile_take(), js::tile_pixels);
    #[cfg(not(target_arch = "wasm32"))]
    None
}

/// Tells the shell which depth tiles to fetch (`[z, x, y, ...]`), most urgent first (#68).
pub fn depth_want(keys: &[u32]) {
    #[cfg(target_arch = "wasm32")]
    js::depth_want(keys);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = keys;
}

/// The next decoded depth tile, if waiting: `([z, x, y], width, height, RGBA8 pixels)`.
pub fn depth_take() -> Option<([u32; 3], u32, u32, Vec<u8>)> {
    #[cfg(target_arch = "wasm32")]
    return take_tile_with(js::depth_take(), js::depth_pixels);
    #[cfg(not(target_arch = "wasm32"))]
    None
}

/// Depth pyramid manifest (`depth/manifest.txt`), empty when absent (#68).
pub fn depth_manifest() -> String {
    #[cfg(target_arch = "wasm32")]
    return js::depth_manifest();
    #[cfg(not(target_arch = "wasm32"))]
    String::new()
}

/// Auxiliary perception pyramid (`aux/manifest.txt`), empty when absent (#262/#263).
pub fn aux_manifest() -> String {
    #[cfg(target_arch = "wasm32")]
    return js::aux_manifest();
    #[cfg(not(target_arch = "wasm32"))]
    String::new()
}

pub fn aux_want(keys: &[u32]) {
    #[cfg(target_arch = "wasm32")]
    js::aux_want(keys);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = keys;
}

pub fn aux_take() -> Option<([u32; 3], u32, u32, Vec<u8>)> {
    #[cfg(target_arch = "wasm32")]
    return take_tile_with(js::aux_take(), js::aux_pixels);
    #[cfg(not(target_arch = "wasm32"))]
    None
}

/// Night lightmap pyramid (`e/manifest.txt`), empty when absent (#262/#263).
pub fn night_manifest() -> String {
    #[cfg(target_arch = "wasm32")]
    return js::night_manifest();
    #[cfg(not(target_arch = "wasm32"))]
    String::new()
}

pub fn night_want(keys: &[u32]) {
    #[cfg(target_arch = "wasm32")]
    js::night_want(keys);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = keys;
}

pub fn night_take() -> Option<([u32; 3], u32, u32, Vec<u8>)> {
    #[cfg(target_arch = "wasm32")]
    return take_tile_with(js::night_take(), js::night_pixels);
    #[cfg(not(target_arch = "wasm32"))]
    None
}

/// Foreground hero cutout pyramid (`fg/manifest.txt`), empty when absent (#262/#263).
pub fn fg_manifest() -> String {
    #[cfg(target_arch = "wasm32")]
    return js::fg_manifest();
    #[cfg(not(target_arch = "wasm32"))]
    String::new()
}

pub fn fg_want(keys: &[u32]) {
    #[cfg(target_arch = "wasm32")]
    js::fg_want(keys);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = keys;
}

pub fn fg_take() -> Option<([u32; 3], u32, u32, Vec<u8>)> {
    #[cfg(target_arch = "wasm32")]
    return take_tile_with(js::fg_take(), js::fg_pixels);
    #[cfg(not(target_arch = "wasm32"))]
    None
}

/// Tells the shell where the camera is: centre in pyramid px (x right, y down), the scale in
/// world px per CSS px, and the scale limits (so it can disable the zoom buttons at the ends).
pub fn send_view(x: f32, y: f32, scale: f32, min: f32, max: f32) {
    #[cfg(target_arch = "wasm32")]
    js::view(x, y, scale, min, max);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (x, y, scale, min, max);
}

/// A single tap or click on the map (#42), once the double-tap window has passed: the point
/// in pyramid px (x right, y down) and the scale, for the shell's building hit test.
pub fn send_tap(x: f32, y: f32, scale: f32) {
    #[cfg(target_arch = "wasm32")]
    js::tap(x, y, scale);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (x, y, scale);
}

/// A single tap on a live aircraft (#58): its callsign, type and altitude as JSON
/// ([`crate::planes::PlaneHit::json`]), for the shell's place panel.
pub fn send_aircraft(json: &str) {
    #[cfg(target_arch = "wasm32")]
    js::aircraft(json);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = json;
}

/// A single tap on a live vessel (#57): its name, group, AIS type, nav status and timestamp as JSON
/// ([`crate::ships::ShipHit::json`]), for the shell's place panel.
pub fn send_ship(json: &str) {
    #[cfg(target_arch = "wasm32")]
    js::ship(json);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = json;
}

/// A single tap on a landmark easter egg (#79, Cama de Anchieta), for the shell's place panel.
pub fn send_landmark(json: &str) {
    #[cfg(target_arch = "wasm32")]
    js::landmark(json);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = json;
}

/// The satellite image time of the cloud mask drawn (#60), Unix ms, 0 when there is none: the
/// About sheet shows it as "imagem de satélite das HH:MM".
pub fn send_sky(image_ms: f64) {
    #[cfg(target_arch = "wasm32")]
    js::sky(image_ms);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = image_ms;
}

/// The tide drawn (#61), for the About sheet's "enchendo" / "vazando" line:
/// `{"level":-0.11,"wave":1.4,"trend":1,"fixed":false}` (trend 1 rising, −1 falling, 0 not
/// known yet), or `{"level":null}` with no tide.
pub fn send_tide(json: &str) {
    #[cfg(target_arch = "wasm32")]
    js::tide(json);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = json;
}

/// The "em desenho" label drawn in undrawn cells: RGBA8 pixels rendered by the shell with the
/// system font at the device pixel ratio, so the wasm needs no font. `None` if the shell has
/// none (then cells get the grid only).
pub fn undrawn_label() -> Option<(u32, u32, Vec<u8>)> {
    #[cfg(target_arch = "wasm32")]
    {
        let size = js::label_size();
        let (w, h) = (*size.first()?, *size.get(1)?);
        if w == 0 || h == 0 || w > 2048 || h > 2048 {
            return None;
        }
        let expected = w.checked_mul(h).and_then(|n| n.checked_mul(4))? as usize;
        let px = js::label_pixels();
        (px.len() == expected).then_some((w, h, px))
    }
    #[cfg(not(target_arch = "wasm32"))]
    None
}

pub fn send_stats(json: &str) {
    #[cfg(target_arch = "wasm32")]
    js::stats(json);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = json;
}

/// The pyramid's `manifest.txt`, fetched by `web/loader.js` before the wasm starts.
pub fn tile_manifest() -> String {
    #[cfg(target_arch = "wasm32")]
    return js::manifest();
    #[cfg(not(target_arch = "wasm32"))]
    String::new()
}

pub fn send_event(name: &str, json: &str) {
    #[cfg(target_arch = "wasm32")]
    js::event(name, json);
    #[cfg(not(target_arch = "wasm32"))]
    bevy::log::info!("event {name}: {json}");
}

/// 1x1 fully transparent RGBA image used as a zero-byte startup placeholder before deferred sprite sheets load.
pub fn blank_transparent_image() -> Image {
    let mut img = Image::new_fill(
        Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0, 0, 0, 0],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::linear();
    img
}

/// Maps compass heading degrees (0 deg = North clockwise) into the 8 isometric sprite sheet rows `0..=7`.
/// Loads `low_path` (on `DeviceTier::Low`) or `hd_path` into `slot` once `tiles_ready` is true,
/// setting `*loaded = true` so the atlas is deferred until first full tile coverage (#264).
pub fn load_tiered_atlas(
    assets: &bevy::asset::AssetServer,
    tier: DeviceTier,
    tiles_ready: bool,
    loaded: &mut bool,
    hd_path: &'static str,
    low_path: &'static str,
    slot: &mut bevy::asset::Handle<Image>,
) {
    if !*loaded && tiles_ready {
        let path = if tier == DeviceTier::Low {
            low_path
        } else {
            hd_path
        };
        *slot = assets.load(path);
        *loaded = true;
    }
}

/// Maps a screen-space forward vector (`+Y` up, `+X` right) onto one of 8 clockwise octant rows
/// (`0 = Up, 1 = Up-Right, 2 = Right, 3 = Down-Right, 4 = Down, 5 = Down-Left, 6 = Left, 7 = Up-Left`).
pub fn screen_dir_octant(fwd: bevy::math::Vec2) -> usize {
    if !fwd.is_finite() || fwd.length_squared() < 1e-8 {
        return 0;
    }
    let deg = fwd.x.atan2(fwd.y).to_degrees().rem_euclid(360.0);
    (((deg + 22.5) / 45.0).floor() as usize) % 8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_tier_sets_conservative_defaults() {
        let p = Params::from_query_with_env("?tier=low", DeviceTier::Standard, Some(3.0));
        assert_eq!(p.tier, DeviceTier::Low);
        assert_eq!(p.uploads, 2);
        assert_eq!(p.dpr, Some(2.0));
        assert_eq!(p.effective_tile_cache(390.0), 48);
        assert_eq!(p.effective_tile_cache(900.0), 48);
        assert_eq!(p.effective_depth_cache(), 32);

        let low_dpr = Params::from_query_with_env("?tier=low", DeviceTier::Standard, Some(1.5));
        assert_eq!(low_dpr.dpr, None);
    }

    #[test]
    fn standard_tier_keeps_existing_defaults() {
        let p = Params::from_query_with_env("", DeviceTier::Standard, Some(3.0));
        assert_eq!(p.tier, DeviceTier::Standard);
        assert_eq!(p.uploads, 3);
        assert_eq!(p.dpr, None);
        assert_eq!(p.effective_tile_cache(390.0), 64);
        assert_eq!(p.effective_tile_cache(900.0), 96);
        assert_eq!(p.effective_depth_cache(), 48);
    }

    #[test]
    fn explicit_query_params_override_low_tier_regardless_of_order() {
        let p = Params::from_query_with_env(
            "?uploads=5&cache=80&dpr=3&tier=low",
            DeviceTier::Standard,
            Some(3.0),
        );
        assert_eq!(p.tier, DeviceTier::Low);
        assert_eq!(p.uploads, 5);
        assert_eq!(p.dpr, Some(3.0));
        assert_eq!(p.effective_tile_cache(390.0), 80);

        let override_std =
            Params::from_query_with_env("?tier=standard", DeviceTier::Low, Some(3.0));
        assert_eq!(override_std.tier, DeviceTier::Standard);
        assert_eq!(override_std.uploads, 3);
        assert_eq!(override_std.dpr, None);
    }

    #[test]
    fn screen_dir_octant_maps_eight_directions_and_degenerate_inputs() {
        use bevy::math::Vec2;
        assert_eq!(screen_dir_octant(Vec2::ZERO), 0);
        assert_eq!(screen_dir_octant(Vec2::NAN), 0);
        let dirs = [
            Vec2::new(0.0, 1.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, -1.0),
            Vec2::new(0.0, -1.0),
            Vec2::new(-1.0, -1.0),
            Vec2::new(-1.0, 0.0),
            Vec2::new(-1.0, 1.0),
        ];
        for (expected, d) in dirs.into_iter().enumerate() {
            assert_eq!(screen_dir_octant(d), expected, "{d:?}");
        }
    }
}
