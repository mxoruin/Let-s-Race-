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
use bevy::render::{
    extract_resource::{ExtractResource, ExtractResourcePlugin},
    render_resource::Maintain,
    renderer::RenderDevice,
};
use std::sync::{atomic::AtomicBool, Mutex};
#[derive(Resource, Default, Clone, ExtractResource)]
struct Probe(bool);
static DEVICE: Mutex<Option<RenderDevice>> = Mutex::new(None);
static ARMED: AtomicBool = AtomicBool::new(false);
static PAIR: AtomicU64 = AtomicU64::new(0);
struct PresentStart(Instant, Option<u64>);
static PRESENT_US: AtomicU64 = AtomicU64::new(0);
impl Layer<Registry> for PresentLayer {
    fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, ctx: Context<'_, Registry>) {
        if attrs.metadata().name() == "present_frames" {
            // Only on a paused render snapshot. Release the lock before
            // polling since device callbacks can themselves emit traces.
            let queue = if ARMED.swap(false, Ordering::AcqRel) {
                let device = DEVICE.lock().unwrap().take();
                device.map(|device| {
                    let t = Instant::now();
                    let _ = device.poll(Maintain::Wait);
                    t.elapsed().as_micros().min(u32::MAX as u128) as u64
                })
            } else {
                None
            };
            if let Some(span) = ctx.span(id) {
                span.extensions_mut()
                    .insert(PresentStart(Instant::now(), queue));
            }
        }
    }
    fn on_close(&self, id: Id, ctx: Context<'_, Registry>) {
        if let Some(span) = ctx.span(&id) {
            if span.name() == "present_frames" {
                if let Some(start) = span.extensions().get::<PresentStart>() {
                    let us = start.0.elapsed().as_micros() as u64 + 1;
                    if let Some(q) = start.1 {
                        PAIR.store((q << 32) | us.min(u32::MAX as u64), Ordering::Release);
                    } else {
                        PRESENT_US.store(us, Ordering::Relaxed);
                    }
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
fn mark_submit(mut timer: ResMut<Timer>, probe: Option<Res<Probe>>, device: Res<RenderDevice>) {
    if probe.is_some_and(|p| p.0) {
        *DEVICE.lock().unwrap() = Some(device.clone());
        ARMED.store(true, Ordering::Release);
    }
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
    if ARMED.swap(false, Ordering::AcqRel) {
        DEVICE.lock().unwrap().take();
    }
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
            .init_resource::<Probe>()
            .add_plugins(ExtractResourcePlugin::<Probe>::default())
            .add_systems(Last, probe_pause.after(collect))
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

#[derive(Default)]
struct Trial {
    age: f32,
    count: u32,
    queue: u64,
    present: u64,
    done: bool,
}
fn probe_pause(
    s: Res<Session>,
    options: Res<settings::Options>,
    time: Res<Time<Real>>,
    window: Single<&Window>,
    mut trial: Local<Trial>,
    mut probe: ResMut<Probe>,
    mut report: ResMut<Summary>,
) {
    if s.phase != Phase::Paused || !options.fps || !window.focused {
        if trial.age > 0. {
            if let Some(i) = report.0.find("\nPAUSE TEST") {
                report.0.truncate(i);
            }
            *trial = Trial::default();
            probe.0 = false;
        }
        return;
    }
    if trial.done {
        return;
    }
    trial.age += time.delta_secs();
    if trial.age < 1. {
        return;
    }
    if !probe.0 {
        PAIR.store(0, Ordering::Release);
        probe.0 = true;
        return;
    }
    let pair = PAIR.swap(0, Ordering::Acquire);
    if pair != 0 {
        trial.count += 1;
        if trial.count > 3 {
            trial.queue += pair >> 32;
            trial.present += (pair as u32 - 1) as u64;
        }
    }
    if trial.count >= 15 || trial.age > 12. {
        trial.done = true;
        probe.0 = false;
        let line = if trial.count >= 15 {
            format!(
                "QUEUE {:.1}   PRESENT {:.1} ms",
                trial.queue as f32 / 12000.,
                trial.present as f32 / 12000.
            )
        } else {
            "UNAVAILABLE".to_owned()
        };
        info!("LR_PAUSE_PROBE {line}");
        report.0.push_str("\nPAUSE TEST   ");
        report.0.push_str(&line);
    }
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
