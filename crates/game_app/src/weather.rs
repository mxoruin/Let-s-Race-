use bevy::{
    asset::{load_internal_asset, weak_handle},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::{mesh::MeshVertexBufferLayoutRef, render_resource::*},
};
const SHADER: Handle<Shader> = weak_handle!("cdca43e1-17d0-41bd-b289-25b5bb700959");

pub struct Evening;
impl Plugin for Evening {
    fn build(&self, app: &mut App) {
        load_internal_asset!(app, SHADER, "evening.wgsl", Shader::from_wgsl);
        app.add_plugins(MaterialPlugin::<Surface>::default());
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct Surface {
    #[uniform(0)]
    pub outdoors: f32,
    #[texture(1)]
    #[sampler(2)]
    pub cracks: Handle<Image>,
}
impl Material for Surface {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn specialize(
        _: &MaterialPipeline<Self>,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}
