// The original mixed colours as they are stored in image files, without converting them to light
// first, and its see-through lights and shadows only look right that way. So everything is drawn
// with stored values, and this converts the finished picture to light, which is what Bevy expects.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

@group(0) @binding(0) var screen: texture_2d<f32>;
@group(0) @binding(1) var screen_sampler: sampler;
@group(0) @binding(2) var<uniform> unused: vec4<f32>;

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let c = clamp(textureLoad(screen, vec2<i32>(in.position.xy), 0).rgb, vec3(0.0), vec3(1.0));
    let light = select(pow((c + 0.055) / 1.055, vec3(2.4)), c / 12.92, c <= vec3(0.04045));
    return vec4(light, 1.0);
}
