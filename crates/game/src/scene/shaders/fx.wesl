// Fire, smoke and sparks. One premultiplied-alpha pass draws both: fire adds light, smoke covers.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::view_transformations::depth_ndc_to_view_z;
@if(DEPTH_PREPASS)
import bevy_pbr::prepass::utils::prepass_depth;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> params: vec4<f32>; // x: time

fn hash(p: vec2<f32>) -> f32 {
    var v = bitcast<vec2<u32>>(vec2<i32>(floor(p + 0.5)));
    v = v * 1664525u + 1013904223u;
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v = v ^ (v >> vec2(16u));
    v.x += v.y * 1664525u;
    return f32((v.x ^ (v.x >> 16u)) & 0xFFFFFFu) / 16777216.0;
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}

fn fbm(p0: vec2<f32>) -> f32 {
    var p = p0;
    var s = 0.0;
    var a = 0.5;
    for (var i = 0; i < 5; i += 1) {
        s += a * vnoise(p);
        p = mat2x2<f32>(1.6, 1.2, -1.2, 1.6) * p;
        a *= 0.5;
    }
    return s;
}

// Colour of burning gas: t of 0 is dark red, 1 is white hot.
fn fire_color(t: f32) -> vec3<f32> {
    return vec3(1.0, 0.0, 0.0) * smoothstep(0.0, 0.35, t)
        + vec3(0.0, 0.36, 0.0) * smoothstep(0.12, 0.75, t)
        + vec3(0.0, 0.34, 0.05) * smoothstep(0.55, 1.0, t)
        + vec3(0.0, 0.0, 0.35) * smoothstep(0.75, 1.15, t);
}

// Fire that flows along a line without a gap. Its colour holds other things: length, whether it is holy,
// how narrow it starts, and power.
fn ribbon(in: VertexOutput, seed: f32, kind: f32, p: vec2<f32>, fade: f32) -> vec4<f32> {
    let sprayed = kind >= 4.0;
    let wide = kind - select(3.0, 4.0, sprayed);
    let len = in.color.r;
    let u = in.uv.y * len;
    let v = p.x * wide * 1.4;
    let t = params.x * select(4.5, 8.0, sprayed);
    let warp = fbm(vec2(v * 2.4 + seed * 3.17, u * 1.5 - t));
    let n = fbm(vec2(v * 4.6 + seed, u * 2.6 - t * 1.6) + warp * 1.5);
    // Swells from its source on, and ends in tongues.
    var w = wide * mix(in.color.b, 1.0, pow(saturate(u / 2.4), 0.7));
    w *= sqrt(smoothstep(0.0, 0.7, len - u + (warp - 0.5) * 0.9));
    let r = abs(v) / max(w, 0.01) + (n - 0.5) * select(1.1, 1.0 * saturate(0.25 + u), sprayed);
    let body = smoothstep(1.05, 0.15, r);
    let density = saturate(body * 1.6 - (1.0 - in.color.a) * 1.15) * fade;
    let hot = saturate(0.20 + 1.0 * density - 0.60 * (n - 0.25));
    let warm = fire_color(hot);
    var glow = mix(warm, warm.bgr * vec3(0.7, 1.1, 1.0), in.color.g);
    // Right at the nozzle gas burns blue. Once it has broken off, it no longer starts out narrow.
    if sprayed && in.color.b < 0.14 {
        glow = mix(vec3(0.10, 0.28, 0.9), glow, smoothstep(0.05, 0.45, u));
    }
    return vec4(glow * hot * hot * params.y * density * 0.85, density * 0.5);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let seed = in.uv_b.x;
    let heat = in.uv_b.y;     // -1: mist, 0: smoke, up to 1: fire, 1.2: flake, 1.35: splash, 1.45: bubble, 1.7: halo, 2: spark, 2.5: lightning,
                              // from 3 and from 4: a ribbon of fire, plain or sprayed, and half its width
    // Fire has no light on it, so its colour says which kind it is: red for ordinary, green for holy.
    let holy = in.color.g * smoothstep(0.1, 0.7, heat);
    let p = in.uv * 2.0 - 1.0;
    let r = length(p);

    var fade = 1.0;
@if(DEPTH_PREPASS) {
    // Soften where the sprite cuts into solid geometry.
    let scene_z = -depth_ndc_to_view_z(prepass_depth(in.position, 0u));
    let this_z = -depth_ndc_to_view_z(in.position.z);
    fade = saturate((scene_z - this_z) / 0.18);
}

    if heat >= 2.9 {
        return ribbon(in, seed, heat, p, fade);
    }

    if heat >= 2.3 {
        // One piece of a line, soft to both sides.
        let core = exp(-p.x * p.x * 7.0) * smoothstep(1.0, 0.7, abs(p.y));
        return vec4(in.color.rgb * core, 0.0);
    }

    if heat >= 1.5 && heat < 1.9 {
        let soft = saturate(1.0 - r);
        return vec4(in.color.rgb * soft * soft * (0.3 + 0.7 * fade), 0.0);
    }

    if heat >= 1.5 {
        let core = exp(-r * r * 9.0) * in.color.a;
        return vec4(in.color.rgb * core, 0.0);
    }

    if heat >= 1.42 {
        // A bubble: its rim, and where the light from above shows on it.
        let rim = smoothstep(0.45, 0.92, r) * smoothstep(1.0, 0.93, r) * 0.60;
        let shine = smoothstep(0.30, 0.10, length(p - vec2(-0.32, -0.38))) + 0.35 * smoothstep(0.22, 0.08, length(p - vec2(0.34, 0.42)));
        let a = saturate(rim + shine + 0.07 * smoothstep(1.0, 0.95, r)) * in.color.a * fade;
        return vec4(in.color.rgb * a, a * 0.55);
    }

    if heat >= 1.3 {
        let ring = smoothstep(0.55, 0.80, r) * smoothstep(1.0, 0.85, r) * in.color.a;
        return vec4(in.color.rgb * ring, ring);
    }

    if heat >= 1.1 {
        let cover = smoothstep(1.0, 0.55, r) * in.color.a * fade;
        return vec4(in.color.rgb * cover, cover);
    }

    if heat < -0.5 {
        let thick = fbm(p * 1.6 + seed * 3.17 + vec2(params.x * 0.03, 0.0));
        let cover = smoothstep(1.0, 0.0, r + (thick - 0.5) * 0.9) * in.color.a * fade;
        return vec4(in.color.rgb * cover, cover);
    }

    let t = params.x;
    let warp = fbm(p * 1.3 + seed * 3.17 + vec2(0.0, -t * 0.35));
    let n = fbm(p * 1.9 + seed + warp * 1.4 + vec2(0.0, t * 0.55 * heat));
    // Eat into the puff from its thin parts as it ages, so it breaks up instead of just fading.
    let body = smoothstep(1.0, 0.15, r + (n - 0.5) * 1.1);
    let density = saturate(body * 1.6 - (1.0 - in.color.a) * 1.15) * fade;

    let hot = saturate(heat * (0.18 + 1.05 * density) - 0.55 * (n - 0.25));
    let warm = fire_color(hot);
    let glow = mix(warm, warm.bgr * vec3(0.7, 1.1, 1.0), holy) * pow(hot, 2.0) * params.y * density;
    // Smoke gets a hint of shape from a fake light above.
    let shade = 0.65 + 0.5 * saturate(0.5 - p.y * 0.6 + (n - 0.5));
    let smoke = in.color.rgb * shade * density * (1.0 - smoothstep(0.1, 0.7, heat));
    let cover = density * mix(0.85, 0.55, saturate(heat));
    return vec4(smoke * 0.85 + glow, cover);
}
