// The paper of the map (#129, #137): faint cell grid, registration ticks and the
// "em desenho" note in cells of the map rectangle where nothing is drawn yet (neither detail
// nor base). See src/paper.rs.

import bevy_sprite_render::mesh2d::{vertex_output::VertexOutput, view_bindings::view};

struct PaperParams {
    // xy: pyramid px -> mask uv; z: cell size px; w: device pixel ratio
    grid: vec4<f32>,
    // xy: note size in physical px (0 = none)
    label: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> p: PaperParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var mask_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var mask_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var label_tex: texture_2d<f32>;

// Linear RGB (the render target is sRGB): paper = sRGB (232, 228, 220), the tiler's
// background and the canvas clear colour; ink = sRGB (59, 42, 30), the tile outlines.
// Mixing in linear space is fine for these faint marks.
const PAPER_LINEAR: vec3<f32> = vec3<f32>(0.80695, 0.77582, 0.71569);
const INK_LINEAR: vec3<f32> = vec3<f32>(0.04374, 0.02315, 0.01298);

// 1 where no cell is drawn, fading to 0 before a drawn cell's edge (one mask texel per cell,
// bilinear: 0.5 on the edge itself)
fn free_at(pyr: vec2<f32>) -> f32 {
    let m = textureSampleLevel(mask_tex, mask_sampler, pyr * p.grid.xy, 0.0).r;
    return 1.0 - smoothstep(0.12, 0.45, m);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let pyr = vec2<f32>(in.world_position.x, -in.world_position.y);
    // world px per physical px (orthographic, no rotation)
    let px = max(abs(dpdx(in.world_position.x)), 1e-4);
    let cell = p.grid.z;
    let dpr = p.grid.w;
    let free = free_at(pyr);
    if free <= 0.0 {
        return vec4<f32>(PAPER_LINEAR, 1.0);
    }

    // distance to the nearest cell line, physical px
    let g = abs(fract(pyr / cell + 0.5) - 0.5) * cell / px;
    let screen_cell = cell / px / dpr; // cell size on screen, CSS px
    let show = smoothstep(36.0, 110.0, screen_cell);
    let w = 0.5 * dpr;
    let line = 1.0 - smoothstep(w - 0.5, w + 0.75, min(g.x, g.y));
    // a small "+" at every corner, like registration marks on a drawing board
    let arm = 5.0 * dpr;
    let tw = 0.6 * dpr;
    let tick = max(
        (1.0 - smoothstep(tw - 0.5, tw + 0.75, g.x)) * (1.0 - smoothstep(arm - 0.5, arm + 0.5, g.y)),
        (1.0 - smoothstep(tw - 0.5, tw + 0.75, g.y)) * (1.0 - smoothstep(arm - 0.5, arm + 0.5, g.x)),
    );
    var a = max(line * 0.07, tick * 0.3) * show * free;

    // the note, 1:1 in physical px at the centre of every other cell in each direction (one
    // per 2 x 2 cells): the centre is projected to the screen and snapped to a pixel, so every
    // texel lands on exactly one pixel. A note whose box would cross the screen edge is not
    // drawn (it fades out over the last 24 px instead of being cut).
    let size = p.label.xy;
    let idx = floor(pyr / cell);
    let even = all(abs(idx - 2.0 * floor(idx * 0.5)) < vec2<f32>(0.5));
    if size.x > 0.0 && even {
        let centre = (idx + 0.5) * cell;
        let clip = view.clip_from_world * vec4<f32>(centre.x, -centre.y, 0.0, 1.0);
        let ndc = clip.xy / clip.w;
        let c = view.viewport.xy + vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5) * view.viewport.zw;
        let lo = floor(c) - floor(size * 0.5);
        let t = floor(in.position.xy - lo);
        let inside = all(t >= vec2<f32>(0.0)) && all(t < size);
        let room = smoothstep(size.x / dpr * 1.4, size.x / dpr * 2.0, screen_cell);
        if inside && room > 0.0 {
            let gap = min(lo - view.viewport.xy, view.viewport.xy + view.viewport.zw - (lo + size));
            let edge = smoothstep(0.0, 24.0 * dpr, min(gap.x, gap.y));
            let texel = textureLoad(label_tex, vec2<i32>(clamp(t, vec2<f32>(0.0), size - 1.0)), 0);
            let la = texel.a * room * edge * free_at(centre) * 0.7;
            a = max(a, la);
        }
    }

    return vec4<f32>(mix(PAPER_LINEAR, INK_LINEAR, a), 1.0);
}
