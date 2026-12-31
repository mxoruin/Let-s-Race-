use super::*;
use bevy::diagnostic::DiagnosticsStore;
use std::time::Instant;

pub struct FrameReport;
#[derive(Resource)]
struct Profiling;
#[derive(Default, Resource)]
pub struct Summary(pub String);

impl Plugin for FrameReport {
    fn build(&self, app: &mut App) {
        app.init_resource::<Summary>()
            .add_systems(First, start.after(settings::pace))
            .init_resource::<Start>()
            .add_systems(Last, collect.after(audio::update));
        // GPU query readbacks are opt-in and never required for normal play.
        if settings::activity_int("profileRender") == 1 {
            app.insert_resource(Profiling)
                .add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin)
                .add_systems(Last, log_passes);
        }
    }
}
#[derive(Default, Resource)]
struct Start(Option<Instant>);
fn start(mut stamp: ResMut<Start>) {
    stamp.0 = Some(Instant::now());
}

#[derive(Default)]
struct Samples {
    frame: Vec<f32>,
    update: f32,
    sleep: f32,
    active: bool,
}
fn collect(
    s: Res<Session>,
    options: Res<settings::Options>,
    time: Res<Time<Real>>,
    stamp: Res<Start>,
    pacing: Res<settings::Pacing>,
    mut samples: Local<Samples>,
    mut report: ResMut<Summary>,
    diag: Res<DiagnosticsStore>,
    profile: Option<Res<Profiling>>,
) {
    if !options.fps || s.phase != Phase::Driving {
        samples.active = false;
        if s.phase == Phase::Grid || !options.fps {
            report.0.clear();
        }
        return;
    }
    if !samples.active {
        samples.frame.clear();
        samples.update = 0.;
        samples.sleep = 0.;
        samples.active = true;
        return;
    }
    samples.frame.push(time.delta_secs() * 1000.);
    samples.sleep += pacing.wait_ms;
    samples.update += stamp.0.unwrap().elapsed().as_secs_f32() * 1000.;
    let count = samples.frame.len();
    if count < 30 {
        return;
    }
    samples.frame.sort_unstable_by(f32::total_cmp);
    let mean = samples.frame.iter().sum::<f32>() / count as f32;
    let p95 = samples.frame[28];
    let update = samples.update / count as f32;
    let wait = samples.sleep / count as f32;
    samples.sleep = 0.;
    if profile.is_some() {
        let timing = |name: &str, suffix: &str| {
            let mut passes = diag
                .iter()
                .filter(|d| {
                    let path = d.path().as_str();
                    path.ends_with(suffix) && path.contains(name)
                })
                .filter_map(|d| d.average())
                .peekable();
            if passes.peek().is_none() {
                "--".to_owned()
            } else {
                format!("{:.1}", passes.sum::<f64>())
            }
        };
        let gpu = timing("main_opaque_pass_3d", "elapsed_gpu");
        let (source, opaque, shadow) = if gpu == "--" {
            (
                "CPU",
                timing("main_opaque_pass_3d", "elapsed_cpu"),
                timing("shadow pass directional", "elapsed_cpu"),
            )
        } else {
            ("GPU", gpu, timing("shadow pass directional", "elapsed_gpu"))
        };
        report.0 = format!(
            "ms  AVG {mean:.1}  P95 {p95:.1}  UPD {update:.1}  {source} 3D {opaque}  SH {shadow}"
        );
    } else {
        report.0 = format!("ms  FRAME {mean:.1}  P95 {p95:.1}  UPD {update:.1}  CAP {wait:.1}");
    }
    samples.frame.clear();
    samples.update = 0.;
}

fn log_passes(
    time: Res<Time<Real>>,
    mut next: Local<f32>,
    diag: Res<DiagnosticsStore>,
    s: Res<Session>,
) {
    if s.phase != Phase::Driving || time.elapsed_secs() < *next {
        return;
    }
    *next = time.elapsed_secs() + 3.;
    for d in diag.iter() {
        let path = d.path().as_str();
        if path.starts_with("render/")
            && (path.ends_with("elapsed_gpu") || path.ends_with("elapsed_cpu"))
        {
            if let Some(ms) = d.average() {
                info!("RaceProfile {path} {ms:.3} ms");
            }
        }
    }
}
