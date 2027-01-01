#import bevy_pbr::{
    mesh_functions,
    forward_io::{Vertex, VertexOutput},
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
}

// Keep the opaque fragment stage eligible for early depth rejection.
// Each road strip and the backdrop floor use separate, planar quads.
@vertex fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let m=mesh_functions::get_world_from_local(v.instance_index);
    out.world_position=mesh_functions::mesh_position_local_to_world(m,vec4<f32>(v.position,1.));
    out.position=position_world_to_clip(out.world_position.xyz);
#ifdef VERTEX_COLORS
    out.color=v.color;
#endif
#ifdef VERTEX_NORMALS
    out.world_normal=mesh_functions::mesh_normal_local_to_world(v.normal,v.instance_index);
#endif
#ifdef VERTEX_TANGENTS
    out.world_tangent=mesh_functions::mesh_tangent_local_to_world(m,v.tangent,v.instance_index);
#endif
#ifdef VERTEX_UVS_A
    out.uv=v.uv;
#endif
#ifdef VERTEX_UVS_B
    out.uv_b=v.uv_b;
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index=v.instance_index;
#endif
    if view.world_position.y<0. {
#ifdef BACKDROP
        if v.color.a>0.25 {out.position=vec4<f32>(0.,0.,-1.,1.);}
#endif
#ifdef TRACK_STRIPS
        if out.world_position.y<0.012 && (v.color.a<1.75 || v.color.a>2.25) {
            out.position=vec4<f32>(0.,0.,-1.,1.);
        }
#endif
    }
    return out;
}
