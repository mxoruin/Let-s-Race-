//! Deterministic capture for the same renderer used in gameplay.
use super::*;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};

#[derive(Resource)]
pub struct Capture {
    pub frame: Option<u32>,
    settled: u8,
}
pub fn install(app: &mut App) {
    let tick = settings::activity_int("captureTick");
    let frame = (tick > 0).then(|| (tick - 1).min(36000) as u32);
    app.insert_resource(Capture { frame, settled: 0 })
        .add_systems(PreUpdate, snapshot.after(settings::sync).before(ui::input));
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

fn snapshot(
    mut capture: ResMut<Capture>,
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
                "LR_CAPTURE_READY frame={frame} meters={:.1} imported={}",
                session.car.meters, session.imported
            );
        }
    }
}
