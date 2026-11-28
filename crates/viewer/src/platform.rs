//! URL parameters and the tiny JS bridge between the wasm and the HTML shell.
//!
//! Rust never touches the DOM: it hands a JSON string to `window.itaverso.stats()` /
//! `window.itaverso.event()` / `window.itaverso.view()`, which `web/loader.js` defines before
//! the wasm starts. That keeps Bevy's UI/text stack (and its font) out of the bundle: the
//! chrome (zoom buttons, About sheet, splash) is HTML/CSS in `web/`.
//!
//! The other direction is three exported functions (`zoom_by`, `pan_by`, `go_home`) that
//! queue a [`Command`] for [`crate::camera::handle_input`] to apply on the next frame.

use std::sync::Mutex;

use bevy::prelude::Resource;

#[derive(Resource, Clone, Debug)]
pub struct Params {
    /// Number of moving benchmark sprites (`?n=`), 0 by default on the real map.
    pub sprites: usize,
    /// LRU capacity in tiles, colour+depth pairs (`?cache=`).
    pub cache: usize,
    /// Depth occlusion. Off: the real map has no depth pyramid yet, so `?occlusion=` is
    /// ignored (the sprites and their shader are kept for benchmarking, #10).
    pub occlusion: bool,
    /// Depth render-target resolution relative to the canvas (`?depthscale=`).
    pub depth_scale: f32,
    /// Device-pixel-ratio override (`?dpr=`); `None` = the browser's.
    pub dpr: Option<f32>,
    /// Scripted benchmark duration in seconds (`?bench=`); 0 = interactive.
    pub bench_secs: f32,
    /// Level-of-detail bias in zoom levels (`?lodbias=`); positive = sharper, more tiles.
    pub lod_bias: f32,
    /// RNG seed for sprite paths (`?seed=`).
    pub seed: u64,
    /// Initial view `?view=X,Y,scale`: image-pixel centre and world px per CSS px.
    pub view: Option<[f32; 3]>,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            sprites: 0,
            cache: 64,
            occlusion: false,
            depth_scale: 0.5,
            dpr: None,
            bench_secs: 0.0,
            lod_bias: 0.0,
            seed: 7,
            view: None,
        }
    }
}

impl Params {
    pub fn from_query(q: &str) -> Self {
        let mut p = Self::default();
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
                "cache" => p.cache = v.parse().map(|n: usize| n.max(8)).unwrap_or(p.cache),
                "depthscale" => {
                    p.depth_scale = v
                        .parse()
                        .map(|f: f32| f.clamp(0.125, 1.0))
                        .unwrap_or(p.depth_scale)
                }
                "dpr" => p.dpr = v.parse().ok().filter(|f: &f32| *f > 0.1 && *f <= 4.0),
                "bench" => {
                    p.bench_secs = v.parse().map(|f: f32| f.clamp(0.0, 3600.0)).unwrap_or(30.0)
                }
                "lodbias" => p.lod_bias = v.parse().map(|f: f32| f.clamp(-2.0, 2.0)).unwrap_or(0.0),
                "seed" => p.seed = v.parse().unwrap_or(p.seed),
                "view" => {
                    let f: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                    if let [x, y, s] = f[..] {
                        p.view = Some([x, y, s.max(0.05)]);
                    }
                }
                _ => {}
            }
        }
        p
    }

    pub fn load() -> Self {
        #[cfg(target_arch = "wasm32")]
        {
            let q = web_sys::window()
                .and_then(|w| w.location().search().ok())
                .unwrap_or_default();
            Self::from_query(&q)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            Self::from_query(&std::env::args().nth(1).unwrap_or_default())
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
}

static COMMANDS: Mutex<Vec<Command>> = Mutex::new(Vec::new());

pub fn push_command(c: Command) {
    if let Ok(mut q) = COMMANDS.lock() {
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
    pub fn go_home(animate: bool) {
        push_command(Command::Home { animate });
    }
}

#[cfg(target_arch = "wasm32")]
mod js {
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = itaverso, js_name = stats)]
        pub fn stats(json: &str);
        #[wasm_bindgen(js_namespace = itaverso, js_name = event)]
        pub fn event(name: &str, json: &str);
        #[wasm_bindgen(js_namespace = itaverso, js_name = manifest)]
        pub fn manifest() -> String;
        #[wasm_bindgen(js_namespace = itaverso, js_name = view)]
        pub fn view(x: f32, y: f32, scale: f32, min: f32, max: f32);
        #[wasm_bindgen(js_namespace = itaverso, js_name = labelSize)]
        pub fn label_size() -> Vec<u32>;
        #[wasm_bindgen(js_namespace = itaverso, js_name = labelPixels)]
        pub fn label_pixels() -> Vec<u8>;
    }
}

/// Tells the shell where the camera is: centre in pyramid px (x right, y down), the scale in
/// world px per CSS px, and the scale limits (so it can disable the zoom buttons at the ends).
pub fn send_view(x: f32, y: f32, scale: f32, min: f32, max: f32) {
    #[cfg(target_arch = "wasm32")]
    js::view(x, y, scale, min, max);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (x, y, scale, min, max);
}

/// The "em desenho" label drawn in undrawn cells: RGBA8 pixels rendered by the shell with the
/// system font at the device pixel ratio, so the wasm needs no font. `None` if the shell has
/// none (then cells get the grid only).
pub fn undrawn_label() -> Option<(u32, u32, Vec<u8>)> {
    #[cfg(target_arch = "wasm32")]
    {
        let size = js::label_size();
        let (w, h) = (*size.first()?, *size.get(1)?);
        let px = js::label_pixels();
        (w > 0 && h > 0 && px.len() == (w * h * 4) as usize).then_some((w, h, px))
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
