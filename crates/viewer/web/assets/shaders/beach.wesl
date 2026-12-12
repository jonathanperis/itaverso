// Seasonal beach life sprites (#67) with depth occlusion (#68, src/beach_life.rs).
//
// Drawn at z -78 (above tiles and tide, under sky-ground cloud shadows and day/night tint), so
// cloud shadows and sunlight/dusk grades fall on kiosks, umbrellas, people, and shoreline walkers
// automatically, while beachfront buildings occlude sprites behind them.
//
// Per vertex: uv.x = 4 * cell + local_u, uv.y = local_v; COLOR.rgb = linear tint, COLOR.a = packed
// kind base (0.0 kiosk, 0.35 umbrella, 0.70 person/walker) + clamp(above_ground_m, 0, 25) * 0.01.
// Uniform `fade.xyz` holds the zoom opacity per kind so zooming fades smoothly with zero vertex rebuilds.

import bevy_sprite_render::mesh2d::{vertex_output::VertexOutput, view_bindings::view};

struct BeachParams {
    // x: kiosk opacity, y: umbrella opacity, z: person/walker opacity, w: unused
    fade: vec4<f32>,
    // rgb: linear daylight tint, w: daytime sun factor
    tint: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> params: BeachParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var atlas: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var atlas_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var depth_tex: texture_2d<f32>;

const COLS: f32 = 4.0;
const ROWS: f32 = 4.0;
const SHADOW_RGB: vec3<f32> = vec3<f32>(0.23, 0.16, 0.12);

fn to_byte(linear: f32) -> f32 {
    var s: f32;
    if linear <= 0.0031308 {
        s = linear * 12.92;
    } else {
        s = 1.055 * pow(linear, 1.0 / 2.4) - 0.055;
    }
    return round(clamp(s, 0.0, 1.0) * 255.0);
}

fn depth_occludes(frag_xy: vec2<f32>, above_ground_m: f32) -> bool {
    if above_ground_m < 0.0 {
        return false;
    }
    let dims = vec2<f32>(textureDimensions(depth_tex));
    let p = vec2<i32>(frag_xy * dims / view.viewport.zw);
    let d = textureLoad(depth_tex, clamp(p, vec2<i32>(0), vec2<i32>(dims) - vec2<i32>(1)), 0);
    let b_byte = to_byte(d.b);
    if b_byte < 0.5 {
        return false;
    }
    let q_s = to_byte(d.r) * 256.0 + to_byte(d.g);
    if q_s < 0.5 {
        return false;
    }
    let surface_m = -32.0 + (q_s - 1.0) * 0.25;
    let ground_m = -32.0 + (b_byte - 1.0) * 1.0;
    return surface_m > ground_m + above_ground_m;
}

fn texel(local: vec2<f32>, cell: f32) -> vec4<f32> {
    if any(local < vec2<f32>(0.0)) || any(local > vec2<f32>(1.0)) {
        return vec4<f32>(0.0);
    }
    let col = cell - COLS * floor(cell / COLS);
    let row = floor(cell / COLS);
    return textureSampleLevel(atlas, atlas_sampler, vec2<f32>((col + local.x) / COLS, (row + local.y) / ROWS), 0.0);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // compute derivatives in uniform control flow before any discard/branch
    let fw = fwidth(in.uv) * 0.25;
    let sun_dx = select(-0.08, 0.08, dpdx(in.uv.x) < 0.0);
    let cell = floor((in.uv.x + 0.5) / 4.0);
    let local = vec2<f32>(in.uv.x - 4.0 * cell, in.uv.y);
    let base_tag = select(0.70, select(0.35, 0.0, in.color.a < 0.30), in.color.a < 0.65);
    let kind_fade = select(params.fade.z, select(params.fade.y, params.fade.x, base_tag < 0.20), base_tag < 0.50);
    let above_ground_m = (in.color.a - base_tag) * 100.0;

    var rgb = vec3<f32>(0.0);
    var a = 0.0;
    var sh_a = 0.0;
    for (var i = 0; i < 4; i++) {
        let o = vec2<f32>(select(-1.0, 1.0, (i & 1) == 1), select(-1.0, 1.0, i >= 2));
        let t = texel(local + o * fw, cell);
        rgb += t.rgb * t.a;
        a += t.a;
        sh_a += texel(local + o * fw + vec2<f32>(sun_dx, -0.07), cell).a;
    }
    if depth_occludes(in.position.xy - view.viewport.xy, above_ground_m) {
        discard;
    }
    if a >= 0.01 {
        let out_a = (a * 0.25) * kind_fade;
        if out_a < 0.01 {
            discard;
        }
        return vec4<f32>((rgb / a) * in.color.rgb * params.tint.rgb, out_a);
    }
    let sh_out = (sh_a * 0.25) * 0.28 * kind_fade;
    if sh_out < 0.01 {
        discard;
    }
    return vec4<f32>(SHADOW_RGB * in.color.rgb * params.tint.rgb, sh_out);
}
