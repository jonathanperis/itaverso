// Live aircraft (8 isometric headings) and their shadows (#58, #264), one mesh (src/planes.rs).
//
// Per vertex: uv = cell-local coordinate (0..1 across the sprite's cell; a shadow's quad reaches
// past it, -0.25..1.25 at most, to leave room for its blur) plus whole-number tags:
//   tag.x = atlas cell (0..5)
//   tag.y = 8 * blur_milli + octant (blur_milli == 0 -> plane at octant row 0..7; > 0 -> shadow)

import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var atlas: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var atlas_sampler: sampler;

const CELLS: f32 = 6.0;
const ROWS: f32 = 9.0;
const DISK: array<vec2<f32>, 16> = array<vec2<f32>, 16>(
    vec2<f32>(0.176777, 0.000000),
    vec2<f32>(-0.225772, 0.206827),
    vec2<f32>(0.034556, -0.393771),
    vec2<f32>(0.284575, 0.371170),
    vec2<f32>(-0.522224, -0.092367),
    vec2<f32>(0.494690, -0.314693),
    vec2<f32>(-0.165454, 0.615528),
    vec2<f32>(-0.315575, -0.607587),
    vec2<f32>(0.684649, 0.250013),
    vec2<f32>(-0.712248, 0.294030),
    vec2<f32>(0.343331, -0.733740),
    vec2<f32>(0.253759, 0.808923),
    vec2<f32>(-0.764763, -0.443156),
    vec2<f32>(0.897126, -0.197270),
    vec2<f32>(-0.547472, 0.778797),
    vec2<f32>(-0.126534, -0.976084),
);

// The atlas texel at `local` (cell units) of `(cell, row)`; transparent outside the cell.
fn texel(local: vec2<f32>, cell: f32, row: f32) -> vec4<f32> {
    if any(local < vec2<f32>(0.0)) || any(local > vec2<f32>(1.0)) {
        return vec4<f32>(0.0);
    }
    return textureSampleLevel(atlas, atlas_sampler, vec2<f32>((cell + local.x) / CELLS, (row + local.y) / ROWS), 0.0);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // derivatives before any branch (uniform control flow)
    let fw = fwidth(in.uv) * 0.25;
    let tag = floor((in.uv + vec2<f32>(1.5)) / 4.0);
    let cell = tag.x;
    let blur_idx = floor(tag.y / 8.0);
    let octant = tag.y - 8.0 * blur_idx;
    let blur = blur_idx / 1000.0;
    let local = in.uv - 4.0 * tag;

    if blur_idx < 0.5 {
        // the plane: 4 samples across the pixel, as the atlas has no mipmaps and is drawn
        // smaller than its 128 px cells on most screens
        var rgb = vec3<f32>(0.0);
        var a = 0.0;
        for (var i = 0; i < 4; i++) {
            let o = vec2<f32>(select(-1.0, 1.0, (i & 1) == 1), select(-1.0, 1.0, i >= 2));
            let t = texel(local + o * fw, cell, octant);
            rgb += t.rgb * t.a;
            a += t.a;
        }
        if a < 0.01 {
            discard;
        }
        return vec4<f32>(rgb / a * in.color.rgb, a * 0.25 * in.color.a);
    }

    // the shadow: the octant sprite's alpha, blurred over a disc of the given radius
    var a = 0.0;
    for (var i = 0; i < 16; i++) {
        a += texel(local + DISK[i] * blur, cell, octant).a;
    }
    a = min(a / 8.0, 1.0);
    if a < 0.004 {
        discard;
    }
    return vec4<f32>(in.color.rgb, a * in.color.a);
}
