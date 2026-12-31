use super::*;
use bevy::input::touch::{TouchInput, TouchPhase};

#[derive(Default)]
struct Finger {
    id: u64,
    part: Option<Part>,
    start: Vec2,
    angle: f32,
    turn: f32,
}
#[derive(Resource, Default)]
pub struct Controls {
    fingers: [Finger; 10],
    pub touched: u32,
    pub steer: f32,
}
impl Controls {
    pub fn down(&self, p: Part) -> bool {
        self.fingers.iter().any(|f| f.part == Some(p))
    }
}
fn steering(signal: f32, o: &settings::Options) -> f32 {
    let v = (signal.abs() - o.dead).max(0.) / (1. - o.dead);
    signal.signum() * (v * o.steer).min(1.55)
}
fn transmission(s: &mut Session, p: Part) {
    if p == Up || p == Down {
        s.car.shift(if p == Up { 1 } else { -1 });
    }
}
fn pedals(c: &Controls, o: &settings::Options) -> Drive {
    Drive {
        gas: c.down(Gas),
        brake: c.down(Brake),
        handbrake: c.down(Hand),
        steer: c.steer,
        manual: o.manual,
        assist: o.assist,
        throttle: o.throttle,
        brake_gain: o.brake,
    }
}
pub fn input(
    nav: Res<crate::transitions::Transition>,
    mut touches: EventReader<TouchInput>,
    mut c: ResMut<Controls>,
    mut s: ResMut<Session>,
    o: Res<settings::Options>,
    screen: Res<Screen>,
    window: Single<&Window>,
    time: Res<Time>,
) {
    if nav.busy() || !window.focused || s.phase != Phase::Driving {
        touches.clear();
        *c = default();
        s.controls = default();
        return;
    }
    let center = screen.center(Wheel);
    c.touched = 0;
    for e in touches.read() {
        let pos = e.position / screen.scale;
        let v = pos - center;
        let angle = v.y.atan2(v.x);
        match e.phase {
            TouchPhase::Started => {
                let Some(p) = PARTS
                    .into_iter()
                    .find(|p| interactive(*p) && enabled(*p, &o) && screen.hit(*p, pos))
                else {
                    continue;
                };
                if let Some(f) = c.fingers.iter_mut().find(|f| f.part.is_none()) {
                    *f = Finger {
                        id: e.id,
                        part: Some(p),
                        start: pos,
                        angle,
                        turn: 0.,
                    };
                }
                c.touched |= 1 << (p as u32);
                if o.haptic || !matches!(p, Gas | Brake | Left | Right) {
                    settings::call("clickSound");
                }
                if p == Pause {
                    s.phase = Phase::Paused;
                    *c = default();
                    s.controls = default();
                    break;
                }
                if p == Camera {
                    s.camera = (s.camera + 1) % 3;
                }
                transmission(&mut s, p);
            }
            TouchPhase::Moved => {
                if let Some(f) = c
                    .fingers
                    .iter_mut()
                    .find(|f| f.id == e.id && f.part == Some(Wheel))
                {
                    if (f.start - center).length() < 20. {
                        f.turn = ((pos.x - f.start.x) / 54.).clamp(-1., 1.);
                    } else if v.length() > 12. {
                        let d = angle - f.angle;
                        f.turn = (f.turn + d.sin().atan2(d.cos()) / 2.45).clamp(-1., 1.);
                        f.angle = angle;
                    }
                }
            }
            TouchPhase::Ended | TouchPhase::Canceled => {
                for f in &mut c.fingers {
                    if f.id == e.id {
                        f.part = None;
                    }
                }
            }
        }
    }
    if s.phase != Phase::Driving {
        return;
    }
    let signal = match o.mode {
        1 => c
            .fingers
            .iter()
            .find(|f| f.part == Some(Wheel))
            .map_or(0., |f| f.turn),
        2 => settings::tilt(),
        _ => (c.down(Right) as i32 - c.down(Left) as i32) as f32,
    };
    c.steer += (steering(signal, &o) - c.steer) * (1. - (-time.delta_secs() * 21.).exp());
    if c.steer.abs() < 0.002 {
        c.steer = 0.;
    }
    s.controls = pedals(&c, &o);
}
