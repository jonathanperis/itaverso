// The tide's edge on the beaches (#61, src/tide.rs).
//
// One strip along every beach's OSM shoreline. uv.x is metres of ground landward of the OSM line
// (negative: seaward), uv.y the furthest the edge may climb there (the clamp, metres), and the
// normal's x the fade at a beach's ends. The edge sits `t.edge.x` metres landward (from the sea
// level), never past the clamp; its foam runs up and back by `t.edge.y` metres with phase
// `t.edge.w`. Output is premultiplied (blend: src + dst * (1 - src.a)). The layer is under the
// day / night layer, so the light tints it like the drawing.

import bevy_sprite_render::mesh2d::{vertex_output::VertexOutput, view_bindings::view};

struct TideParams {
    // x: edge (m landward of the OSM line, before the clamp); y: foam run-up (m); z: foam width
    // (m); w: run-up phase (radians)
    edge: vec4<f32>,
    // x: layer opacity (zoom fade); y: device pixel ratio
    look: vec4<f32>,
    // rgb: linear daylight tint; w: depth occlusion active (> 0.5)
    tint: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> t: TideParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var depth_tex: texture_2d<f32>;

// Width of the wet sand behind the edge, m (src/tide.rs WET_M).
const WET: f32 = 7.0;
// The strip's seaward end, m (src/tide.rs SEA_REACH_M): everything fades out before it.
const SEA_REACH: f32 = 66.0;
// Linear colours, picked from the drawing's palette: shallow turquoise water, wet and damp sand,
// foam.
const WATER: vec3<f32> = vec3<f32>(0.05, 0.45, 0.43);
const WET_SAND: vec3<f32> = vec3<f32>(0.42, 0.27, 0.11);
const DAMP_SAND: vec3<f32> = vec3<f32>(0.68, 0.47, 0.20);
const DRY_SAND: vec3<f32> = vec3<f32>(0.82, 0.60, 0.25);
const SHALLOW: vec3<f32> = vec3<f32>(0.26, 0.70, 0.66);
const FOAM: vec3<f32> = vec3<f32>(0.93, 0.95, 0.94);

fn to_byte(linear: f32) -> f32 {
    var s: f32;
    if linear <= 0.0031308 {
        s = linear * 12.92;
    } else {
        s = 1.055 * pow(linear, 1.0 / 2.4) - 0.055;
    }
    return round(clamp(s, 0.0, 1.0) * 255.0);
}

// Attenuate tide overlay where derived depth shows elevated rocks, kiosks, or seawalls (> 1 m above ground).
fn depth_protect(frag_xy: vec2<f32>) -> f32 {
    if t.tint.w < 0.5 {
        return 1.0;
    }
    let dims = vec2<f32>(textureDimensions(depth_tex));
    let p = vec2<i32>(frag_xy * dims / view.viewport.zw);
    let d = textureLoad(depth_tex, clamp(p, vec2<i32>(0), vec2<i32>(dims) - vec2<i32>(1)), 0);
    let b_byte = to_byte(d.b);
    if b_byte < 0.5 {
        return 1.0;
    }
    let q_s = to_byte(d.r) * 256.0 + to_byte(d.g);
    if q_s < 0.5 {
        return 1.0;
    }
    let surface_m = -32.0 + (q_s - 1.0) * 0.25;
    let ground_m = -32.0 + (b_byte - 1.0) * 1.0;
    return 1.0 - smoothstep(1.0, 2.2, surface_m - ground_m);
}

// a over b, premultiplied
fn over(a: vec4<f32>, b: vec4<f32>) -> vec4<f32> {
    return a + b * (1.0 - a.a);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let d = in.uv.x;
    let c = in.uv.y;
    let end = clamp(in.world_normal.x, 0.0, 1.0);
    // metres per screen pixel, for edges that stay one or two pixels soft at every zoom
    let aa = max(fwidth(d), 0.02);
    let wx = in.world_position.x;

    let still = min(t.edge.x, c);
    // the run-up varies along the shore, so the foam never moves as one straight line
    let along = wx * 0.0021 + 2.0 * sin(wx * 0.00053);
    let s = sin(t.edge.w - along);
    let edge = min(still + 0.5 * t.edge.y * s, c);
    // > 0: the dry side of the moving edge
    let x = d - edge;

    // shallow water over the sand a high tide covers, fading into the drawn sea seaward of the
    // OSM line, and a lighter rim of shallow water just seaward of the edge at any tide
    let wet_side = 1.0 - smoothstep(-aa, aa, x);
    let sea_fade = clamp(24.0 + 1.2 * max(still, 0.0), 24.0, SEA_REACH - 8.0);
    let wa = 0.55 * smoothstep(-aa, 2.5 + aa, -x) * smoothstep(-sea_fade, -0.4 * sea_fade, d);
    let ra = 0.28 * wet_side * (1.0 - smoothstep(0.0, 10.0, -x));
    let water = vec4<f32>(WATER * wa, wa);
    var col = over(vec4<f32>(SHALLOW * ra, ra), water);

    // sand: the drawn water (and surf) a low tide uncovers, more of it the further the tide is out,
    // and the wet band behind the edge. Wet at the water, damp behind it, and the drawing's dry
    // sand where the cover fades out, with faint ripples along the shore.
    let dry = 1.0 - wet_side;
    let out_by = smoothstep(0.0, 4.0, -still);
    let reach = clamp(-0.9 * still, 6.0, 30.0);
    let cover = dry * out_by * mix(0.95, 0.6, smoothstep(0.0, 0.6 * reach, d))
        * (1.0 - smoothstep(0.6 * reach, reach + 8.0, d));
    let wet = 0.38 * dry * (1.0 - smoothstep(0.0, WET, x));
    let sa = max(cover, wet);
    if sa > 0.0 {
        let ripple = 1.0 + 0.025 * sin(x * 1.3 + 3.0 * sin(wx * 0.007 + x * 0.21));
        let sand = mix(mix(WET_SAND, DAMP_SAND, smoothstep(0.0, 10.0, x)), DRY_SAND, smoothstep(6.0, 26.0, x)) * ripple;
        col = over(vec4<f32>(sand * sa, sa), col);
    }

    // foam at the edge (on its water side), broken up along the shore
    let fw = t.edge.z;
    let band = smoothstep(-fw - aa, -0.4 * fw, x) * (1.0 - smoothstep(-0.5 * aa, 0.6 + aa, x));
    if band > 0.0 {
        let breakup = 0.65 + 0.35 * sin(wx * 0.013 + 1.7 * sin(wx * 0.0041));
        let fa = 0.9 * band * breakup;
        col = over(vec4<f32>(FOAM * fa, fa), col);
    }

    let k0 = end * t.look.x * smoothstep(-SEA_REACH, -SEA_REACH + 6.0, d);
    if col.a * k0 < 0.002 {
        discard;
    }
    let protect = depth_protect(in.position.xy - view.viewport.xy);
    let k = k0 * protect;
    col = vec4<f32>(col.rgb * t.tint.rgb, col.a) * k;
    if col.a < 0.002 {
        discard;
    }
    return col;
}
