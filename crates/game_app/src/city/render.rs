use super::*;
use bevy::{
    asset::{load_internal_asset, weak_handle},
    core_pipeline::core_3d::{
        graph::{Core3d, Node3d},
        CORE_3D_DEPTH_FORMAT,
    },
    ecs::query::QueryItem,
    render::{
        mesh::VertexBufferLayout,
        render_graph::{
            NodeRunError, RenderGraphApp, RenderGraphContext, RenderLabel, ViewNode, ViewNodeRunner,
        },
        render_resource::*,
        renderer::{RenderContext, RenderDevice, RenderQueue},
        view::{ExtractedView, ViewDepthTexture, ViewTarget},
        Render, RenderApp, RenderSet,
    },
};
use std::{
    ops::Range,
    sync::atomic::{AtomicBool, Ordering},
};
const SHADER: Handle<Shader> = weak_handle!("03dc6e97-5242-45c1-8c14-338304ec5379");
pub(super) fn install(app: &mut App) {
    load_internal_asset!(app, SHADER, "city.wgsl", Shader::from_wgsl);
    app.sub_app_mut(RenderApp)
        .add_render_graph_node::<ViewNodeRunner<AvenueNode>>(Core3d, CityLabel)
        .add_render_graph_edges(
            Core3d,
            (Node3d::EndMainPass, CityLabel, Node3d::Tonemapping),
        )
        .add_systems(Render, prepare_gpu.in_set(RenderSet::PrepareResources));
}
#[derive(Resource)]
struct CityGpu {
    pipeline: CachedRenderPipelineId,
    tyre_pipeline: CachedRenderPipelineId,
    tyre_buffer: Buffer,
    vertices: Buffer,
    indices: Buffer,
    ranges: Vec<Range<u32>>,
    uniform: Buffer,
    bind: BindGroup,
    instances: Option<Buffer>,
    draws: Vec<(Range<u32>, Range<u32>)>,
    stats: AtomicBool,
    source: Option<Arc<Batches>>,
    staging: Vec<Record>,
}
fn stream_layout(start: u32, count: u32, step_mode: VertexStepMode) -> VertexBufferLayout {
    VertexBufferLayout {
        array_stride: 16 * count as u64,
        step_mode,
        attributes: (0..count)
            .map(|i| VertexAttribute {
                format: VertexFormat::Float32x4,
                offset: 16 * i as u64,
                shader_location: start + i,
            })
            .collect(),
    }
}
impl CityGpu {
    fn new(
        device: &RenderDevice,
        cache: &PipelineCache,
        maps: &bevy::render::texture::GpuImage,
    ) -> Self {
        let mut mesh = shapes::MeshData::default();
        let ranges = KINDS
            .into_iter()
            .map(|k| {
                let first = mesh.indices.len() as u32;
                mesh.shape(k);
                first..mesh.indices.len() as u32
            })
            .collect();
        let vertices = device.create_buffer_with_data(&BufferInitDescriptor {
            label: Some("city templates"),
            contents: bytemuck::cast_slice(&mesh.vertices),
            usage: BufferUsages::VERTEX,
        });
        let indices = device.create_buffer_with_data(&BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&mesh.indices),
            usage: BufferUsages::INDEX,
        });
        let uniform = device.create_buffer(&BufferDescriptor {
            label: None,
            size: 80,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(
            "city view",
            &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::VERTEX,
                    ty: BindingType::Buffer {
                        ty: BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 2,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Sampler(SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        );
        let bind = device.create_bind_group(
            "city view",
            &layout,
            &[
                BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(&maps.texture_view),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::Sampler(&maps.sampler),
                },
            ],
        );
        let mut descriptor = RenderPipelineDescriptor {
            label: Some("avenue".into()),
            layout: vec![layout],
            push_constant_ranges: vec![],
            vertex: VertexState {
                shader: SHADER.clone(),
                shader_defs: vec![],
                entry_point: "vertex".into(),
                buffers: vec![
                    stream_layout(0, 2, VertexStepMode::Vertex),
                    stream_layout(2, 4, VertexStepMode::Instance),
                ],
            },
            primitive: PrimitiveState {
                cull_mode: Some(Face::Back),
                ..default()
            },
            depth_stencil: Some(DepthStencilState {
                format: CORE_3D_DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: CompareFunction::GreaterEqual,
                stencil: default(),
                bias: default(),
            }),
            multisample: default(),
            fragment: Some(FragmentState {
                shader: SHADER.clone(),
                shader_defs: vec![],
                entry_point: "fragment".into(),
                targets: vec![Some(ColorTargetState {
                    format: ViewTarget::TEXTURE_FORMAT_HDR,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
            }),
            zero_initialize_workgroup_memory: false,
        };
        let pipeline = cache.queue_render_pipeline(descriptor.clone());
        descriptor.label = Some("tyre trails".into());
        descriptor.vertex.entry_point = "trail_vertex".into();
        descriptor.vertex.buffers = vec![stream_layout(0, 2, VertexStepMode::Instance)];
        descriptor.primitive.cull_mode = None;
        descriptor
            .depth_stencil
            .as_mut()
            .unwrap()
            .depth_write_enabled = false;
        let frag = descriptor.fragment.as_mut().unwrap();
        frag.entry_point = "trail_fragment".into();
        frag.targets[0].as_mut().unwrap().blend = Some(BlendState::ALPHA_BLENDING);
        let tyre_pipeline = cache.queue_render_pipeline(descriptor);
        let tyre_buffer = device.create_buffer(&BufferDescriptor {
            label: Some("tyre samples"),
            size: (tyre_fx::CAP * 32) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipeline,
            tyre_pipeline,
            tyre_buffer,
            vertices,
            indices,
            ranges,
            uniform,
            bind,
            instances: None,
            draws: vec![],
            stats: AtomicBool::new(false),
            source: None,
            staging: vec![],
        }
    }
}
fn prepare_gpu(
    mut commands: Commands,
    city: Option<Res<VisibleCity>>,
    gpu: Option<ResMut<CityGpu>>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    cache: Res<PipelineCache>,
    finishes: Option<Res<crate::weather::FinishMaps>>,
    images: Res<bevy::render::render_asset::RenderAssets<bevy::render::texture::GpuImage>>,
) {
    let Some(mut gpu) = gpu else {
        if let Some(maps) = finishes.and_then(|m| images.get(&m.0)) {
            commands.insert_resource(CityGpu::new(&device, &cache, maps));
        }
        return;
    };
    let Some(batch) = city.as_ref().and_then(|c| c.0.as_ref()) else {
        if gpu.source.is_some() {
            gpu.source = None;
            gpu.draws.clear();
        }
        return;
    };
    if gpu.source.as_ref().is_some_and(|s| Arc::ptr_eq(s, batch)) {
        return;
    }
    let gpu = &mut *gpu;
    gpu.source = Some(batch.clone());
    gpu.draws.clear();
    gpu.staging.clear();
    for (mesh, items) in gpu.ranges.iter().zip(&batch.0) {
        if items.is_empty() {
            continue;
        }
        let start = gpu.staging.len() as u32;
        gpu.staging.extend_from_slice(items);
        gpu.draws
            .push((mesh.clone(), start..gpu.staging.len() as u32));
    }
    let bytes = bytemuck::cast_slice(&gpu.staging);
    if gpu
        .instances
        .as_ref()
        .is_none_or(|b| b.size() < bytes.len() as u64)
    {
        gpu.instances = Some(device.create_buffer(&BufferDescriptor {
            label: Some("city instances"),
            size: bytes.len().next_power_of_two() as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }));
    }
    queue.write_buffer(gpu.instances.as_ref().unwrap(), 0, bytes);
    gpu.stats.store(true, Ordering::Relaxed);
}
#[derive(RenderLabel, Hash, Debug, Clone, PartialEq, Eq)]
struct CityLabel;
#[derive(Default)]
struct AvenueNode;
impl ViewNode for AvenueNode {
    type ViewQuery = (
        &'static ExtractedView,
        &'static ViewTarget,
        &'static ViewDepthTexture,
    );
    fn run<'w>(
        &self,
        _: &mut RenderGraphContext,
        ctx: &mut RenderContext<'w>,
        (view, target, depth): QueryItem<'w, Self::ViewQuery>,
        world: &'w World,
    ) -> Result<(), NodeRunError> {
        let Some(gpu) = world.get_resource::<CityGpu>() else {
            return Ok(());
        };
        if gpu.draws.is_empty() || !view.hdr {
            return Ok(());
        }
        let Some(pipeline) = world
            .resource::<PipelineCache>()
            .get_render_pipeline(gpu.pipeline)
        else {
            return Ok(());
        };
        let clip = view.clip_from_world.unwrap_or_else(|| {
            view.clip_from_view * view.world_from_view.compute_matrix().inverse()
        });
        let mut data = [0f32; 20];
        data[..16].copy_from_slice(&clip.to_cols_array());
        data[16..].copy_from_slice(&view.world_from_view.translation().extend(1.).to_array());
        world
            .resource::<RenderQueue>()
            .write_buffer(&gpu.uniform, 0, bytemuck::cast_slice(&data));
        let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
            label: Some("Avenue"),
            color_attachments: &[Some(target.get_color_attachment())],
            depth_stencil_attachment: Some(depth.get_attachment(StoreOp::Store)),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_render_pipeline(pipeline);
        pass.set_bind_group(0, &gpu.bind, &[]);
        pass.set_vertex_buffer(0, gpu.vertices.slice(..));
        pass.set_vertex_buffer(1, gpu.instances.as_ref().unwrap().slice(..));
        pass.set_index_buffer(gpu.indices.slice(..), 0, IndexFormat::Uint32);
        let mut copies = 0;
        let mut calls = 0;
        for (mesh, instances) in &gpu.draws {
            pass.draw_indexed(mesh.clone(), 0, instances.clone());
            copies += instances.len();
            calls += 1;
        }
        if let Some(fx) = world
            .get_resource::<tyre_fx::Spray>()
            .filter(|fx| fx.count > 0)
        {
            if let Some(trails) = world
                .resource::<PipelineCache>()
                .get_render_pipeline(gpu.tyre_pipeline)
            {
                world.resource::<RenderQueue>().write_buffer(
                    &gpu.tyre_buffer,
                    0,
                    bytemuck::cast_slice(&fx.data[..fx.count]),
                );
                pass.set_render_pipeline(trails);
                pass.set_bind_group(0, &gpu.bind, &[]);
                pass.set_vertex_buffer(0, gpu.tyre_buffer.slice(..));
                pass.draw(0..6, 0..fx.count as u32);
            }
        }
        if gpu.stats.swap(false, Ordering::Relaxed) {
            info!("CityDraw copies={copies} calls={calls}");
        }
        Ok(())
    }
}
