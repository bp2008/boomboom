// Fits scene brightness into what the display can show. In HDR, fire and highlights keep going far
// past paper white; in SDR they roll off at white. Bevy's own tone mappers currently stop at 1.0.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

@group(0) @binding(0) var screen: texture_2d<f32>;
@group(0) @binding(1) var screen_sampler: sampler;

struct Display {
    peak: f32,       // brightest output, as a multiple of paper white
    exposure: f32,
    saturation: f32,
    vignette: f32,
}
@group(0) @binding(2) var<uniform> display: Display;

// Straight through up to `knee`, then a smooth shoulder that approaches `peak`.
fn shoulder(x: vec3<f32>, peak: f32) -> vec3<f32> {
    let knee = 0.45 * min(peak, 1.6);
    let range = peak - knee;
    let over = max(x - knee, vec3(0.0));
    return min(x, vec3(knee)) + range * (1.0 - exp(-over / range));
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    var c = max(textureSampleLevel(screen, screen_sampler, in.uv, 0.0).rgb, vec3(0.0)) * display.exposure;

    let luma = vec3(0.2126, 0.7152, 0.0722);
    c = max(mix(vec3(dot(c, luma)), c, display.saturation), vec3(0.0));

    let q = in.uv - 0.5;
    c *= 1.0 - display.vignette * dot(q, q);

    // Per channel gives a natural drift to white; by brightness keeps the hue. Blend the two.
    let by_channel = shoulder(c, display.peak);
    let y = dot(c, luma);
    let by_luma = c * (shoulder(vec3(y), display.peak).x / max(y, 1e-5));
    c = min(mix(by_luma, by_channel, 0.65), vec3(display.peak));

    // Break up banding in the dark gradients, but leave black alone: some displays can really show it.
    let grain = fract(52.9829189 * fract(dot(in.position.xy, vec2(0.06711056, 0.00583715)))) - 0.5;
    return vec4(max(c + grain / 512.0 * smoothstep(0.0, 0.002, max(max(c.r, c.g), c.b)), vec3(0.0)), 1.0);
}
