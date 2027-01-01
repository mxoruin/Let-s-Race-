//! Deterministic capture for the same renderer used in gameplay.
use super::*;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};

#[derive(Resource)]
pub struct Capture {
    pub frame: Option<u32>,
    pub ao_only: bool,
    pub(crate) settled: u8,
    moving: bool,
    started: bool,
    samples: Vec<f32>,
}
pub static INDEX_AUDIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn install(app: &mut App) {
    if settings::activity_int("auditLayers") == 1 {
        app.add_systems(Last, audit);
    }
    let tick = settings::activity_int("captureTick");
    INDEX_AUDIT.store(tick > 0, std::sync::atomic::Ordering::Relaxed);
    let frame = (tick > 0).then(|| (tick - 1).min(36000) as u32);
    app.insert_resource(Capture {
        frame,
        ao_only: settings::activity_int("captureAo") == 1,
        settled: 0,
        moving: settings::activity_int("driveProbe") == 1,
        started: false,
        samples: Vec::new(),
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
    time: Res<Time<Real>>,
    mut capture: ResMut<Capture>,
    mut session: ResMut<Session>,
    mut options: ResMut<settings::Options>,
    cache: Res<scenery::Ahead>,
    city: Res<city::Map>,
) {
    let Some(frame) = capture.frame else {
        return;
    };
    // Live performance numbers cannot be part of a deterministic still.
    let testing = capture.settled == 32 && session.phase == Phase::Paused;
    if options.fps != testing {
        options.fps = testing;
    }
    let moving = capture.moving && capture.settled == 32;
    if moving && capture.samples.len() == 120 {
        return;
    }
    if capture.settled == 0 || moving {
        if !moving
            && (session.preparing
                || !cache.ready(options.detail)
                || !city.ready()
                || settings::activity_int("captureReady") != 1)
        {
            return;
        }
        session.phase = Phase::Driving;
        session.camera = options.camera as usize;
        session.laps = options.laps;
        let finish = options.laps as f32 * LENGTH;
        let drift = !moving && settings::activity_int("captureDrift") != 0;
        let Session {
            car, rails, tracks, ..
        } = &mut *session;
        // The probe advances one fixed physics tick per rendered frame after
        // warm-up, covering the same road regardless of device performance.
        let ticks = if moving { 1 } else { frame };
        for tick in 0..ticks {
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
            if !moving && drift && tick + 21 >= frame {
                input.handbrake = true;
                input.steer = 0.82;
            }
            car.drive(input, finish, Some(rails));
            tracks.record(car);
            if car.meters >= finish {
                break;
            }
        }
        if moving {
            // The first interval still belongs to the stationary camera.
            if !capture.started {
                capture.started = true;
                sun_cache::take_counts();
                capture.samples.reserve_exact(120);
            } else {
                capture.samples.push(time.delta_secs() * 1000.);
                if capture.samples.len() == 120 {
                    let (hits, draws) = sun_cache::take_counts();
                    info!("LR_SUN reuse={hits} redraw={draws}");
                    capture.samples.sort_unstable_by(f32::total_cmp);
                    info!(
                        "LR_DRIVE mean={:.2} p95={:.2} meters={:.1}",
                        capture.samples.iter().sum::<f32>() / 120.,
                        capture.samples[113],
                        car.meters
                    );
                }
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
pub static AUDIT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
fn audit(
    c: Res<Capture>,
    time: Res<Time<Real>>,
    mut frame: Local<usize>,
    mut samples: Local<Vec<f32>>,
    mut lights: Query<&mut DirectionalLight>,
) {
    use std::sync::atomic::Ordering;
    if c.settled < 32 {
        return;
    }
    let labels = [
        "full",
        "mirror",
        "trees",
        "car",
        "city",
        "shadows",
        "fragments",
        "full",
    ];
    let step = *frame / 21;
    if step >= labels.len() {
        return;
    }
    let tick = *frame % 21;
    if tick == 0 {
        AUDIT.store(step, Ordering::Relaxed);
        for mut l in &mut lights {
            l.shadows_enabled = step != 5;
        }
    }
    if tick >= 6 {
        samples.push(time.delta_secs() * 1000.);
    }
    if tick == 20 {
        samples.sort_by(f32::total_cmp);
        info!("LR_COST omitted={} median={:.2}", labels[step], samples[7]);
        samples.clear();
    }
    *frame += 1;
}
