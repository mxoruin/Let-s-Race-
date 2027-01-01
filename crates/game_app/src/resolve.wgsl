#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
#import bevy_core_pipeline::tonemapping::ACESFitted

@group(1) @binding(0) var scene: texture_2d<f32>;

#import race::gtao::atmosphere
// One physical source texel per output pixel. The sRGB attachment encodes
// the result after linear blending with the HUD.
@fragment fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let c=textureLoad(scene,vec2<i32>(in.position.xy),0);
    let air=atmosphere(vec2<i32>(in.position.xy));
    return vec4<f32>(ACESFitted(max(c.rgb*(1.-air.a)+air.rgb,vec3<f32>(0.))),c.a);
}
