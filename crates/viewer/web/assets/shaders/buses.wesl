// Scheduled buses (#66), one sprite mesh per bus (src/buses.rs).
//
// Per vertex: uv = cell-local coordinate (0..1 across the sprite's cell) plus `4 * cell`
// on u (0 = intercity ARTESP coach, 1 = municipal Prefeitura bus). COLOR = linear daylight tint.

import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var atlas: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var atlas_sampler: sampler;

const CELLS: f32 = 2.0;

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
    if a < 0.01 {
        discard;
    }
    return vec4<f32>(rgb / a * in.color.rgb, a * 0.25 * in.color.a);
}
