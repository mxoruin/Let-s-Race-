mod scenery;
mod settings;
mod ui;
mod weather;
use bevy::prelude::*;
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
    controls: Drive,
    phase: Phase,
    laps: usize,
    orbit: f32,
    paint: usize,
}

#[derive(Component)]
struct Vehicle;

#[bevy_main]
fn main() {
    let mut app = App::new();
    app.insert_resource(ClearColor(Color::srgb_u8(126, 199, 230)))
        .insert_resource(Time::<Fixed>::from_hz(HZ))
        .init_resource::<Session>()
        .init_resource::<settings::Options>()
        .insert_resource(bevy::winit::WinitSettings::mobile())
        .add_plugins(DefaultPlugins)
        .add_plugins(weather::Evening)
        .add_plugins(ui::RaceUi)
        .add_systems(Startup, scenery::setup)
        .add_systems(FixedUpdate, simulate)
        .add_systems(PreUpdate, settings::sync)
        .add_systems(Update, (follow, scenery::refresh))
        .add_systems(Last, settings::pace);
    use bevy::render::{Render, RenderApp, RenderSet};
    app.sub_app_mut(RenderApp)
        .add_systems(Render, loading_complete.in_set(RenderSet::Cleanup));
    app.run();
}

fn loading_complete(
    cache: Res<bevy::render::render_resource::PipelineCache>,
    views: Query<&bevy::render::camera::ExtractedCamera>,
    mut sent: Local<bool>,
    mut ready: Local<bool>,
) {
    if *sent {
        return;
    }
    if views.is_empty()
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
    }
    *ready = true;
}

fn simulate(mut session: ResMut<Session>) {
    if session.phase != Phase::Driving {
        return;
    }
    let input = session.controls;
    let distance = session.laps as f32 * LENGTH;
    session.car.advance(input, distance);
    if session.car.meters >= distance {
        session.phase = Phase::Finish;
        settings::call("finishSound");
    }
}

fn follow(
    s: Res<Session>,
    options: Res<settings::Options>,
    mut lens: Single<&mut Projection, With<Camera3d>>,
    mut vehicle: Single<&mut Transform, With<Vehicle>>,
    mut cam: Single<&mut Transform, (With<Camera3d>, Without<Vehicle>)>,
) {
    let (x, z, yaw) = course(s.car.meters, s.car.lane);
    let pivot = Vec3::new(x, 0., z);
    let rot = Quat::from_rotation_y(yaw);
    vehicle.translation = pivot;
    vehicle.rotation = rot * Quat::from_rotation_y(-s.car.lateral * 0.018);
    let racing = matches!(s.phase, Phase::Driving | Phase::Paused);
    if let Projection::Perspective(lens) = &mut **lens {
        lens.fov = if racing {
            options.fov.to_radians()
        } else {
            std::f32::consts::FRAC_PI_4
        };
    }
    let (eye, target) = match s.phase {
        Phase::Grid => {
            let t = 0.95 + s.orbit;
            (
                Vec3::new(5.8 * t.sin(), 1.65, -5.8 * t.cos()),
                Vec3::new(0.55 * t.cos(), 0.7, 0.55 * t.sin()),
            )
        }
        Phase::Finish => (Vec3::new(4.5, 2., 5.), Vec3::Y * 0.5),
        _ if options.camera == 1 => (Vec3::new(0., 1.16, -1.45), Vec3::new(0., 0.88, -9.)),
        _ if options.camera == 2 => (Vec3::new(0., 0.6, -2.36), Vec3::new(0., 0.62, -9.)),
        _ => (Vec3::new(0., 3.65, 9.5), Vec3::new(0., 0.95, -4.)),
    };
    **cam =
        Transform::from_translation(pivot + rot * eye).looking_at(pivot + rot * target, Vec3::Y);
}
