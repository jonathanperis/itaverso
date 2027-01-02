// Rain streaks and wind specks over the map (#60, src/sky.rs): one screen-sized quad, uv (0, 0)
// at the top left. Everything is in CSS px. It is drawn above the day / night layer, so the
// colours are multiplied by the daylight tint here.

import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;

struct AirParams {
    // xy: viewport, CSS px; z: device pixel ratio; w: clock, s (wraps every 600 s)
    view: vec4<f32>,
    // xy: speck offset (pan minus drift), CSS px; zw: rain offset (pan across and along the
    // fall direction), CSS px; all wrapped at AIR_PERIOD_CSS
    offset: vec4<f32>,
    // x: rain density; y: streak alpha; zw: fall direction (unit, y down)
    rain: vec4<f32>,
    // x: speck density; y: strength 0..1; zw: wind direction (unit, y down)
    wind: vec4<f32>,
    tint: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> a: AirParams;

const RAIN_RGB: vec3<f32> = vec3<f32>(0.78, 0.83, 0.9);
const SPECK_RGB: vec3<f32> = vec3<f32>(1.0, 0.98, 0.92);
const PI: f32 = 3.14159265;
// Every pattern repeats over this many CSS px (src/sky.rs AIR_PERIOD_CSS: the offsets wrap there)...
const PERIOD: f32 = 7680.0;
// ... and streak speeds are whole multiples of this, px/s, so each one moves a whole PERIOD in
// the 600 s of the clock (src/sky.rs RAIN_SPEED_STEP).
const SPEED_STEP: f32 = 12.8;

fn hash(x: u32) -> u32 {
    let v = x * 747796405u + 2891336453u;
    let w = ((v >> ((v >> 28u) + 4u)) ^ v) * 277803737u;
    return (w >> 22u) ^ w;
}

// Wraps cell `i` into `0..round(n)` once per cell, so a wrapped offset lands on the same cells.
fn wrap_cell(i: vec2<f32>, n: vec2<f32>) -> vec2<u32> {
    // round, not truncate: PERIOD / cell is computed at run time, and a GPU dividing as
    // x * rcp(y) can return 79.99999 for 80, which would make the hash repeat a cell early
    let w = vec2<i32>(round(n));
    return vec2<u32>(((vec2<i32>(i) % w) + w) % w);
}

fn rnd_cell(c: vec2<u32>, seed: u32) -> f32 {
    return f32(hash(c.x ^ hash(c.y + seed)) & 0xffffu) / 65535.0;
}

// One layer of streaks: columns `cw` px wide across the fall direction, cells `cl` px long
// along it, a streak `len` px long and `w` px wide in some of them, falling at about `speed`
// px/s. `o` is the pan across and along the fall direction. Each column's speed is rounded to a
// SPEED_STEP, so it repeats exactly at the clock's wrap.
fn streaks(css: vec2<f32>, o: vec2<f32>, d: vec2<f32>, cw: f32, cl: f32, len: f32, w: f32, speed: f32, seed: u32) -> f32 {
    let n = vec2<f32>(PERIOD / cw, PERIOD / cl);
    let across = dot(css, vec2<f32>(-d.y, d.x)) + o.x;
    let col = floor(across / cw);
    let col_c = wrap_cell(vec2<f32>(col, 0.0), n);
    let h = rnd_cell(col_c, seed);
    let v = round(speed * (0.85 + 0.3 * h) / SPEED_STEP) * SPEED_STEP;
    let along = dot(css, d) + o.y - a.view.w * v + h * cl * 7.0;
    let cell = floor(along / cl);
    let cell_c = wrap_cell(vec2<f32>(col, cell), n);
    if rnd_cell(cell_c, seed + 1u) >= a.rain.x {
        return 0.0;
    }
    let h2 = rnd_cell(cell_c, seed + 2u);
    let fy = along - cell * cl - h2 * (cl - len);
    if fy < 0.0 || fy > len {
        return 0.0;
    }
    let fx = across - col * cw - cw * (0.25 + 0.5 * rnd_cell(cell_c, seed + 3u));
    // brightest at the head (the lower end), fading up the tail; edges antialiased in device px
    let body = fy / len;
    let edge = clamp((0.5 * w - abs(fx)) * a.view.z + 0.5, 0.0, 1.0);
    return body * edge;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let css = in.uv * a.view.xy;
    let t = a.view.w;
    var rgb = vec3<f32>(0.0);
    var alpha = 0.0;

    if a.rain.x > 0.0 {
        let d = a.rain.zw;
        // a far, finer layer and a near one
        let r = 0.65 * streaks(css, a.offset.zw, d, 8.0, 96.0, 18.0, 1.0, 620.0, 11u)
            + streaks(css, a.offset.zw, d, 12.0, 160.0, 30.0, 1.4, 900.0, 37u);
        alpha = min(r, 1.0) * a.rain.y;
        rgb = RAIN_RGB;
    }

    if a.wind.x > 0.0 {
        let d = a.wind.zw;
        let n = vec2<f32>(-d.y, d.x);
        let q = css + a.offset.xy;
        let cell = floor(q / 48.0);
        let k = vec2<f32>(PERIOD / 48.0);
        let cell_c = wrap_cell(cell, k);
        if rnd_cell(cell_c, 71u) < a.wind.x {
            let h = vec4<f32>(
                rnd_cell(cell_c, 72u),
                rnd_cell(cell_c, 73u),
                rnd_cell(cell_c, 74u),
                rnd_cell(cell_c, 75u),
            );
            // a slow sway across the wind, and a fade in and out over 10 s
            let sway = sin(2.0 * PI * (0.5 * t + h.z)) * (1.0 + 2.0 * a.wind.y);
            let c = cell * 48.0 + vec2<f32>(12.0) + 24.0 * h.xy + n * sway;
            let l = q - c;
            let rx = dot(l, d) / (1.8 + 2.2 * a.wind.y);
            let ry = dot(l, n) / 1.2;
            let r2 = rx * rx + ry * ry;
            let r_max = 1.0 + 0.556 / max(a.view.z, 0.25);
            if r2 <= r_max * r_max {
                let r = sqrt(r2);
                let life = sin(PI * fract(0.1 * t + h.w));
                let s = clamp((1.0 - r) * a.view.z * 0.9 + 0.5, 0.0, 1.0) * life * 0.85;
                rgb = mix(rgb, SPECK_RGB, s / max(s + alpha * (1.0 - s), 1e-4));
                alpha = s + alpha * (1.0 - s);
            }
        }
    }

    if alpha < 0.004 {
        discard;
    }
    return vec4<f32>(rgb * a.tint.rgb, alpha);
}
