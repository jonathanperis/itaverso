// Live aircraft and their shadows (#58), one mesh (src/planes.rs).
//
// Per vertex: uv = cell-local coordinate (0..1 across the sprite's cell; a shadow's quad reaches
// past it, -0.25..1.25 at most, to leave room for its blur) plus whole-number tags: 4 x atlas
// cell on u, 4 x round(blur radius x 1000) on v, 0 for the plane. COLOR = linear rgb (already
// multiplied by the daylight tint) and opacity.

import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var atlas: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var atlas_sampler: sampler;

const CELLS: f32 = 6.0;

// The atlas texel at `local` (cell units) of `cell`; transparent outside the cell.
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
    let blur = tag.y / 1000.0;
    let local = in.uv - 4.0 * tag;

    if tag.y < 0.5 {
        // the plane: 4 samples across the pixel, as the atlas has no mipmaps and is drawn
        // smaller than its 128 px cells on most screens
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

    // the shadow: the sprite's alpha, blurred over a disc of the given radius (golden-angle
    // spiral, 16 taps)
    let r = blur;
    var a = 0.0;
    for (var i = 0; i < 16; i++) {
        let f = (f32(i) + 0.5) / 16.0;
        let ang = f32(i) * 2.39996;
        let o = vec2<f32>(cos(ang), sin(ang)) * sqrt(f) * r;
        a += texel(local + o, cell).a;
    }
    // doubled: a thin wing or fuselage would otherwise blur away to a faint smudge
    a = min(a / 8.0, 1.0);
    if a < 0.004 {
        discard;
    }
    return vec4<f32>(in.color.rgb, a * in.color.a);
}
