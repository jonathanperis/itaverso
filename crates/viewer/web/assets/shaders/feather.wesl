// The soft edge of the drawing (#129): paper fading in over the last ~16 CSS px of a drawn
// cell where it meets an undrawn one, with a faint deckle. See src/paper.rs.
//
// uv.x = distance from the edge in world px, uv.y = position along the edge in world px.

import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;

struct FeatherParams {
    // x: device pixel ratio; y: feather width in CSS px
    p: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> f: FeatherParams;

// linear RGB of the paper, sRGB (232, 228, 220); see paper.wesl
const PAPER_LINEAR: vec3<f32> = vec3<f32>(0.80695, 0.77582, 0.71569);

fn hash(n: f32) -> f32 {
    return fract(sin(n) * 43758.5453);
}

// smooth 1-D value noise in [-1, 1]
fn noise(x: f32) -> f32 {
    let i = floor(x);
    let t = fract(x);
    let u = t * t * (3.0 - 2.0 * t);
    return mix(hash(i), hash(i + 1.0), u) * 2.0 - 1.0;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // CSS px per world px
    let css = 1.0 / max(abs(dpdx(in.world_position.x)) * f.p.x, 1e-4);
    let d = in.uv.x * css;
    // deckle tied to the paper (40 world px wavelength), faded out when it gets too fine
    let wave = 40.0 * css;
    var deckle = 0.0;
    if wave > 6.0 {
        deckle = (noise(in.uv.y / 40.0) * 2.0 + noise(in.uv.y / 13.0)) * smoothstep(6.0, 20.0, wave);
    }
    let w = f.p.y;
    let a = 1.0 - smoothstep(0.0, w, d + deckle);
    return vec4<f32>(PAPER_LINEAR, a);
}
