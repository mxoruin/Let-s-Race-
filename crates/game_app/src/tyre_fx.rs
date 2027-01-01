//! Rear axle samples at fixed physics ticks. One bounded batch for both tyres.
use super::*;
use bevy::render::extract_resource::ExtractResource;
const TICKS: usize = 40;
const PETALS: usize = 24;
use game_core::{MAX_PETAL_STATIONS, PETAL_WINDOW as WINDOW};
// At most eight stations plus one across the lap seam.
pub const CAP: usize = TICKS * 4 + MAX_PETAL_STATIONS * 2 * PETALS;
#[derive(Default)]
pub(super) struct Station {
    index: Option<i32>,
    settled: [[[f32; 8]; PETALS]; 2],
}
#[derive(Clone, Copy, Default)]
struct Contact {
    points: [Vec2; 2],
    skid: f32,
    spray: f32,
    stamp: f32,
}
pub struct Tracks {
    samples: [Contact; TICKS],
    next: usize,
}
impl Default for Tracks {
    fn default() -> Self {
        Self {
            samples: [Contact::default(); TICKS],
            next: 0,
        }
    }
}
impl Tracks {
    pub fn record(&mut self, c: &Car) {
        if c.seconds < 0.025 {
            self.samples.fill(Contact::default());
            self.next = 0;
        }
        let (x, z, heading) = course(c.meters, c.lane);
        let (sin, cos) = (heading + c.angle).sin_cos();
        let rear = Vec2::new(x, z) + Vec2::new(sin, cos) * 1.36;
        let half = Vec2::new(cos, -sin) * 0.82;
        let pace = (c.speed / 38.).clamp(0., 1.);
        let wet = if pace > 0.15 {
            audio::water(c.meters - 1.36, c.lane)
        } else {
            0.
        };
        self.samples[self.next] = Contact {
            points: [rear - half, rear + half],
            stamp: c.seconds,
            skid: c.skid,
            spray: (wet * pace * 0.68 + c.skid * 0.95).min(1.),
        };
        self.next = (self.next + 1) % TICKS;
    }
}
// start/end XZ, half width, height, opacity and particle seed
#[derive(Resource, Clone, ExtractResource)]
pub struct Spray {
    pub data: [[f32; 8]; CAP],
    pub count: usize,
}
impl Default for Spray {
    fn default() -> Self {
        Self {
            data: [[0.; 8]; CAP],
            count: 0,
        }
    }
}
pub(super) fn collect(
    s: Res<Session>,
    options: Res<settings::Options>,
    mut fx: ResMut<Spray>,
    mut last: Local<Option<(f32, usize)>>,
    mut cache: Local<Vec<Station>>,
) {
    if !matches!(s.phase, Phase::Driving | Phase::Paused) || s.car.seconds < 0.025 {
        *last = None;
        if fx.count > 0 {
            fx.count = 0;
        }
        return;
    }
    if *last == Some((s.car.seconds, options.detail)) {
        return;
    }
    *last = Some((s.car.seconds, options.detail));
    let tracks = &s.tracks;
    let mut count = 0;
    for i in 1..TICKS {
        let a = tracks.samples[(tracks.next + i - 1) % TICKS];
        let b = tracks.samples[(tracks.next + i) % TICKS];
        if a.stamp == 0. || b.stamp <= a.stamp {
            continue;
        }
        let age = s.car.seconds - b.stamp;
        for side in 0..2 {
            let p = a.points[side];
            let q = b.points[side];
            if b.skid > 0.05 && (q - p).length_squared() > 0.0004 {
                fx.data[count] = [
                    p.x,
                    p.y,
                    q.x,
                    q.y,
                    0.135,
                    0.,
                    b.skid * 0.74 * i as f32 / TICKS as f32,
                    0.,
                ];
                count += 1;
            }
            if b.spray > 0.08 && age < 0.32 {
                let seed = b.stamp * 43. + side as f32 * 11.;
                let offset = (q - p) * age * 12. + Vec2::new(seed.sin(), seed.cos()) * age * 1.35;
                let center = q + offset;
                fx.data[count] = [
                    center.x,
                    center.y,
                    0.,
                    0.,
                    0.22 + age * 2.7,
                    0.24 + age * 1.9,
                    b.spray * (0.39 - age),
                    seed,
                ];
                count += 1;
            }
        }
    }
    // Wrap before applying the planting cadence. A lap isn't a multiple of 20m.
    cache.resize_with(WINDOW, Station::default);
    for (raw, i) in game_core::petal_window(s.car.meters) {
        if !scenery::planting(i, options.detail) || (i / 18) % 3 == 1 {
            continue;
        }
        let m = i as f32 * 4.;
        let distance = raw as f32 * 4. - s.car.meters;
        if distance >= 124. {
            continue;
        }
        let slot = &mut cache[raw.rem_euclid(WINDOW as i32) as usize];
        let cached = slot.index == Some(i);
        slot.index = Some(i);
        let fade = ((124. - distance) / 30.).clamp(0., 1.);
        for (bank, side) in [-1., 1.].into_iter().enumerate() {
            if scenery::cliffs::side(i / 32) == Some(side) {
                continue;
            }
            for j in 0..PETALS {
                if j >= 9 && cached {
                    fx.data[count] = slot.settled[bank][j];
                    fx.data[count][6] = fade * 0.9;
                    count += 1;
                    continue;
                }
                let seed = (i * 41 + j as i32 * 97).rem_euclid(997) as f32 + side * 7.;
                let angle = seed * 2.39996;
                let (sn, cs) = angle.sin_cos();
                let air = j < 9;
                let cycle = (s.car.seconds * (0.175 + 0.036 * sn) + seed * 0.733).fract();
                let flutter = s.car.seconds * 2.6 + angle;
                let (lane, along, y, tilt, alpha) = if air {
                    (
                        12.7 - 7.5 * cycle + cs * 1.65 + flutter.sin() * 0.54,
                        sn * 4. + cycle * 2.,
                        0.07 + 5.25 * (1. - cycle),
                        flutter * 1.56,
                        (cycle.min(1. - cycle) * 9.).clamp(0., 1.),
                    )
                } else {
                    (
                        5.15 + 1.6 * cs + sn * 0.7,
                        sn * 5. + (seed % 4.),
                        0.,
                        angle,
                        1.,
                    )
                };
                let (x, z, _) = course(m + along, lane * side);
                fx.data[count] = [
                    x,
                    z,
                    tilt,
                    1.,
                    0.042 + 0.017 * cs,
                    y,
                    alpha * fade * 0.9,
                    sn,
                ];
                if !air {
                    slot.settled[bank][j] = fx.data[count];
                }
                count += 1;
            }
        }
    }
    fx.count = count;
}
