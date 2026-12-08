// Scheduled buses (#66) with depth occlusion (#68), one sprite mesh per bus (src/buses.rs).
//
// Per vertex: uv = cell-local coordinate (0..1 across the sprite's cell) plus `4 * cell`
// on u (0 = intercity ARTESP coach, 1 = municipal Prefeitura bus). COLOR.rgb = linear daylight tint;
// COLOR.a = height budget above terrain `h_ground` (m).

import bevy_sprite_render::mesh2d::{vertex_output::VertexOutput, view_bindings::view};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var atlas: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var atlas_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var depth_tex: texture_2d<f32>;

const CELLS: f32 = 2.0;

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

fn texel(local: vec2<f32>, cell: f32) -> vec4<f32> {
    if any(local < vec2<f32>(0.0)) || any(local > vec2<f32>(1.0)) {
        return vec4<f32>(0.0);
    }
    return textureSampleLevel(atlas, atlas_sampler, vec2<f32>((cell + local.x) / CELLS, local.y), 0.0);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let fw = fwidth(in.uv) * 0.25;
    let tag_u = floor((in.uv.x + 1.5) / 4.0);
    let local = vec2<f32>(in.uv.x - 4.0 * tag_u, in.uv.y);

    var rgb = vec3<f32>(0.0);
    var a = 0.0;
    for (var i = 0; i < 4; i++) {
        let o = vec2<f32>(select(-1.0, 1.0, (i & 1) == 1), select(-1.0, 1.0, i >= 2));
        let t = texel(local + o * fw, tag_u);
        rgb += t.rgb * t.a;
        a += t.a;
    }
    if depth_occludes(in.position.xy - view.viewport.xy, in.color.a) {
        discard;
    }
    if a < 0.01 {
        discard;
    }
    return vec4<f32>(rgb / a * in.color.rgb, a * 0.25);
}
