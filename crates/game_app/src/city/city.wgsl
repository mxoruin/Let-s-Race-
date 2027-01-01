#import race::finish::{specular,tangent,relief,lighting,Lighting}
@group(0) @binding(1) var maps:texture_2d_array<f32>;
@group(0) @binding(2) var filtering:sampler;
struct CityView {
    clip: mat4x4<f32>,
    eye: vec4<f32>,
}
@group(0) @binding(0) var<uniform> camera: CityView;
struct Output {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) color: vec4<f32>,
    @location(1) @interpolate(flat) normal: vec4<f32>,
    @location(2) coords: vec3<f32>,
    @location(3) @interpolate(flat) finish:vec4<f32>,
    @location(4) ray:vec3<f32>,
    @location(5) @interpolate(flat) axis:vec3<f32>,
}
@vertex fn vertex(@location(0) local: vec4<f32>, @location(1) normal: vec4<f32>,
    @location(2) origin: vec4<f32>, @location(3) dims: vec4<f32>, @location(4) paint: vec4<f32>, @location(5) finish:vec4<f32>) -> Output {
    let c=origin.w;
    let s=dims.w;
    let wall=finish.w==1.;
    let b=select(finish.w,0.,wall);
    let a=sqrt(1.-b*b);
    let rot = mat3x3<f32>(vec3<f32>(c*a,b,-s*a),vec3<f32>(-c*b,a,s*b),vec3<f32>(s,0.,c));
    var p = origin.xyz + rot * (local.xyz * dims.xyz);
    // Close the gap under solid tower foundations in the reflected view.
    if camera.eye.y<0. && p.y<0. {
        p.y=select(0.,camera.eye.y-0.1,origin.y-dims.y*0.5 < -0.5 && b==0.);
    }
    let n = normalize(rot * (normal.xyz / dims.xyz));
    var out:Output;
    out.position=camera.clip*vec4<f32>(p,1.);
    let t=tangent(n);
    out.axis=t;
    out.coords=vec3<f32>(dot(p,t),dot(p,cross(n,t)),p.y);
    out.ray=camera.eye.xyz-p;
    out.normal=vec4<f32>(n,normal.w);
    out.color=vec4<f32>(paint.rgb*local.w,paint.w);
    out.finish=vec4<f32>(finish.xyz,select(0.,1.,wall));
    return out;
}

@fragment fn fragment(in:Output)->Lighting{
    let k=i32(in.finish.x);
    let t=in.axis;
    let metres=in.coords.xy;
    let height=in.coords.z;
    let size=select(select(vec2<f32>(1.),vec2<f32>(2.4),k==1),vec2<f32>(1.76,1.2),k==0);
    let uv=metres/size;
    // Flat material index. Reconstruct the baker's linear colour ramps
    // after filtering the normal, height and occlusion together.
    let layer=select(select(14,15,k==2),select(18,19,k==4),k==0 || k==4);
    let detail=textureSample(maps,filtering,uv,layer);
    let h=detail.z;
    let cavity=max(0.,(1.-detail.w)/0.9-0.5*max(0.,0.52-h));
    var base=vec3<f32>(0.42+0.34*h);
    var finishRough=0.56-0.28*h;
    if k==0 {
        base=vec3<f32>(0.19,0.17,0.15)+vec3<f32>(0.21,-0.044,-0.081)*h;
        finishRough=0.91-0.17*h;
    }else if k==1 {
        base=vec3<f32>(0.186,0.185,0.18)+vec3<f32>(0.16,0.156,0.15)*h;
        finishRough=0.89-0.18*h;
    }else if k==4 {
        base=vec3<f32>(0.025,0.048,0.075)+vec3<f32>(0.025,0.037,0.049)*h;
        finishRough=0.18-0.14*h;
    }
    let stain=textureSample(maps,filtering,metres*0.067,2).a;
    let n=relief(in.normal.xyz,t,detail.xy);
    let v=normalize(in.ray);
    let l=vec3<f32>(0.0714,0.10565,-0.99184);
    let metal=in.finish.z;

    let tint=clamp(in.color.rgb*1.7+0.57,vec3<f32>(0.65),vec3<f32>(1.32));
    var albedo=select(base.rgb*tint,in.color.rgb*base.r*1.45,k==2);
    let dirt=(1.-smoothstep(0.,2.2,height))*(0.24+0.16*stain);
    let down=fract((height-0.95)/3.25);
    var rust=0.;
    let streak_uv=metres*vec2<f32>(0.65,0.052);
    let dx=dpdx(streak_uv);
    let dy=dpdy(streak_uv);
    if in.finish.w>0.5 && in.finish.y>0.1 && down>0.78 && height>3.5 {
        let streak=textureSampleGrad(maps,filtering,streak_uv,4,dx,dy).a;
        rust=(1.-smoothstep(0.,0.22,1.-down))*smoothstep(0.77,0.82,streak)*0.43;
        albedo=mix(albedo,vec3<f32>(0.22,0.064,0.018),rust);
    }
    albedo=min(vec3<f32>(0.8),albedo*(1.-dirt)*(0.78+0.36*stain+0.055*in.finish.y));
    // Recesses catch less warm skylight beneath projecting ledges.
    let recess=1.-0.26*(1.-smoothstep(0.,0.105,1.-down))*in.finish.w;
    albedo*=recess;
    let rough=clamp(finishRough+0.2*cavity+dirt*0.35+rust*0.3,0.05,1.);
    let f0=mix(vec3<f32>(0.04),albedo,metal);
    let sky=vec3<f32>(0.53,0.62,0.77)*(0.72+n.y*0.25+0.28*smoothstep(0.,22.,height));
    let sun=vec3<f32>(1.32,0.77,0.41);
    let fresnel=f0+(1.-f0)*pow(1.-saturate(dot(n,v)),5.);
    let reflection=mix(vec3<f32>(0.1,0.13,0.19),vec3<f32>(0.87,0.65,0.5),smoothstep(-0.2,0.4,reflect(-v,n).y));
    let diffuse=albedo*(1.-metal)*(1.-fresnel)*(sky*detail.w+sun*max(dot(n,l),0.));
    let gloss=specular(n,v,l,rough,f0)*sun+reflection*fresnel*(1.-rough*0.8)*detail.w;
    let emission=in.color.rgb*in.color.w+vec3<f32>(1.6,1.22,0.74)*in.normal.w;
    var color=diffuse+gloss+emission;
    if camera.eye.y<0. {
        let haze=1.-exp(-0.0055*max(length(in.ray)-18.,0.));
        color=mix(color,vec3<f32>(0.39,0.33,0.31),haze);
    }
    let ambient=albedo*(1.-metal)*(1.-fresnel)*sky*detail.w;
    return lighting(vec4<f32>(color,1.),ambient,1.,in.normal.xyz);
}

struct Trail {
    @builtin(position) position:vec4<f32>,
    @location(0) uv:vec2<f32>,
    @location(1) params:vec4<f32>,
    @location(2) @interpolate(flat) petal:u32,
}
@vertex fn trail_vertex(@builtin(vertex_index) i:u32,@location(0) ends:vec4<f32>,@location(1) params:vec4<f32>)->Trail{
    let corners=array<vec2<f32>,6>(vec2<f32>(-1.,-1.),vec2<f32>(1.,-1.),vec2<f32>(1.,1.),vec2<f32>(-1.,-1.),vec2<f32>(1.,1.),vec2<f32>(-1.,1.));
    let uv=corners[i];
    var pos:vec3<f32>;
    let petal=ends.w==1. && params.x<0.08;
    if petal {
        let rot=vec2<f32>(cos(ends.z),sin(ends.z));
        let offset=(rot*uv.x+vec2<f32>(-rot.y,rot.x)*uv.y*0.64)*params.x;
        if params.y>0. {
            let eye=normalize(camera.eye.xz-ends.xy);
            let p=ends.xy+vec2<f32>(eye.y,-eye.x)*offset.x;
            pos=vec3<f32>(p.x,params.y+offset.y,p.y);
        }else{
            pos=vec3<f32>(ends.x+offset.x,0.016,ends.y+offset.y);
        }
    }else if params.y>0. {
        let look=normalize(camera.eye.xz-ends.xy);
        let p=ends.xy+vec2<f32>(look.y,-look.x)*uv.x*params.x;
        pos=vec3<f32>(p.x,params.y*(1.+uv.y),p.y);
    }else{
        let d=normalize(ends.zw-ends.xy);
        let p=mix(ends.xy,ends.zw,uv.y*0.5+0.5)+vec2<f32>(d.y,-d.x)*uv.x*params.x+d*uv.y*0.016;
        pos=vec3<f32>(p.x,0.012,p.y);
    }
    var out:Trail;
    out.position=camera.clip*vec4<f32>(pos,1.);
    out.uv=uv;
    out.params=params;
    out.petal=select(0u,1u,petal);
    return out;
}
fn trail_color(in:Trail)->vec4<f32>{
    if in.petal==1u {
        let p=in.uv;
        let d=dot(p,p)+0.29*p.x*p.y*p.y+max(0.,p.x-0.65-abs(p.y))*1.6;
        let tint=mix(vec3<f32>(0.62,0.105,0.18),vec3<f32>(1.,0.67,0.72),0.52+0.34*p.x+0.12*in.params.w);
        return vec4<f32>(tint*select(0.65,1.,in.params.y>0.),in.params.z*(1.-smoothstep(0.65,1.,d)));
    }
    if in.params.y==0. {
        let grooves=0.82+0.18*cos(in.uv.x*19.);
        return vec4<f32>(0.009,0.009,0.013,in.params.z*grooves*(1.-smoothstep(0.7,1.,abs(in.uv.x))));
    }
    let dust=textureSampleLevel(maps,filtering,in.uv*0.28+in.params.w,2,1.).a;
    let falloff=1.-smoothstep(0.,1.,dot(in.uv,in.uv));
    return vec4<f32>(0.57,0.59,0.64,falloff*in.params.z*dust);
}
@fragment fn trail_fragment(in:Trail)->Lighting{
    let c=trail_color(in);
    return lighting(c,vec3<f32>(0.),c.a,vec3<f32>(0.,1.,0.));
}
