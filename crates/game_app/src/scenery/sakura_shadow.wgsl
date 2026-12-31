#import bevy_pbr::prepass_io::VertexOutput
@group(2) @binding(2) var flower:texture_2d<f32>;
@group(2) @binding(3) var linear_filter:sampler;
@fragment fn fragment(in:VertexOutput){
    let dx=dpdx(in.uv);
    let dy=dpdy(in.uv);
    if in.uv.x<4. {
        if textureSampleGrad(flower,linear_filter,in.uv,dx,dy).a<0.18 {discard;}
    }
}
