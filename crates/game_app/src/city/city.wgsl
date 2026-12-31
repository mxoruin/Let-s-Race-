struct CityView {
    clip: mat4x4<f32>,
    eye: vec4<f32>,
}
@group(0) @binding(0) var<uniform> camera: CityView;
struct Output {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec3<f32>,
}
@vertex fn vertex(@location(0) local: vec4<f32>, @location(1) normal: vec4<f32>,
    @location(2) origin: vec4<f32>, @location(3) dims: vec4<f32>, @location(4) paint: vec4<f32>) -> Output {
    let c = cos(origin.w);
    let s = sin(origin.w);
    let a = cos(dims.w);
    let b = sin(dims.w);
    let rot = mat3x3<f32>(vec3<f32>(c*a,b,-s*a),vec3<f32>(-c*b,a,s*b),vec3<f32>(s,0.,c));
    let p = origin.xyz + rot * (local.xyz * dims.xyz);
    let n = normalize(rot * (normal.xyz / dims.xyz));
    let sun = max(dot(n,vec3<f32>(-0.12,0.18,-0.976)),0.);
    let sky = vec3<f32>(0.53,0.62,0.77) * (0.72 + n.y*0.25 + 0.28*smoothstep(0.,22.,p.y));
    let light = sky + vec3<f32>(1.32,0.77,0.41)*sun;
    let color = paint.rgb * (light * local.w + paint.w) + vec3<f32>(1.6,1.22,0.74)*normal.w;
    let haze = 1. - exp(-0.0055*max(distance(camera.eye.xyz,p)-18.,0.));
    var out: Output;
    out.position = camera.clip * vec4<f32>(p,1.);
    out.color = mix(color,vec3<f32>(0.39,0.33,0.31),haze);
    return out;
}
@fragment fn fragment(in: Output) -> @location(0) vec4<f32> {
    return vec4<f32>(in.color,1.);
}
