//! Single HDR camera. Keep the sky contribution separate through the opaque pass.
use bevy::{
    asset::{load_internal_asset, weak_handle},
    core_pipeline::{
        core_3d::{
            graph::{Core3d, Node3d},
            AlphaMask3d, MainOpaquePass3dNode, Opaque3d,
        },
        fullscreen_vertex_shader::fullscreen_shader_vertex_state,
    },
    ecs::query::QueryItem,
    prelude::*,
    render::{
        render_graph::{NodeRunError, RenderGraph, RenderGraphContext, ViewNode, ViewNodeRunner},
        render_phase::ViewBinnedRenderPhases,
        render_resource::{binding_types::*, *},
        renderer::{RenderContext, RenderDevice, RenderQueue},
        view::{ExtractedView, ViewDepthTexture, ViewTarget},
        Render, RenderApp, RenderSet,
    },
};
const AO: Handle<Shader> = weak_handle!("97180408-c2b7-484d-ba40-ee834855a950");
const SKY: TextureFormat = TextureFormat::Rgba8Unorm;
const NORMAL: TextureFormat = TextureFormat::Rg8Unorm;
pub fn targets(f: &mut FragmentState) {
    // Material specialization also runs for depth-only shadow pipelines.
    if !matches!(f.targets.as_slice(), [Some(t)] if t.format == ViewTarget::TEXTURE_FORMAT_HDR) {
        return;
    }
    f.targets.extend([Some(SKY.into()), Some(NORMAL.into())]);
}
#[derive(Resource)]
struct Passes {
    layout: BindGroupLayout,
    merge: BindGroupLayout,
    rebuild: BindGroupLayout,
    params: Buffer,
}
#[derive(Resource)]
pub(crate) struct Buffers {
    id: TextureViewId,
    size: UVec2,
    sky: TextureView,
    normal: TextureView,
    raw: TextureView,
    filtered: TextureView,
    reconstruct: BindGroup,
    reflected_sky: TextureView,
    reflected_normal: TextureView,
    read: BindGroup,
    pub(crate) apply: BindGroup,
}
#[derive(Resource)]
pub(crate) struct DebugAo(pub(crate) bool);
pub(crate) fn merge_layout(device: &RenderDevice) -> BindGroupLayout {
    device.create_bind_group_layout(
        "ambient and fog resolve",
        &BindGroupLayoutEntries::with_indices(
            ShaderStages::FRAGMENT,
            (
                (2, uniform_buffer_sized(false, None)),
                (
                    4,
                    texture_2d(TextureSampleType::Float { filterable: false }),
                ),
                (5, texture_2d(TextureSampleType::Uint)),
            ),
        ),
    )
}

fn prepare(
    mut commands: Commands,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    lamps: Option<Res<crate::weather::Beams>>,
    cache: Res<PipelineCache>,
    debug: Res<DebugAo>,
    mut pipes: Local<Option<Passes>>,
    buffers: Option<Res<Buffers>>,
    views: Query<(
        &ViewDepthTexture,
        &ExtractedView,
        &bevy::render::camera::ExtractedCamera,
    )>,
) {
    let Some((depth, view, _)) = views.iter().find(|(_, v, c)| v.hdr && c.order == 0) else {
        return;
    };
    let p = pipes.get_or_insert_with(|| {
        let tex = || texture_2d(TextureSampleType::Float { filterable: false });
        let layout = device.create_bind_group_layout(
            "horizons",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (texture_depth_2d(), tex(), uniform_buffer_sized(false, None)),
            ),
        );
        let merge = merge_layout(&device);
        let rebuild = device.create_bind_group_layout(
            "reconstruct fog and AO",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (
                    texture_depth_2d(),
                    tex(),
                    uniform_buffer_sized(false, None),
                    tex(),
                ),
            ),
        );
        let pipeline = |name: &'static str, bind: &BindGroupLayout, blend| {
            let targets = vec![Some(ColorTargetState {
                format: if name == "reconstruct" {
                    TextureFormat::Rgba32Uint
                } else {
                    ViewTarget::TEXTURE_FORMAT_HDR
                },
                blend,
                write_mask: ColorWrites::ALL,
            })];
            cache.queue_render_pipeline(RenderPipelineDescriptor {
                label: Some(name.into()),
                layout: vec![bind.clone()],
                vertex: fullscreen_shader_vertex_state(),
                fragment: Some(FragmentState {
                    shader: AO,
                    shader_defs: vec![],
                    entry_point: name.into(),
                    targets,
                }),
                primitive: default(),
                depth_stencil: None,
                multisample: default(),
                push_constant_ranges: vec![],
                zero_initialize_workgroup_memory: false,
            })
        };
        let horizon = pipeline("horizon", &layout, None);
        let filter = pipeline(
            if debug.0 { "preview" } else { "resolve" },
            &merge,
            (!debug.0).then_some(BlendState {
                color: BlendComponent {
                    src_factor: BlendFactor::One,
                    dst_factor: BlendFactor::OneMinusSrcAlpha,
                    operation: BlendOperation::Add,
                },
                alpha: BlendComponent {
                    src_factor: BlendFactor::Zero,
                    dst_factor: BlendFactor::One,
                    operation: BlendOperation::Add,
                },
            }),
        );
        commands.insert_resource(Ids(
            horizon,
            filter,
            pipeline("reconstruct", &rebuild, None),
        ));
        let params = device.create_buffer(&BufferDescriptor {
            label: Some("AO view"),
            size: 128,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Passes {
            layout,
            merge,
            rebuild,
            params,
        }
    });
    let clip = view.clip_from_view;
    let mut data = [0f32; 32];
    data[..16].copy_from_slice(
        &view
            .world_from_view
            .compute_matrix()
            .inverse()
            .to_cols_array(),
    );
    let pose = lamps.map_or(Vec4::ZERO, |b| b.pose);
    let center =
        view.world_from_view.compute_matrix().inverse() * Vec4::new(pose.x, 0., pose.y, 1.);
    data[20..24].copy_from_slice(&center.to_array());
    use crate::scenery::environment::{SUN, TINT};
    let sun = view.world_from_view.rotation().inverse() * Vec3::from(SUN);
    data[24..27].copy_from_slice(&sun.to_array());
    data[28..31].copy_from_slice(&TINT);
    data[16..20].copy_from_slice(&[
        1. / clip.x_axis.x,
        1. / clip.y_axis.y,
        clip.w_axis.z,
        depth.texture.height() as f32 * clip.y_axis.y * 0.5,
    ]);
    queue.write_buffer(&p.params, 0, bytemuck::cast_slice(&data));
    if buffers.is_some_and(|b| b.id == depth.view().id()) {
        return;
    }
    let make = |format, step: u32| {
        device
            .create_texture(&TextureDescriptor {
                label: Some("AO surface"),
                size: Extent3d {
                    width: depth.texture.width().div_ceil(step),
                    height: depth.texture.height().div_ceil(step),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&default())
    };
    let sky = make(SKY, 1);
    let normal = make(NORMAL, 1);
    let raw = make(ViewTarget::TEXTURE_FORMAT_HDR, 2);
    let read = device.create_bind_group(
        "GTAO",
        &p.layout,
        &BindGroupEntries::sequential((depth.view(), &normal, p.params.as_entire_binding())),
    );
    let filtered = make(TextureFormat::Rgba32Uint, 2);
    let reconstruct = device.create_bind_group(
        "bilateral",
        &p.rebuild,
        &BindGroupEntries::sequential((depth.view(), &normal, p.params.as_entire_binding(), &raw)),
    );
    let apply = device.create_bind_group(
        "ambient and fog",
        &p.merge,
        &BindGroupEntries::with_indices((
            (2, p.params.as_entire_binding()),
            (4, &sky),
            (5, &filtered),
        )),
    );
    commands.insert_resource(Buffers {
        reconstruct,
        filtered,
        id: depth.view().id(),
        size: UVec2::new(
            depth.texture.width().div_ceil(2),
            depth.texture.height().div_ceil(2),
        ),
        sky,
        normal,
        raw,
        reflected_sky: make(SKY, 2),
        reflected_normal: make(NORMAL, 2),
        read,
        apply,
    });
}
#[derive(Resource)]
pub(crate) struct Ids(
    pub(crate) CachedRenderPipelineId,
    pub(crate) CachedRenderPipelineId,
    pub(crate) CachedRenderPipelineId,
);
fn auxiliary(view: &TextureView, discard: bool) -> RenderPassColorAttachment<'_> {
    let mut a = attachment(view, false);
    if discard {
        a.ops.store = StoreOp::Discard;
    }
    a
}
fn attachment(view: &TextureView, load: bool) -> RenderPassColorAttachment<'_> {
    RenderPassColorAttachment {
        view,
        resolve_target: None,
        ops: Operations {
            load: if load {
                LoadOp::Load
            } else {
                LoadOp::Clear(default())
            },
            store: StoreOp::Store,
        },
    }
}
pub fn install(app: &mut App) {
    let debug = crate::settings::activity_int("captureAo") == 1;
    load_internal_asset!(app, AO, "gtao.wgsl", Shader::from_wgsl);
    app.sub_app_mut(RenderApp)
        .insert_resource(DebugAo(debug))
        .add_systems(Render, prepare.in_set(RenderSet::PrepareResources));
    let world = app.sub_app_mut(RenderApp).world_mut();
    let runner = ViewNodeRunner::new(RaceOpaque::default(), world);
    let mut graph = world.resource_mut::<RenderGraph>();
    let node = graph
        .get_sub_graph_mut(Core3d)
        .unwrap()
        .get_node_state_mut(Node3d::MainOpaquePass)
        .unwrap();
    // Keep the existing graph dependencies, including shadow passes.
    node.node = Box::new(runner);
    node.type_name = std::any::type_name::<ViewNodeRunner<RaceOpaque>>();
}

#[derive(Default)]
struct RaceOpaque;

impl ViewNode for RaceOpaque {
    type ViewQuery = <MainOpaquePass3dNode as ViewNode>::ViewQuery;

    fn run<'w>(
        &self,
        graph: &mut RenderGraphContext,
        ctx: &mut RenderContext<'w>,
        query: QueryItem<'w, Self::ViewQuery>,
        world: &'w World,
    ) -> Result<(), NodeRunError> {
        let (camera, view, target, depth, _, _, _) = query;
        let mirror = camera.order < 0;
        let id = &view.retained_view_entity;

        let Some(b) = world.get_resource::<Buffers>().filter(|b| {
            if mirror {
                target.main_texture().width() == b.size.x
                    && target.main_texture().height() == b.size.y
            } else {
                b.id == depth.view().id()
            }
        }) else {
            return Ok(());
        };
        let Some(opaque) = world.resource::<ViewBinnedRenderPhases<Opaque3d>>().get(id) else {
            return Ok(());
        };
        let Some(mask) = world
            .resource::<ViewBinnedRenderPhases<AlphaMask3d>>()
            .get(id)
        else {
            return Ok(());
        };
        let entity = graph.view_entity();
        {
            let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
                label: Some("race opaque"),
                color_attachments: &[
                    Some(target.get_color_attachment()),
                    Some(auxiliary(
                        if mirror { &b.reflected_sky } else { &b.sky },
                        mirror,
                    )),
                    Some(auxiliary(
                        if mirror {
                            &b.reflected_normal
                        } else {
                            &b.normal
                        },
                        mirror,
                    )),
                ],
                depth_stencil_attachment: Some(depth.get_attachment(if mirror {
                    StoreOp::Discard
                } else {
                    StoreOp::Store
                })),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            if crate::visuals::AUDIT.load(std::sync::atomic::Ordering::Relaxed) == 6 {
                pass.set_scissor_rect(0, 0, 1, 1);
            } else if mirror {
                // Only upward mirror rays intersect the road. Allow for camera
                // roll at both edges and the full distorted blur footprint.
                let basis = view.world_from_view.compute_matrix();
                let lens = view.clip_from_view;
                let up = basis.y_axis.y;
                if up > 0.01 {
                    let roll = (basis.x_axis.y / lens.x_axis.x).abs();
                    let span = (roll - basis.z_axis.y) * lens.y_axis.y / up;
                    let rows = ((1. + span) * 0.5 * b.size.y as f32).ceil();
                    let end = (rows + 18.).clamp(1., b.size.y as f32);
                    pass.set_scissor_rect(0, 0, b.size.x, end as u32);
                }
            }
            if let Err(e) = opaque.render(&mut pass, world, entity) {
                error!("opaque {e:?}");
            }
            if let Err(e) = mask.render(&mut pass, world, entity) {
                error!("mask {e:?}");
            }
        }
        if mirror {
            return Ok(());
        }
        let ids = world.resource::<Ids>();
        let cache = world.resource::<PipelineCache>();
        let (Some(a), Some(f), Some(rebuild)) = (
            cache.get_render_pipeline(ids.0),
            cache.get_render_pipeline(ids.1),
            cache.get_render_pipeline(ids.2),
        ) else {
            return Ok(());
        };
        for (label, out, pipeline, group, load) in [
            ("GTAO", &b.raw, a, &b.read, false),
            (
                "AO reconstruction and fog",
                &b.filtered,
                rebuild,
                &b.reconstruct,
                false,
            ),
            (
                "ambient resolve",
                target.main_texture_view(),
                f,
                &b.apply,
                true,
            ),
        ] {
            // The direct path composites AO and mist in the ACES pass.
            if load && world.contains_resource::<crate::resolve::Direct>() {
                break;
            }
            let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
                label: Some(label),
                color_attachments: &[Some(attachment(out, load))],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_render_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
        Ok(())
    }
}
