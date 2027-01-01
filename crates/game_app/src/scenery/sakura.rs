use super::*;
use bevy::{
    asset::{load_internal_asset, weak_handle},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    render::{mesh::MeshVertexBufferLayoutRef, render_resource::*},
};
const BLOOM: Handle<Shader> = weak_handle!("679c4052-3092-413c-86c7-ec571f4f599c");
const SHADOW: Handle<Shader> = weak_handle!("b368c175-562b-4a2d-b6ee-1e42b5cb02fe");
pub fn install(app: &mut App) {
    load_internal_asset!(app, BLOOM, "sakura.wgsl", Shader::from_wgsl);
    load_internal_asset!(app, SHADOW, "sakura_shadow.wgsl", Shader::from_wgsl);
    app.add_plugins(MaterialPlugin::<Tree>::default());
}
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct Tree {
    #[texture(0)]
    #[sampler(1)]
    bark: Handle<Image>,
    #[texture(2)]
    #[sampler(3)]
    blossom: Handle<Image>,
}
impl Material for Tree {
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Mask(0.18)
    }
    fn fragment_shader() -> ShaderRef {
        BLOOM.into()
    }
    fn prepass_fragment_shader() -> ShaderRef {
        SHADOW.into()
    }
    fn specialize(
        _: &MaterialPipeline<Self>,
        d: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(f) = &mut d.fragment {
            crate::depth::targets(f);
        }
        d.primitive.cull_mode = None;
        Ok(())
    }
}
pub fn material(images: &mut Assets<Image>, oak: bool) -> Tree {
    use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
    let mut add = |width, data: &[u8]| {
        let mut img = Image::new_uninit(
            Extent3d {
                width,
                height: 1024,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        );
        img.texture_descriptor.mip_level_count = 11;
        img.data = Some(data.to_vec());
        img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            ..ImageSamplerDescriptor::linear()
        });
        images.add(img)
    };
    if oak {
        return Tree {
            bark: add(1024, include_bytes!(concat!(env!("OUT_DIR"), "/oak_trunk"))),
            blossom: add(1024, include_bytes!(concat!(env!("OUT_DIR"), "/oak_leaf"))),
        };
    }
    Tree {
        bark: add(512, include_bytes!(concat!(env!("OUT_DIR"), "/bark"))),
        blossom: add(1024, include_bytes!(concat!(env!("OUT_DIR"), "/blossom"))),
    }
}
pub fn mesh(data: &[u8]) -> Mesh {
    let count = u32::from_le_bytes(data[..4].try_into().unwrap()) as usize;
    let (verts, faces) = data[4..].split_at(count * 32);
    let mut points = Vec::with_capacity(count);
    let mut normals = Vec::with_capacity(count);
    let mut uv = Vec::with_capacity(count);
    for v in verts.chunks_exact(32) {
        let [x, y, z, nx, ny, nz, u, w] = bytemuck::pod_read_unaligned::<[f32; 8]>(v);
        points.push([x, y, z]);
        normals.push([nx, ny, nz]);
        uv.push([u, w]);
    }
    let indices = faces
        .chunks_exact(2)
        .map(|p| u16::from_le_bytes([p[0], p[1]]))
        .collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_indices(Indices::U16(indices))
}
