mod scenery;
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
}

#[derive(Component)]
struct Vehicle;

#[bevy_main]
fn main() {
    App::new()
        .insert_resource(ClearColor(Color::srgb_u8(126, 199, 230)))
        .insert_resource(Time::<Fixed>::from_hz(HZ))
        .init_resource::<Session>()
        .add_plugins(DefaultPlugins)
        .add_plugins(ui::RaceUi)
        .add_systems(Startup, scenery::setup)
        .add_systems(FixedUpdate, simulate)
        .add_systems(Update, follow)
        .run();
}

fn simulate(mut session: ResMut<Session>) {
    if session.phase != Phase::Driving {
        return;
    }
    let input = session.controls;
    session.car.tick(input);
    if session.car.meters >= LENGTH {
        session.phase = Phase::Finish;
    }
}

fn follow(
    s: Res<Session>,
    mut vehicle: Single<&mut Transform, With<Vehicle>>,
    mut cam: Single<&mut Transform, (With<Camera3d>, Without<Vehicle>)>,
    time: Res<Time>,
) {
    let (x, z, yaw) = course(s.car.meters, s.car.lane);
    let pivot = Vec3::new(x, 0., z);
    let rot = Quat::from_rotation_y(yaw);
    vehicle.translation = pivot;
    vehicle.rotation = rot * Quat::from_rotation_y(-s.car.lateral * 0.018);
    let (eye, target) = match s.phase {
        Phase::Grid => {
            let t = 0.8 + 0.3 * (time.elapsed_secs() * 0.32).sin();
            (
                Vec3::new(6. * t.sin(), 1.7, -6. * t.cos()),
                Vec3::new(1.1, 0.65, 1.1),
            )
        }
        Phase::Finish => (Vec3::new(4.5, 2., 5.), Vec3::Y * 0.5),
        _ => (Vec3::new(0., 3.2, 7.3), Vec3::new(0., 0.55, -4.)),
    };
    **cam =
        Transform::from_translation(pivot + rot * eye).looking_at(pivot + rot * target, Vec3::Y);
}
