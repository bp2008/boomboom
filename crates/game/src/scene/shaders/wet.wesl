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
    // For the sea, yzw are its colour where it is shallow, and for clouds, that of what one sees between them. Otherwise:
    // x: time, y: puddle level (0 dry .. 1 flooded), z: ripple strength, below zero without the rings of drops, w: glow of the water in cd/m2
    params: vec4<f32>,
    // x: what else it is (0 nothing, 1 a dance floor, 2 the lights far below it, 3 glittering snow, 4 the sea, 5 lava, 6 light through waves far above,
    // 7 clouds far below, 8 the same in a storm that one flies through), y: strength of that,
    // z: how wet everything is from rain, w: how much snow has settled on it, both from 0 to 1
    look: vec4<f32>,
    // xy: half the size of the board, z: 1 if there is a map of it
    board: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> wet: Wet;
// Red: water that has been spilt, green: how upset the water in a well is. For the sea and for lava, red: how close
// the shore is, green: whether it flows.
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var flood_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var flood_sampler: sampler;

fn flood_at(p: vec2<f32>) -> vec2<f32> {
    if wet.board.z < 0.5 || any(abs(p) > wet.board.xy) {
        return vec2(0.0);
    }
    return textureSampleLevel(flood_map, flood_sampler, p / wet.board.xy * 0.5 + 0.5, 0.0).rg;
}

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

// Lines of light, like through moving water.
fn web_of_light(q: vec2<f32>, t: f32) -> f32 {
    let a = abs(vnoise(q + vec2(t, -t * 0.7)) - 0.5);
    let b = abs(vnoise(q * 1.3 + vec2(-t * 0.8, t) + 9.0) - 0.5);
    return pow(1.0 - saturate(min(a, b) * 7.0), 3.0);
}

// Looks down into a well: tiles on its walls and its floor, and a lamp down there. The surface bends
// what is seen, and the water swallows red first.
fn well(p: vec2<f32>, V: vec3<f32>, N: vec3<f32>, t: f32, pixel: f32) -> vec3<f32> {
    let half = 0.335;
    let depth = 0.62;
    let cell = floor(p + 0.5);
    let start = p - cell;
    let d = refract(-V, N, 0.75);
    let to_walls = (vec2(half) - sign(d.xz) * start) / max(abs(d.xz), vec2(1e-4));
    let to_floor = depth / max(-d.y, 0.05);
    let far = max(min(min(to_walls.x, to_walls.y), to_floor), 0.0);
    let hit = vec3(start.x, 0.0, start.y) + d * far;
    var uv = hit.xz;
    var side = 1.0;
    if to_floor > min(to_walls.x, to_walls.y) {
        uv = select(vec2(hit.x, hit.y), vec2(hit.z, hit.y), to_walls.x < to_walls.y);
        side = 0.75;
    }
    let q = uv * 11.0;
    let f = abs(fract(q) - 0.5);
    // On huge boards the joints are smaller than a pixel.
    let joint = mix(smoothstep(0.5, 0.40, max(f.x, f.y)), 0.8, smoothstep(0.02, 0.06, pixel));
    let r = hash2(floor(q) + cell * 13.0);
    let tile = mix(vec3(0.05, 0.34, 0.42), vec3(0.16, 0.70, 0.72), r.x * r.x) * (0.22 + 0.78 * joint) * side;
    let away = length(hit - vec3(0.0, -depth, 0.0));
    let lamp = 0.10 + 1.45 * exp(-away * 4.2);
    let web = web_of_light(cell * 3.7 + hit.xz * 6.5 + hit.y * 2.0, t * 0.35);
    let through = exp(-far * vec3(2.6, 0.75, 0.35));
    let haze = vec3(0.0, 0.055, 0.13) * (1.0 - exp(-far * 1.6));
    return tile * (lamp + web * (0.35 + 1.1 * lamp)) * through + haze;
}

// Any colour of the rainbow, softly.
fn hue(h: f32) -> vec3<f32> {
    return 0.5 + 0.5 * cos(6.28318 * (h + vec3(0.0, 0.33, 0.67)));
}

// Tiles of light that change with the beat, and the spots of the mirror balls that wander over them.
fn dance_floor(p: vec2<f32>, t: f32) -> vec3<f32> {
    let cell = floor(p + 0.5);
    let q = abs(p - cell);
    let edge = max(q.x, q.y);
    let beat = t * 2.0;
    let r = hash2(cell + floor(beat * 0.5) * 17.0);
    let old = hash2(cell + (floor(beat * 0.5) - 1.0) * 17.0);
    let change = smoothstep(0.0, 0.35, fract(beat * 0.5));
    // Mostly the blues and purples of the original, so that fire stands out.
    let wave = 0.62 + 0.16 * sin(length(cell) * 0.5 - t * 1.1) + 0.10 * (mix(old.y, r.y, change) - 0.5);
    let bright = 0.10 + 0.55 * pow(mix(old.x, r.x, change), 3.0) + 0.10 * exp(-3.0 * fract(beat));
    let glass = smoothstep(0.47, 0.42, edge) * (0.65 + 0.35 * smoothstep(0.0, 0.45, edge));
    let frame = smoothstep(0.455, 0.475, edge) * smoothstep(0.5, 0.49, edge) * 0.35;
    var light = hue(1.0 - wave) * (bright * glass + frame);

    let angle = t * 0.13;
    let turned = mat2x2<f32>(cos(angle), sin(angle), -sin(angle), cos(angle)) * p * 1.15;
    let spot = turned - floor(turned) - 0.5;
    let which = hash2(floor(turned));
    let place = (which - 0.5) * 0.5;
    light += hue(which.x + t * 0.05) * smoothstep(0.10, 0.03, length(spot - place)) * 0.55 * step(0.45, which.y);
    return light;
}

// The drifting colours that the original has behind this level.
fn far_lights(p: vec2<f32>, t: f32) -> vec3<f32> {
    let q = p * 0.09;
    let a = fbm(q + vec2(t * 0.02, -t * 0.015));
    let b = fbm(q * 1.7 + a * 1.5 + vec2(-t * 0.02, t * 0.01) + 5.0);
    let light = mix(vec3(0.02, 0.03, 0.22), vec3(0.20, 0.03, 0.26), smoothstep(0.35, 0.65, a));
    return mix(light, vec3(0.01, 0.17, 0.20), smoothstep(0.5, 0.75, b));
}

struct Liquid {
    color: vec3<f32>,
    light: vec3<f32>,
    slope: vec2<f32>,
    roughness: f32,
}

// Waves that run up the shore with foam on them. `deep` is its colour far out.
fn sea(p: vec2<f32>, t: f32, map: vec2<f32>, deep: vec3<f32>, shallow: vec3<f32>, wild: f32, pixel: f32) -> Liquid {
    let q = p - vec2(0.0, 1.5) * t * map.g;
    let away = (1.0 - map.r) * 2.5;
    let calm = smoothstep(0.25, 0.05, pixel);
    // Two sheets of noise that slide over each other never look like a pattern.
    let e = 0.06;
    let a = q * 1.25 + vec2(t * 0.21, t * 0.13);
    let b = q * 2.70 + vec2(-t * 0.27, t * 0.19) + 7.0;
    let here = vec2(vnoise(a), vnoise(b));
    let bump = vec2(vnoise(a + vec2(e, 0.0)) - here.x, vnoise(a + vec2(0.0, e)) - here.x) + 0.55 * vec2(vnoise(b + vec2(e, 0.0)) - here.y, vnoise(b + vec2(0.0, e)) - here.y);
    let swell = vec2(0.7, 0.4) * cos(dot(p, vec2(0.9, 0.5)) + t * 0.9) + vec2(-0.3, 0.8) * cos(dot(p, vec2(-0.45, 1.1)) + t * 1.15);
    var out: Liquid;
    out.slope = (bump / e * 0.17 + swell * 0.05) * wild * calm;

    let ragged = vnoise(q * 3.1 + 3.0);
    // Foam is like lace: thin lines around holes.
    let lace = q * 2.3 + vec2(ragged, here.x) * 0.9;
    let holes = abs(vnoise(lace + vec2(t * 0.10, 0.0)) - 0.5) + 0.55 * abs(vnoise(lace * 2.7 - vec2(0.0, t * 0.13)) - 0.5);
    let fine = 1.0 - smoothstep(0.04, 0.34, holes);
    let wash = 0.10 + 0.09 * sin(t * 0.9 + ragged * 5.0);
    // Rivers have less of it at their banks.
    var foam = smoothstep(wash + 0.16, wash, away) * (0.55 + 0.45 * fine) * (1.0 - 0.65 * map.g);
    // Lines of it that come in, one after the other.
    let line = sin(away * 6.5 + t * 1.3 * (1.0 - map.g) + ragged * 3.2 + p.x * 0.4);
    foam += smoothstep(0.80, 0.97, line) * smoothstep(1.5, 0.3, away) * smoothstep(0.35, 0.65, fine) * 0.8;
    // In a river it is drawn out into streaks.
    let streak = vnoise(vec2(p.x * 5.0 + ragged * 0.8, (p.y - t * 2.1) * 0.9));
    foam += map.g * smoothstep(0.70, 0.86, streak) * 0.55;
    // And caps far out when it is wild.
    let cap = fbm(q * 0.75 + vec2(t * 0.16, t * 0.05));
    foam += smoothstep(0.76 - 0.08 * wild, 0.92 - 0.08 * wild, cap) * fine * 0.55 * smoothstep(0.6, 1.6, wild);
    foam = saturate(foam);

    let near = smoothstep(2.3, 0.0, away);
    let web = web_of_light(q * 2.1, t * 0.30) * near * calm;
    let hill = 0.80 + 0.40 * here.x;
    out.color = mix(deep * hill, shallow * (0.85 + 0.30 * here.y) + shallow * web * 0.9, near * near);
    out.color = mix(out.color, vec3(0.86, 0.91, 0.92), foam * 0.9);
    out.roughness = mix(0.07, 0.75, foam);
    out.light = vec3(0.0);
    return out;
}

// Plates of crust that drift, with fire in between.
fn lava(p: vec2<f32>, t: f32, map: vec2<f32>, pixel: f32) -> Liquid {
    let q = p - vec2(0.0, 0.42) * t * map.g + vec2(t * 0.03, 0.0);
    let bend = vec2(vnoise(q * 0.9 + t * 0.06), vnoise(q * 0.9 + 11.0 - t * 0.05)) - 0.5;
    let r = q * 0.95 + bend * 1.6;
    let seam = abs(fbm(r) - 0.5);
    let small = abs(vnoise(r * 4.3 + 5.0) - 0.5);
    let bank = map.r;
    // Open places, which come and go.
    let pool = smoothstep(0.60, 0.84, fbm(q * 0.42 + vec2(0.0, t * 0.025)) + 0.10 * sin(t * 0.35 + p.x * 0.3));
    var heat = 1.0 - smoothstep(0.0, 0.060, seam);
    heat = max(heat, (1.0 - smoothstep(0.0, 0.10, small)) * 0.42);
    heat = max(heat, pool * (0.72 + 0.28 * vnoise(r * 2.6 + t * 0.2)));
    // It is coldest where it touches rock, but glows right along the edge.
    heat = max(heat * (1.0 - 0.45 * smoothstep(0.55, 0.95, bank)), smoothstep(0.90, 0.98, bank) * 0.55);
    heat = saturate(heat + 0.07);
    var out: Liquid;
    out.light = mix(vec3(0.16, 0.008, 0.0), mix(vec3(1.0, 0.15, 0.012), vec3(1.0, 0.52, 0.12), smoothstep(0.55, 1.0, heat)), smoothstep(0.05, 0.6, heat)) * heat * heat;
    out.color = mix(vec3(0.030, 0.022, 0.022), vec3(0.10, 0.02, 0.01), heat);
    out.slope = bend * 0.25 + (vec2(small, seam) - 0.25) * 0.5 * smoothstep(0.2, 0.05, pixel);
    out.roughness = 0.62;
    return out;
}

// How high clouds are, from 0 to 1: heaps on top of heaps, which swell slowly.
fn heaps(p: vec2<f32>, t: f32) -> f32 {
    let bend = vec2(vnoise(p * 0.55 + t * 0.05), vnoise(p * 0.55 + 23.0 - t * 0.04)) - 0.5;
    let q = p + bend * 1.5;
    // Round on top, and with sharp folds in between.
    var heap = 0.0;
    var size = 0.50;
    var r = q;
    for (var k = 0; k < 5; k += 1) {
        let puff = abs(vnoise(r + t * 0.02 * f32(k)) * 2.0 - 1.0);
        heap += size * (1.0 - puff * puff);
        r = mat2x2<f32>(1.6, 1.2, -1.2, 1.6) * r + 5.3;
        size *= 0.52;
    }
    let where_any = smoothstep(0.30, 0.66, fbm(p * 0.45 + 3.0));
    return where_any * (0.25 + 0.75 * saturate(heap * 1.02));
}

// A sea of clouds in the light of a low sun, with holes in it, and what is deeper down moves less. `lit` is the colour
// of those that are lit.
fn clouds(p: vec2<f32>, V: vec3<f32>, t: f32, lit: vec3<f32>, gap: vec3<f32>, is_storm: bool) -> vec3<f32> {
    let speed = select(vec2(0.05, 0.012), vec2(1.15, 0.05), is_storm);
    let down = V.xz / max(V.y, 0.3);
    var light = gap;
    for (var layer = 0; layer < 2; layer += 1) {
        let near = f32(layer);
        // The lower ones are further away, and hazy.
        let q = (p - down * (1.0 - near) * 7.0) * mix(0.16, 0.21, near) + speed * t * mix(0.55, 1.0, near) + near * 31.0;
        let h = heaps(q, t);
        let sunward = vec2(-0.75, -0.66);
        let slope = h - heaps(q + sunward * 0.10, t);
        let shine = saturate(0.42 + slope * 3.4 + (h - 0.5) * 0.9);
        let shade = mix(lit * 0.50, gap, 0.50);
        let cloud = mix(mix(shade, lit, shine), gap, 0.45 * (1.0 - near));
        light = mix(light, cloud, smoothstep(0.24, 0.46, h));
    }
    if is_storm {
        // Lightning somewhere in them.
        for (var k = 0; k < 2; k += 1) {
            let beat = t * 0.45 + f32(k) * 0.37;
            let r = hash2(vec2(floor(beat), f32(k) * 7.0));
            let age = fract(beat);
            let flash = exp(-age * 16.0) + 0.7 * exp(-abs(age - 0.16) * 40.0);
            let away = length(p - (r - 0.5) * vec2(46.0, 30.0));
            light += vec3(0.55, 0.70, 1.0) * flash * exp(-away * 0.16) * (0.35 + 1.5 * heaps(p * 0.15 + speed * t + 31.0, t)) * step(0.35, r.y);
        }
    }
    return light;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xz;

    if wet.look.x > 3.5 && wet.look.x < 5.5 {
        let map = flood_at(p);
        let wide = fwidth(p.x) + fwidth(p.y);
        var liquid: Liquid;
        if wet.look.x < 4.5 {
            liquid = sea(p, wet.params.x, map, pbr.material.base_color.rgb, abs(wet.params.yzw), wet.look.y, wide);
            pbr.material.reflectance = vec3(0.62);
        } else {
            liquid = lava(p, wet.params.x, map, wide);
            pbr.material.emissive = vec4(liquid.light * wet.look.y, pbr.material.emissive.a);
        }
        pbr.material.base_color = vec4(liquid.color, 1.0);
        pbr.material.perceptual_roughness = liquid.roughness;
        pbr.N = normalize(vec3(-liquid.slope.x, 1.0, -liquid.slope.y));
        pbr.clearcoat_N = pbr.N;
        var out: FragmentOutput;
@if(PREPASS_PIPELINE) {
        out = deferred_output(in, pbr);
} @else {
        out.color = apply_pbr_lighting(pbr);
        out.color = main_pass_post_lighting_processing(pbr, out.color);
}
        return out;
    }

    if wet.look.x > 6.5 {
        // Nothing casts a shadow on what is so far away.
        let light = clouds(p, pbr.V, wet.params.x, pbr.material.base_color.rgb, wet.params.yzw, wet.look.x > 7.5);
        pbr.material.emissive = vec4(light * wet.look.y, pbr.material.emissive.a);
        pbr.material.base_color = vec4(0.0, 0.0, 0.0, 1.0);
        pbr.material.reflectance = vec3(0.0);
        pbr.material.perceptual_roughness = 1.0;
        var out: FragmentOutput;
@if(PREPASS_PIPELINE) {
        out = deferred_output(in, pbr);
} @else {
        out.color = apply_pbr_lighting(pbr);
        out.color = main_pass_post_lighting_processing(pbr, out.color);
}
        return out;
    }

    // Water collects where the low-frequency noise is low. Slabs drain into the joints a little.
    let spilt = flood_at(p);
    let level = wet.params.y + spilt.x * 0.40;
    var water = 0.0;
    var damp = 0.0;
    if level > 0.0 {
        let basin = fbm(p * 0.42 + vec2(3.1, 7.7));
        water = smoothstep(0.02, -0.02, basin - level);
        damp = smoothstep(0.16, 0.0, basin - level);
    }

    // What rain falls on shines, and water runs off it.
    let soaked = wet.look.z;
    let upward = pbr.N.y;
    let gloss = max(damp, soaked * 0.9);
    damp = max(damp, soaked * 0.45);

    let albedo = pbr.material.base_color.rgb;
    pbr.material.base_color = vec4(albedo * mix(1.0, 0.45, damp) * mix(1.0, mix(0.55, 0.25, soaked), water), 1.0);
    pbr.material.perceptual_roughness = mix(mix(pbr.material.perceptual_roughness, 0.30, gloss * 0.8), 0.03, water * water);
    // Real water reflects about 2% straight on. Raised here because the camera looks steeply down.
    // Less under clouds, which would turn it all grey.
    pbr.material.reflectance = mix(pbr.material.reflectance, vec3(mix(0.95, 0.68, soaked)), water);

    // On huge boards ripples are smaller than a pixel, and would only make patterns.
    let pixel = fwidth(p.x) + fwidth(p.y);
    var slope = vec2(0.0);
    if level > 0.0 {
        // More drops in the rain.
        let many = 1.0 + 1.4 * soaked;
        slope = ripple_slope(p * many, wet.params.x * many) * abs(wet.params.z) * smoothstep(0.2, 0.04, pixel);
        // Waves of a well that has been hit.
        let shaken = p * 21.0 + wet.params.x * vec2(9.0, -7.0);
        slope = slope * (1.0 + 3.0 * spilt.y) + vec2(cos(shaken.x), sin(shaken.y)) * spilt.y * 0.16;
        let surface = normalize(vec3(-slope.x, 1.0, -slope.y));
        // Level before it shines, or the edges of the slabs would glint through.
        pbr.N = normalize(mix(pbr.N, surface, max(sqrt(water), damp * 0.8)));
        pbr.clearcoat_N = pbr.N;
    }

    // Snow stays on what faces up, in patches at first.
    let snow = wet.look.w;
    if snow > 0.0 {
        let patches = fbm(p * 1.3 + in.world_position.y * 1.3) * 0.86 + vnoise(p * 9.0) * 0.14;
        let cover = smoothstep(0.94 - snow, 1.26 - snow, patches + 0.1) * smoothstep(0.35, 0.75, upward);
        pbr.material.base_color = vec4(mix(pbr.material.base_color.rgb, vec3(0.80, 0.85, 0.93), cover), 1.0);
        pbr.material.perceptual_roughness = mix(pbr.material.perceptual_roughness, 0.85, cover);
        pbr.material.metallic *= 1.0 - cover;
    }

    if wet.params.w > 0.0 {
        let light = well(p, pbr.V, normalize(vec3(-slope.x, 1.0, -slope.y)), wet.params.x, pixel);
        pbr.material.emissive = vec4(light * wet.params.w, pbr.material.emissive.a);
    }

    let look = u32(wet.look.x);
    if look == 1u {
        pbr.material.emissive = vec4(dance_floor(p, wet.params.x) * wet.look.y, pbr.material.emissive.a);
    } else if look == 2u {
        pbr.material.emissive = vec4(far_lights(p, wet.params.x) * wet.look.y, pbr.material.emissive.a);
    } else if look == 3u {
        // Single flakes that catch the light, each for a moment.
        let flake = hash2(p * 45.0);
        let glint = step(0.985, flake.x) * pow(max(sin(flake.y * 90.0 + wet.params.x * (0.5 + flake.y)), 0.0), 24.0);
        pbr.material.emissive = vec4(vec3(0.8, 0.9, 1.0) * glint * wet.look.y * smoothstep(0.05, 0.02, pixel), pbr.material.emissive.a);
    } else if look == 6u {
        // Two nets of it, and clouds that drift over them.
        let t = wet.params.x * 0.24;
        let bend = vec2(vnoise(p * 0.7 + t), vnoise(p * 0.7 + 7.0 - t)) * 0.9;
        let net = web_of_light(p * 1.15 + bend, t) + 0.55 * web_of_light(p * 2.1 - bend + 3.0, t * 1.3);
        let shade = smoothstep(0.25, 0.75, vnoise(p * 0.16 + vec2(t * 0.35, t * 0.2)));
        pbr.material.emissive = vec4(pbr.material.base_color.rgb * vec3(0.70, 1.0, 0.95) * net * (0.35 + 0.65 * shade) * wet.look.y, pbr.material.emissive.a);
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
