//! The vehicle has its own moving contact footprint. Track shadow casters
//! are static until a section streams or a rail deforms.
use super::*;
use bevy::{
    pbr::{
        CascadeShadowConfig, Cascades, SimulationLightSystems, ViewLightEntities,
        ViewLightsUniformOffset, ViewShadowBindings,
    },
    render::{
        camera::{CameraProjection, ExtractedCamera},
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        primitives::CascadesFrusta,
        render_resource::{PipelineCache, TextureId},
        renderer::render_system,
        Render, RenderApp, RenderSet,
    },
};

#[derive(Resource, Default, Clone, ExtractResource)]
struct Revision(u64);

use std::sync::atomic::{AtomicU32, Ordering};
static REUSED: AtomicU32 = AtomicU32::new(0);
static REFRESHED: AtomicU32 = AtomicU32::new(0);

pub fn take_counts() -> (u32, u32) {
    (
        REUSED.swap(0, Ordering::Relaxed),
        REFRESHED.swap(0, Ordering::Relaxed),
    )
}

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
    mirrored: bool,
    sun: Quat,
}

fn anchor(
    camera: Single<
        (Entity, &GlobalTransform, &Projection, &Camera),
        (With<Camera3d>, Without<scenery::Mirror>),
    >,
    mirror: Single<&Camera, With<scenery::Mirror>>,
    mut light: Single<(
        &DirectionalLight,
        &mut Cascades,
        &CascadesFrusta,
        &CascadeShadowConfig,
        &GlobalTransform,
    )>,
    chunks: Query<(), Changed<scenery::Chunk>>,
    mut removed: RemovedComponents<scenery::Chunk>,
    mut cache: Local<Anchor>,
    mut revision: ResMut<Revision>,
) {
    let (id, t, Projection::Perspective(p), cam) = *camera else {
        cache.saved = None;
        revision.0 = revision.0.wrapping_add(1);
        return;
    };
    let changed = removed.read().count() != 0 || !chunks.is_empty();
    let sun = light.4.rotation();
    if !cam.is_active
        || cache.mirrored != mirror.is_active
        || !light.0.shadows_enabled
        || changed
        || cache.sun != sun
    {
        cache.mirrored = mirror.is_active;
        cache.sun = sun;
        cache.saved = None;
        // Let newly streamed geometry reach the render world before reuse.
        cache.warm = 4;
    }
    if cache.warm == 0
        && t.translation().distance_squared(cache.position) < 100.
        && t.rotation().dot(cache.rotation).abs() > 0.998
        && (p.fov - cache.fov).abs() < 0.035
        && cache.aspect == p.aspect_ratio
    {
        // The frusta still describe the previous depth texture at this point
        // in PostUpdate. Keep a metre of padding for bias and filtering.
        // Limit depth movement as well, especially with a low sunset.
        let covered = light
            .2
            .frusta
            .get(&id)
            .and_then(|v| v.first())
            .is_some_and(|old| {
                let corners = p.get_frustum_corners(-light.3.minimum_distance, -light.3.bounds[0]);
                let world = t.affine();
                corners.into_iter().all(|corner| {
                    let point = world.transform_point3a(corner);
                    old.half_spaces[..4]
                        .iter()
                        .all(|plane| plane.normal().dot(point) + plane.d() > 1.)
                })
            });
        if let Some(saved) = cache.saved.as_ref().filter(|_| {
            covered
                || (t.translation() == cache.position
                    && t.rotation() == cache.rotation
                    && p.fov == cache.fov)
        }) {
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
    let Some(a) = iter.next() else {
        *last = None;
        return;
    };
    let stable = pipelines.waiting_pipelines().next().is_none();
    let Some(b) = iter.next() else {
        let (view, bindings, mut lights, _) = a;
        if view.order != 0 || lights.lights.len() != 1 {
            *last = None;
            return;
        }
        let key = (bindings.directional_light_depth_texture.id(), revision.0);
        if stable && *last == Some(key) {
            lights.lights.clear();
            REUSED.fetch_add(1, Ordering::Relaxed);
        } else {
            REFRESHED.fetch_add(1, Ordering::Relaxed);
        }
        *last = stable.then_some(key);
        return;
    };
    if iter.next().is_some() {
        *last = None;
        return;
    }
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
    if *last == Some(key) && stable {
        secondary.lights.clear();
        REUSED.fetch_add(1, Ordering::Relaxed);
    } else {
        secondary.lights[0] = primary.lights[0];
        REFRESHED.fetch_add(1, Ordering::Relaxed);
    }
    primary.lights.clear();
    *last = stable.then_some(key);
}
