#define_import_path race::gtao
// Reverse-Z perspective, distances in metres. The two slices share all
// horizon samples across the fine, corner and chassis scales.
struct Params {
    view: mat4x4<f32>,
    proj: vec4<f32>,
    car: vec4<f32>,
    sun: vec4<f32>,
    tint: vec4<f32>,
}
@group(0) @binding(0) var depthTex:texture_depth_2d;
@group(0) @binding(1) var normals:texture_2d<f32>;
@group(0) @binding(2) var<uniform> camera:Params;
@group(0) @binding(3) var ao:texture_2d<f32>;
@group(0) @binding(4) var sky:texture_2d<f32>;
@group(0) @binding(5) var effects:texture_2d<u32>;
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
// All four destinations have the same 3x3 neighbourhood. Store a full
// resolution result in the four channels of each half-resolution texel.
struct Centre {
    n:vec3<f32>, z:f32, plane:f32, slope:vec2<f32>, limit:f32,
}
fn centre(p:vec2<i32>)->Centre{
    let n=normalAt(textureLoad(normals,p,0).rg);
    let z=metres(p);
    let v=(camera.view*vec4<f32>(n,0.)).xyz;
    return Centre(n,z,dot(v,ray(p)),v.xy*vec2<f32>(1.,-1.)/camera.proj.w,
                  select(0.,1./(0.024+0.002*z),z<=65.));
}
fn weight(c:Centre,d:vec2<f32>,z:f32,n:vec3<f32>)->f32{
    let dz=abs(c.plane*(z-c.z)+dot(c.slope,d)*z);
    return max(0.,1.-dz*c.limit)*smoothstep(0.68,0.97,dot(c.n,n))/(1.+dot(d,d)*0.32);
}
// One pair of optical depths and one sun lobe per 2x2 block. Correct
// density for the four depths already fetched for AO. At silhouettes
// replace the affected lanes with an independent optical integral.
fn densities(r:vec4<f32>,start:f32,k:f32)->vec4<u32>{
    let x=max(r-start,vec4<f32>(0.));
    let delta=x-x.x;
    let t=exp(-k*x.x);
    var f=1.-t*(1.-k*delta);
    if any(abs(delta)>vec4<f32>(2.)){
        f=1.-exp(-k*x);
    }
    return vec4<u32>(round(saturate(f)*511.));
}
@fragment fn reconstruct(@builtin(position) pixel:vec4<f32>)->@location(0) vec4<u32>{
    let q=vec2<i32>(pixel.xy);
    let p=q*2;
    let end=vec2<i32>(textureDimensions(depthTex))-1;
    let a=centre(p);
    let b=centre(min(end,p+vec2<i32>(1,0)));
    let c=centre(min(end,p+vec2<i32>(0,1)));
    let d=centre(min(end,p+vec2<i32>(1,1)));
    let enabled=vec4<f32>(a.limit,b.limit,c.limit,d.limit)>vec4<f32>(0.);
    let direction=ray(p)+vec3<f32>(0.5,-0.5,0.)/camera.proj.w;
    let r=vec4<f32>(a.z,b.z,c.z,d.z)*length(direction);
    let glow=exp(-1.5*distance(normalize(direction),camera.sun.xyz));
    // 8 bits AO, 9 each for terrain and city, 6 for sqrt(sun).
    let fog=(densities(r,9.,0.008)<<vec4<u32>(8u)) |
            (densities(r,18.,0.0055)<<vec4<u32>(17u)) |
            vec4<u32>(u32(round(glow*63.))<<26u);
    if !any(enabled) {return fog;}
    let extent=vec2<i32>(textureDimensions(ao))-1;
    var sum=vec4<f32>(0.);
    var total=vec4<f32>(0.);
    for(var y=-1;y<=1;y++){
        for(var x=-1;x<=1;x++){
            let tap=clamp(q+vec2<i32>(x,y),vec2<i32>(0),extent);
            let s=textureLoad(ao,tap,0);
            let delta=vec2<f32>(tap*2-p);
            let n=normalAt(s.zw);
            let w=vec4<f32>(weight(a,delta,s.y,n),
                weight(b,delta-vec2<f32>(1.,0.),s.y,n),
                weight(c,delta-vec2<f32>(0.,1.),s.y,n),
                weight(d,delta-vec2<f32>(1.,1.),s.y,n));
            sum+=s.x*w;
            total+=w;
        }
    }
    let occ=select(vec4<f32>(0.),sum/max(total,vec4<f32>(0.001)),enabled);
    return fog | vec4<u32>(round(occ*255.));
}
fn sampleEffects(p:vec2<i32>)->u32{
    return textureLoad(effects,p/2,0)[(p.x&1)+2*(p.y&1)];
}
fn obscurance(bits:u32,contact:f32)->f32{
    let shadow=select(contact,0.,contact>232.5/255.);
    return shadow+(1.-shadow)*f32(bits&255u)/255.;
}
// Both output paths use scene*(1-alpha)+rgb in linear light.
fn atmosphere(p:vec2<i32>)->vec4<f32>{
    let s=textureLoad(sky,p,0);
    let bits=sampleEffects(p);
    let loss=s.rgb*obscurance(bits,s.a);
    let code=round(s.a*255.);
    if code<233. {return vec4<f32>(-loss,0.);}
    let city=code==255.;
    let amount=f32((bits>>select(8u,17u,city))&511u)/511.;
    let glow=f32(bits>>26u)/63.;
    var color=mix(vec3<f32>(0.19,0.20,0.26),camera.tint.rgb*0.62,glow*glow);
    if code>=254. {
        color=select(vec3<f32>(0.29,0.245,0.28),vec3<f32>(0.39,0.33,0.31),city);
    }else{
        color=mix(color,vec3<f32>(0.82,0.84,0.91),(code-233.)/125.);
    }
    return vec4<f32>(mix(-loss,color,amount),amount);
}
@fragment fn resolve(@builtin(position) pixel:vec4<f32>)->@location(0) vec4<f32>{
    return atmosphere(vec2<i32>(pixel.xy));
}
@fragment fn preview(@builtin(position) pixel:vec4<f32>)->@location(0) vec4<f32>{
    let p=vec2<i32>(pixel.xy);
    let visibility=1.-obscurance(sampleEffects(p),textureLoad(sky,p,0).a);
    return vec4<f32>(vec3<f32>(visibility*visibility*visibility*1.65),1.);
}
