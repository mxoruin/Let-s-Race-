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
#[bind_group_data(Layer)]
pub struct Surface {
    pub layer: Layer,
    #[uniform(0)]
    pub outdoors: f32,
    #[texture(1)]
    #[sampler(2)]
    pub cracks: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    pub environment: Handle<Image>,
    #[texture(5)]
    #[sampler(6)]
    pub sky: Handle<Image>,
    #[texture(7)]
    #[sampler(8)]
    pub filtered: Handle<Image>,
    #[uniform(9)]
    pub headlights: Vec4,
    #[uniform(10)]
    pub sun: Vec4,
    #[uniform(11)]
    pub tint: Vec4,
}
#[derive(Clone, Copy, Debug, Hash, Eq, PartialEq)]
pub enum Layer {
    Backdrop,
    Vehicle,
    Course,
}
impl From<&Surface> for Layer {
    fn from(surface: &Surface) -> Self {
        surface.layer
    }
}
impl Material for Surface {
    fn alpha_mode(&self) -> AlphaMode {
        // Bevy draws the mask phase after opaque geometry in the same pass.
        // No discard in the shader, so hidden clouds can fail early depth.
        if self.layer == Layer::Backdrop {
            AlphaMode::Mask(0.)
        } else {
            AlphaMode::Opaque
        }
    }
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn specialize(
        _: &MaterialPipeline<Self>,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(fragment) = &mut descriptor.fragment {
            let layer = match key.bind_group_data {
                Layer::Backdrop => "BACKDROP",
                Layer::Vehicle => "CAR_BODY",
                Layer::Course => "COURSE_SURFACE",
            };
            fragment.shader_defs.push(layer.into());
        }
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}
