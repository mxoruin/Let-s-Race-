use super::*;
use bevy::diagnostic::DiagnosticsStore;
use std::time::Instant;

use bevy::render::{renderer::render_system, view::prepare_windows, Render, RenderApp, RenderSet};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};

use bevy::log::{
    tracing::span::{Attributes, Id},
    tracing_subscriber::{layer::Context, Layer, Registry},
};

// Bevy 0.16 wraps view cleanup and SurfaceTexture::present in this span.
// Only report a value when the renderer actually emitted the span.
pub struct PresentLayer;
struct PresentStart(Instant);
static PRESENT_US: AtomicU64 = AtomicU64::new(0);
impl Layer<Registry> for PresentLayer {
    fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, ctx: Context<'_, Registry>) {
        if attrs.metadata().name() == "present_frames" {
            if let Some(span) = ctx.span(id) {
                span.extensions_mut().insert(PresentStart(Instant::now()));
            }
        }
    }
    fn on_close(&self, id: Id, ctx: Context<'_, Registry>) {
        if let Some(span) = ctx.span(&id) {
            if span.name() == "present_frames" {
                if let Some(start) = span.extensions().get::<PresentStart>() {
                    PRESENT_US.store(start.0.elapsed().as_micros() as u64 + 1, Ordering::Relaxed);
                }
            }
        }
    }
}

// One nonblocking snapshot shared by the pipelined render and app schedules.
// Each half stores elapsed microseconds on the render thread.
#[derive(Resource, Default, Clone)]
struct RenderTimes(Arc<AtomicU64>);
#[derive(Resource, Default)]
struct Timer {
    start: Option<Instant>,
    acquire: u64,
}
fn mark(mut timer: ResMut<Timer>) {
    timer.start = Some(Instant::now());
}
fn mark_submit(mut timer: ResMut<Timer>) {
    timer.start = Some(Instant::now());
}
fn acquired(mut timer: ResMut<Timer>) {
    timer.acquire = timer
        .start
        .take()
        .unwrap()
        .elapsed()
        .as_micros()
        .min(u32::MAX as u128) as u64;
}
fn submitted(mut timer: ResMut<Timer>, times: Res<RenderTimes>) {
    let submit = timer
        .start
        .take()
        .unwrap()
        .elapsed()
        .as_micros()
        .min(u32::MAX as u128) as u64;
    times
        .0
        .store((timer.acquire << 32) | submit, Ordering::Relaxed);
}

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
        let times = RenderTimes::default();
        app.insert_resource(times.clone());
        app.sub_app_mut(RenderApp)
            .insert_resource(times)
            .init_resource::<Timer>()
            .add_systems(
                Render,
                (
                    mark.in_set(RenderSet::ManageViews).before(prepare_windows),
                    acquired
                        .in_set(RenderSet::ManageViews)
                        .after(prepare_windows),
                    mark_submit.in_set(RenderSet::Render).before(render_system),
                    submitted.in_set(RenderSet::Render).after(render_system),
                ),
            );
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
    acquire: f32,
    submit: f32,
    present: f32,
    measured: usize,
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
    times: Res<RenderTimes>,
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
        samples.acquire = 0.;
        samples.submit = 0.;
        samples.present = 0.;
        samples.measured = 0;
        samples.active = true;
        return;
    }
    let present = PRESENT_US.swap(0, Ordering::Relaxed);
    if present > 0 {
        samples.present += (present - 1) as f32 * 0.001;
        samples.measured += 1;
    }
    let snapshot = times.0.load(Ordering::Relaxed);
    samples.acquire += (snapshot >> 32) as f32 * 0.001;
    samples.submit += (snapshot as u32) as f32 * 0.001;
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
    let acq = samples.acquire / count as f32;
    let submit = samples.submit / count as f32;
    let output = if crate::resolve::ACTIVE.load(Ordering::Relaxed) {
        "DIR"
    } else {
        "STD"
    };
    let mode = if options.fast { "FAST" } else { "FIFO" };
    let present = if samples.measured == 0 {
        "--".to_string()
    } else {
        format!("{:.1}", samples.present / samples.measured as f32)
    };
    samples.present = 0.;
    samples.measured = 0;
    use std::fmt::Write;
    let _ = write!(
        report.0,
        "\n{}Hz {mode} {} {output} WAIT {wait:.1}  ACQ {acq:.1}  REN {submit:.1}  PRES {present}",
        pacing.hz, options.cap
    );
    samples.acquire = 0.;
    samples.submit = 0.;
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
    info!(
        "RaceProfile present sample {} us (+1, zero means unavailable)",
        PRESENT_US.load(Ordering::Relaxed)
    );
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
