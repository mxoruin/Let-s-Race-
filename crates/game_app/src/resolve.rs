//! Composite the native UI directly over ACES on the Android swapchain.
use bevy::{
    asset::{load_internal_asset, weak_handle},
    core_pipeline::{
        blit::BlitPipeline, core_3d::graph::Core3d,
        fullscreen_vertex_shader::fullscreen_shader_vertex_state, tonemapping::Tonemapping,
    },
    prelude::*,
    render::{
        camera::{CameraOutputMode, ExtractedCamera},
        render_graph::{Node as GraphNode, NodeRunError, RenderGraph, RenderGraphContext},
        render_phase::ViewSortedRenderPhases,
        render_resource::*,
        renderer::RenderContext,
        view::{ExtractedView, ViewTarget},
        Render, RenderApp, RenderSet,
    },
    ui::{
        graph::{NodeUi, SubGraphUi},
        TransparentUi, UiPassNode, UiViewTarget,
    },
};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
pub static ACTIVE: AtomicBool = AtomicBool::new(false);
static BENCH_STOCK: AtomicBool = AtomicBool::new(false);
const SHADER: Handle<Shader> = weak_handle!("113c4f55-b8e8-4865-854e-99590990ae01");
const FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;

pub fn install(app: &mut App) {
    if crate::settings::activity_int("compareResolve") == 1 {
        app.add_systems(Last, compare);
    }
    load_internal_asset!(app, SHADER, "resolve.wgsl", Shader::from_wgsl);
    let render = app.sub_app_mut(RenderApp);
    render.add_systems(
        Render,
        select_path
            .after(RenderSet::ManageViews)
            .before(RenderSet::Queue),
    );
    let stock = UiPassNode::new(render.world_mut());
    let mut graph = render.world_mut().resource_mut::<RenderGraph>();
    let ui = graph
        .get_sub_graph_mut(Core3d)
        .unwrap()
        .get_sub_graph_mut(SubGraphUi)
        .unwrap();
    // Bevy 0.16's UI subgraph contains just this node.
    ui.add_node(
        NodeUi::UiPass,
        Composite {
            stock,
            bind: Mutex::default(),
        },
    );
}

#[derive(Resource)]
pub(crate) struct Direct {
    ui: Entity,
    pipeline: CachedRenderPipelineId,
}
fn select_path(
    mut commands: Commands,
    mut pipeline: Local<Option<CachedRenderPipelineId>>,
    cache: Res<PipelineCache>,
    blit: Res<BlitPipeline>,
    device: Res<bevy::render::renderer::RenderDevice>,
    debug: Res<crate::depth::DebugAo>,
    ids: Option<Res<crate::depth::Ids>>,
    mut views: Query<(Entity, &UiViewTarget, &mut ExtractedView)>,
    mut cameras: Query<(&ViewTarget, &mut ExtractedCamera, &mut Tonemapping)>,
) {
    commands.remove_resource::<Direct>();
    let Some((entity, link, mut view)) = views.iter_mut().find(|(_, link, _)| {
        cameras
            .get(link.0)
            .is_ok_and(|(_, camera, _)| camera.order == 0)
    }) else {
        return;
    };
    let Ok((target, mut camera, mut tone)) = cameras.get_mut(link.0) else {
        return;
    };
    // Native UI pipelines support RGBA8 sRGB or half float. Keep the
    // stock path on other surfaces and while the shader is compiling.
    if debug.0
        || ids.is_none_or(|ids| {
            cache.get_render_pipeline(ids.0).is_none()
                || cache.get_render_pipeline(ids.1).is_none()
                || cache.get_render_pipeline(ids.2).is_none()
        })
        || BENCH_STOCK.load(Ordering::Relaxed)
        || !view.hdr
        || camera.viewport.is_some()
        || target.out_texture_format() != FORMAT
        || target.main_texture_format() != ViewTarget::TEXTURE_FORMAT_HDR
        || *tone != Tonemapping::AcesFitted
        || camera.physical_target_size
            != Some(UVec2::new(
                target.main_texture().width(),
                target.main_texture().height(),
            ))
    {
        return;
    }
    let id = *pipeline.get_or_insert_with(|| {
        cache.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some("ACES and HUD".into()),
            layout: vec![
                crate::depth::merge_layout(&device),
                blit.texture_bind_group.clone(),
            ],
            vertex: fullscreen_shader_vertex_state(),
            fragment: Some(FragmentState {
                shader: SHADER,
                shader_defs: vec![
                    ShaderDefVal::UInt("TONEMAPPING_LUT_TEXTURE_BINDING_INDEX".into(), 3),
                    ShaderDefVal::UInt("TONEMAPPING_LUT_SAMPLER_BINDING_INDEX".into(), 4),
                ],
                entry_point: "fragment".into(),
                targets: vec![Some(FORMAT.into())],
            }),
            primitive: default(),
            depth_stencil: None,
            multisample: default(),
            push_constant_ranges: vec![],
            zero_initialize_workgroup_memory: false,
        })
    });
    if cache.get_render_pipeline(id).is_none() {
        return;
    }
    // Only the temporary UI view changes format. World rendering remains HDR.
    view.hdr = false;
    *tone = Tonemapping::None;
    camera.output_mode = CameraOutputMode::Skip;
    commands.insert_resource(Direct {
        ui: entity,
        pipeline: id,
    });
}
struct Composite {
    stock: UiPassNode,
    bind: Mutex<Option<(TextureViewId, BindGroup)>>,
}

// Capture-only A/B test. Discard frames after each switch so extraction,
// pipeline compilation and queued presents can settle before sampling.
fn compare(
    capture: Res<crate::visuals::Capture>,
    time: Res<Time<Real>>,
    mut round: Local<usize>,
    mut tick: Local<usize>,
    mut samples: Local<Vec<f32>>,
) {
    const STOCK: [bool; 6] = [true, false, false, true, true, false];
    if capture.settled < 32 || *round >= STOCK.len() {
        return;
    }
    let stock = STOCK[*round];
    if *tick == 0 {
        BENCH_STOCK.store(stock, Ordering::Relaxed);
    }
    *tick += 1;
    if *tick <= 12 {
        return;
    }
    if ACTIVE.load(Ordering::Relaxed) == stock {
        warn!("LR_AB unavailable round={}", *round);
        BENCH_STOCK.store(false, Ordering::Relaxed);
        *round = STOCK.len();
        return;
    }
    samples.push(time.delta_secs() * 1000.);
    if samples.len() == 40 {
        samples.sort_unstable_by(f32::total_cmp);
        info!(
            "LR_AB round={} stock={} mean={:.2} p95={:.2}",
            *round,
            stock,
            samples.iter().sum::<f32>() / 40.,
            samples[37]
        );
        samples.clear();
        *round += 1;
        *tick = 0;
    }
}
impl GraphNode for Composite {
    fn update(&mut self, world: &mut World) {
        self.stock.update(world);
    }
    fn run<'w>(
        &self,
        graph: &mut RenderGraphContext,
        ctx: &mut RenderContext<'w>,
        world: &'w World,
    ) -> Result<(), NodeRunError> {
        let ui = graph.view_entity();
        if world
            .get::<UiViewTarget>(ui)
            .and_then(|v| world.get::<ExtractedCamera>(v.0))
            .is_some_and(|c| c.order < 0)
        {
            return Ok(());
        }
        let Some(direct) = world.get_resource::<Direct>().filter(|d| d.ui == ui) else {
            ACTIVE.store(false, Ordering::Relaxed);
            return self.stock.run(graph, ctx, world);
        };
        let view = world.get::<ExtractedView>(ui).unwrap();
        let target = world
            .get::<ViewTarget>(world.get::<UiViewTarget>(ui).unwrap().0)
            .unwrap();
        let pipeline = world
            .resource::<PipelineCache>()
            .get_render_pipeline(direct.pipeline)
            .unwrap();
        let blit = world.resource::<BlitPipeline>();
        let src = target.main_texture_view();
        let mut bind = self.bind.lock().unwrap();
        if bind.as_ref().is_none_or(|(id, _)| *id != src.id()) {
            *bind = Some((
                src.id(),
                ctx.render_device().create_bind_group(
                    Some("race HDR input"),
                    &blit.texture_bind_group,
                    &BindGroupEntries::sequential((src, &blit.sampler)),
                ),
            ));
        }
        let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
            label: Some("race composite"),
            color_attachments: &[Some(
                target.out_texture_color_attachment(Some(LinearRgba::BLACK)),
            )],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_render_pipeline(pipeline);
        pass.set_bind_group(0, &world.resource::<crate::depth::Buffers>().apply, &[]);
        pass.set_bind_group(1, &bind.as_ref().unwrap().1, &[]);
        pass.draw(0..3, 0..1);
        if !ACTIVE.swap(true, Ordering::Relaxed) {
            info!("RaceComposite direct ACES and UI");
        }
        if let Some(phase) = world
            .resource::<ViewSortedRenderPhases<TransparentUi>>()
            .get(&view.retained_view_entity)
        {
            if let Err(e) = phase.render(&mut pass, world, ui) {
                error!("HUD draw failed {e:?}");
            }
        }
        Ok(())
    }
}
