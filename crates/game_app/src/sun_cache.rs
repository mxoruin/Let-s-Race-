//! The vehicle has its own moving contact footprint. Track shadow casters
//! are static until a section streams or a rail deforms.
use super::*;
use bevy::{
    pbr::{
        Cascades, SimulationLightSystems, ViewLightEntities, ViewLightsUniformOffset,
        ViewShadowBindings,
    },
    render::{
        camera::ExtractedCamera,
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        render_resource::{PipelineCache, TextureId},
        renderer::render_system,
        Render, RenderApp, RenderSet,
    },
};

#[derive(Resource, Default, Clone, ExtractResource)]
struct Revision(u64);

pub fn install(app: &mut App) {
    app.init_resource::<Revision>()
        .add_plugins(ExtractResourcePlugin::<Revision>::default())
        .add_systems(
            PostUpdate,
            anchor
                .after(SimulationLightSystems::UpdateDirectionalLightCascades)
                .before(bevy::pbr::update_directional_light_frusta),
        );
    app.sub_app_mut(RenderApp).add_systems(
        Render,
        share.in_set(RenderSet::Render).before(render_system),
    );
}

#[derive(Default)]
struct Anchor {
    saved: Option<Cascades>,
    position: Vec3,
    rotation: Quat,
    fov: f32,
    aspect: f32,
    warm: u8,
}

fn anchor(
    camera: Single<
        (&GlobalTransform, &Projection, &Camera),
        (With<Camera3d>, Without<scenery::Mirror>),
    >,
    mirror: Single<&Camera, With<scenery::Mirror>>,
    mut light: Single<(&DirectionalLight, &mut Cascades)>,
    chunks: Query<(), Changed<scenery::Chunk>>,
    mut removed: RemovedComponents<scenery::Chunk>,
    mut cache: Local<Anchor>,
    mut revision: ResMut<Revision>,
) {
    let (t, Projection::Perspective(p), cam) = *camera else {
        return;
    };
    let changed = removed.read().count() != 0 || !chunks.is_empty();
    if !cam.is_active || !mirror.is_active || !light.0.shadows_enabled || changed {
        cache.saved = None;
        // Let newly streamed geometry reach the render world before reuse.
        cache.warm = 4;
    }
    if cache.warm == 0
        && t.translation().distance_squared(cache.position) < 16.
        && t.rotation().dot(cache.rotation).abs() > 0.9994
        && (p.fov - cache.fov).abs() < 0.035
        && cache.aspect == p.aspect_ratio
    {
        if let Some(saved) = &cache.saved {
            light.1.clone_from(saved);
            return;
        }
    }
    revision.0 = revision.0.wrapping_add(1);
    if cache.warm > 0 {
        cache.warm -= 1;
        return;
    }
    cache.saved = Some(light.1.clone());
    cache.position = t.translation();
    cache.rotation = t.rotation();
    cache.fov = p.fov;
    cache.aspect = p.aspect_ratio;
}

// Bevy 0.16 allocates a directional texture array shared between views.
// The reflection is rendered first. Use the main camera's light projection
// and draw its casters before the reflection, then keep the depth for both.
fn share(
    mut views: Query<(
        &ExtractedCamera,
        &ViewShadowBindings,
        &mut ViewLightEntities,
        &mut ViewLightsUniformOffset,
    )>,
    revision: Res<Revision>,
    pipelines: Res<PipelineCache>,
    mut last: Local<Option<(TextureId, u64)>>,
) {
    let mut iter = views.iter_mut();
    let (Some(a), Some(b), None) = (iter.next(), iter.next(), iter.next()) else {
        *last = None;
        return;
    };
    let (main, mirror) = if a.0.order == 0 { (a, b) } else { (b, a) };
    let (_, bindings, mut primary, offset) = main;
    let (_, other, mut secondary, mut mirror_offset) = mirror;
    let texture = bindings.directional_light_depth_texture.id();
    if texture != other.directional_light_depth_texture.id()
        || primary.lights.len() != 1
        || secondary.lights.len() != 1
    {
        *last = None;
        return;
    }
    mirror_offset.offset = offset.offset;
    let key = (texture, revision.0);
    if *last == Some(key) && pipelines.waiting_pipelines().next().is_none() {
        secondary.lights.clear();
    } else {
        secondary.lights[0] = primary.lights[0];
    }
    primary.lights.clear();
    *last = pipelines
        .waiting_pipelines()
        .next()
        .is_none()
        .then_some(key);
}
