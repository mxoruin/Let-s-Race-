mod scenery;
mod settings;
mod ui;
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
}

#[derive(Component)]
struct Vehicle;

#[bevy_main]
fn main() {
    App::new()
        .insert_resource(ClearColor(Color::srgb_u8(126, 199, 230)))
        .insert_resource(Time::<Fixed>::from_hz(HZ))
        .init_resource::<Session>()
        .init_resource::<settings::Options>()
        .insert_resource(bevy::winit::WinitSettings::mobile())
        .add_plugins(DefaultPlugins)
        .add_plugins(ui::RaceUi)
        .add_systems(Startup, scenery::setup)
        .add_systems(FixedUpdate, simulate)
        .add_systems(PreUpdate, settings::sync)
        .add_systems(Update, (follow, scenery::refresh))
        .add_systems(Last, settings::pace)
        .run();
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
    time: Res<Time>,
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
            let t = 0.8 + 0.3 * (time.elapsed_secs() * 0.32).sin();
            (
                Vec3::new(6. * t.sin(), 1.7, -6. * t.cos()),
                Vec3::new(1.1, 0.65, 1.1),
            )
        }
        Phase::Finish => (Vec3::new(4.5, 2., 5.), Vec3::Y * 0.5),
        _ if options.camera == 1 => (Vec3::new(0., 1.16, -1.45), Vec3::new(0., 0.88, -9.)),
        _ if options.camera == 2 => (Vec3::new(0., 0.6, -2.36), Vec3::new(0., 0.62, -9.)),
        _ => (Vec3::new(0., 3.2, 7.3), Vec3::new(0., 0.55, -4.)),
    };
    **cam =
        Transform::from_translation(pivot + rot * eye).looking_at(pivot + rot * target, Vec3::Y);
}
