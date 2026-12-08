// ?debug=roads road graph overlay (#63, src/roads_debug.rs).
//
// Draws road class ribbons, one-way directional arrows, and signal/stop/bus_stop markers
// from vertex colours (linear RGB).

import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    if in.color.a < 0.01 {
        discard;
    }
    return in.color;
}
