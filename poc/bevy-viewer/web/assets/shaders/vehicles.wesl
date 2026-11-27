// Moving sprites with depth occlusion (issue #10).
//
// Per vertex: uv into the sprite atlas, COLOR.rgb = tint, COLOR.a = the sprite's
// normalised isometric ground depth (u + v) / 8192, or < 0 for "never occluded".
//
// `depth_tex` is an off-screen copy of the screen made from the per-tile depth
// textures: R = depth high byte, G = low byte, B = 255 where a building is.
// It is an sRGB texture (so the 8-bit values survive Bevy's sRGB main pass
// unchanged), so we re-encode to recover the exact bytes.

import bevy_sprite_render::mesh2d::{vertex_output::VertexOutput, view_bindings::view};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var atlas: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var atlas_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var depth_tex: texture_2d<f32>;

fn to_byte(linear: f32) -> f32 {
    var s: f32;
    if linear <= 0.0031308 {
        s = linear * 12.92;
    } else {
        s = 1.055 * pow(linear, 1.0 / 2.4) - 0.055;
    }
    return round(clamp(s, 0.0, 1.0) * 255.0);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let texel = textureSample(atlas, atlas_sampler, in.uv);
    let sprite_depth = in.color.a;

    if sprite_depth >= 0.0 {
        let dims = vec2<f32>(textureDimensions(depth_tex));
        let frag = in.position.xy - view.viewport.xy;
        let p = vec2<i32>(frag * dims / view.viewport.zw);
        let d = textureLoad(depth_tex, clamp(p, vec2<i32>(0), vec2<i32>(dims) - vec2<i32>(1)), 0);
        if d.b > 0.5 {
            let key = to_byte(d.r) * 256.0 + to_byte(d.g);
            let occluder = (key - 1.0) / 65534.0;
            // ~4 ground units of slack against quantisation
            if occluder > sprite_depth + 0.0005 {
                discard;
            }
        }
    }

    if texel.a < 0.02 {
        discard;
    }
    return vec4<f32>(texel.rgb * in.color.rgb, texel.a);
}
