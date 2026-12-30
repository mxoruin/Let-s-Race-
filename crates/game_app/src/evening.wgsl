#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::{view, globals}
@group(2) @binding(0) var<uniform> outdoors: f32;

fn hash(p:vec2<f32>) -> f32 {
    var q=fract(p.xyx*vec3<f32>(0.1031,0.1030,0.0973));
    q+=dot(q,q.yzx+33.33);
    return fract((q.x+q.y)*q.z);
}
fn noise(p:vec2<f32>) -> f32 {
    let c=floor(p);
    let f=fract(p);
    let t=f*f*(3.0-2.0*f);
    return mix(mix(hash(c),hash(c+vec2<f32>(1.,0.)),t.x),
        mix(hash(c+vec2<f32>(0.,1.)),hash(c+1.),t.x),t.y);
}
fn drizzle(pixel:vec2<f32>) -> f32 {
    let p=vec2<f32>(pixel.x+pixel.y*0.16,pixel.y)/view.viewport.w;
    let col=floor(p.x*54.);
    let v=p.y*9.-globals.time*(9.+hash(vec2<f32>(col,3.))*5.);
    let seed=vec2<f32>(col,floor(v));
    let dx=abs(fract(p.x*54.)-hash(seed));
    return (1.-smoothstep(0.,0.065,dx))*(1.-smoothstep(0.,0.12,abs(fract(v)-0.5)))
        *step(0.65,hash(seed+18.));
}
@fragment
fn fragment(in:VertexOutput) -> @location(0) vec4<f32> {
    if outdoors<0.5 {return vec4<f32>(in.color.rgb,1.);}
    let pos=in.world_position.xyz;
    let ray=pos-view.world_position;
    let dir=normalize(ray);
    let sun=normalize(vec3<f32>(0.072,0.118,-1.));
    let d=distance(dir,sun);
    let haze=mix(vec3<f32>(0.38,0.34,0.39),vec3<f32>(0.95,0.43,0.195),exp(-3.*d));
    var color=in.color.rgb*vec3<f32>(0.61,0.52,0.56);
    if in.color.a<0.25 {
        let sky=mix(haze,vec3<f32>(0.065,0.088,0.18),smoothstep(0.,0.43,dir.y));
        let q=dir.xz/(max(dir.y,0.)+0.18)*vec2<f32>(2.,6.);
        let clouds=smoothstep(0.39,0.86,noise(q)*0.7+noise(q*2.7)*0.3);
        color=mix(sky,vec3<f32>(0.16,0.14,0.20),clouds*0.53);
        color+=vec3<f32>(1.,0.42,0.12)*(0.65*exp(-12.*d)+0.4*exp(-35.*d));
        color=mix(color,vec3<f32>(1.,0.94,0.63),1.-smoothstep(0.032,0.035,d));
    }else{
        if in.color.a<0.75 {
            // Anchor wet areas in track space, with small ripples breaking up the glint.
            let p=pos.xz;
            let grain=hash(floor(p*46.));
            let wet=smoothstep(0.51,0.69,noise(p*0.39)*0.76+noise(p*2.7)*0.24);
            let reflected=reflect(dir,vec3<f32>(0.,1.,0.));
            let glint=distance(reflected,sun);
            let sheen=vec3<f32>(0.20,0.21,0.27)+vec3<f32>(1.,0.46,0.16)*exp(-9.*glint);
            color=color*(0.78+0.36*grain)*(1.-wet*0.53)
                +wet*sheen*(0.38+0.27*grain)*(1.-abs(dir.y));
        }
        let fog=1.-exp(-0.008*max(0.,length(ray)-9.));
        color=mix(color,haze,fog);
    }
    return vec4<f32>(mix(color,vec3<f32>(0.82,0.84,0.91),0.16*drizzle(in.position.xy)),1.);
}
