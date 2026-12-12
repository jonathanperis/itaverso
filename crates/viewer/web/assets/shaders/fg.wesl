// Foreground 2x2 hero spire/palm/landmark cutouts (fg/, #263).
// Standard tier only, zero vertex parallax, premultiplied RGBA with One / OneMinusSrcAlpha,
// and soft cursor peek (fading toward 0.35 alpha near the pointer).

import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;

struct FgParams {
    // rgb: linear daylight tint; w: tile fade-in alpha (0..1)
    tint_alpha: vec4<f32>,
    // xy: night sub-rect UV offset; z: night UV scale; w: 1.0 if real night bound else 0.0
    night_uv: vec4<f32>,
    // xy: cursor world pos; z: hover active (>= 0.0); w: night_mix (0..1)
    hover: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> p: FgParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var color_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var color_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var lightmap_tex: texture_2d<f32>;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let fg = textureSampleLevel(color_tex, color_sampler, in.uv, 0.0);
    if fg.a < 0.01 {
        discard;
    }

    var rgb = fg.rgb * p.tint_alpha.rgb;
    let night_mix = clamp(p.hover.w, 0.0, 1.0);
    if p.night_uv.w > 0.5 && night_mix > 0.01 {
        let n_uv = clamp(in.uv * p.night_uv.z + p.night_uv.xy, vec2<f32>(0.0), vec2<f32>(1.0));
        let e_rgb = textureSampleLevel(lightmap_tex, color_sampler, n_uv, 0.0).rgb;
        rgb += e_rgb * (fg.a * night_mix * 1.15);
    }

    var peek = 1.0;
    if p.hover.z >= 0.0 {
        let d = distance(in.world_position.xy, p.hover.xy);
        peek = mix(0.35, 1.0, smoothstep(24.0, 120.0, d));
    }
    let k = p.tint_alpha.w * peek;
    return vec4<f32>(rgb * k, fg.a * k);
}
