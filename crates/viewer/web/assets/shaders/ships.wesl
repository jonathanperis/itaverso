// Live ships and their moving wakes (#57), src/ships.rs.
//
// Per vertex: uv = local coordinate (0..1) plus whole-number tags: 4 x atlas cell on u, and
// 4 x mode on v (0 = ship sprite from ships.png, 1 = Kelvin wake behind the stern).
// COLOR = linear rgb (already multiplied by Daylight::tint) and opacity.

import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;

struct ShipParams {
    // x: wake animation phase (radians, 0 under reduced motion); yzw: unused
    anim: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var atlas: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var atlas_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<uniform> params: ShipParams;

const CELLS: f32 = 7.0;
const FOAM: vec3<f32> = vec3<f32>(0.92, 0.96, 0.96);

fn texel(local: vec2<f32>, cell: f32) -> vec4<f32> {
    if any(local < vec2<f32>(0.0)) || any(local > vec2<f32>(1.0)) {
        return vec4<f32>(0.0);
    }
    return textureSampleLevel(atlas, atlas_sampler, vec2<f32>((cell + local.x) / CELLS, local.y), 0.0);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // derivatives before any branch (uniform control flow)
    let fw = fwidth(in.uv) * 0.25;
    let tag = floor((in.uv + vec2<f32>(1.5)) / 4.0);
    let cell = tag.x;
    let local = in.uv - 4.0 * tag;

    if tag.y < 0.5 {
        // ship sprite: 4 samples across the pixel for sharp, clean mip-free edges
        var rgb = vec3<f32>(0.0);
        var a = 0.0;
        for (var i = 0; i < 4; i++) {
            let o = vec2<f32>(select(-1.0, 1.0, (i & 1) == 1), select(-1.0, 1.0, i >= 2));
            let t = texel(local + o * fw, cell);
            rgb += t.rgb * t.a;
            a += t.a;
        }
        if a < 0.01 {
            discard;
        }
        return vec4<f32>(rgb / a * in.color.rgb, a * 0.25 * in.color.a);
    }

    // moving wake behind the stern: local.x = 1 at stern -> 0 at tail; local.y = 0.5 centreline
    if any(local < vec2<f32>(0.0)) || any(local > vec2<f32>(1.0)) {
        discard;
    }
    let s = 1.0 - local.x;
    let w = abs(local.y - 0.5) * 2.0;
    let fade_tail = 1.0 - smoothstep(0.05, 1.0, s);
    let fade_bow = smoothstep(0.0, 0.06, s);

    // V-wake arms widening aft plus a softer prop wash along the centreline
    let arm_w = 0.14 + 0.72 * s;
    let arm_band = 0.11 + 0.10 * s;
    let arm = 1.0 - smoothstep(0.02, arm_band, abs(w - arm_w));
    let center = (1.0 - smoothstep(0.0, 0.18 + 0.18 * s, w)) * (1.0 - smoothstep(0.0, 0.75, s));
    let ripple = 0.72 + 0.28 * sin(s * 22.0 - params.anim.x + w * 9.0);
    let alpha = clamp((arm * 0.85 + center * 0.55) * fade_tail * fade_bow * ripple, 0.0, 1.0) * in.color.a;
    if alpha < 0.008 {
        discard;
    }
    return vec4<f32>(FOAM * in.color.rgb, alpha);
}
