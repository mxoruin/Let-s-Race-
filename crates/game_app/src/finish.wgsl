#define_import_path race::finish

// GGX distribution with Schlick masking and Fresnel. Input colours are linear.
fn specular(n:vec3<f32>,v:vec3<f32>,l:vec3<f32>,rough:f32,f0:vec3<f32>)->vec3<f32>{
    let h=normalize(v+l);
    let nv=max(dot(n,v),0.001);
    let nl=max(dot(n,l),0.);
    let nh=max(dot(n,h),0.);
    let a=max(rough*rough,0.015);
    let d=nh*nh*(a*a-1.)+1.;
    let k=(rough+1.)*(rough+1.)*0.125;
    let mask=(nv*(1.-k)+k)*(nl*(1.-k)+k);
    let edge=1.-saturate(dot(v,h));
    let edge2=edge*edge;
    let f=f0+(1.-f0)*(edge2*edge2*edge);
    return f*(nl*a*a/max(12.56637*d*d*mask,0.000001));
}

// Choose a stable tangent frame for axial, sloped and horizontal surfaces.
fn tangent(n:vec3<f32>)->vec3<f32>{
    return normalize(cross(select(vec3<f32>(0.,1.,0.),vec3<f32>(0.,0.,1.),abs(n.y)>0.88),n));
}
fn relief(n:vec3<f32>,t:vec3<f32>,xy:vec2<f32>)->vec3<f32>{
    let p=xy*2.-1.;
    return normalize(n*sqrt(max(0.01,1.-dot(p,p)))+t*p.x+cross(n,t)*p.y);
}

struct Lighting {
    @location(0) hdr:vec4<f32>,
    @location(1) skyPart:vec4<f32>,
    @location(2) octNormal:vec2<f32>,
}
fn lighting(hdr:vec4<f32>,ambient:vec3<f32>,contact:f32,normal:vec3<f32>)->Lighting{
    let n=normal/max(dot(abs(normal),vec3<f32>(1.)),0.00001);
    let folded=(1.-abs(n.yx))*select(vec2<f32>(-1.),vec2<f32>(1.),n.xy>=vec2<f32>(0.));
    return Lighting(hdr,vec4<f32>(ambient,contact),0.5+0.5*select(n.xy,folded,n.z<0.));
}
