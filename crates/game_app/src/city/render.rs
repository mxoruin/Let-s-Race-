use super::*;
// The first kind supplies the shared mesh. Keep separate district lists
// for visibility and preserve front-to-back order within each draw.
const TEMPLATES: [&[Kind]; 10] = [
    &[Tower, Wire, Roof],
    &[Wall, Stripe, Window],
    &[Frame],
    &[FlatFrame],
    &[Ledge],
    &[Balcony],
    &[Pipe],
    &[Door],
    &[Sign],
    &[Lamp],
];
use bevy::{
    asset::{load_internal_asset, weak_handle},
    core_pipeline::core_3d::{Opaque3d, Opaque3dBatchSetKey, Opaque3dBinKey, CORE_3D_DEPTH_FORMAT},
    ecs::{
        component::Tick,
        query::ROQueryItem,
        system::{lifetimeless::SRes, SystemParamItem},
    },
    render::{
        mesh::VertexBufferLayout,
        primitives::Frustum,
        render_phase::{
            AddRenderCommand, BinnedRenderPhaseType, DrawFunctions, InputUniformIndex,
            RenderCommand, RenderCommandResult, TrackedRenderPass, ViewBinnedRenderPhases,
        },
        render_resource::*,
        renderer::{RenderDevice, RenderQueue},
        view::{ExtractedView, ViewTarget},
        Render, RenderApp, RenderSet,
    },
};
use std::{
    ops::Range,
    sync::atomic::{AtomicBool, Ordering},
};
pub(super) static READY: AtomicBool = AtomicBool::new(false);
const SHADER: Handle<Shader> = weak_handle!("03dc6e97-5242-45c1-8c14-338304ec5379");
pub(super) fn install(app: &mut App) {
    load_internal_asset!(app, SHADER, "city.wgsl", Shader::from_wgsl);
    app.sub_app_mut(RenderApp)
        .add_render_command::<Opaque3d, DrawCity>()
        .add_systems(Render, queue_city.in_set(RenderSet::Queue))
        .add_systems(Render, prepare_gpu.in_set(RenderSet::PrepareResources));
}
// Transform template bounds once, matching the rotation in city.wgsl.
// The sphere gives a quick plane test. Refine straddlers with the box.
pub(super) struct Bounds {
    center: bevy::math::Vec3A,
    half: bevy::math::Vec3A,
    radius: f32,
}
impl Bounds {
    pub(super) fn new(r: &Record, local: &bevy::render::primitives::Aabb) -> Self {
        let (c, s) = (r[3], r[7]);
        let b = if r[15] == 1. { 0. } else { r[15] };
        let a = (1. - b * b).sqrt();
        let x = Vec3::new(c * a, b, -s * a) * r[4];
        let y = Vec3::new(-c * b, a, s * b) * r[5];
        let z = Vec3::new(s, 0., c) * r[6];
        let p = local.center;
        let h = local.half_extents;
        let center = Vec3::from_slice(r) + x * p.x + y * p.y + z * p.z;
        let half = x.abs() * h.x + y.abs() * h.y + z.abs() * h.z + Vec3::splat(0.02);
        let radius = (Vec3::from(h) * Vec3::from_slice(&r[4..])).length() + 0.04;
        Self {
            center: center.into(),
            half: half.into(),
            radius,
        }
    }
    fn visible(&self, f: &Frustum, mirror_y: Option<f32>) -> bool {
        let mut center = self.center;
        let mut half = self.half;
        let mut radius = self.radius;
        if let Some(y) = mirror_y.filter(|_| center.y < half.y) {
            // The mirror shader extends foundations down to the eye,
            // or clamps vertices to the water plane.
            let lo = (center.y - half.y).min(y - 0.12);
            let hi = (center.y + half.y).max(0.02);
            center.y = (lo + hi) * 0.5;
            half.y = (hi - lo) * 0.5;
            radius = half.length();
        }
        // Infinite reverse-Z projection has no finite far plane.
        let p = center.extend(1.);
        f.half_spaces[..5].iter().all(|plane| {
            let d = plane.normal_d().dot(p);
            d >= 0. || (d >= -radius && d >= -plane.normal().abs().dot(half))
        })
    }
}
#[derive(Resource)]
struct CityGpu {
    pipeline: CachedRenderPipelineId,
    tyre_pipeline: CachedRenderPipelineId,
    tyre_buffer: Buffer,
    vertices: Buffer,
    indices: Buffer,
    trail_start: u32,
    ranges: Vec<Range<u32>>,
    uniform: Buffer,
    bind: BindGroup,
    reflected: BindGroup,
    mirror_uniform: Buffer,
    instances: Option<Buffer>,
    draws: Vec<(Range<u32>, [Range<u32>; 2])>,
    stats: AtomicBool,
    source: Option<Arc<CityWindow>>,
    staging: Vec<Record>,
    visible: Vec<u8>,
    occluders: Vec<occlusion::Wedge>,
    ends: [u32; TEMPLATES.len()],
    previous_clip: Option<(Mat4, Option<Mat4>)>,
    cuts: [[u32; 2]; TEMPLATES.len()],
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
        let ranges = TEMPLATES
            .into_iter()
            .map(|kinds| {
                let first = mesh.indices.len() as u32;
                mesh.shape(kinds[0]);
                first..mesh.indices.len() as u32
            })
            .collect();
        let before = mesh.vertices.len();
        let keep = indexing::remap(before, &mut mesh.indices, |i| {
            mesh.vertices[i].map(f32::to_bits)
        });
        indexing::gather(&mut mesh.vertices, &keep);
        info!(
            "LR_INDEX kind=city before={before} after={} corners={}",
            keep.len(),
            mesh.indices.len()
        );
        // Append one shared quad after the template ranges.
        let trail_start = mesh.indices.len() as u32;
        mesh.indices.extend([0, 1, 2, 0, 2, 3]);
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
                    visibility: ShaderStages::VERTEX_FRAGMENT,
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
        let mirror_uniform = device.create_buffer(&BufferDescriptor {
            label: Some("reflected city"),
            size: 80,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let reflected = device.create_bind_group(
            "reflected city",
            &layout,
            &BindGroupEntries::sequential((
                mirror_uniform.as_entire_binding(),
                &maps.texture_view,
                &maps.sampler,
            )),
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
        crate::depth::targets(descriptor.fragment.as_mut().unwrap());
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
        frag.targets[1].as_mut().unwrap().blend = Some(BlendState {
            color: BlendState::ALPHA_BLENDING.color,
            alpha: BlendComponent {
                src_factor: BlendFactor::Zero,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            },
        });
        frag.targets[2].as_mut().unwrap().write_mask = ColorWrites::empty();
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
            trail_start,
            ranges,
            uniform,
            bind,
            reflected,
            mirror_uniform,
            instances: None,
            draws: vec![],
            stats: AtomicBool::new(false),
            source: None,
            staging: vec![],
            visible: vec![],
            occluders: vec![],
            ends: [0; TEMPLATES.len()],
            previous_clip: None,
            cuts: [[0; 2]; TEMPLATES.len()],
        }
    }
}
fn prepare_gpu(
    mut commands: Commands,
    city: Option<Res<VisibleCity>>,
    views: Query<(&ExtractedView, &bevy::render::camera::ExtractedCamera)>,
    gpu: Option<ResMut<CityGpu>>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    fx: Option<Res<tyre_fx::Spray>>,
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
    let Some((view, _)) = views.iter().find(|(view, c)| view.hdr && c.order == 0) else {
        return;
    };
    let clip = view
        .clip_from_world
        .unwrap_or_else(|| view.clip_from_view * view.world_from_view.compute_matrix().inverse());
    let gpu = &mut *gpu;
    let new_area = !gpu.source.as_ref().is_some_and(|s| Arc::ptr_eq(s, batch));
    if let Some(fx) = fx.filter(|f| f.count > 0 && (new_area || f.is_changed())) {
        queue.write_buffer(
            &gpu.tyre_buffer,
            0,
            bytemuck::cast_slice(&fx.data[..fx.count]),
        );
    }
    let mirror = views
        .iter()
        .find(|(v, c)| v.hdr && c.order < 0)
        .map(|(v, _)| {
            let matrix = v
                .clip_from_world
                .unwrap_or_else(|| v.clip_from_view * v.world_from_view.compute_matrix().inverse());
            (matrix, v.world_from_view.translation())
        });
    let key = (clip, mirror.map(|m| m.0));
    if !new_area && gpu.previous_clip == Some(key) {
        return;
    }
    gpu.previous_clip = Some(key);
    let mut data = [0f32; 20];
    data[..16].copy_from_slice(&clip.to_cols_array());
    data[16..].copy_from_slice(&view.world_from_view.translation().extend(1.).to_array());
    queue.write_buffer(&gpu.uniform, 0, bytemuck::cast_slice(&data));

    // Reject only fully offscreen templates. Lamp origins sit at their foot.
    let reflected = mirror.map(|(matrix, pos)| {
        data[..16].copy_from_slice(&matrix.to_cols_array());
        data[16..].copy_from_slice(&pos.extend(1.).to_array());
        queue.write_buffer(&gpu.mirror_uniform, 0, bytemuck::cast_slice(&data));
        (Frustum::from_clip_from_world(&matrix), pos.y)
    });
    let frustum = Frustum::from_clip_from_world(&clip);
    // Both eyes have identical horizontal positions. Only use solid
    // foundations that span both eyes and keep the towers themselves.
    let eye = view.world_from_view.translation();
    gpu.occluders.clear();
    gpu.occluders.extend(batch.towers().filter_map(|t| {
        let delta = Vec3::from_slice(t).xz() - eye.xz();
        if delta.length_squared() > 145. * 145. || t[1] - t[5] * 0.5 >= -0.52 {
            return None;
        }
        occlusion::Wedge::new(t, eye)
    }));
    if new_area {
        gpu.visible.resize(batch.capacity, 0);
        gpu.staging.resize(batch.capacity, [0.; 16]);
        gpu.source = Some(batch.clone());
    }
    // Reserve a fixed range per template for this district. Losing one
    // window no longer shifts every subsequent template on the GPU.
    let mut spans = [const { 0usize..0usize }; TEMPLATES.len()];
    let mut used = 0;
    let mut start = 0;
    gpu.draws.clear();
    for (k, kinds) in TEMPLATES.into_iter().enumerate() {
        let mut next = start;
        let mut changed = new_area;
        for &kind in kinds.iter().rev() {
            for &index in &batch.ids[kind as usize] {
                let i = next;
                next += 1;
                let id = index as usize;
                let bounds = &batch.pool.bounds[id];
                let main = bounds.visible(&frustum, None);
                let reflection = reflected
                    .as_ref()
                    .is_some_and(|(f, y)| bounds.visible(f, Some(*y)));
                let mut visible = main || reflection;
                // Lamp origins are at their feet and wires are sloped.
                if visible && !matches!(kind, Tower | Lamp | Wire) {
                    let part = &batch.pool.records[id];
                    let low = part[1] - part[5] * 0.5 - 0.02;
                    if low >= 0. && (part[15] == 0. || kind == Wall) {
                        let high = part[1] + part[5] * 0.5 + 0.02;
                        let delta = Vec3::from_slice(part).xz() - eye.xz();
                        let radius = Vec2::new(part[4], part[6]).length() * 0.6 + 0.02;
                        visible = !gpu
                            .occluders
                            .iter()
                            .any(|w| w.hides(delta, radius, low, high, eye.y));
                    }
                }
                let visible = if visible {
                    main as u8 | ((reflection as u8) << 1)
                } else {
                    0
                };
                changed |= visible != gpu.visible[i];
                gpu.visible[i] = visible;
            }
        }
        if changed {
            let mut dirty = next..0;
            let mut end = start;
            let items = kinds
                .iter()
                .rev()
                .flat_map(|&kind| &batch.ids[kind as usize]);
            // Main-only, shared, mirror-only. Each camera still needs just
            // one contiguous draw and shared records are uploaded once.
            for mask in [1, 3, 2] {
                for (&id, &show) in items.clone().zip(&gpu.visible[start..next]) {
                    if show == mask {
                        let item = &batch.pool.records[id as usize];
                        if new_area || end >= gpu.ends[k] as usize || gpu.staging[end] != *item {
                            gpu.staging[end] = *item;
                            dirty.start = dirty.start.min(end);
                            dirty.end = end + 1;
                        }
                        end += 1;
                    }
                }
                if mask == 1 {
                    gpu.cuts[k][0] = end as u32;
                }
                if mask == 3 {
                    gpu.cuts[k][1] = end as u32;
                }
            }
            gpu.ends[k] = end as u32;
            if !dirty.is_empty() {
                // One write for initial loading. During movement coalesce
                // nearby edits, but don't resend large unchanged groups.
                if used > 0 && (new_area || dirty.start <= spans[used - 1].end + 64) {
                    spans[used - 1].end = dirty.end;
                } else {
                    spans[used] = dirty;
                    used += 1;
                }
            }
        }
        if gpu.ends[k] > start as u32 {
            gpu.draws.push((
                gpu.ranges[k].clone(),
                [start as u32..gpu.cuts[k][1], gpu.cuts[k][0]..gpu.ends[k]],
            ));
        }
        start = next;
    }
    // Projecting frames, ledges and glass mask expensive wall shading.
    gpu.draws.reverse();
    if used == 0 {
        return;
    }
    let size = std::mem::size_of::<Record>();
    if gpu
        .instances
        .as_ref()
        .is_none_or(|b| b.size() < (gpu.staging.len() * size) as u64)
    {
        gpu.instances = Some(device.create_buffer(&BufferDescriptor {
            label: Some("city instances"),
            size: (gpu.staging.len() * size).next_power_of_two() as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }));
    }
    for dirty in spans.into_iter().take(used) {
        queue.write_buffer(
            gpu.instances.as_ref().unwrap(),
            (dirty.start * size) as u64,
            bytemuck::cast_slice(&gpu.staging[dirty]),
        );
    }
    if new_area {
        gpu.stats.store(true, Ordering::Relaxed);
    }
}
// Use the opaque pass before the sky. Avoid a second HDR/depth load and store.
fn queue_city(
    views: Query<(Entity, &ExtractedView), With<bevy::render::camera::ExtractedCamera>>,
    city: Option<Res<VisibleCity>>,
    gpu: Option<Res<CityGpu>>,
    mut phases: ResMut<ViewBinnedRenderPhases<Opaque3d>>,
    functions: Res<DrawFunctions<Opaque3d>>,
    mut tick: Local<Tick>,
) {
    let Some(gpu) = gpu else { return };
    if !city.is_some_and(|c| c.0.is_some()) {
        return;
    }
    for (entity, view) in &views {
        if !view.hdr {
            continue;
        }
        let Some(phase) = phases.get_mut(&view.retained_view_entity) else {
            continue;
        };
        let now = tick.get().wrapping_add(1);
        tick.set(now);
        phase.add(
            Opaque3dBatchSetKey {
                pipeline: gpu.pipeline,
                draw_function: functions.read().id::<DrawCity>(),
                material_bind_group_index: None,
                vertex_slab: default(),
                index_slab: None,
                lightmap_slab: None,
            },
            Opaque3dBinKey {
                asset_id: SHADER.id().untyped(),
            },
            (entity, view.retained_view_entity.main_entity),
            InputUniformIndex::default(),
            BinnedRenderPhaseType::NonMesh,
            *tick,
        );
    }
}
struct DrawCity;
impl RenderCommand<Opaque3d> for DrawCity {
    type ViewQuery = &'static bevy::render::camera::ExtractedCamera;
    type ItemQuery = ();
    type Param = (
        SRes<CityGpu>,
        SRes<PipelineCache>,
        Option<SRes<tyre_fx::Spray>>,
    );
    fn render<'w>(
        _: &Opaque3d,
        view: ROQueryItem<'w, Self::ViewQuery>,
        _: Option<ROQueryItem<'w, Self::ItemQuery>>,
        (gpu, cache, fx): SystemParamItem<'w, '_, Self::Param>,
        pass: &mut TrackedRenderPass<'w>,
    ) -> RenderCommandResult {
        let gpu = gpu.into_inner();
        let cache = cache.into_inner();
        let Some(pipeline) = cache.get_render_pipeline(gpu.pipeline) else {
            return RenderCommandResult::Skip;
        };
        if crate::visuals::AUDIT.load(Ordering::Relaxed) == 4 || gpu.draws.is_empty() {
            return RenderCommandResult::Skip;
        }
        pass.set_render_pipeline(pipeline);
        READY.store(true, Ordering::Release);
        pass.set_bind_group(
            0,
            if view.order < 0 {
                &gpu.reflected
            } else {
                &gpu.bind
            },
            &[],
        );
        pass.set_vertex_buffer(0, gpu.vertices.slice(..));
        pass.set_vertex_buffer(1, gpu.instances.as_ref().unwrap().slice(..));
        pass.set_index_buffer(gpu.indices.slice(..), 0, IndexFormat::Uint32);
        let mut copies = 0;
        let mut calls = 0;
        for (mesh, ranges) in &gpu.draws {
            let instances = &ranges[(view.order < 0) as usize];
            if instances.is_empty() {
                continue;
            }
            pass.draw_indexed(mesh.clone(), 0, instances.clone());
            copies += instances.len();
            calls += 1;
        }
        if let Some(fx) = fx.filter(|fx| fx.count > 0) {
            if let Some(trails) = cache.get_render_pipeline(gpu.tyre_pipeline) {
                pass.set_render_pipeline(trails);
                pass.set_bind_group(
                    0,
                    if view.order < 0 {
                        &gpu.reflected
                    } else {
                        &gpu.bind
                    },
                    &[],
                );
                pass.set_vertex_buffer(0, gpu.tyre_buffer.slice(..));
                pass.draw_indexed(gpu.trail_start..gpu.trail_start + 6, 0, 0..fx.count as u32);
            }
        }
        if gpu.stats.swap(false, Ordering::Relaxed) {
            let mut union = 0;
            let mut main = 0;
            let mut mirror = 0;
            for (_, r) in &gpu.draws {
                union += r[1].end - r[0].start;
                main += r[0].len();
                mirror += r[1].len();
            }
            info!(
                "CityDraw copies={copies} calls={calls} union={union} main={main} mirror={mirror}"
            );
        }
        RenderCommandResult::Success
    }
}
