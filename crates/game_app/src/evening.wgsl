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
@group(2) @binding(12) var lattice: texture_2d<f32>;
@group(2) @binding(13) var tile_sampler: sampler;
@group(2) @binding(14) var ground: texture_2d<f32>;
@group(2) @binding(15) var ground_sampler: sampler;
fn noise(p:vec2<f32>) -> f32 {
    let c=floor(p);
    let f=fract(p);
    let t=f*f*(3.0-2.0*f);
    return textureSampleLevel(lattice,tile_sampler,(c+t+0.5)/512.,0.).r;
}
@group(2) @binding(16) var rain: texture_2d<f32>;
@group(2) @binding(17) var<uniform> road_ambient:vec4<f32>;
struct SceneState { lamps:vec4<f32>, visual:vec4<f32> }
@group(2) @binding(9) var<storage, read> scene:SceneState;
// Subsequent upgrades use enabled(1) through enabled(9). Zero is the baseline.
fn enabled(minimum:u32)->bool {return u32(scene.visual.x)>=minimum;}
fn drizzle(pixel:vec2<f32>) -> f32 {
    let p=vec2<f32>(pixel.x+pixel.y*0.16,pixel.y)/view.viewport.w;
    let seconds=select(globals.time,scene.visual.y,scene.visual.y>=0.);
    return textureSampleLevel(rain,tile_sampler,vec2<f32>(p.x*0.5,p.y-seconds*1.24),0.).r;
}
@group(2) @binding(3) var probes: texture_2d<f32>;
@group(2) @binding(4) var probe_sampler: sampler;
@group(2) @binding(5) var panorama: texture_2d<f32>;
@group(2) @binding(6) var panorama_sampler: sampler;
@group(2) @binding(7) var filtered: texture_2d<f32>;
@group(2) @binding(8) var filtered_sampler: sampler;
@group(2) @binding(10) var<uniform> solar:vec4<f32>;
@group(2) @binding(11) var<uniform> sunlight:vec4<f32>;

fn oct_uv(r:vec3<f32>)->vec2<f32>{
    var p=r.xz/max(dot(abs(r),vec3<f32>(1.)),0.00001);
    if r.y<0. {
        p=(1.-abs(p.yx))*select(vec2<f32>(-1.),vec2<f32>(1.),p>=vec2<f32>(0.));
    }
    return p*0.5+0.5;
}
fn ibl(r:vec3<f32>,level:f32)->vec3<f32>{
    let uv=clamp(oct_uv(r),vec2<f32>(0.002),vec2<f32>(0.998));
    let c=textureSampleLevel(filtered,filtered_sampler,vec2<f32>(uv.x,(uv.y+level)*0.25),0.).rgb;
    return c*c*16.;
}
fn environment(r:vec3<f32>,roughness:f32)->vec3<f32>{
    let level=select(0.,1.,roughness>0.15);
    let sky=ibl(r,level);
    if outdoors>0.5{return sky;}
    let uv=clamp(oct_uv(r),vec2<f32>(0.002),vec2<f32>(0.998));
    let c=textureSampleLevel(probes,probe_sampler,vec2<f32>((uv.x+level)*0.5,uv.y),0.).rgb;
    return c*c*16.+sky*0.16;
}

// Pair of vehicle-space dipped beams evaluated on receiving surfaces.
fn headlights(pos:vec3<f32>)->vec3<f32>{
    let lamps=scene.lamps;
    if pos.y>=1.25 {return vec3<f32>(0.);}
    let delta=pos.xz-lamps.xy;
    let distance_ahead=dot(delta,lamps.zw)-2.;
    if distance_ahead<=0. || distance_ahead>43. {return vec3<f32>(0.);}
    let lateral=abs(dot(delta,vec2<f32>(-lamps.w,lamps.z)));
    let spread=0.36+distance_ahead*0.24;
    if lateral>0.72+spread*3. {return vec3<f32>(0.);}
    if abs(pos.y)<0.001 {
        let uv=(vec2<f32>(lateral/(0.72+spread*3.),distance_ahead/43.)*vec2<f32>(255.,511.)+0.5)/vec2<f32>(256.,512.);
        let intensity=textureSampleLevel(ground,ground_sampler,uv,0.).r;
        return vec3<f32>(3.5,4.,4.5)*intensity*intensity;
    }
    let dx=(vec2<f32>(lateral)-vec2<f32>(0.72,-0.72))/spread;
    let dy=(pos.y-0.58+distance_ahead*0.044)/(0.17+distance_ahead*0.095);
    let cones=exp(-1.6*dx*dx);
    let beam=(cones.x+cones.y)*exp(-dy*dy)*(1.-smoothstep(0.65,1.25,pos.y));
    return vec3<f32>(1.75,2.,2.25)*beam*(1.-smoothstep(24.,43.,distance_ahead))/(1.+distance_ahead*distance_ahead*0.004);
}

#ifdef CAR_BODY
#ifdef VERTEX_UVS_A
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
    var sharp=environment(r,clearcoatRoughness);
    if outdoors<0.5 {
        let edge=pow(1.-nv,2.);
        sharp+=edge*mix(vec3<f32>(0.26,0.54,0.93),vec3<f32>(1.12,0.67,0.32),smoothstep(-0.7,0.7,r.x));
    }
    let grain=hash(floor(in.uv*480.));
    let flake=(smoothstep(0.82,1.,grain)-0.09)*(1.-smoothstep(0.002,0.009,footprint));
    let metallic=0.32+0.19*flake;
    let pigment=in.color.rgb;
    let f0=mix(vec3<f32>(0.04),pigment,metallic);
    let base=pigment*(0.66+ibl(n,3.)*0.85)*(0.94-0.35*metallic)+broad*f0*(1.-baseRoughness)*(0.48+0.45*flake);
    let weight=clearcoat*fresnel*(1.-clearcoatRoughness*0.5);
    let gloss=sharp*weight;
    return base*(1.-weight)+gloss/(1.+gloss*0.72);
}
#endif
#endif
fn shade(in:VertexOutput) -> vec4<f32> {

    let pos=in.world_position.xyz;
    let ray=pos-view.world_position;
    let dir=normalize(ray);
    let face=normalize(cross(dpdx(pos),dpdy(pos)));
    let normal=select(-face,face,dot(face,dir)<0.);
    let sun=solar.xyz;
#ifdef CAR_BODY
#ifdef VERTEX_UVS_A
    let footprint=length(fwidth(in.uv));
    if in.color.a>3.5 {
        return vec4<f32>(ember(in,dir,footprint),1.);
    }
#endif
#ifdef VERTEX_UVS_B
    let x=abs(in.uv_b.x);
    let line=pos.y-0.57-(x-0.63)*0.18;
    if in.uv_b.y< -1.72 && x>0.46 && x<0.84 && abs(line)<0.038 {
        return vec4<f32>(vec3<f32>(3.6,4.4,5.3)*(1.-smoothstep(0.015,0.038,abs(line)))+in.color.rgb,1.);
    }
#endif
    if in.color.a>1.5 {
        let reflected=reflect(dir,normal);
        let rim=pow(1.-clamp(abs(dot(dir,normal)),0.,1.),4.);
        let glass=in.color.a>2.5;
        let reflection=environment(reflected,select(0.34,0.05,glass));
        let base=in.color.rgb*(0.56+0.8*ibl(normal,3.)+0.35*max(dot(normal,sun),0.)*sunlight.rgb);
        return vec4<f32>(base+reflection*(0.06+0.29*rim),1.);
    }
#endif
    if outdoors<0.5 {
        var light=vec3<f32>(0.84)+ibl(normal,3.)*0.42;
#ifdef BACKDROP
        // Soft key over the turntable, amber and blue pools on the side walls.
        let floor_pos=pos.xz;
        let warm=pos-vec3<f32>(4.,2.,-3.);
        let cool=pos-vec3<f32>(-4.,2.,2.);
        let pool=exp(-0.13*dot(floor_pos,floor_pos));
        light=light*(0.32+0.95*pool)
            +vec3<f32>(1.65,0.82,0.34)*exp(-0.069*dot(warm,warm))
            +vec3<f32>(0.22,0.61,1.58)*exp(-0.067*dot(cool,cool))+headlights(pos);
        if pos.y<0.02 {
            let footprint=abs(floor_pos)/vec2<f32>(1.13,2.38);
            light*=0.16+0.84*smoothstep(0.65,1.25,max(footprint.x,footprint.y));
        }
#endif
        return vec4<f32>(in.color.rgb*light,1.);
    }
    let d=distance(dir,sun);
    let haze=mix(vec3<f32>(0.19,0.20,0.26),sunlight.rgb*0.62,exp(-3.*d));
    var color=in.color.rgb;
#ifdef BACKDROP
    if in.color.a<0.25 {
        let sky=textureSampleLevel(panorama,panorama_sampler,oct_uv(dir),0.).rgb;
        color=sky*sky*16.;
    }else
#endif
    {
        var shading_normal=normal;
        var asphalt=false;
        var head=vec3<f32>(0.);
#ifndef CAR_BODY
        head=headlights(pos);
#endif
#ifdef COURSE_SURFACE
#ifndef VERTEX_TANGENTS
        if in.color.a<0.75 {
            // Asphalt strips are horizontal. Reuse the upward sky probe instead
            // of computing a different derivative-based direction per fragment.
            shading_normal=vec3<f32>(0.,1.,0.);
            asphalt=true;
            // Anchor wet areas in track space, with small ripples breaking up the glint.
            let p=pos.xz;
            let grain=textureLoad(lattice,vec2<i32>(floor(p*46.)) & vec2<i32>(511),0).r;
            let wet=smoothstep(0.51,0.69,noise(p*0.39)*0.76+noise(p*2.7)*0.24);
            color*= (0.78+0.36*grain)*(1.-wet*0.53);
            if wet>0. {
                let reflected=reflect(dir,vec3<f32>(0.,1.,0.));
                let glint=distance(reflected,sun);
                let sheen=ibl(reflected,1.)*0.31+sunlight.rgb*exp(-9.*glint)+head*0.12;
                color+=wet*sheen*(0.38+0.27*grain)*(1.-abs(dir.y));
            }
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
        shading_normal=rock;
        bias_normal=n;
#endif
        let view_z=dot(vec3<f32>(view.view_from_world[0].z,view.view_from_world[1].z,view.view_from_world[2].z),pos)+view.view_from_world[3].z;
        var visibility=1.;
        if view_z > -72. {
            let shadow=fetch_directional_shadow(0u,in.world_position,bias_normal,view_z);
            visibility=1.-0.86*(1.-shadow)*(1.-smoothstep(52.,72.,-view_z));
        }
        var ambient=road_ambient.rgb;
        if !asphalt {ambient=ibl(shading_normal,3.);}
        let direct=max(0.,dot(shading_normal,sun))*sunlight.rgb*visibility;
#ifdef COURSE_SURFACE
        // Lift indirect light on terrain only, preserving the dusk sky and vehicle paint.
        color*=vec3<f32>(0.48,0.51,0.56)+ambient*1.65+direct*1.25+head;
#else
        color*=vec3<f32>(0.13)+ambient*1.05+direct*1.25+head;
#endif
        color+=head*0.038;
        let fog=1.-exp(-0.008*max(0.,length(ray)-9.));
        color=mix(color,haze,fog);
    }
    return vec4<f32>(mix(color,vec3<f32>(0.82,0.84,0.91),0.16*drizzle(in.position.xy)),1.);
}

// Linear scene colour. The camera applies ACES once after the complete scene.
@fragment
fn fragment(in:VertexOutput)->@location(0) vec4<f32>{
    return shade(in);
}
