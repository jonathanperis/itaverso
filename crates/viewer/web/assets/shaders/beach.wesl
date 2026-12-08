// Seasonal beach life sprites (#67, src/beach_life.rs).
//
// Drawn at z -78 (above tiles and tide, under sky-ground cloud shadows and day/night tint), so
// cloud shadows and sunlight/dusk grades fall on kiosks, umbrellas, people, and shoreline walkers
// automatically.
//
// Per vertex: uv.x = 4 * cell + local_u, uv.y = local_v; COLOR.rgb = linear tint, COLOR.a = kind
// tag (0.0 kiosk, 0.5 umbrella, 1.0 person/walker). Uniform `fade.xyz` holds the zoom opacity per
// kind so zooming fades smoothly with zero vertex rebuilds.

import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;

struct BeachParams {
    // x: kiosk opacity, y: umbrella opacity, z: person/walker opacity, w: unused
    fade: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> params: BeachParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var atlas: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var atlas_sampler: sampler;

const CELLS: f32 = 8.0;

fn texel(local: vec2<f32>, cell: f32) -> vec4<f32> {
    if any(local < vec2<f32>(0.0)) || any(local > vec2<f32>(1.0)) {
        return vec4<f32>(0.0);
    }
    return textureSampleLevel(atlas, atlas_sampler, vec2<f32>((cell + local.x) / CELLS, local.y), 0.0);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // compute derivatives in uniform control flow before any discard/branch
    let fw = fwidth(in.uv) * 0.25;
    let cell = floor((in.uv.x + 0.5) / 4.0);
    let local = vec2<f32>(in.uv.x - 4.0 * cell, in.uv.y);
    let kind_fade = select(params.fade.z, select(params.fade.y, params.fade.x, in.color.a < 0.25), in.color.a < 0.75);

    var rgb = vec3<f32>(0.0);
    var a = 0.0;
    for (var i = 0; i < 4; i++) {
        let o = vec2<f32>(select(-1.0, 1.0, (i & 1) == 1), select(-1.0, 1.0, i >= 2));
        let t = texel(local + o * fw, cell);
        rgb += t.rgb * t.a;
        a += t.a;
    }
    let out_a = (a * 0.25) * kind_fade;
    if a < 0.01 || out_a < 0.01 {
        discard;
    }
    return vec4<f32>((rgb / a) * in.color.rgb, out_a);
}
