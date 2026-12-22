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

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let seed = in.uv_b.x;
    let heat = in.uv_b.y;     // 0: smoke, up to 1: fire, 1.2: flake, 2 and above: spark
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

    if heat >= 1.5 {
        let core = exp(-r * r * 9.0) * in.color.a;
        return vec4(in.color.rgb * core, 0.0);
    }

    if heat >= 1.1 {
        let cover = smoothstep(1.0, 0.55, r) * in.color.a * fade;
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
