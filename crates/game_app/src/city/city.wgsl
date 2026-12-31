#import race::finish::{specular,tangent,relief}
@group(0) @binding(1) var maps:texture_2d_array<f32>;
@group(0) @binding(2) var filtering:sampler;
struct CityView {
    clip: mat4x4<f32>,
    eye: vec4<f32>,
}
@group(0) @binding(0) var<uniform> camera: CityView;
struct Output {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) world: vec3<f32>,
    @location(3) @interpolate(flat) finish:vec4<f32>,
    @location(4) ray:vec3<f32>,
}
@vertex fn vertex(@location(0) local: vec4<f32>, @location(1) normal: vec4<f32>,
    @location(2) origin: vec4<f32>, @location(3) dims: vec4<f32>, @location(4) paint: vec4<f32>, @location(5) finish:vec4<f32>) -> Output {
    let c = cos(origin.w);
    let s = sin(origin.w);
    let a = cos(dims.w);
    let b = sin(dims.w);
    let rot = mat3x3<f32>(vec3<f32>(c*a,b,-s*a),vec3<f32>(-c*b,a,s*b),vec3<f32>(s,0.,c));
    let p = origin.xyz + rot * (local.xyz * dims.xyz);
    let n = normalize(rot * (normal.xyz / dims.xyz));
    var out:Output;
    out.position=camera.clip*vec4<f32>(p,1.);
    out.world=p;
    out.ray=camera.eye.xyz-p;
    out.normal=vec4<f32>(n,normal.w);
    out.color=vec4<f32>(paint.rgb*local.w,paint.w);
    out.finish=finish;
    return out;
}

@fragment fn fragment(in:Output)->@location(0) vec4<f32>{
    let k=i32(in.finish.x);
    let t=tangent(in.normal.xyz);
    let b=cross(in.normal.xyz,t);
    let p=in.world;
    let metres=vec2<f32>(dot(p,t),dot(p,b));
    let size=select(select(vec2<f32>(1.),vec2<f32>(2.4),k==1),vec2<f32>(1.76,1.2),k==0);
    let uv=metres/size;
    let base=textureSample(maps,filtering,uv,2*k);
    let detail=textureSample(maps,filtering,uv,2*k+1);
    let stain=textureSample(maps,filtering,metres*0.067,8).a;
    let n=relief(in.normal.xyz,t,detail.xy);
    let v=normalize(in.ray);
    let l=vec3<f32>(0.0714,0.10565,-0.99184);
    let metal=in.finish.z;
    let glass=k==4;
    let tint=clamp(in.color.rgb*1.7+0.57,vec3<f32>(0.65),vec3<f32>(1.32));
    var albedo=select(base.rgb*tint,in.color.rgb*base.r*1.45,k==2);
    let dirt=(1.-smoothstep(0.,2.2,p.y))*(0.24+0.16*stain);
    let streak=textureSample(maps,filtering,metres*vec2<f32>(0.65,0.052),4).a;
    let down=fract((p.y-0.95)/3.25);
    let rust=select(0.,(1.-smoothstep(0.,0.22,1.-down))*smoothstep(0.74,0.83,streak)*0.55,k<=1 && p.y>3.5);
    albedo=mix(albedo,vec3<f32>(0.22,0.064,0.018),rust);
    albedo=min(vec3<f32>(0.8),albedo*(1.-dirt)*(0.86+0.18*stain+0.055*in.finish.y));
    let rough=clamp(detail.z+dirt*0.35+rust*0.3,0.05,1.);
    let f0=mix(vec3<f32>(0.04),albedo,metal);
    let sky=vec3<f32>(0.53,0.62,0.77)*(0.72+n.y*0.25+0.28*smoothstep(0.,22.,p.y));
    let sun=vec3<f32>(1.32,0.77,0.41);
    let fresnel=f0+(1.-f0)*pow(1.-saturate(dot(n,v)),5.);
    let reflection=mix(vec3<f32>(0.1,0.13,0.19),vec3<f32>(0.87,0.65,0.5),smoothstep(-0.2,0.4,reflect(-v,n).y));
    let diffuse=albedo*(1.-metal)*(1.-fresnel)*(sky*detail.w+sun*max(dot(n,l),0.));
    let gloss=specular(n,v,l,rough,f0)*sun+reflection*fresnel*(1.-rough*0.8)*detail.w;
    let emission=in.color.rgb*in.color.w+vec3<f32>(1.6,1.22,0.74)*in.normal.w;
    let haze=1.-exp(-0.0055*max(length(in.ray)-18.,0.));
    return vec4<f32>(mix(diffuse+gloss+emission,vec3<f32>(0.39,0.33,0.31),haze),1.);
}
