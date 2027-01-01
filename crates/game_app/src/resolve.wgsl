#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
#import bevy_core_pipeline::tonemapping::ACESFitted

@group(1) @binding(0) var scene: texture_2d<f32>;

#import race::gtao::ambient_loss
// One physical source texel per output pixel. The sRGB attachment encodes
// the result after linear blending with the HUD.
@fragment fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let c=textureLoad(scene,vec2<i32>(in.position.xy),0);
    return vec4<f32>(ACESFitted(max(c.rgb-ambient_loss(vec2<i32>(in.position.xy)),vec3<f32>(0.))),c.a);
}
