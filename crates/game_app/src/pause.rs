//! Persistent pause overlay. Touch targets and presentation share the same safe-area layout.
use super::*;
use bevy::input::{
    keyboard::{Key, KeyboardInput},
    touch::{TouchInput, TouchPhase},
};
use theme::*;
use transitions::{Effect, Transition};
mod art;
mod view;
pub struct PauseMenu;
impl Plugin for PauseMenu {
    fn build(&self, app: &mut App) {
        app.init_resource::<Menu>()
            .add_systems(Startup, view::spawn)
            .add_systems(PreUpdate, input.after(hud::driving_input))
            .add_systems(Update, (view::render, view::details).chain());
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    Resume,
    Restart,
    Settings,
    Exit,
    Cancel,
    Confirm,
}
use Action::*;
const ACTIONS: [Action; 6] = [Resume, Restart, Settings, Exit, Cancel, Confirm];
#[derive(Default, Resource)]
struct Menu {
    active: bool,
    age: f32,
    pending: Option<Action>,
    dialog: f32,
    closing: bool,
    finger: Option<(u64, Action)>,
    pulse: Option<(Action, Vec2, f32)>,
}
struct Layout {
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
    mid: Vec2,
    width: f32,
    row: f32,
    gap: f32,
    unit: f32,
}
impl Layout {
    fn new(w: &Window, scale: f32, o: &settings::Options) -> Self {
        let [l, t, r, b] = o.safe.map(|n| n as f32 / w.scale_factor() / scale);
        let size = w.size() / scale;
        let mid = (size + Vec2::new(l - r, t - b)) * 0.5;
        let unit = (size.x * 0.01).min((size.y - t - b) * 0.025);
        Self {
            left: l.max(size.x * 0.05),
            right: size.x - r.max(size.x * 0.04),
            top: t.max(size.y * 0.07),
            bottom: size.y - b.max(size.y * 0.04),
            mid,
            width: (size.x * 0.31).min(unit * 32.),
            row: (unit * 4.8).max(36.),
            gap: unit * 0.9,
            unit,
        }
    }
    fn origin(&self) -> f32 {
        self.mid.y - (self.row * 4. + self.gap * 3. + self.unit * 11.) * 0.5
    }
    fn modal(&self) -> Rect {
        Rect::from_center_size(
            self.mid,
            Vec2::new((self.unit * 38.).clamp(298., 360.), self.unit * 8. + 96.),
        )
    }
    fn button(&self, a: Action) -> Rect {
        let u = self.unit;
        if matches!(a, Cancel | Confirm) {
            let m = self.modal();
            let width = (m.width() - 6. * u) * 0.5;
            return Rect::from_center_size(
                Vec2::new(
                    m.center().x + (width + u) * if a == Confirm { 0.5 } else { -0.5 },
                    m.max.y - 2.5 * u - 18.,
                ),
                Vec2::new(width, 36.),
            );
        }
        let y = self.origin() + 11. * u + (self.row + self.gap) * a as usize as f32;
        Rect::new(self.left, y, self.left + self.width, y + self.row)
    }
    fn hit(&self, p: Vec2, modal: bool) -> Option<Action> {
        ACTIONS
            .into_iter()
            .find(|&a| matches!(a, Cancel | Confirm) == modal && self.button(a).contains(p))
    }
}
fn input(
    mut events: EventReader<TouchInput>,
    mut keys: EventReader<KeyboardInput>,
    mut m: ResMut<Menu>,
    mut s: ResMut<Session>,
    o: Res<settings::Options>,
    mut nav: ResMut<Transition>,
    time: Res<Time<Real>>,
    window: Single<&Window>,
    scale: Res<UiScale>,
) {
    let back = keys.read().fold(false, |hit, e| {
        hit || e.state.is_pressed()
            && !e.repeat
            && matches!(e.logical_key, Key::BrowserBack | Key::Escape)
    });
    if back && window.focused && !nav.busy() && s.phase == Phase::Driving {
        s.phase = Phase::Paused;
        s.controls = default();
    }
    if s.phase != Phase::Paused {
        if m.active {
            *m = default();
        }
        events.clear();
        return;
    }
    if !m.active {
        m.active = true;
        events.clear();
        return;
    }
    let dt = if o.reduced {
        2.
    } else {
        time.delta_secs().min(0.1)
    };
    if m.age < 1.3 {
        m.age += dt;
    }
    if m.pulse.is_some() {
        let (_, _, t) = m.pulse.as_mut().unwrap();
        *t += dt;
        if *t >= 0.42 {
            m.pulse = None;
        }
    }
    if m.pending.is_some() {
        if m.closing {
            m.dialog = (m.dialog - dt / 0.15).max(0.);
            if m.dialog == 0. {
                m.pending = None;
                m.closing = false;
            }
        } else if m.dialog < 1. {
            m.dialog = (m.dialog + dt / 0.26).min(1.);
        }
    }
    if nav.busy()
        || !window.focused
        || m.closing
        || m.pending.is_some() && m.dialog < 1.
        || m.age < if o.low { 0.26 } else { 0.428 }
    {
        events.clear();
        if m.finger.is_some() {
            m.finger = None;
        }
        return;
    }
    let layout = Layout::new(&window, scale.0, &o);
    let mut action = back.then_some(if m.pending.is_some() { Cancel } else { Resume });
    for e in events.read() {
        let pos = e.position / scale.0;
        let hit = layout.hit(pos, m.pending.is_some());
        match e.phase {
            TouchPhase::Started if m.finger.is_none() => {
                if let Some(a) = hit {
                    m.finger = Some((e.id, a));
                    m.pulse = Some((a, pos - layout.button(a).min, 0.));
                    settings::call("clickSound");
                }
            }
            TouchPhase::Ended | TouchPhase::Canceled
                if m.finger.is_some_and(|(id, _)| id == e.id) =>
            {
                let (_, a) = m.finger.take().unwrap();
                if e.phase == TouchPhase::Ended && hit == Some(a) {
                    action = Some(a);
                }
            }
            _ => (),
        }
    }
    match action {
        Some(Resume) => nav.start(Phase::Driving, Effect::Resume, &o),
        Some(Settings) => nav.start(Phase::Paused, Effect::Settings, &o),
        Some(Restart | Exit) => {
            m.pending = action;
            m.dialog = 0.;
            m.finger = None;
        }
        Some(Cancel) => m.closing = true,
        Some(Confirm) => {
            if let Some(a) = m.pending {
                nav.start(
                    if a == Restart {
                        Phase::Driving
                    } else {
                        Phase::Grid
                    },
                    Effect::Warp,
                    &o,
                );
            }
        }
        None => (),
    }
}
