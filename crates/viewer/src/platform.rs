//! URL parameters and the tiny JS bridge used by the stats overlay.
//!
//! Rust never touches the DOM: it hands a JSON string to `window.itaverso.stats()` /
//! `window.itaverso.event()`, which `web/loader.js` defines before the wasm starts.
//! That keeps Bevy's UI/text stack (and its font) out of the bundle.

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
    }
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
