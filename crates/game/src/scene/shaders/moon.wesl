// The night sky above the spooky woods: clouds without a gap, but for a moment, when the full moon shows.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;

// x: time, y: how much of the moon is uncovered, from 0 to 1, z: how light the day is
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> params: vec4<f32>;
// Where the moon is.
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> moon: vec4<f32>;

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
    for (var i = 0; i < 6; i += 1) {
        s += a * vnoise(p);
        p = mat2x2<f32>(1.6, 1.2, -1.2, 1.6) * p;
        a *= 0.5;
    }
    return s;
}

// How high the tops of the trees reach in this direction.
fn trees(x: f32, seed: f32) -> f32 {
    var high = 0.0;
    for (var k = 0; k < 3; k += 1) {
        let f = 9.0 + 6.5 * f32(k);
        let i = floor(x * f + seed);
        for (var j = -1.0; j <= 1.0; j += 1.0) {
            let at = i + j + 0.5 + 0.5 * (hash(vec2(i + j, seed)) - 0.5);
            let top = 0.10 + 0.10 * hash(vec2(i + j, seed + 7.0)) - 0.012 * f32(k);
            let off = abs(x * f + seed - at) / f;
            // Fir trees: steps that get wider to the ground.
            let ragged = 0.010 * abs(fract((top - off * 3.0) * 44.0) - 0.5);
            high = max(high, top - off * 4.2 + ragged);
        }
    }
    return high;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dir = normalize(in.world_position.xyz - view.world_position);
    let t = params.x;
    let on = dir.xy / max(-dir.z, 0.05);
    let off = on - moon.xy;
    let d = length(off);
    let shown = params.y;

    // --- Clouds, that drift to the right and change slowly ---
    let p = vec2(on.x * 2.1, on.y * 3.4) - vec2(t * 0.115, 0.0);
    let warp = vec2(fbm(p + vec2(3.1, t * 0.03)), fbm(p + vec2(7.7, 1.3 - t * 0.02)));
    let n = fbm(p * 1.3 + warp * 1.9);
    let wisps = fbm(p * 3.1 + warp * 2.5 - vec2(t * 0.08, 0.0));
    // The gap has no clear edge, as it is one between clouds.
    let ragged = 0.5 + 1.0 * saturate((n - 0.30) * 2.4) + 0.5 * (wisps - 0.45);
    let gap = shown * exp(-pow(d * ragged / 0.15, 2.0));
    // Wisps keep passing in front of it.
    let dense = saturate(0.66 + 1.1 * (n - 0.35) + 0.25 * wisps - gap * (1.10 - 0.95 * wisps * wisps));

    // --- The moon ---
    let r = moon.z;
    let q = off / r;
    let disc = smoothstep(1.03, 0.97, length(q));
    let seas = smoothstep(0.42, 0.62, fbm(q * 1.7 + vec2(11.3, 4.1)));
    let craters = fbm(q * 7.0 + vec2(2.0, 9.0));
    let edge = sqrt(saturate(1.0 - dot(q, q)));
    let face = vec3(1.0, 0.96, 0.86) * (0.62 + 0.38 * edge) * (1.0 - 0.52 * seas) * (0.86 + 0.28 * craters);

    // --- Its light in the clouds ---
    let near = exp(-d * 5.0) * 0.55 + exp(-d * 15.0) * 1.5;
    let glow = near * (0.10 + 0.90 * shown);
    // Thin edges of clouds are the brightest.
    let silver = dense * (1.25 - dense);
    var c = vec3(0.010, 0.013, 0.020) * (0.5 + 1.3 * n) + vec3(0.35, 0.38, 0.42) * params.z * (0.4 + 0.8 * n);
    c += vec3(0.62, 0.72, 0.92) * glow * (0.10 + 1.6 * silver * (0.35 + 0.9 * wisps));
    let through = pow(1.0 - dense, 1.6);
    c = c + face * disc * through * 1.75 * shown;

    // --- Mist over the woods ---
    let height = on.y;
    let mist = smoothstep(0.34, 0.10, height) * (0.5 + 0.5 * wisps);
    c = mix(c, vec3(0.030, 0.036, 0.048) * (0.7 + 1.6 * glow + 6.0 * params.z), 0.75 * mist);
    for (var k = 0.0; k < 2.0; k += 1.0) {
        let tops = trees(on.x * (1.0 - 0.25 * k) + 3.0 * k, 31.0 + 17.0 * k) * (1.12 - 0.22 * k) + 0.030 + 0.012 * vnoise(vec2(on.x * 22.0 + 9.0 * k, 3.0));
        let shade = vec3(0.0065, 0.0075, 0.0095) * (1.0 - k) * (1.0 + 2.0 * glow) + vec3(0.03) * params.z;
        c = mix(c, shade, smoothstep(0.003, -0.003, height - tops));
    }
    // Down to where the ground begins, everything is black.
    return vec4(c * smoothstep(-0.10, 0.06, height), 1.0);
}
