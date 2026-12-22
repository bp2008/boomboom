// Water: puddles with moving ripples on top of a normal material, or a whole pool of it.
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_functions::alpha_discard;

@if(PREPASS_PIPELINE)
import bevy_pbr::{
    prepass::io::{VertexOutput, FragmentOutput},
    deferred::functions::deferred_output,
};
@else
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct Wet {
    // x: time, y: puddle level (0 dry .. 1 flooded), z: ripple strength, below zero without the rings of drops, w: glow of the water in cd/m2
    params: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> wet: Wet;

// Integer hash. The usual sin() trick rounds differently on either side of a cell edge, which shows
// up as hard rectangles.
fn hash2(p: vec2<f32>) -> vec2<f32> {
    var v = bitcast<vec2<u32>>(vec2<i32>(floor(p + 0.5)));
    v = v * 1664525u + 1013904223u;
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v = v ^ (v >> vec2(16u));
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v = v ^ (v >> vec2(16u));
    return vec2<f32>(v & vec2(0xFFFFFFu)) / 16777216.0;
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash2(i).x;
    let b = hash2(i + vec2(1.0, 0.0)).x;
    let c = hash2(i + vec2(0.0, 1.0)).x;
    let d = hash2(i + vec2(1.0, 1.0)).x;
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm(p0: vec2<f32>) -> f32 {
    var p = p0;
    var s = 0.0;
    var a = 0.5;
    for (var i = 0; i < 4; i += 1) {
        s += a * vnoise(p);
        p = p * 2.03 + vec2(17.0, 9.0);
        a *= 0.5;
    }
    return s / 0.9375;
}

// Slope of the water: gentle swell plus rings from falling drops.
fn ripple_slope(p: vec2<f32>, t: f32) -> vec2<f32> {
    var g = vec2(0.0);
    g += vec2(1.0, 0.4) * cos(dot(p, vec2(5.1, 2.0)) + t * 1.3) * 0.010;
    g += vec2(-0.5, 1.0) * cos(dot(p, vec2(-3.2, 6.7)) + t * 1.7) * 0.010;
    g += vec2(0.8, -0.9) * cos(dot(p, vec2(9.0, -8.1)) - t * 2.3) * 0.006;
    if wet.params.z < 0.0 {
        return g;
    }
    for (var j = -1; j <= 1; j += 1) {
        for (var i = -1; i <= 1; i += 1) {
            let cell = floor(p) + vec2(f32(i), f32(j));
            let r = hash2(cell);
            let period = 2.5 + 3.0 * r.x;
            let clock = t / period + r.y * 7.0;
            let r2 = hash2(cell + floor(clock) * 31.0);
            let age = fract(clock) * period;
            let d = p - (cell + 0.2 + 0.6 * r2);
            let dist = length(d) + 1e-4;
            let x = dist - age * 0.55;
            let ring = sin(x * 38.0) * exp(-x * x * 90.0) * exp(-age * 1.7);
            g += d / dist * ring * 0.16;
        }
    }
    return g;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xz;

    // Water collects where the low-frequency noise is low. Slabs drain into the joints a little.
    let basin = fbm(p * 0.42 + vec2(3.1, 7.7));
    let level = wet.params.y;
    let water = smoothstep(0.02, -0.02, basin - level);
    let damp = smoothstep(0.16, 0.0, basin - level);

    let albedo = pbr.material.base_color.rgb;
    pbr.material.base_color = vec4(albedo * mix(1.0, 0.45, damp) * mix(1.0, 0.55, water), 1.0);
    pbr.material.perceptual_roughness = mix(mix(pbr.material.perceptual_roughness, 0.30, damp * 0.8), 0.03, water * water);
    // Real water reflects about 2% straight on. Raised here because the camera looks steeply down.
    pbr.material.reflectance = mix(pbr.material.reflectance, vec3(0.95), water);

    // On huge boards ripples are smaller than a pixel, and would only make patterns.
    let pixel = fwidth(p.x) + fwidth(p.y);
    let slope = ripple_slope(p, wet.params.x) * abs(wet.params.z) * smoothstep(0.2, 0.04, pixel);
    let surface = normalize(vec3(-slope.x, 1.0, -slope.y));
    // Level before it shines, or the edges of the slabs would glint through.
    pbr.N = normalize(mix(pbr.N, surface, max(sqrt(water), damp * 0.8)));
    pbr.clearcoat_N = pbr.N;

    // Pools are lit from below: a drifting web of bright lines, like light through moving water.
    if wet.params.w > 0.0 {
        let t = wet.params.x * 0.35;
        let q = p * 5.0 + slope * 6.0;
        let a = abs(vnoise(q + vec2(t, -t * 0.7)) - 0.5);
        let b = abs(vnoise(q * 1.3 + vec2(-t * 0.8, t) + 9.0) - 0.5);
        let web = pow(1.0 - saturate(min(a, b) * 9.0), 4.0);
        let light = vec3(0.004, 0.10, 0.34) + vec3(0.10, 0.75, 0.95) * web;
        pbr.material.emissive = vec4(light * wet.params.w, pbr.material.emissive.a);
    }

    var out: FragmentOutput;
@if(PREPASS_PIPELINE) {
    out = deferred_output(in, pbr);
} @else {
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
}
    return out;
}
