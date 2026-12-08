// Moving sprites with depth occlusion (#10, #68).
//
// Per vertex: uv into the sprite atlas, COLOR.rgb = tint, COLOR.a = sprite height budget
// above local terrain `h_ground` (metres, derived from `DIR`/`UP`: `max(0, ΔY_m) / cos(45 deg) + slack`),
// or < 0 for "never occluded" (planes and ships).
//
// `depth_tex` is an off-screen sRGB render target drawn by `DepthCam` from the `256 px` lossless
// depth pyramid: `R, G` = 12-bit quantized `z_surface` (`-32..+991.5 m`, step `0.25 m`),
// `B` = stripped terrain floor `h_ground` (`-32..+222 m`, step `1.0 m`; `0` = invalid/no depth).

import bevy_sprite_render::mesh2d::{vertex_output::VertexOutput, view_bindings::view};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var atlas: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var atlas_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var depth_tex: texture_2d<f32>;

fn to_byte(linear: f32) -> f32 {
    var s: f32;
    if linear <= 0.0031308 {
        s = linear * 12.92;
    } else {
        s = 1.055 * pow(linear, 1.0 / 2.4) - 0.055;
    }
    return round(clamp(s, 0.0, 1.0) * 255.0);
}

fn depth_occludes(frag_xy: vec2<f32>, above_ground_m: f32) -> bool {
    if above_ground_m < 0.0 {
        return false;
    }
    let dims = vec2<f32>(textureDimensions(depth_tex));
    let p = vec2<i32>(frag_xy * dims / view.viewport.zw);
    let d = textureLoad(depth_tex, clamp(p, vec2<i32>(0), vec2<i32>(dims) - vec2<i32>(1)), 0);
    let b_byte = to_byte(d.b);
    if b_byte < 0.5 {
        return false;
    }
    let q_s = to_byte(d.r) * 256.0 + to_byte(d.g);
    if q_s < 0.5 {
        return false;
    }
    let surface_m = -32.0 + (q_s - 1.0) * 0.25;
    let ground_m = -32.0 + (b_byte - 1.0) * 1.0;
    return surface_m > ground_m + above_ground_m;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let texel = textureSample(atlas, atlas_sampler, in.uv);
    if depth_occludes(in.position.xy - view.viewport.xy, in.color.a) {
        discard;
    }
    if texel.a < 0.02 {
        discard;
    }
    return vec4<f32>(texel.rgb * in.color.rgb, texel.a);
}
