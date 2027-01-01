#import race::finish::{specular,tangent,relief,Lighting,lighting}
@group(2) @binding(18) var maps:texture_2d_array<f32>;
@group(2) @binding(19) var filtering:sampler;
#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::{view, globals}
#import bevy_pbr::shadows::sample_directional_cascade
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
@group(2) @binding(20) var planar:texture_2d<f32>;
@group(2) @binding(21) var water_sampler:sampler;

fn car_paint(base:vec3<f32>)->vec3<f32> {
    if road_ambient.w<0.5 { return base*vec3<f32>(0.82,0.84,1.0); }
    if road_ambient.w<1.5 { return base*vec3<f32>(0.90,0.045,0.012); }
    return base*vec3<f32>(0.86,0.93,1.0);
}

// The mirror basis keeps screen X and reverses Y. A ray hitting y=0
// has identical perspective depth in the two cameras.
fn water(pixel:vec2<f32>,n:vec3<f32>,dir:vec3<f32>,rough:f32,pool:f32)->vec3<f32>{
    let uv=(pixel-view.viewport.xy)/view.viewport.zw;
    let texel=1./vec2<f32>(textureDimensions(planar));
    let slope=(view.view_from_world*vec4<f32>(n-vec3<f32>(0.,1.,0.),0.)).xy;
    let point=vec2<f32>(uv.x,1.-uv.y)+slope*texel*mix(6.,0.36,pool);
    var c=textureSampleLevel(planar,water_sampler,point,0.).rgb;
    if rough>0.085 {
        // Elongate the reflection along the projected road toward the viewer.
        let spread=rough*texel;
        let a=vec2<f32>(1.65,-4.2)*spread;
        let b=vec2<f32>(-1.6,-9.6)*spread;
        c=c*0.32+0.22*(textureSampleLevel(planar,water_sampler,point+a,0.).rgb
                      +textureSampleLevel(planar,water_sampler,point-a,0.).rgb)
                +0.12*(textureSampleLevel(planar,water_sampler,point+b,0.).rgb
                      +textureSampleLevel(planar,water_sampler,point-b,0.).rgb);
    }
    let fresnel=0.02+0.98*pow(1.-saturate(-dir.y),5.);
    let strength=mix(0.055,0.27,pool)*(0.31+0.69*fresnel);
    return c/(1.+c*0.66)*strength;
}
@group(2) @binding(9) var<storage, read> scene:SceneState;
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

var<private> indirect:vec3<f32>;
var<private> contact:f32;
var<private> geometry:vec3<f32>;
#ifdef CAR_BODY
#ifdef VERTEX_UVS_A
fn ember(in:VertexOutput,dir:vec3<f32>,footprint:f32,dx:vec2<f32>,dy:vec2<f32>)->vec3<f32>{
    let clearcoat=1.0;
    let clearcoatRoughness=0.05;
    let m=in.uv_b;
    let height=(in.uv.x-m.x)/0.73;
    let uv=in.uv*2.;
    let surface=textureSampleGrad(maps,filtering,uv,13,dx*2.,dy*2.);
    let coat=textureSampleGrad(maps,filtering,uv,12,dx*2.,dy*2.);
    // Door shut lines on the flanks, bonnet and boot seams on horizontal panels.
    let x=abs(m.x);
    let side=smoothstep(0.74,0.86,x)*smoothstep(0.18,0.29,height)*(1.-smoothstep(0.84,1.,height));
    let door=min(abs(m.y+0.74+0.13*height),abs(m.y-0.69-0.09*height));
    let hood=abs(x-0.64+0.065*(abs(m.y)-1.));
    let seam=min(door+1.-side,hood+1.-smoothstep(0.85,1.08,abs(m.y))+1.-smoothstep(0.48,0.62,height));
    let width=max(0.001,footprint*0.36);
    let gap=(1.-smoothstep(0.,width+0.003,seam))*min(1.,0.005/width);
    let edge=max(1.-smoothstep(0.,0.045,seam),smoothstep(0.79,1.,x));
    let wear=edge*(1.-smoothstep(0.45,0.79,coat.a));
    let mud=(1.-smoothstep(0.1,0.63,height))*(0.14+0.42*noise(in.uv*8.));
    let baseRoughness=clamp(surface.z+mud+wear*0.2,0.05,1.);
    let smoothN=normalize(in.world_normal);
    let n=relief(smoothN,tangent(smoothN),surface.xy);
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
    let metallic=select(0.,1.,wear>0.54 || flake>0.66);
    var pigment=min(in.color.rgb*coat.rgb*1.45,vec3<f32>(0.8));
    pigment=mix(pigment,vec3<f32>(0.47,0.46,0.43),wear);
    pigment=mix(pigment,vec3<f32>(0.115,0.078,0.056),mud);
    let f0=mix(vec3<f32>(0.04),pigment,metallic);
    let diffuseSky=pigment*(0.66+ibl(n,3.)*0.85)*(0.94-0.35*metallic);
    let base=diffuseSky+broad*f0*(1.-baseRoughness)*(0.48+0.45*flake);
    geometry=smoothN;
    let weight=clearcoat*fresnel*(1.-clearcoatRoughness*0.5);
    indirect=diffuseSky*(1.-weight)*surface.a*(1.-gap*0.85);
    let gloss=sharp*weight;
    return (base*(1.-weight)*surface.a+gloss/(1.+gloss*0.72)*(1.-mud))*(1.-gap*0.85);
}
#endif
#endif
fn shade(in:VertexOutput) -> vec4<f32> {

    let pos=in.world_position.xyz;
    let ray=pos-view.world_position;
    let dir=normalize(ray);
#ifdef TRACK_STRIPS
    let vertical=in.color.a>1.75 && in.color.a<2.25;
    let face=select(vec3<f32>(0.,1.,0.),vec3<f32>(in.uv.x,0.,in.uv.y),vertical);
#else
    let face=normalize(cross(dpdx(pos),dpdy(pos)));
#endif
    let normal=select(-face,face,dot(face,dir)<0.);
    geometry=normal;
    let sun=solar.xyz;
#ifdef TRACK_STRIPS
    let axis=select(vec3<f32>(-normal.y,0.,0.),vec3<f32>(normal.z,0.,-normal.x),vertical);
#else
    let axis=tangent(normal);
#endif
    let metres=vec2<f32>(dot(pos,axis),dot(pos,cross(normal,axis)));
    let du=dpdx(metres);
    let dv=dpdy(metres);
#ifdef CAR_BODY
#ifdef VERTEX_UVS_A
    let dx=dpdx(in.uv);
    let dy=dpdy(in.uv);
    let footprint=length(abs(dx)+abs(dy));
    // Rear lenses use the source trim colour to avoid lighting red paint.
    if in.uv_b.y>1.55 && outdoors>0.5 {
        let ax=abs(in.uv_b.x);
        let height=(in.uv.x-in.uv_b.x)/0.73;
        let model=scene.visual.w;
        let level=select(0.775,select(0.724,0.655,model>1.5),model>0.5);
        let red=in.color.r>max(0.016,2.*max(in.color.g,in.color.b)) && in.color.a<1.5;
        if red && abs(height-level)<0.088 && ax>0.25 {
            let core=1.-smoothstep(0.012,0.069,abs(height-level));
            return vec4<f32>(vec3<f32>(1.,0.004,0.009)*(0.23+core*0.19+scene.visual.x*(1.15+core*0.85)),1.);
        }
        let port=select(vec2<f32>(0.53,0.282),select(vec2<f32>(0.315,0.32),vec2<f32>(0.108,0.305),model>1.5),model>0.5);
        let radius=length(vec2<f32>(abs(ax-port.x)-0.055,height-port.y));
        if radius<0.062 && in.uv_b.y>1.83 {
            let glow=(1.-smoothstep(0.012,0.061,radius))*(0.24+scene.visual.z*5.);
            return vec4<f32>(in.color.rgb*0.38+vec3<f32>(1.,0.095,0.012)*glow,1.);
        }
    }
    if in.color.a>3.5 || (in.color.a>1.5 && in.color.a<2.5) {
        return vec4<f32>(ember(in,dir,footprint,dx,dy),1.);
    }
#endif
#ifdef VERTEX_UVS_B
    let x=abs(in.uv_b.x);
    let line=pos.y-0.57-(x-0.63)*0.18;
    if in.uv_b.y< -1.72 && x>0.46 && x<0.84 && abs(line)<0.038 {
        return vec4<f32>(vec3<f32>(3.6,4.4,5.3)*(1.-smoothstep(0.015,0.038,abs(line)))+in.color.rgb,1.);
    }
#endif
    let glass=in.color.a>2.5;
    let layer=select(4,8,glass);
    let tile=textureSampleGrad(maps,filtering,in.uv,layer,dx,dy);
    let detail=textureSampleGrad(maps,filtering,in.uv,layer+1,dx,dy);
    let trimN=relief(normal,tangent(normal),detail.xy);
    let rim=pow(1.-saturate(abs(dot(dir,trimN))),5.);
    let reflection=environment(reflect(dir,trimN),detail.z);
    let dirt=(1.-smoothstep(0.05,0.52,(in.uv.x-in.uv_b.x)/0.73))*0.22;
    let tint=select(in.color.rgb*tile.rgb*1.45,in.color.rgb*0.65+tile.rgb*0.35,glass);
    let trim=mix(min(tint,vec3<f32>(0.8)),vec3<f32>(0.09,0.061,0.042),dirt);
    indirect=trim*(0.56+0.8*ibl(trimN,3.))*detail.a;
    return vec4<f32>(indirect+reflection*(0.05+0.38*rim)*(1.-detail.z),1.);
#else
    if outdoors<0.5 {
        var fill=vec3<f32>(0.84)+ibl(normal,3.)*0.42;
        var light=fill;
#ifdef BACKDROP
        // Soft key over the turntable, amber and blue pools on the side walls.
        let floor_pos=pos.xz;
        let warm=pos-vec3<f32>(4.,2.,-3.);
        let cool=pos-vec3<f32>(-4.,2.,2.);
        let pool=exp(-0.13*dot(floor_pos,floor_pos));
        fill*=0.32+0.95*pool;
        light=fill
            +vec3<f32>(1.65,0.82,0.34)*exp(-0.069*dot(warm,warm))
            +vec3<f32>(0.22,0.61,1.58)*exp(-0.067*dot(cool,cool))+headlights(pos);
        if pos.y<0.02 {
            let footprint=abs(floor_pos)/vec2<f32>(1.13,2.38);
            contact=0.84*(1.-smoothstep(0.65,1.25,max(footprint.x,footprint.y)));
        }
#endif
        let slab=pos.y<0.002 || all(abs(in.color.rgb-vec3<f32>(0.25,0.21,0.16))<vec3<f32>(0.035));
        let layer=select(4,2,slab);
        let scale=select(1.,1./2.4,slab);
        let stain=noise(metres*0.26);
        let slabUV=metres*scale+vec2<f32>(stain*0.24,-stain*0.16);
        let base=textureSampleGrad(maps,filtering,slabUV,layer,du*scale,dv*scale);
        let detail=textureSampleGrad(maps,filtering,slabUV,layer+1,du*scale,dv*scale);
        let n=relief(normal,axis,detail.xy);
        let paint=min(select(in.color.rgb,car_paint(in.color.rgb),in.color.a>1.3 && in.color.a<1.5)*base.rgb*select(1.45,3.4,slab),vec3<f32>(0.8));
        let gloss=environment(reflect(dir,n),detail.z)*(1.-detail.z)*0.065;
        indirect=paint*fill*detail.a*(0.91+0.14*stain);
        return vec4<f32>(paint*light*detail.a*(0.91+0.14*stain)+gloss,1.);
    }
    let reflectionView=view.world_position.y<0.;
    var terrain=false;
    var color=in.color.rgb;
#ifdef CAR_BODY
    // Imported body panels carry a dedicated vertex marker. Paint is a
    // per-material value, so changing paint never rebuilds the GLB mesh.
    if in.color.a>1.3 && in.color.a<1.5 {
        color=car_paint(in.color.rgb);
    }
#endif
#ifdef BACKDROP
    if in.color.a<0.25 {
        let sky=textureSampleLevel(panorama,panorama_sampler,oct_uv(dir),0.).rgb;
        color=sky*sky*16.;
    }else
#endif
    {
        var shading_normal=normal;
        var asphalt=false;
        var reflectedLight=vec3<f32>(0.);
        var highlights=vec3<f32>(0.);
        var head=vec3<f32>(0.);
#ifndef CAR_BODY
        head=headlights(pos);
#endif
#ifdef COURSE_SURFACE
#ifndef VERTEX_TANGENTS
        let tag=in.color.a;
        asphalt=tag<0.75;
        let paving=tag>4.5;
        let shoulder=tag>1.25 && tag<1.75;
        let rail=tag>1.75 && tag<2.25;
#ifdef TRACK_STRIPS
        let foliage=false;
#else
        let foliage=tag>2.5 && tag<3.5;
#endif
        let layer=select(select(select(15,14,shoulder),17,paving),16,asphalt);
        let scale=select(select(select(1.,1./2.4,shoulder),1./1.6,paving),0.5,asphalt);
        let stains=noise(metres*0.134);
        // Keep paving joints straight. Warp both channels of irregular surfaces together.
        let warp=select(0.,stains-0.5,asphalt || shoulder);
        let roadUV=metres*scale+vec2<f32>(0.61,-0.43)*warp;
        let detail=textureSampleGrad(maps,filtering,roadUV,layer,du*scale,dv*scale);
        shading_normal=relief(normal,axis,detail.xy);
        // Invert the baker's AO term to recover cavity after filtering.
        let h=detail.z;
        let cavity=max(0.,(1.-detail.a)/0.9-0.5*max(0.,0.52-h));
        var rough=0.56-0.28*h;
        if asphalt {
            rough=0.95-0.21*h;
            color=vec3<f32>(0.05,0.051,0.054)+vec3<f32>(0.043,0.045,0.046)*h;
        } else if paving || shoulder {
            rough=select(0.89-0.18*h,0.92-0.19*h,paving);
            color=vec3<f32>(0.186,0.185,0.18)+vec3<f32>(0.16,0.156,0.15)*h;
        } else {
            color=min(color*((0.42+0.34*h)*1.45),vec3<f32>(0.8));
        }
        rough+=0.2*cavity;
        color*=detail.a*(0.86+0.14*stains);
        if foliage {
            let leaves=noise(pos.xz*4.+pos.y*3.);
            color*=0.58+0.75*leaves;
        }
        if rail{
            let streak=noise(metres*vec2<f32>(4.,0.67));
            let rust=smoothstep(0.52,0.88,streak)*(1.-smoothstep(0.,0.38,1.-fract(pos.y/0.24)));
            color=mix(color,vec3<f32>(0.19,0.061,0.018),rust*0.62);
            color*=0.69+0.31*smoothstep(0.,0.45,pos.y);
            rough+=0.18*rust;
        }
        if asphalt{
#ifdef TRACK_STRIPS
            // Broken tyre bands follow the bends. Windblown grit collects
            // just inside the kerbs and shares the existing surface grain.
            let lane=abs(in.uv.x);
            let grit=smoothstep(4.1,6.45,lane+stains*0.9);
            let dust=grit*smoothstep(0.37,0.78,h*0.51+stains*0.49);
            let rubber=1.-smoothstep(0.055,0.34,abs(abs(lane-2.85)-0.83+(stains-0.5)*0.4));
            color*=1.-0.26*rubber*(0.28+stains)-0.18*(1.-smoothstep(0.14,0.5,h));
            color=mix(color,vec3<f32>(0.157,0.106,0.065)*detail.a,dust*0.78);
            rough+=0.08*dust;
#endif
        }
#ifdef TRACK_STRIPS
        if !vertical && pos.y<0.012 && view.world_position.y>0. {
            let p=pos.xz;
            // The pavement's packed height and roughness share the same UV.
            // Drainage favours the two gutters and local depressions.
            let gutter=select(0.,smoothstep(3.8,6.1,abs(in.uv.x)),asphalt);
            let low=0.60*noise(p*0.26)+0.18*noise(p*1.83)+0.22*(1.-h)+0.13*gutter;
            let damp=smoothstep(0.18,0.44,low);
            let pool=smoothstep(0.56,0.70,low);
            rough=mix(mix(0.90,0.4+0.18*(rough-0.8),damp),0.05,pool);
            if damp>0.001 {
                reflectedLight=damp*water(in.position.xy,shading_normal,dir,rough,pool);
                shading_normal=normalize(mix(shading_normal,normal,pool*0.95));
                color*=1.-0.38*damp-0.23*pool;
            }
        }
#endif
        highlights+=select(1.,0.08,foliage)*specular(shading_normal,-dir,sun,rough,vec3<f32>(0.04))*sunlight.rgb*0.24;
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
        let ndotl=max(0.,dot(shading_normal,sun));
        if ndotl>0. && view_z > -72. {
            // scenery.rs uses one cascade ending at 72 m. The outer
            // depth check already excludes pixels beyond that cascade.
            let shadow=sample_directional_cascade(0u,0u,in.world_position,bias_normal);
            visibility=1.-0.86*(1.-shadow)*(1.-smoothstep(52.,72.,-view_z));
        }
        var ambient=road_ambient.rgb;
        if !asphalt {ambient=ibl(shading_normal,3.);}
        let direct=ndotl*sunlight.rgb*visibility;
#ifdef COURSE_SURFACE
        // Lift indirect light on terrain only, preserving the dusk sky and vehicle paint.
        indirect=color*(vec3<f32>(0.48,0.51,0.56)+ambient*1.65);
        color=(color+highlights)*(vec3<f32>(0.48,0.51,0.56)+ambient*1.65+direct*1.25+head);
#else
        indirect=color*(vec3<f32>(0.13)+ambient*1.05);
        color*=vec3<f32>(0.13)+ambient*1.05+direct*1.25+head;
#endif
        color+=head*0.038+reflectedLight;
#ifdef COURSE_SURFACE
#ifndef VERTEX_TANGENTS
        // Soft tyre and chassis contact, independent of sun cascade resolution.
        let local=pos.xz-scene.lamps.xy;
        if dot(local,local)<10. && pos.y<0.03 {
            let f=scene.lamps.zw;
            let q=abs(vec2<f32>(dot(local,vec2<f32>(-f.y,f.x)),dot(local,f)));
            let edge=max(q-vec2<f32>(0.50,1.44),vec2<f32>(0.));
            let body=1.-smoothstep(0.17,0.94,length(edge*vec2<f32>(1.04,0.85)));
            let tyre=1.-smoothstep(0.11,0.4,length(q-vec2<f32>(0.87,1.37)));
            contact=max(0.68*body,0.91*tyre);
        }
#endif
#endif
        terrain=true;
        // The reflection camera already renders at half resolution.
        if reflectionView {
            let haze=mix(vec3<f32>(0.19,0.20,0.26),sunlight.rgb*0.62,exp(-3.*distance(dir,sun)));
            let fog=1.-exp(-0.008*max(0.,length(ray)-9.));
            color=mix(color,haze,fog);
        }
    }
    let rain=select(0.16*drizzle(in.position.xy),0.,reflectionView);
    // Contact never exceeds 0.91. Reserve upper UNORM codes for fog
    // classes and the amount of sharp rain layered over the terrain.
    if terrain && contact==0. && !reflectionView {
        contact=(233.+round(rain*125.))/255.;
    }
    indirect*=1.-rain;
    return vec4<f32>(mix(color,vec3<f32>(0.82,0.84,0.91),rain),1.);
#endif
}

// Linear scene colour. The camera applies ACES once after the complete scene.
@fragment
fn fragment(in:VertexOutput)->Lighting{
    let hdr=shade(in);
    return lighting(hdr,indirect,contact,geometry);
}
