// Living map tiles (#263): directional sun relighting, Night lightmaps (e/),
// neighbor-guarded foliage wind sway, rain ripples + wet-asphalt night reflections,
// water shimmer, and localized semantic hover highlight.

import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;

struct TileParams {
    // rgb: linear daylight tint; w: tile fade-in alpha (0..1)
    tint_alpha: vec4<f32>,
    // xy: aux sub-rect UV offset; z: aux UV scale; w: 1.0 if real aux bound else 0.0
    aux_uv: vec4<f32>,
    // xy: night sub-rect UV offset; z: night UV scale; w: 1.0 if real night bound else 0.0
    night_uv: vec4<f32>,
    // xyz: camera/tile-space sun unit vector L_cam; w: daytime sun factor (0..1)
    sun: vec4<f32>,
    // x: night_mix (0..1); y: rain_mm_h; z: wind_ms; w: wrapped clock s (0 = reduced motion)
    env: vec4<f32>,
    // xy: cursor world pos; z: hovered class (0..7, < 0 = inactive); w: quality (1 = std, 0 = low)
    hover: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> p: TileParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var color_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var color_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var aux_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var lightmap_tex: texture_2d<f32>;

fn read_aux(uv: vec2<f32>, aux_dims: vec2<f32>) -> vec4<f32> {
    let px = clamp(vec2<i32>(floor(clamp(uv, vec2<f32>(0.0), vec2<f32>(0.99999)) * aux_dims)), vec2<i32>(0), vec2<i32>(aux_dims) - vec2<i32>(1));
    return textureLoad(aux_tex, px, 0);
}

fn decode_cls(b_val: f32) -> u32 {
    return (u32(round(clamp(b_val, 0.0, 1.0) * 255.0)) >> 5u) & 7u;
}

fn hash2(c: vec2<i32>) -> f32 {
    let x = bitcast<u32>(c.x) * 374761393u + bitcast<u32>(c.y) * 668265263u;
    let h = ((x ^ (x >> 13u)) * 1274126177u);
    return f32((h ^ (h >> 16u)) & 0xffffu) / 65535.0;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let has_aux = p.aux_uv.w;
    let has_night = p.night_uv.w;
    let aux_on = has_aux > 0.5;

    var sample_uv = in.uv;
    var a_uv0 = vec2<f32>(0.0);
    var aux_dims = vec2<f32>(1.0);
    var aux_uv_per_w = vec2<f32>(0.0);
    var cls = 0u;
    var rough = 4.0 / 7.0;
    var puddle = 0u;
    var window_glass = 0u;
    var aux_rg = vec2<f32>(0.5);

    // Gate fwidth + aux texture reads on uniform `aux_on` so coarse/low-tier tiles skip them.
    if aux_on {
        aux_dims = vec2<f32>(textureDimensions(aux_tex));
        let raw_a_uv = in.uv * p.aux_uv.z + p.aux_uv.xy;
        a_uv0 = clamp(raw_a_uv, vec2<f32>(0.0), vec2<f32>(1.0));
        aux_uv_per_w = fwidth(raw_a_uv) / max(fwidth(in.world_position.xy), vec2<f32>(1e-4));
        var aux = read_aux(a_uv0, aux_dims);
        let cls0 = decode_cls(aux.b);

        // Neighbor-guarded foliage wind sway: shift UVs only inside foliage masks so edges never shear
        if cls0 == 3u && p.env.z > 1.5 && p.env.w > 0.0 {
            let w_m = in.world_position.xy * 0.25;
            let gust = smoothstep(1.5, 12.0, p.env.z);
            let phase = p.env.w * 2.1 + w_m.x * 0.23 + w_m.y * 0.19;
            let delta = vec2<f32>(sin(phase), cos(phase * 0.87) * 0.5) * (0.0020 * gust);
            let shifted_uv = clamp(in.uv + delta, vec2<f32>(0.001), vec2<f32>(0.999));
            let a_uv1 = clamp(shifted_uv * p.aux_uv.z + p.aux_uv.xy, vec2<f32>(0.0), vec2<f32>(1.0));
            let aux1 = read_aux(a_uv1, aux_dims);
            if decode_cls(aux1.b) == 3u {
                sample_uv = shifted_uv;
                aux = aux1;
            }
        }

        let b_u = u32(round(clamp(aux.b, 0.0, 1.0) * 255.0));
        cls = (b_u >> 5u) & 7u;
        rough = f32((b_u >> 2u) & 7u) / 7.0;
        puddle = (b_u >> 1u) & 1u;
        window_glass = b_u & 1u;
        aux_rg = aux.rg;
    }

    let c = textureSampleLevel(color_tex, color_sampler, sample_uv, 0.0);

    // 1. Directional sun relighting + low-sun window glint
    var rgb = c.rgb;
    let sun_factor = clamp(p.sun.w, 0.0, 1.0);
    if aux_on && sun_factor > 0.005 {
        let nxy = aux_rg * 2.0 - 1.0;
        let n = normalize(vec3<f32>(nxy, sqrt(max(1.0 - dot(nxy, nxy), 0.06))));
        let tilt = clamp(1.0 + dot(n.xy, p.sun.xy) * (0.42 - 0.18 * rough) * sun_factor, 0.82, 1.18);
        rgb *= tilt;
        if window_glass == 1u {
            let half_v = normalize(p.sun.xyz + vec3<f32>(0.0, 0.0, 1.0));
            let ndh = max(dot(n, half_v), 0.0);
            let x2 = ndh * ndh;
            let x4 = x2 * x2;
            let x8 = x4 * x4;
            let x16 = x8 * x8;
            let spec = (x16 * x2) * sun_factor;
            rgb += vec3<f32>(0.22, 0.18, 0.12) * spec;
        }
    }

    // 2. Subtle sunlit water glints on ocean/estuary pixels when animated
    let clock = p.env.w;
    if has_aux > 0.5 && cls == 1u && clock > 0.0 {
        // Feather smoothly near aux/ coverage or shoreline edges on standard tier
        var water_cov = 1.0;
        if p.hover.w > 0.5 {
            let edge_step = min(aux_uv_per_w * 16.0, vec2<f32>(4.0) / aux_dims);
            let c_l = select(0.0, 1.0, decode_cls(read_aux(a_uv0 - vec2<f32>(edge_step.x, 0.0), aux_dims).b) == 1u);
            let c_r = select(0.0, 1.0, decode_cls(read_aux(a_uv0 + vec2<f32>(edge_step.x, 0.0), aux_dims).b) == 1u);
            let c_u = select(0.0, 1.0, decode_cls(read_aux(a_uv0 - vec2<f32>(0.0, edge_step.y), aux_dims).b) == 1u);
            let c_d = select(0.0, 1.0, decode_cls(read_aux(a_uv0 + vec2<f32>(0.0, edge_step.y), aux_dims).b) == 1u);
            water_cov = (c_l + c_r + c_u + c_d) * 0.25;
        }

        let w_m = in.world_position.xy * 0.25;
        let g1 = sin(w_m.x * 0.29 + w_m.y * 0.88 + clock * 1.15);
        let g2 = sin(w_m.x * -0.37 + w_m.y * 0.94 - clock * 0.95 + 1.7);
        let g3 = sin(w_m.x * 0.14 - w_m.y * 0.21 + clock * 0.42);
        let crest = max(g1, 0.0) * max(g2, 0.0) * (0.55 + 0.45 * g3);
        let glint = smoothstep(0.45, 0.95, crest);
        let strength = (0.016 * sun_factor + 0.004) * water_cov;
        rgb += vec3<f32>(1.0, 0.98, 0.90) * (glint * strength);
    }

    // 3. Rain surface darkening and analytical expanding rings on puddles / water
    let wet = smoothstep(0.05, 1.5, p.env.y) * has_aux;
    if wet > 0.005 {
        if cls == 0u || cls == 2u {
            let dark = select(0.76, 0.72, cls == 0u);
            rgb *= mix(1.0, dark, wet);
        }
        if (cls == 1u || puddle == 1u) && clock > 0.0 {
            let grid = in.world_position.xy * 0.11;
            let cell = vec2<i32>(floor(grid));
            let seed = hash2(cell);
            let age = fract(clock * 0.85 + seed);
            let center = vec2<f32>(hash2(cell + vec2<i32>(7, 13)), hash2(cell + vec2<i32>(19, 3)));
            let d = length(fract(grid) - center);
            let u = (d - age * 0.45) * 18.0;
            let ring = exp(-(u * u)) * (1.0 - age);
            rgb += vec3<f32>(ring * wet * 0.10);
        }
    }

    // 4. Unified Daylight grade (no separate LIGHT_Z pass)
    rgb *= p.tint_alpha.rgb;

    // 5. Shadow-safe NB3 Night lightmap (e/) + window twinkle + vertically-streaked wet reflections
    let night_mix = clamp(p.env.x, 0.0, 1.0);
    if has_night > 0.5 && night_mix > 0.01 {
        let n_uv = clamp(in.uv * p.night_uv.z + p.night_uv.xy, vec2<f32>(0.0), vec2<f32>(1.0));
        let e_rgb = textureSampleLevel(lightmap_tex, color_sampler, n_uv, 0.0).rgb;
        var twinkle = 1.0;
        if window_glass == 1u && clock > 0.0 {
            twinkle = 0.88 + 0.12 * sin(clock * 2.1 + floor(in.world_position.x * 0.12) * 1.7 + floor(in.world_position.y * 0.12) * 2.9);
        }
        rgb += e_rgb * (1.45 * night_mix * twinkle);

        if wet > 0.005 && cls == 0u && (puddle == 1u || rough < 0.65) {
            let step_v = 0.010 * p.night_uv.z;
            let refl1 = textureSampleLevel(lightmap_tex, color_sampler, clamp(n_uv - vec2<f32>(0.0, step_v), vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb;
            var refl = refl1;
            if p.hover.w > 0.5 {
                let refl2 = textureSampleLevel(lightmap_tex, color_sampler, clamp(n_uv - vec2<f32>(0.0, 2.0 * step_v), vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb;
                let refl3 = textureSampleLevel(lightmap_tex, color_sampler, clamp(n_uv - vec2<f32>(0.0, 3.0 * step_v), vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb;
                refl = refl1 * 0.5 + refl2 * 0.3 + refl3 * 0.2;
            }
            let puddle_gain = select(0.28, 0.55, puddle == 1u);
            rgb += refl * (wet * night_mix * puddle_gain);
        }
    }

    // 6. Localized semantic cursor hover highlight (subtle feedback, zero change when cursor off-map)
    if has_aux > 0.5 && p.hover.z >= 0.0 {
        let h_cls = u32(p.hover.z + 0.5);
        if cls == h_cls {
            let dist = distance(in.world_position.xy, p.hover.xy);
            if dist < 120.0 {
                rgb *= 1.0 + 0.06 * (1.0 - smoothstep(20.0, 120.0, dist));
            }
        }
    }

    return vec4<f32>(rgb, c.a * p.tint_alpha.w);
}
