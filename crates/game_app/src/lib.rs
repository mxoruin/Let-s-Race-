mod audio;
mod city;
mod depth;
mod fleet;
mod hud;
mod indexing;
mod pause;
mod performance;
mod resolve;
mod scenery;
mod settings;
mod sun_cache;
mod theme;
mod transitions;
mod tyre_fx;
mod ui;
mod victory;
mod visuals;
mod weather;
use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use game_core::{course, Car, Drive, HZ, LENGTH};

#[derive(Default, PartialEq, Clone, Copy, Debug)]
enum Phase {
    #[default]
    Grid,
    Driving,
    Paused,
    Finish,
}

#[derive(Resource, Default)]
struct Session {
    car: Car,
    tracks: tyre_fx::Tracks,
    rails: game_core::Rails,
    controls: Drive,
    phase: Phase,
    laps: usize,
    orbit: f32,
    paint: usize,
    model: usize,
    preparing: bool,
    imported: bool,
    camera: usize,
}

#[derive(Component)]
struct Vehicle;

#[derive(Resource, Default, Clone, ExtractResource)]
struct MapReady(bool);

fn update_map_ready(
    track: Res<scenery::Ahead>,
    city: Res<city::Map>,
    settings: Res<settings::Options>,
    mut ready: ResMut<MapReady>,
) {
    let complete = track.ready(settings.detail) && city.ready();
    if complete != ready.0 {
        ready.0 = complete;
        if complete {
            info!(
                "MapReady chunks={} detail={}",
                game_core::CHUNKS,
                settings.detail
            );
        }
    }
}

#[bevy_main]
fn main() {
    let mut app = App::new();
    settings::loading(12);
    app.insert_resource(ClearColor(theme::BLACK))
        .insert_resource(Time::<Fixed>::from_hz(HZ))
        .init_resource::<Session>()
        .init_resource::<settings::Options>()
        .init_resource::<settings::Pacing>()
        .insert_resource(bevy::winit::WinitSettings {
            focused_mode: bevy::winit::UpdateMode::Continuous,
            ..bevy::winit::WinitSettings::mobile()
        })
        .add_plugins(DefaultPlugins.set(bevy::log::LogPlugin {
            custom_layer: |_| Some(Box::new(performance::PresentLayer)),
            ..default()
        }))
        .add_plugins(weather::Evening)
        .add_plugins(scenery::sakura::install)
        .add_plugins(city::Avenue)
        .add_plugins(ui::RaceUi)
        .add_plugins(hud::Hud)
        .add_plugins(pause::PauseMenu)
        .add_plugins(transitions::Navigation)
        .add_plugins(victory::Victory)
        .add_systems(PreStartup, theme::load_fonts)
        .add_systems(Startup, scenery::setup)
        .add_systems(Startup, settings::restore_garage)
        .add_systems(FixedUpdate, simulate)
        .add_systems(PreUpdate, (settings::resize, settings::sync).chain())
        .init_resource::<fleet::Fleet>()
        .init_resource::<scenery::Ahead>()
        .init_resource::<scenery::CarMaterials>()
        .init_resource::<MapReady>()
        .add_plugins(ExtractResourcePlugin::<MapReady>::default())
        .add_systems(PostUpdate, update_map_ready)
        .add_systems(
            PostUpdate,
            scenery::lod::select.before(bevy::render::view::VisibilitySystems::CheckVisibility),
        )
        .add_systems(Update, (follow, scenery::reflect_camera).chain())
        .add_systems(Update, fleet::load)
        .add_systems(Update, scenery::prefetch)
        .add_systems(Update, scenery::refresh)
        .add_systems(First, settings::pace.before(bevy::time::TimeSystem))
        .add_systems(Last, audio::update);
    app.add_plugins(performance::FrameReport);
    app.init_resource::<scenery::Library>();
    visuals::install(&mut app);
    resolve::install(&mut app);
    depth::install(&mut app);
    sun_cache::install(&mut app);
    use bevy::render::{Render, RenderApp, RenderSet};
    app.sub_app_mut(RenderApp)
        .add_systems(Render, loading_complete.in_set(RenderSet::Cleanup));
    settings::loading(30);
    app.run();
}

fn loading_complete(
    map: Option<Res<MapReady>>,
    reveal: Option<Res<transitions::Reveal>>,
    cache: Res<bevy::render::render_resource::PipelineCache>,
    views: Query<&bevy::render::camera::ExtractedCamera>,
    mut sent: Local<bool>,
    mut ready: Local<bool>,
    mut progress: Local<i32>,
) {
    if let Some(frames) = reveal.as_ref().and_then(|r| r.0.as_ref()) {
        use bevy::render::render_resource::CachedPipelineState;
        use std::sync::atomic::Ordering;
        if views.is_empty()
            || cache.waiting_pipelines().next().is_some()
            || cache.pipelines().any(|p| {
                matches!(
                    p.state,
                    CachedPipelineState::Queued | CachedPipelineState::Creating(_)
                )
            })
        {
            frames.store(0, Ordering::Release);
        } else {
            frames.fetch_add(1, Ordering::Release);
        }
    }
    if *sent {
        return;
    }
    let total = cache.pipelines().count();
    let waiting = cache.waiting_pipelines().count();
    let stage = if views.is_empty() {
        49
    } else if total == 0 {
        70
    } else {
        70 + 19 * total.saturating_sub(waiting) as i32 / total as i32
    };
    if stage > *progress {
        settings::loading(stage);
        *progress = stage;
    }
    if !map.is_some_and(|m| m.0)
        || views.is_empty()
        || cache.pipelines().next().is_none()
        || cache.waiting_pipelines().next().is_some()
    {
        *ready = false;
        return;
    }
    // Let a frame using the compiled pipelines reach the surface before removing the cover.
    if *ready {
        settings::call("garageReady");
        *sent = true;
    } else {
        settings::loading(97);
    }
    *ready = true;
}

fn simulate(
    mut session: ResMut<Session>,
    t: Res<transitions::Transition>,
    capture: Res<visuals::Capture>,
) {
    if capture.frame.is_some() || t.busy() || session.phase != Phase::Driving {
        return;
    }
    let input = session.controls;
    let distance = session.laps as f32 * LENGTH;
    let Session {
        car, rails, tracks, ..
    } = &mut *session;
    car.drive(input, distance, Some(rails));
    tracks.record(car);
}

fn follow(
    nav: Res<transitions::Transition>,
    s: Res<Session>,
    options: Res<settings::Options>,
    time: Res<Time>,
    mut blend: Local<Option<(Vec3, Vec3, usize, f32, Vec3, Vec3)>>,
    mut lens: Single<&mut Projection, (With<Camera3d>, Without<crate::scenery::Mirror>)>,
    mut vehicle: Single<&mut Transform, With<Vehicle>>,
    mut cam: Single<
        &mut Transform,
        (
            With<Camera3d>,
            Without<Vehicle>,
            Without<crate::scenery::Mirror>,
        ),
    >,
) {
    let (x, z, yaw) = course(s.car.meters, s.car.lane);
    let pivot = Vec3::new(x, 0., z);
    let rot = Quat::from_rotation_y(yaw + s.car.angle);
    vehicle.translation = pivot;
    let pace = (s.car.speed.max(0.) / 62.).clamp(0., 1.);
    let chase = s.camera == 0;
    let active = matches!(s.phase, Phase::Driving | Phase::Paused);
    vehicle.rotation = if active {
        rot * Quat::from_rotation_x(s.car.pitch * 0.022) * Quat::from_rotation_z(s.car.lean * 0.032)
    } else {
        rot
    };
    let boom = if active && chase {
        rot * Quat::from_rotation_y(s.car.trail)
    } else {
        rot
    };
    let racing = matches!(s.phase, Phase::Driving | Phase::Paused);
    let fov = if racing {
        (options.fov + pace * pace * if chase { 10. } else { 4. })
            .min(98.)
            .to_radians()
    } else {
        std::f32::consts::FRAC_PI_4
    } / (1. + nav.zoom);
    let (eye, target) = match s.phase {
        Phase::Grid => {
            let t = 0.69 + s.orbit;
            (
                Vec3::new(5.8 * t.sin(), 1.65, -5.8 * t.cos()),
                Vec3::new(-0.2 * t.cos(), 0.69, -0.2 * t.sin()),
            )
        }
        Phase::Finish => (Vec3::new(4.5, 2., 5.), Vec3::Y * 0.5),
        _ if s.camera == 1 => (Vec3::new(0., 1.16, -1.45), Vec3::new(0., 0.88, -9.)),
        _ if s.camera == 2 => (Vec3::new(0., 0.6, -2.36), Vec3::new(0., 0.62, -9.)),
        _ => (
            Vec3::new(
                0.,
                2.48 - 0.64 * pace - 0.09 * s.car.pitch,
                7.15 + 0.38 * pace,
            ),
            Vec3::new(0., 0.78, -3.6 - pace * 1.6),
        ),
    };
    let (eye, target) = if racing {
        let b = blend.get_or_insert((eye, target, s.camera, 1., eye, target));
        if b.2 != s.camera {
            *b = (b.4, b.5, s.camera, 0., b.4, b.5);
        }
        b.3 = (b.3 + time.delta_secs() / 0.22).min(1.);
        let t = b.3 * b.3 * (3. - 2. * b.3);
        b.4 = b.0.lerp(eye, t);
        if b.4.z.abs() < 2.4 && b.0.z > 3. {
            b.4.y = b.4.y.max(1.48 * (1. - t) + eye.y * t);
        }
        b.5 = b.1.lerp(target, t);
        (b.4, b.5)
    } else {
        *blend = None;
        (eye, target)
    };
    if matches!(&**lens,Projection::Perspective(p) if p.fov!=fov) {
        if let Projection::Perspective(p) = &mut **lens {
            p.fov = fov;
        }
    }
    let pan = rot * Vec3::new(-nav.offset.x * 7., -nav.offset.y * 4., 0.);
    let mut camera_offset = boom * eye + pan;
    // Keep the chase camera on the track side of the guardrail.
    let right = Quat::from_rotation_y(yaw) * Vec3::X;
    let lane = s.car.lane + camera_offset.dot(right);
    if eye.z > 2. && s.phase != Phase::Grid {
        camera_offset += right * (lane.clamp(-9.4, 9.4) - lane);
    }
    **cam = Transform::from_translation(pivot + camera_offset).looking_at(
        pivot + boom * target + pan,
        if active && chase {
            boom * Vec3::new(0.026 * s.car.lean, 1., 0.).normalize()
        } else {
            Vec3::Y
        },
    );
}
