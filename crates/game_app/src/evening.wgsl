#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::{view, globals}
#import bevy_pbr::shadows::fetch_directional_shadow
@group(2) @binding(1) var cracks: texture_2d<f32>;
@group(2) @binding(2) var crack_sampler: sampler;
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
#ifdef CAR_BODY
#ifdef VERTEX_UVS_A
@group(2) @binding(3) var probes: texture_2d<f32>;
@group(2) @binding(4) var probe_sampler: sampler;

fn environment(r:vec3<f32>,roughness:f32)->vec3<f32>{
    var p=r.xz/dot(abs(r),vec3<f32>(1.));
    if r.y<0. {
        p=(1.-abs(p.yx))*select(vec2<f32>(-1.),vec2<f32>(1.),p>=vec2<f32>(0.));
    }
    let uv=clamp(p*0.5+0.5,vec2<f32>(0.002),vec2<f32>(0.998));
    let offset=vec2<f32>(select(0.,1.,roughness>0.15),outdoors);
    let sample_rgb=textureSampleLevel(probes,probe_sampler,(uv+offset)*0.5,0.).rgb;
    return sample_rgb*sample_rgb*16.;
}

fn ember(in:VertexOutput,dir:vec3<f32>,footprint:f32)->vec3<f32>{
    let clearcoat=1.0;
    let clearcoatRoughness=0.05;
    let baseRoughness=0.34;
    let n=normalize(in.world_normal);
    let nv=clamp(abs(dot(n,dir)),0.,1.);
    let fresnel=0.04+0.96*pow(1.-nv,5.);
    let reflected=reflect(dir,n);
    // Local parallax under the garage lamps, world-anchored canopy on track.
    // Motion follows distance and heading, never a free-running timer.
    let pos=in.world_position.xyz;
    let offset=mix(pos*0.21,vec3<f32>(0.085*sin(pos.z*0.32),0.065*sin(dot(pos.xz,vec2<f32>(0.35,0.22))),0.08*sin(pos.x*0.28)),outdoors);
    let r=normalize(reflected+offset);
    let broad=environment(r,baseRoughness);
    let sharp=environment(r,clearcoatRoughness);
    let grain=hash(floor(in.uv*480.));
    let flake=(smoothstep(0.82,1.,grain)-0.09)*(1.-smoothstep(0.002,0.009,footprint));
    let metallic=0.32+0.19*flake;
    let pigment=in.color.rgb;
    let f0=mix(vec3<f32>(0.04),pigment,metallic);
    let base=pigment*(0.94-0.35*metallic)+broad*f0*(1.-baseRoughness)*(0.48+0.45*flake);
    let weight=clearcoat*fresnel*(1.-clearcoatRoughness*0.5);
    let gloss=sharp*weight;
    return base*(1.-weight)+gloss/(1.+gloss*0.72);
}
#endif
#endif
@fragment
fn fragment(in:VertexOutput) -> @location(0) vec4<f32> {

    let pos=in.world_position.xyz;
    let ray=pos-view.world_position;
    let dir=normalize(ray);
#ifdef CAR_BODY
#ifdef VERTEX_UVS_A
    let footprint=length(fwidth(in.uv));
    if in.color.a>3.5 {
        return vec4<f32>(ember(in,dir,footprint),1.);
    }
#endif
    let normal=normalize(cross(dpdx(pos),dpdy(pos)));
    if in.color.a>1.5 {
        let reflected=reflect(dir,normal);
        let rim=pow(1.-clamp(abs(dot(dir,normal)),0.,1.),4.);
        let sky=smoothstep(-0.2,0.65,reflected.y);
        let bands=1.-smoothstep(0.025,0.085,abs(abs(reflected.y+0.12*reflected.x)-0.58));
        let ceiling=1.-smoothstep(0.03,0.19,abs(abs(reflected.x)-0.43));
        let light=mix(vec3<f32>(0.77,0.88,1.),vec3<f32>(1.,0.68,0.48),outdoors);
        let glass=in.color.a>2.5;
        let coat=select(0.048,0.017,glass);
        let tint=in.color.rgb*(0.5+0.58*abs(normal.y)+0.23*abs(normal.x));
        let spec=(sky*coat+0.065*rim+bands*0.12+ceiling*sky*0.07);
        return vec4<f32>(tint+spec*light*select(1.,0.43,glass),1.);
    }
    if outdoors<0.5 {return vec4<f32>(in.color.rgb,1.);}
#endif
#ifdef BACKDROP
    if outdoors<0.5 {return vec4<f32>(in.color.rgb,1.);}
#endif
    let sun=normalize(vec3<f32>(0.072,0.118,-1.));
    let d=distance(dir,sun);
    let haze=mix(vec3<f32>(0.38,0.34,0.39),vec3<f32>(0.95,0.43,0.195),exp(-3.*d));
    var color=in.color.rgb*vec3<f32>(0.61,0.52,0.56);
#ifdef BACKDROP
    if in.color.a<0.25 {
        let sky=mix(haze,vec3<f32>(0.065,0.088,0.18),smoothstep(0.,0.43,dir.y));
        let q=dir.xz/(max(dir.y,0.)+0.18)*vec2<f32>(2.,6.);
        let clouds=smoothstep(0.39,0.86,noise(q)*0.7+noise(q*2.7)*0.3);
        color=mix(sky,vec3<f32>(0.16,0.14,0.20),clouds*0.53);
        color+=vec3<f32>(1.,0.42,0.12)*(0.65*exp(-12.*d)+0.4*exp(-35.*d));
        color=mix(color,vec3<f32>(1.,0.94,0.63),1.-smoothstep(0.032,0.035,d));
    }else
#endif
    {
#ifdef COURSE_SURFACE
#ifndef VERTEX_TANGENTS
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
#endif
#endif
        var bias_normal=vec3<f32>(0.,1.,0.);
#ifdef VERTEX_TANGENTS
        let n=normalize(in.world_normal);
        var rock=n;
        if dot(ray,ray)<2116. {
            let t=normalize(in.world_tangent.xyz);
            let b=normalize(cross(n,t))*in.world_tangent.w;
            let detail=textureSampleLevel(cracks,crack_sampler,in.uv,0.).xyz*2.-1.;
            let strength=1.-smoothstep(12.,46.,length(ray));
            rock=normalize(n+strength*(t*detail.x+b*detail.y)/max(detail.z,0.2));
        }
        color*=0.68+0.38*rock.y+1.12*max(0.,dot(rock,sun));
        bias_normal=n;
#endif
        let view_z=dot(vec3<f32>(view.view_from_world[0].z,view.view_from_world[1].z,view.view_from_world[2].z),pos)+view.view_from_world[3].z;
        if view_z > -72. {
            let visibility=fetch_directional_shadow(0u,in.world_position,bias_normal,view_z);
            color*=1.-0.51*(1.-visibility)*(1.-smoothstep(52.,72.,-view_z));
        }
        let fog=1.-exp(-0.008*max(0.,length(ray)-9.));
        color=mix(color,haze,fog);
    }
    return vec4<f32>(mix(color,vec3<f32>(0.82,0.84,0.91),0.16*drizzle(in.position.xy)),1.);
}
