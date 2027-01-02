// Landmarks and seasonal easter eggs (#79): Cama de Anchieta, Festa de Sant'Ana,
// and Réveillon beach fireworks, src/easter_eggs.rs.
//
// Per vertex: uv = local coordinate (0..1) plus whole-number tags: 4 x cell/seed on u, and
// 4 x mode on v:
//   mode 0 = sprite from easter_eggs.png (0: Cama rock sign, 1: bandeirinhas, 2/3: crowd)
//   mode 1 = warm festive lantern glint on Sant'Ana bandeirinhas at dusk/night
//   mode 2 = Réveillon beach firework burst (tag.x = burst seed 0..7)
// COLOR = linear rgb and opacity.

import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;

struct EggParams {
    // x: elapsed seconds (0 under reduced motion); y: firework cycle (0..1);
    // z: dusk/night glow (0..1); w: unused
    anim: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var atlas: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var atlas_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<uniform> params: EggParams;

const COLS: f32 = 8.0;
const ROWS: f32 = 4.0;
const TAU: f32 = 6.2831853;
const WARM_WHITE: vec3<f32> = vec3<f32>(1.0, 0.96, 0.84);

fn texel(local: vec2<f32>, cell: f32) -> vec4<f32> {
    if any(local < vec2<f32>(0.0)) || any(local > vec2<f32>(1.0)) {
        return vec4<f32>(0.0);
    }
    let col = cell - COLS * floor(cell / COLS);
    let row = floor(cell / COLS);
    return textureSampleLevel(atlas, atlas_sampler, vec2<f32>((col + local.x) / COLS, (row + local.y) / ROWS), 0.0);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // derivatives before any branch (uniform control flow)
    let fw = fwidth(in.uv) * 0.25;
    let tag = floor((in.uv + vec2<f32>(1.5)) / 4.0);
    let cell = tag.x;
    let local = in.uv - 4.0 * tag;

    if tag.y < 0.5 {
        let sway = sin(local.x * TAU + params.anim.x * 2.4 + cell)
            * 0.022
            * select(0.0, 1.0, params.anim.x > 0.0 && cell > 0.5 && cell < 1.5)
            * smoothstep(0.22, 0.78, local.y);
        let base = local + vec2<f32>(sway, 0.0);
        var rgb = vec3<f32>(0.0);
        var a = 0.0;
        for (var i = 0; i < 4; i++) {
            let o = vec2<f32>(select(-1.0, 1.0, (i & 1) == 1), select(-1.0, 1.0, i >= 2));
            let t = texel(base + o * fw, cell);
            rgb += t.rgb * t.a;
            a += t.a;
        }
        if a < 0.01 {
            discard;
        }
        return vec4<f32>(rgb / a * in.color.rgb, a * 0.25 * in.color.a);
    }

    if any(local < vec2<f32>(0.0)) || any(local > vec2<f32>(1.0)) {
        discard;
    }

    if tag.y < 1.5 {
        // warm lantern glint along bandeirinhas at dusk/night
        let p = (local - vec2<f32>(0.5)) * 2.0;
        let r = length(p);
        let twinkle = select(
            1.0,
            0.78 + 0.22 * sin(params.anim.x * 3.1 + cell * 2.1),
            params.anim.x > 0.0,
        );
        let halo = exp(-r * r * 10.0) * 0.55 + (1.0 - smoothstep(0.06, 0.34, r)) * 0.9;
        let alpha = clamp(halo * twinkle * in.color.a, 0.0, 1.0);
        if alpha < 0.01 {
            discard;
        }
        return vec4<f32>(mix(in.color.rgb, WARM_WHITE, 0.35), alpha);
    }

    // Réveillon beach fireworks (mode 2)
    let seed = cell;
    let cyc = select(
        0.42 + 0.08 * fract(seed * 0.37),
        fract(params.anim.y + seed * 0.19),
        params.anim.x > 0.0,
    );

    let edge_fade = 1.0 - smoothstep(0.36, 0.49, length(local - vec2<f32>(0.5)));
    var rgb = vec3<f32>(0.0);
    var intensity = 0.0;

    // rising golden rocket tail before burst peak
    if cyc < 0.21 {
        let prog = clamp(cyc / 0.19, 0.0, 1.0);
        let head_y = mix(0.88, 0.42, prog);
        let dx = abs(local.x - 0.5);
        let dy = local.y - head_y;
        let tail = select(0.0, 1.0 - smoothstep(0.0, 0.22, dy), dy >= -0.01 && dy <= 0.22);
        let width = 1.0 - smoothstep(0.004, 0.020, dx);
        let head = exp(-((local.x - 0.5) * (local.x - 0.5) + dy * dy) * 2600.0);
        let fade_in = 1.0 - smoothstep(0.15, 0.21, cyc);
        intensity = (tail * width * 0.65 + head * 1.15) * fade_in;
        rgb = WARM_WHITE;
    }

    // chrysanthemum starburst + inner sparkle ring + soft bokeh corona + slight gravity droop
    if cyc >= 0.16 {
        let age = clamp((cyc - 0.16) / 0.78, 0.0, 1.0);
        let env = smoothstep(0.0, 0.07, age) * (1.0 - smoothstep(0.55, 1.0, age));
        let p = local - vec2<f32>(0.5, 0.42);
        // local.y grows downward in screen space, so gravity shifts the burst toward +y
        let pg = vec2<f32>(p.x, p.y - 0.11 * age * age);
        let r = length(pg);
        let ang = atan2(pg.y, pg.x);

        let rad = 0.43 * pow(age, 0.48);
        let ray_o = abs(fract((ang / TAU + seed * 0.11) * 22.0) - 0.5) * 2.0;
        let ray_mask = 1.0 - smoothstep(0.03, 0.25, ray_o);
        let u_tip = (r - rad) / 0.030;
        let tip = exp(-(u_tip * u_tip));
        let trail = (1.0 - smoothstep(0.0, 0.17, max(0.0, rad - r)))
            * smoothstep(0.03, 0.11, r)
            * select(0.0, 1.0, r <= rad + 0.03);

        let rad_in = rad * 0.54;
        let ray_i = abs(fract((ang / TAU + seed * 0.23 + 0.03) * 14.0) - 0.5) * 2.0;
        let ray_in_mask = 1.0 - smoothstep(0.04, 0.28, ray_i);
        let u_in = (r - rad_in) / 0.028;
        let inner = exp(-(u_in * u_in)) * ray_in_mask;

        let flash = (1.0 - smoothstep(0.0, 0.16, age)) * exp(-dot(p, p) * 90.0);
        let corona = exp(-dot(pg, pg) * 14.0) * 0.34;
        let glitter = 0.80 + 0.20 * sin(params.anim.x * 9.0 + r * 45.0 + seed * 5.0);
        let burst = (ray_mask * (tip * 1.40 + trail * 0.45) + inner * 0.85 + corona)
            * glitter
            * env
            + flash;
        let col = mix(in.color.rgb, WARM_WHITE, clamp(tip * 0.52 + flash * 0.9, 0.0, 1.0));
        rgb = mix(rgb, col, clamp(burst, 0.0, 1.0));
        intensity = max(intensity, burst);
    }

    let alpha = clamp(intensity * edge_fade * in.color.a, 0.0, 1.0);
    if alpha < 0.01 {
        discard;
    }
    return vec4<f32>(rgb, alpha);
}
