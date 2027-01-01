use bevy::{
    asset::{load_internal_asset, weak_handle},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::{mesh::MeshVertexBufferLayoutRef, render_resource::*},
};
const PLANE: Handle<Shader> = weak_handle!("a190952d-c13e-42d7-ab6f-6efef9e30ee2");
const SHADER: Handle<Shader> = weak_handle!("cdca43e1-17d0-41bd-b289-25b5bb700959");

use bevy::render::{
    extract_resource::{ExtractResource, ExtractResourcePlugin},
    renderer::{RenderDevice, RenderQueue},
    Render, RenderApp, RenderSet,
};

// Upload the exact pose for this render frame, even when the main world is
// already simulating the next. Keep material bindings stable across frames.
#[derive(Resource, Clone, ExtractResource)]
pub struct Beams {
    pub buffer: Buffer,
    pub(crate) pose: Vec4,
    visual: Vec4,
}
impl Beams {
    pub fn new(device: &RenderDevice) -> Self {
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some("Headlight pose"),
            size: 32,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            buffer,
            pose: Vec4::new(0., 0., 0., -1.),
            visual: Vec4::ZERO,
        }
    }
}
fn follow_vehicle(
    s: Res<crate::Session>,
    car: Single<&Transform, With<crate::Vehicle>>,
    mut lamps: ResMut<Beams>,
    capture: Res<crate::visuals::Capture>,
) {
    let reverse = s.car.gear < 0 && !s.controls.manual;
    let braking = s.controls.handbrake
        || if reverse {
            s.controls.gas
        } else {
            s.controls.brake
        };
    let heat = (s.car.rpm / 8000.).clamp(0., 1.);
    let visual = Vec4::new(
        if braking { 1. } else { 0. },
        capture
            .frame
            .map_or(-1., |f| f as f32 / game_core::HZ as f32),
        heat * heat
            * (if s.controls.gas { 1. } else { 0.48 })
            * (0.9 + 0.1 * (s.car.seconds * 36.).sin()),
        s.model as f32,
    );
    if lamps.visual != visual {
        lamps.visual = visual;
    }
    let forward = car.forward();
    let pose = Vec4::new(car.translation.x, car.translation.z, forward.x, forward.z);
    if lamps.pose != pose {
        lamps.pose = pose;
    }
}
fn upload(lamps: Option<Res<Beams>>, queue: Res<RenderQueue>) {
    let Some(lamps) = lamps else { return };
    if !lamps.is_changed() {
        return;
    }
    let mut bytes = [0u8; 32];
    for (out, v) in bytes.chunks_exact_mut(4).zip(
        lamps
            .pose
            .to_array()
            .into_iter()
            .chain(lamps.visual.to_array()),
    ) {
        out.copy_from_slice(&v.to_le_bytes());
    }
    queue.write_buffer(&lamps.buffer, 0, &bytes);
}
pub struct Evening;
impl Plugin for Evening {
    fn build(&self, app: &mut App) {
        const FINISH: Handle<Shader> = weak_handle!("ecd887bc-b60b-42ca-b438-21e8bb84236f");
        load_internal_asset!(app, FINISH, "finish.wgsl", Shader::from_wgsl);
        load_internal_asset!(app, PLANE, "plane.wgsl", Shader::from_wgsl);
        load_internal_asset!(app, SHADER, "evening.wgsl", Shader::from_wgsl);
        app.add_plugins((
            MaterialPlugin::<Surface>::default(),
            ExtractResourcePlugin::<FinishMaps>::default(),
            ExtractResourcePlugin::<Beams>::default(),
        ))
        .add_systems(PostUpdate, follow_vehicle);
        app.sub_app_mut(RenderApp)
            .add_systems(Render, upload.in_set(RenderSet::PrepareResources));
    }
}

#[derive(Resource, Clone, ExtractResource)]
pub struct FinishMaps(pub Handle<Image>);
pub fn finishes() -> Image {
    use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
    let mut image = Image::new_uninit(
        Extent3d {
            width: 256,
            height: 256,
            depth_or_array_layers: 20,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8Unorm,
        bevy::render::render_asset::RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = 9;
    image.data = Some(include_bytes!(concat!(env!("OUT_DIR"), "/surfaces.bin")).to_vec());
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        anisotropy_clamp: 8,
        ..ImageSamplerDescriptor::linear()
    });
    image
}
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(Layer)]
pub struct Surface {
    pub layer: Kind,
    pub paint: Paint,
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
    #[storage(9, read_only, buffer)]
    pub headlights: Buffer,
    #[uniform(10)]
    pub sun: Vec4,
    #[uniform(11)]
    pub tint: Vec4,
    #[texture(12)]
    #[sampler(13)]
    pub lattice: Handle<Image>,
    #[texture(14)]
    #[sampler(15)]
    pub ground: Handle<Image>,
    #[texture(16)]
    pub rain: Handle<Image>,
    #[uniform(17)]
    pub road_ambient: Vec4,
    #[texture(18, dimension = "2d_array")]
    #[sampler(19)]
    pub finishes: Handle<Image>,
    #[texture(20)]
    #[sampler(21)]
    pub reflection: Handle<Image>,
}
#[derive(Clone, Copy, Debug, Hash, Eq, PartialEq)]
pub enum Kind {
    Backdrop,
    Vehicle,
    Course,
}
#[derive(Clone, Copy, Debug, Hash, Eq, PartialEq)]
pub enum Paint {
    Pearl,
    Red,
    Ice,
}
#[derive(Clone, Copy, Debug, Hash, Eq, PartialEq)]
pub struct Layer {
    kind: Kind,
    paint: Paint,
}
impl From<&Surface> for Layer {
    fn from(surface: &Surface) -> Self {
        Layer {
            kind: surface.layer,
            paint: surface.paint,
        }
    }
}
impl Material for Surface {
    fn alpha_mode(&self) -> AlphaMode {
        // Bevy draws the mask phase after opaque geometry in the same pass.
        // No discard in the shader, so hidden clouds can fail early depth.
        if self.layer == Kind::Backdrop {
            AlphaMode::Mask(0.)
        } else {
            AlphaMode::Opaque
        }
    }
    fn vertex_shader() -> ShaderRef {
        PLANE.into()
    }
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn specialize(
        _: &MaterialPipeline<Self>,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(fragment) = &mut descriptor.fragment {
            crate::depth::targets(fragment);
            let layer = match key.bind_group_data {
                Layer {
                    kind: Kind::Backdrop,
                    ..
                } => "BACKDROP",
                Layer {
                    kind: Kind::Vehicle,
                    ..
                } => "CAR_BODY",
                Layer {
                    kind: Kind::Course, ..
                } => "COURSE_SURFACE",
            };
            descriptor.vertex.shader_defs.push(layer.into());
            fragment.shader_defs.push(layer.into());
            if key.bind_group_data.kind == Kind::Course
                && layout.0.contains(Mesh::ATTRIBUTE_UV_0)
                && !layout.0.contains(Mesh::ATTRIBUTE_TANGENT)
            {
                descriptor.vertex.shader_defs.push("TRACK_STRIPS".into());
                fragment.shader_defs.push("TRACK_STRIPS".into());
            }
        }
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}
