//! Deterministic capture for the same renderer used in gameplay.
use super::*;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};

#[derive(Resource)]
pub struct Capture {
    pub frame: Option<u32>,
    pub ao_only: bool,
    pub(crate) settled: u8,
}
pub fn install(app: &mut App) {
    let tick = settings::activity_int("captureTick");
    let frame = (tick > 0).then(|| (tick - 1).min(36000) as u32);
    app.insert_resource(Capture {
        frame,
        ao_only: settings::activity_int("captureAo") == 1,
        settled: 0,
    })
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
    let testing = capture.settled == 32 && session.phase == Phase::Paused;
    if options.fps != testing {
        options.fps = testing;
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
        let drift = settings::activity_int("captureDrift") != 0;
        let Session {
            car, rails, tracks, ..
        } = &mut *session;
        // Same driver as the game_core solo-run test. This is a one-shot replay,
        // never steering assistance during interactive gameplay.
        for tick in 0..frame {
            let aim = game_core::heading(car.meters + 10.) - game_core::heading(car.meters);
            let sharp = (game_core::heading(car.meters + 60.) - game_core::heading(car.meters))
                .abs()
                > 0.86;
            let mut input = Drive {
                steer: ((car.angle - aim - car.lane * 0.02) * 4.5).clamp(-1., 1.),
                gas: !sharp || car.speed < 37.,
                brake: sharp && car.speed > 40.,
                assist: 0.35,
                throttle: 1.,
                ..default()
            };
            if drift && tick + 21 >= frame {
                input.handbrake = true;
                input.steer = 0.82;
            }
            car.drive(input, finish, Some(rails));
            tracks.record(car);
            if car.meters >= finish {
                break;
            }
        }
    }
    if capture.settled < 32 {
        capture.settled += 1;
        if capture.settled == 32 {
            if settings::activity_int("probePause") == 1 {
                session.phase = Phase::Paused;
                options.fps = true;
            }
            info!(
                "LR_CAPTURE_READY frame={frame} meters={:.1} imported={}",
                session.car.meters, session.imported
            );
        }
    }
}
