#import race::finish::{Lighting,lighting}
#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::view
@group(2) @binding(0) var bark:texture_2d<f32>;
@group(2) @binding(1) var tile:sampler;
@group(2) @binding(2) var flower:texture_2d<f32>;
@group(2) @binding(3) var linear_filter:sampler;
@fragment fn fragment(in:VertexOutput)->Lighting{
    let dx=dpdx(in.uv);
    let dy=dpdy(in.uv);
    var rgb:vec3<f32>;
    if in.uv.x<4. {
        let c=textureSampleGrad(flower,linear_filter,in.uv,dx,dy);
        if c.a<0.18 {discard;}
        rgb=c.rgb*vec3<f32>(1.23,0.84,0.98);
    }else{
        rgb=textureSampleGrad(bark,tile,in.uv,dx,dy).rgb;
    }
    let n=normalize(in.world_normal);
    let light=vec3<f32>(0.53,0.51,0.64)*(0.86+0.14*n.y)+vec3<f32>(0.61,0.35,0.21)*abs(dot(n,vec3<f32>(0.0714,0.10565,-0.99184)));
    var color=rgb*light;
    if view.world_position.y<0. {
        let fog=1.-exp(-0.008*max(distance(in.world_position.xyz,view.world_position)-9.,0.));
        color=mix(color,vec3<f32>(0.29,0.245,0.28),fog);
    }
    let sky=rgb*vec3<f32>(0.53,0.51,0.64)*(0.86+0.14*n.y);
    return lighting(vec4<f32>(color,1.),sky,254./255.,n);
}
