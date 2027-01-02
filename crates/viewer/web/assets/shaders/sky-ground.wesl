// Cloud shadows, fog and the rain's darkening on the map (#60, src/sky.rs).
//
// Drawn over the drawn cells, under the day / night layer (so the light tints it too). Output is
// premultiplied (blend: src + dst * (1 - src.a)): rgb = fog colour * fog, a = 1 - (1 - shade) *
// (1 - fog). So the map is darkened by `shade` and veiled by `fog` in one pass.

import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;

struct GroundParams {
    // mask u = x * to_u.x + y * to_u.y + to_u.z over Bevy world px; v likewise
    to_u: vec4<f32>,
    to_v: vec4<f32>,
    // xy: mask advection (world px); z: 1 with a mask; w: rain darkening
    mask: vec4<f32>,
    // xy: noise drift (world px); z: device pixel ratio
    drift: vec4<f32>,
    // rgb: linear daylight tint; w: daytime sun factor
    tint: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> g: GroundParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var mask_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var mask_sampler: sampler;

// Fog: the paper's pale, slightly cool white (linear).
const FOG_RGB: vec3<f32> = vec3<f32>(0.84, 0.85, 0.87);
// Strongest shadow under a full, broken cloud deck, and the flat dimming of an overcast sky.
const SHADOW_MAX: f32 = 0.2;
const OVERCAST_DIM: f32 = 0.1;
// Densest fog veil: the map always shows through.
const FOG_MAX: f32 = 0.36;
// Scale of the fog noise against the shadows' coarse octave: 45 / 64, so it repeats every 180
// of its cells at the drift's wrap (src/sky.rs FOG_NOISE_SCALE).
const FOG_SCALE: f32 = 0.703125;

fn hash(x: u32) -> u32 {
    let v = x * 747796405u + 2891336453u;
    let w = ((v >> ((v >> 28u) + 4u)) ^ v) * 277803737u;
    return (w >> 22u) ^ w;
}

// Value noise on a lattice that repeats every `n` cells. The drift wraps at 256 cells of the
// coarsest octave (src/sky.rs NOISE_PERIOD_PX), so an octave at scale k repeats with n = 256 k.
fn lattice_pow2(i: vec2<i32>, mask: u32, seed: u32) -> f32 {
    let c = bitcast<vec2<u32>>(i) & vec2<u32>(mask);
    return f32(hash(c.x ^ hash(c.y + seed)) & 0xffffu) / 65535.0;
}

fn noise_pow2(p: vec2<f32>, mask: u32, seed: u32) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let a = lattice_pow2(i, mask, seed);
    let b = lattice_pow2(i + vec2<i32>(1, 0), mask, seed);
    let c = lattice_pow2(i + vec2<i32>(0, 1), mask, seed);
    let d = lattice_pow2(i + vec2<i32>(1, 1), mask, seed);
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

fn lattice(i: vec2<i32>, n: i32, seed: u32) -> f32 {
    let c = vec2<u32>(((i % n) + n) % n);
    return f32(hash(c.x ^ hash(c.y + seed)) & 0xffffu) / 65535.0;
}

fn noise(p: vec2<f32>, n: i32, seed: u32) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let a = lattice(i, n, seed);
    let b = lattice(i + vec2<i32>(1, 0), n, seed);
    let c = lattice(i + vec2<i32>(0, 1), n, seed);
    let d = lattice(i + vec2<i32>(1, 1), n, seed);
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let w = in.world_position.xy;
    var shade = g.mask.w;
    var fog = 0.0;
    if g.mask.z > 0.5 {
        // the mask, advected by the wind since its image time; clear outside its box
        let m = w - g.mask.xy;
        let uv = vec2<f32>(dot(vec3<f32>(m, 1.0), g.to_u.xyz), dot(vec3<f32>(m, 1.0), g.to_v.xyz));
        let inside = step(0.0, uv.x) * step(uv.x, 1.0) * step(0.0, uv.y) * step(uv.y, 1.0);
        let s = textureSampleLevel(mask_tex, mask_sampler, uv, 0.0).rg * inside;
        let cover = s.r;
        let low = s.g;

        // Skip expensive procedural noise octaves where neither cloud shadow nor fog contributes.
        if cover > 0.02 || low > 0.08 {
            // soft patches, 300 m and 75 m octaves (z 8 px are 0.25 m), drifting with the wind;
            // the share of ground in shadow follows the cover
            let p = (w - g.drift.xy) / 1200.0;
            if cover > 0.02 && (g.tint.w > 0.005 || cover > 0.65) {
                let overcast = smoothstep(0.65, 1.0, cover);
                let shadow_max = SHADOW_MAX * clamp(g.tint.w, 0.0, 1.0);
                var blot = 0.0;
                if g.tint.w > 0.005 {
                    let n = 0.7 * noise_pow2(p, 255u, 17u) + 0.3 * noise_pow2(p * 4.0, 1023u, 91u);
                    let edge = 1.0 - cover;
                    blot = smoothstep(edge - 0.08, edge + 0.08, n);
                }
                shade = 1.0 - (1.0 - shade) * (1.0 - shadow_max * blot * (1.0 - 0.6 * overcast)) * (1.0 - OVERCAST_DIM * overcast);
            }

            if low > 0.08 {
                // fog: a light veil, thicker in slow-moving banks
                let f = noise(p * FOG_SCALE + vec2<f32>(31.0, 7.0), 180, 53u);
                fog = FOG_MAX * smoothstep(0.08, 0.9, low) * (0.7 + 0.3 * f);
            }
        }
    }
    let a = 1.0 - (1.0 - shade) * (1.0 - fog);
    if a < 0.002 {
        discard;
    }
    return vec4<f32>(FOG_RGB * g.tint.rgb * fog, a);
}
