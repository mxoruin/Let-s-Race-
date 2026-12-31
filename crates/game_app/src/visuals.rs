//! One graphics ladder. Only capture launches replay a fixed input sequence.
use super::*;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};

#[derive(Resource)]
pub struct Level(pub u8);
#[derive(Resource)]
pub struct Capture {
    pub frame: Option<u32>,
    settled: u8,
}
pub fn install(app: &mut App) {
    let level = settings::activity_int("graphicsLevel").clamp(0, 9) as u8;
    let tick = settings::activity_int("captureTick");
    let frame = (tick > 0).then(|| (tick - 1).min(36000) as u32);
    app.insert_resource(Level(level))
        .insert_resource(Capture { frame, settled: 0 })
        .add_systems(
            PreUpdate,
            (keys, snapshot.after(settings::sync).before(ui::input)),
        );
}

pub fn output() -> impl Bundle {
    // Linear RGBA16Float scene, one fullscreen ACES pass, then native UI.
    (
        Camera {
            hdr: true,
            ..default()
        },
        Tonemapping::AcesFitted,
        DebandDither::Disabled,
    )
}

fn keys(input: Res<ButtonInput<KeyCode>>, mut level: ResMut<Level>) {
    use KeyCode::*;
    let row = [
        Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
    ];
    let pad = [
        Numpad0, Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7, Numpad8, Numpad9,
    ];
    for (i, key) in row.into_iter().enumerate() {
        if input.just_pressed(key) || input.just_pressed(pad[i]) {
            level.0 = i as u8;
        }
    }
    if level.is_changed() {
        info!("LR_LEVEL {}", level.0);
    }
}

fn snapshot(
    mut capture: ResMut<Capture>,
    level: Res<Level>,
    mut session: ResMut<Session>,
    mut options: ResMut<settings::Options>,
    cache: Res<scenery::Ahead>,
) {
    let Some(frame) = capture.frame else {
        return;
    };
    // Live performance numbers cannot be part of a deterministic still.
    if options.fps {
        options.fps = false;
    }
    if capture.settled == 0 {
        if session.preparing
            || !cache.starting_grid_ready(options.detail)
            || settings::activity_int("captureReady") != 1
        {
            return;
        }
        session.phase = Phase::Driving;
        session.camera = options.camera as usize;
        session.laps = options.laps;
        let finish = options.laps as f32 * LENGTH;
        let Session { car, rails, .. } = &mut *session;
        // Same driver as the game_core solo-run test. This is a one-shot replay,
        // never steering assistance during interactive gameplay.
        for _ in 0..frame {
            let aim = game_core::heading(car.meters + 10.) - game_core::heading(car.meters);
            let sharp = (game_core::heading(car.meters + 60.) - game_core::heading(car.meters))
                .abs()
                > 0.86;
            let input = Drive {
                steer: ((car.angle - aim - car.lane * 0.02) * 4.5).clamp(-1., 1.),
                gas: !sharp || car.speed < 37.,
                brake: sharp && car.speed > 40.,
                assist: 0.35,
                throttle: 1.,
                ..default()
            };
            car.drive(input, finish, Some(rails));
            if car.meters >= finish {
                break;
            }
        }
    }
    if capture.settled < 32 {
        capture.settled += 1;
        if capture.settled == 32 {
            info!(
                "LR_CAPTURE_READY frame={frame} level={} meters={:.1} imported={}",
                level.0, session.car.meters, session.imported
            );
        }
    }
}
