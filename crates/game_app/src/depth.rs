//! The single race camera has no post effect that samples scene depth.
//! Keep the shadow map intact and discard only the final scene depth.
use bevy::{
    core_pipeline::core_3d::{
        graph::{Core3d, Node3d},
        AlphaMask3d, MainOpaquePass3dNode, Opaque3d, Transmissive3d, Transparent3d,
    },
    ecs::query::QueryItem,
    prelude::*,
    render::{
        diagnostic::RecordDiagnostics,
        render_graph::{NodeRunError, RenderGraph, RenderGraphContext, ViewNode, ViewNodeRunner},
        render_phase::{TrackedRenderPass, ViewBinnedRenderPhases, ViewSortedRenderPhases},
        render_resource::{CommandEncoderDescriptor, RenderPassDescriptor, StoreOp, TextureUsages},
        renderer::RenderContext,
        RenderApp,
    },
};

pub fn install(app: &mut App) {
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
struct RaceOpaque(MainOpaquePass3dNode);

impl ViewNode for RaceOpaque {
    type ViewQuery = <MainOpaquePass3dNode as ViewNode>::ViewQuery;

    fn run<'w>(
        &self,
        graph: &mut RenderGraphContext,
        ctx: &mut RenderContext<'w>,
        query: QueryItem<'w, Self::ViewQuery>,
        world: &'w World,
    ) -> Result<(), NodeRunError> {
        let (camera, view, target, depth, sky, sky_bind, _) = query;
        let id = &view.retained_view_entity;
        let transparent = world
            .resource::<ViewSortedRenderPhases<Transparent3d>>()
            .get(id);
        let transmission = world
            .resource::<ViewSortedRenderPhases<Transmissive3d>>()
            .get(id);
        if camera.viewport.is_some()
            || sky.is_some()
            || sky_bind.is_some()
            || transparent.is_some_and(|p| !p.items.is_empty())
            || transmission.is_some_and(|p| !p.items.is_empty())
            || depth.texture.usage() != TextureUsages::RENDER_ATTACHMENT
        {
            return self.0.run(graph, ctx, query, world);
        }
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
        let colors = [Some(target.get_color_attachment())];
        static FIRST: std::sync::Once = std::sync::Once::new();
        FIRST.call_once(|| info!("RaceOpaque discard scene depth"));
        let z = depth.get_attachment(StoreOp::Discard);
        let diagnostics = ctx.diagnostic_recorder();
        ctx.add_command_buffer_generation_task(move |device| {
            let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor {
                label: Some("race opaque"),
            });
            {
                let raw = encoder.begin_render_pass(&RenderPassDescriptor {
                    label: Some("race opaque"),
                    color_attachments: &colors,
                    depth_stencil_attachment: Some(z),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                let mut pass = TrackedRenderPass::new(&device, raw);
                let span = diagnostics.pass_span(&mut pass, "main_opaque_pass_3d");
                if let Err(e) = opaque.render(&mut pass, world, entity) {
                    error!("Opaque draw failed {e:?}");
                }
                if let Err(e) = mask.render(&mut pass, world, entity) {
                    error!("Mask draw failed {e:?}");
                }
                span.end(&mut pass);
            }
            encoder.finish()
        });
        Ok(())
    }
}
