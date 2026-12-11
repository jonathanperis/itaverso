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
        let f = (f32(i) + 0.5) / 16.0;
        let ang = f32(i) * 2.39996;
        let o = vec2<f32>(cos(ang), sin(ang)) * sqrt(f) * blur;
        a += texel(local + o, cell, octant).a;
    }
    a = min(a / 8.0, 1.0);
    if a < 0.004 {
        discard;
    }
    return vec4<f32>(in.color.rgb, a * in.color.a);
}
