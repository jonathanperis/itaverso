// The frame of the map (#137): at the outer edge of the map rectangle the drawing fades
// softly onto a dark, warm "map table" with a faint grid. See src/paper.rs.
//
// The mesh is a ring: a band just inside the rectangle and a wide margin outside it.

import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;

struct FrameParams {
    // the map rectangle in pyramid px (y down): x0, y0, x1, y1
    rect: vec4<f32>,
    // x: device pixel ratio; y: cell size px; z: fade width, world px; w: widest fade
    p: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> f: FrameParams;

// Precomputed linear RGB values for sRGB (0..255) table & grid colours.
const NEAR_BROWN: vec3<f32> = vec3<f32>(0.03433981, 0.02028856, 0.01298303); // sRGB(52, 39, 30)
const FAR_BROWN: vec3<f32> = vec3<f32>(0.01520852, 0.00972122, 0.00699541);  // sRGB(33, 25, 20)
const NEAR_OCEAN: vec3<f32> = vec3<f32>(0.00518152, 0.04373503, 0.04518620); // sRGB(16, 59, 60)
const FAR_OCEAN: vec3<f32> = vec3<f32>(0.00303527, 0.01938236, 0.02121901);  // sRGB(10, 38, 40)
const GRID_COLOR: vec3<f32> = vec3<f32>(0.18782078, 0.11697067, 0.07227185); // sRGB(120, 96, 76)

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let pyr = vec2<f32>(in.world_position.x, -in.world_position.y);
    // world px per physical px, and per CSS px
    let px = max(abs(dpdx(in.world_position.x)), 1e-4);
    let css = px * f.p.x;
    let cell = f.p.y;

    // signed distance to the rectangle's edge, world px: > 0 inside, < 0 outside
    let q = max(f.rect.xy - pyr, pyr - f.rect.zw);
    let outside = length(max(q, vec2<f32>(0.0)));
    let d = select(-max(q.x, q.y), -outside, outside > 0.0);

    // the fade: about a cell of ground, kept between 48 and 200 CSS px on screen
    let w = min(clamp(f.p.z / css, 48.0, 200.0) * css, f.p.w);
    let k = clamp(d / w, 0.0, 1.0);
    // most of the darkening near the edge, a long soft tail into the drawing
    let a = (1.0 - k) * (1.0 - k);

    // the table: warm dark brown from the ink token (#3b2a1e), softening smoothly into deep
    // ocean teal (#103b3c) along the southern coast edge
    let brown_table = mix(NEAR_BROWN, FAR_BROWN, smoothstep(0.0, 6.0 * cell, outside));

    let ocean_table = mix(NEAR_OCEAN, FAR_OCEAN, smoothstep(0.0, 6.0 * cell, outside));
    let south_w = smoothstep(f.rect.w - 1.5 * cell, f.rect.w + 0.25 * cell, pyr.y);
    var table = mix(brown_table, ocean_table, south_w);

    // faint cell grid on the table, one physical px wide, fading in past the edge
    let g = abs(fract(pyr / cell + 0.5) - 0.5) * cell / px;
    let lw = 0.5 * f.p.x;
    let line = 1.0 - smoothstep(lw - 0.5, lw + 0.75, min(g.x, g.y));
    let show = smoothstep(24.0, 72.0, cell / css) * smoothstep(0.0, 0.5 * w, outside);
    table = mix(table, GRID_COLOR, line * 0.16 * show);

    return vec4<f32>(table, a);
}
