#define_import_path race::gtao
// Reverse-Z perspective, distances in metres. The two slices share all
// horizon samples across the fine, corner and chassis scales.
struct Params {
    view: mat4x4<f32>,
    proj: vec4<f32>,
    car: vec4<f32>,
}
@group(0) @binding(0) var depthTex:texture_depth_2d;
@group(0) @binding(1) var normals:texture_2d<f32>;
@group(0) @binding(2) var<uniform> camera:Params;
@group(0) @binding(3) var ao:texture_2d<f32>;
@group(0) @binding(4) var sky:texture_2d<f32>;
fn normalAt(oct:vec2<f32>)->vec3<f32>{
    let xy=oct*2.-1.;
    let z=1.-abs(xy.x)-abs(xy.y);
    let unfolded=xy+min(z,0.)*select(vec2<f32>(-1.),vec2<f32>(1.),xy>=vec2<f32>(0.));
    return normalize(vec3<f32>(unfolded,z));
}
fn metres(p:vec2<i32>)->f32{
    return camera.proj.z/max(0.000001,textureLoad(depthTex,p,0));
}
fn ray(p:vec2<i32>)->vec3<f32>{
    let uv=(vec2<f32>(p)+0.5)/vec2<f32>(textureDimensions(depthTex));
    return vec3<f32>((uv*2.-1.)*camera.proj.xy*vec2<f32>(1.,-1.),-1.);
}
// Integral of cos(theta-n) sin(theta) between the two horizons.
// Use the tangent plane as the unoccluded lower bound for each side.
fn slice(p:vec2<i32>,pos:vec3<f32>,v:vec3<f32>,n:vec3<f32>,axis:vec2<f32>,radius:f32)->f32{
    let t=normalize(cross(v,vec3<f32>(axis,0.)));
    let u=cross(t,v);
    let x=dot(n,u);
    let y=max(dot(n,v),0.001);
    let len=sqrt(x*x+y*y);
    let sine=x/len;
    let cosine=y/len;
    var total=0.;
    let pixels=camera.proj.w/(-pos.z);
    let stepDir=axis*vec2<f32>(1.,-1.);
    for(var side=-1.;side<=1.;side+=2.){
        let base=-side*sine;
        var h=base;
        var previous=vec2<i32>(0);
        for(var i=0;i<5;i++){
            let r=array<f32,5>(0.045,0.15,0.5,0.93,2.1)[i];
            if r>radius {break;}
            let delta=vec2<i32>(round(stepDir*side*max(1.,pixels*r)));
            if all(previous==delta){continue;}
            previous=delta;
            let q=p+delta;
            if any(vec2<u32>(q)>=textureDimensions(depthTex)){break;}
            let d=ray(q)*metres(q)-pos;
            let dd=dot(d,d);
            let bias=max(0.003,-pos.z*0.0004);
            if dd>=radius*radius || dot(n,d)<=bias {continue;}
            let elevation=(dot(v,d)-bias)*inverseSqrt(max(0.000001,dd));
            let falloff=1.-smoothstep(0.12*radius*radius,radius*radius,dd);
            h=max(h,mix(base,elevation,falloff));
        }
        if h>base {
            let b=min(h,1.);
            let arc=acos(base)-acos(b);
            total+=0.5*(cosine*(b*b-base*base)+side*sine*(arc+b*sqrt(max(0.,1.-b*b))-base*cosine));
        }
    }
    return max(0.,total*len);
}
@fragment fn horizon(@builtin(position) pixel:vec4<f32>)->@location(0) vec4<f32>{
    let p=vec2<i32>(pixel.xy)*2;
    let z=metres(p);
    let oct=textureLoad(normals,p,0).rg;
    if z>65. {return vec4<f32>(0.,66.,oct);}
    let pos=ray(p)*z;
    let v=normalize(-pos);
    let face=(camera.view*vec4<f32>(normalAt(oct),0.)).xyz;
    let n=select(-face,face,dot(face,v)>=0.);
    let radius=1.+2.*(1.-smoothstep(2.6,4.2,distance(pos,camera.car.xyz)));
    let a=slice(p,pos,v,n,vec2<f32>(0.92388,0.38268),radius);
    let b=slice(p,pos,v,n,vec2<f32>(-0.38268,0.92388),radius);
    return vec4<f32>(min(0.72,0.4*(a+b))*(1.-smoothstep(43.,65.,z)),z,oct);
}
// Joint bilateral blur and reconstruction. Plane distance allows samples
// along sloping roads while rejecting foreground/background boundaries.
fn obscurance(p:vec2<i32>,contact:f32)->f32{
    let z=metres(p);
    if z>65. {return contact;}
    let n=normalAt(textureLoad(normals,p,0).rg);
    // Rotate only the central normal. Dot products are invariant under rotation.
    let viewN=(camera.view*vec4<f32>(n,0.)).xyz;
    let plane=dot(viewN,ray(p));
    let slope=viewN.xy*vec2<f32>(1.,-1.)/camera.proj.w;
    let limit=1./(0.024+0.002*z);
    let extent=vec2<i32>(textureDimensions(ao))-1;
    var sum=0.;
    var weights=0.;
    for(var y=-1;y<=1;y++){
        for(var x=-1;x<=1;x++){
            let q=clamp(p/2+vec2<i32>(x,y),vec2<i32>(0),extent);
            let s=textureLoad(ao,q,0);
            let d=vec2<f32>(q*2-p);
            let dz=abs(plane*(s.y-z)+dot(slope,d)*s.y);
            let w=max(0.,1.-dz*limit)*smoothstep(0.68,0.97,dot(n,normalAt(s.zw)))/(1.+dot(d,d)*0.32);
            sum+=s.x*w;
            weights+=w;
        }
    }
    return contact+(1.-contact)*sum/max(weights,0.001);
}
fn ambient_loss(p:vec2<i32>)->vec3<f32>{
    let s=textureLoad(sky,p,0);
    if all(s.rgb==vec3<f32>(0.)){return vec3<f32>(0.);}
    return s.rgb*obscurance(p,s.a);
}
@fragment fn resolve(@builtin(position) pixel:vec4<f32>)->@location(0) vec4<f32>{
    return vec4<f32>(ambient_loss(vec2<i32>(pixel.xy)),0.);
}
@fragment fn preview(@builtin(position) pixel:vec4<f32>)->@location(0) vec4<f32>{
    let p=vec2<i32>(pixel.xy);
    let visibility=1.-obscurance(p,textureLoad(sky,p,0).a);
    return vec4<f32>(vec3<f32>(visibility*visibility*visibility*1.65),1.);
}
