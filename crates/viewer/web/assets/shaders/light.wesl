// Day / golden hour / dusk / night (#59): the colour the drawn map is multiplied by. The
// pipeline blends this as dst * src (see src/light.rs), so the tiles under it are only tinted.

import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;

struct LightParams {
    // rgb: linear-RGB multiplier from the sun's elevation; a unused
    tint: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> l: LightParams;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(l.tint.rgb, 1.0);
}
