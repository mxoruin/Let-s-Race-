//! Pine Ridge. Positions are integrated once at two metre intervals.
mod handling;
pub mod layout;
mod rail;
pub use rail::Rails;
use std::{f32::consts::TAU, sync::OnceLock};
pub const HZ: f64 = 60.;
pub const CHUNKS: i32 = 66;
pub const CHUNK: f32 = 128.;
pub const LENGTH: f32 = CHUNKS as f32 * CHUNK;
const N: usize = LENGTH as usize / 2;
pub const PETAL_WINDOW: usize = 40;
pub const MAX_PETAL_STATIONS: usize = 9;
/// Return an unwrapped sample for distance and a wrapped index for planting.
pub fn petal_window(m: f32) -> impl Iterator<Item = (i32, i32)> {
    let first = (m / 4.).floor() as i32 - 5;
    (first..first + PETAL_WINDOW as i32).map(|raw| (raw, raw.rem_euclid((LENGTH / 4.) as i32)))
}

#[test]
fn petals_follow_plantings_across_laps_and_fit_buffer() {
    let indices = |m| {
        petal_window(m)
            .map(|(_, i)| i)
            .filter(|i| i % 5 == 2)
            .collect::<Vec<_>>()
    };
    for step in -5..(LENGTH / 4.) as i32 {
        let m = step as f32 * 4.;
        let stations = indices(m);
        assert!(stations.len() <= MAX_PETAL_STATIONS);
        assert_eq!(stations, indices(m + LENGTH));
    }
    assert!(indices(LENGTH - 4.).contains(&2));
}
pub fn window(m: f32) -> [i32; 7] {
    let current = (m / CHUNK).floor() as i32;
    std::array::from_fn(|i| (current + i as i32 - 2).rem_euclid(CHUNKS))
}
// Three rotationally symmetric sectors close the loop without stretching the last segment.
pub fn heading(m: f32) -> f32 {
    // Arc length and heading in degrees. Ease curvature into the straights.
    const KEYS: &[(f32, f32)] = &[
        (0., 0.),
        (95., 0.),
        (240., -50.),
        (410., 27.),
        (520., 27.),
        (715., -57.),
        (860., -57.),
        (1030., 4.),
        (1140., 4.),
        (1300., -131.),
        (1390., -131.),
        (1550., -50.),
        (1660., -50.),
        (1790., -100.),
        (1940., -20.),
        (2040., -20.),
        (2230., -115.),
        (2340., -115.),
        (2500., -56.),
        (2690., -120.),
        (2816., -120.),
    ];
    let length = LENGTH / 3.;
    let sector = (m / length).floor();
    let d = (m - sector * length).clamp(0., length);
    let i = KEYS.partition_point(|p| p.0 < d).max(1);
    let (start, a) = KEYS[i - 1];
    let (end, b) = KEYS[i];
    let t = (d - start) / (end - start);
    (a + (b - a) * t * t * (3. - 2. * t)).to_radians() - sector * TAU / 3.
}
pub fn course(m: f32, lane: f32) -> (f32, f32, f32) {
    static PATH: OnceLock<Vec<(f32, f32)>> = OnceLock::new();
    let path = PATH.get_or_init(|| {
        let mut points = vec![(0., 0.)];
        for i in 0..N - 1 {
            let (x, z) = points[i];
            let (sin, cos) = heading(i as f32 * 2. + 1.).sin_cos();
            points.push((x - 2. * sin, z - 2. * cos));
        }
        points.push((0., 0.));
        points
    });
    let d = m.rem_euclid(LENGTH) * 0.5;
    let i = (d as usize).min(N - 1);
    let t = d - i as f32;
    let (x, z) = path[i];
    let (u, v) = path[i + 1];
    let yaw = heading(d * 2.);
    (
        x + t * (u - x) + lane * yaw.cos(),
        z + t * (v - z) - lane * yaw.sin(),
        yaw,
    )
}

#[derive(Default, Clone, Copy)]
pub struct Drive {
    pub gas: bool,
    pub brake: bool,
    pub steer: f32,
    pub handbrake: bool,
    pub manual: bool,
    pub assist: f32,
    pub throttle: f32,
    pub brake_gain: f32,
}
#[derive(Default, Clone, Copy)]
pub struct Car {
    pub speed: f32,
    pub lane: f32,
    pub meters: f32,
    pub seconds: f32,
    pub lateral: f32,
    /// Velocity heading minus body heading, radians. Positive on right-hand slides.
    pub slip: f32,
    pub yaw_rate: f32,
    pub rear_lock: f32,
    pub skid: f32,
    pub lean: f32,
    pub pitch: f32,
    pub trail: f32,
    pub angle: f32,
    pub hit: f32,
    pub rebound: f32,
    pub dents: [f32; 4],
    pub gear: i8,
    pub rpm: f32,
}
const LIMIT: [f32; 8] = [0., 48., 81., 117., 150., 178., 201., 224.];
impl Car {
    pub fn shift(&mut self, delta: i8) {
        let gear = (self.gear + delta).clamp(-1, 7);
        if gear < 0 && self.speed > 0.3 || gear > 0 && self.speed < -0.3 {
            return;
        }
        if gear > 0 && self.speed * 3.6 > LIMIT[gear as usize] * 1.12 {
            return;
        }
        self.gear = gear;
    }
    pub fn tick(&mut self, input: Drive) {
        self.advance(input, LENGTH);
    }
    pub fn advance(&mut self, input: Drive, finish: f32) {
        self.drive(input, finish, None);
    }
    pub fn drive(&mut self, input: Drive, finish: f32, rails: Option<&mut Rails>) {
        if self.meters >= finish {
            return;
        }
        let dt = 1. / HZ as f32;
        let kph = self.speed.abs() * 3.6;
        if !input.manual {
            if kph < 1. && !input.gas && !input.brake {
                self.gear = 0;
            } else if kph < 1. && input.brake && !input.gas {
                self.gear = -1;
            } else if self.gear <= 0 && self.speed >= 0. && input.gas {
                self.gear = 1;
            } else if self.gear > 0 && self.gear < 7 && kph > LIMIT[self.gear as usize] * 0.96 {
                self.gear += 1;
            } else if self.gear > 1 && kph < LIMIT[self.gear as usize - 1] * 0.78 {
                self.gear -= 1;
            }
        }
        let reverse = self.gear < 0;
        let limit = if reverse {
            32.
        } else {
            LIMIT[self.gear as usize]
        };
        let throttle = if input.throttle > 0. {
            input.throttle
        } else {
            1.
        };
        let brake = if input.brake_gain > 0. {
            input.brake_gain
        } else {
            1.
        };
        let powered = if reverse && !input.manual {
            input.brake && !input.gas
        } else {
            input.gas && !input.brake
        };
        let braking = if reverse && !input.manual {
            input.gas
        } else {
            input.brake
        };
        let before = self.speed;
        let mut force = if powered && self.gear != 0 && kph < limit {
            if reverse {
                -5. * throttle
            } else {
                11. * throttle
            }
        } else {
            0.
        };
        force *= 1. - 0.55 * self.skid;
        force -= 0.003 * self.speed * self.speed.abs();
        self.speed += force * dt;
        let drag = if braking {
            24. * brake
        } else if !powered {
            2.5
        } else {
            0.
        };
        self.speed = self.speed.signum()
            * (self.speed.abs()
                - dt * (drag + if input.handbrake { 13. } else { 0. } + 4.5 * self.slip.abs()))
            .max(0.);
        let target = if self.gear == 0 {
            if input.gas {
                6300.
            } else {
                850.
            }
        } else {
            850. + 6550. * (kph / limit).min(1.)
        };
        self.rpm += (target - self.rpm) * 0.18;
        self.handling(input, dt, (self.speed - before) / dt);
        self.travel(dt, rails);
        self.seconds += dt;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transmission() {
        let mut car = Car::default();
        let gas = Drive {
            gas: true,
            manual: true,
            ..Default::default()
        };
        car.tick(gas);
        assert_eq!(car.speed, 0.);
        car.shift(-1);
        car.tick(gas);
        assert!(car.speed < 0.);
        let mut car = Car::default();
        for _ in 0..900 {
            // Straight test stand isolates automatic shifting from corner collisions.
            car.meters = 0.;
            car.advance(
                Drive {
                    gas: true,
                    assist: 1.,
                    ..Default::default()
                },
                LENGTH * 3.,
            );
        }
        assert_eq!(car.gear, 7);
        assert!(car.rpm > 5000.);
        let speed = car.speed;
        car.advance(
            Drive {
                handbrake: true,
                ..Default::default()
            },
            LENGTH * 3.,
        );
        assert!(car.speed < speed);
    }
    #[test]
    fn second_lap_progresses() {
        let mut car = Car {
            meters: LENGTH,
            ..Default::default()
        };
        car.advance(
            Drive {
                gas: true,
                ..Default::default()
            },
            2. * LENGTH,
        );
        assert!(car.meters > LENGTH);
    }
    #[test]
    fn solo_run() {
        for throttle in [1., 1.25] {
            let mut c = Car::default();
            for _ in 0..18000 {
                // Test-only driver aims at a point ahead. No such input is generated in game.
                let aim = heading(c.meters + 10.) - heading(c.meters);
                let steer = ((c.angle - aim - c.lane * 0.02) * 4.5).clamp(-1., 1.);
                let sharp = (heading(c.meters + 60.) - heading(c.meters)).abs() > 0.86;
                c.tick(Drive {
                    steer,
                    gas: !sharp || c.speed < 37.,
                    brake: sharp && c.speed > 40.,
                    assist: 0.35,
                    throttle,
                    ..Default::default()
                });
            }
            println!(
                "throttle {throttle}: {} s, {}m, dents {:?}",
                c.seconds, c.meters, c.dents
            );
            assert_eq!(c.dents, [0.; 4]);
            assert!(c.meters >= LENGTH && (120.0..300.).contains(&c.seconds));
        }
    }
    #[test]
    fn streaming() {
        for i in -CHUNKS..CHUNKS {
            let a = window(i as f32 * CHUNK);
            let b = window((i + 1) as f32 * CHUNK);
            assert_eq!(a[1..], b[..6]);
            assert!(a.iter().all(|n| (0..CHUNKS).contains(n)));
        }
        assert_eq!(window(0.), window(LENGTH));
    }
    #[test]
    fn closed_track() {
        for n in 0..1000 {
            let d = n as f32 * LENGTH / 1000.;
            let (x, z, _) = course(d, 0.);
            let (u, v, _) = course(d + 0.1, 0.);
            assert!(((x - u).hypot(z - v) - 0.1).abs() < 0.001);
        }
        assert_eq!(course(0., 0.), course(LENGTH, 0.));
    }
    #[test]
    fn unsteered_car_hits_first_bend() {
        let mut c = Car::default();
        for _ in 0..600 {
            c.tick(Drive {
                gas: true,
                assist: 1.,
                ..Default::default()
            });
            if c.hit > 0. {
                break;
            }
        }
        assert!(c.hit > 0. && c.lane < -7. && c.meters < 240.);
    }
    #[test]
    fn steering_is_independent() {
        let mut c = Car {
            meters: 125.,
            speed: 30.,
            gear: 3,
            ..Default::default()
        };
        let initial = heading(c.meters);
        for _ in 0..40 {
            c.tick(Drive {
                assist: 1.,
                ..Default::default()
            });
            assert!((heading(c.meters) + c.angle - initial).abs() < 0.0001);
        }
        assert!(c.lane.abs() > 0.5);
    }
    #[test]
    fn fence_collision() {
        for side in [-1., 1.] {
            for reverse in [false, true] {
                let mut rails = Rails::default();
                let mut c = Car {
                    lane: side * 7.9,
                    speed: if reverse { -9. } else { 42. },
                    angle: side * if reverse { 0.6 } else { -0.6 },
                    gear: if reverse { -1 } else { 5 },
                    ..Default::default()
                };
                let start = c.speed.abs();
                for _ in 0..16 {
                    c.drive(
                        Drive {
                            manual: true,
                            ..Default::default()
                        },
                        LENGTH,
                        Some(&mut rails),
                    );
                    if c.hit > 0. {
                        break;
                    }
                }
                assert!(c.hit > 0. && c.speed.abs() < start);
                assert!(c.dents.iter().any(|d| *d > 0.));
                assert!(rails.depth(0, side) > 0.);
                assert_eq!(rails.depth(0, -side), 0.);
                assert_eq!(rails.depth(0, side), rails.depth(CHUNKS * 32, side));
                assert!(rails.revision[0] > 0 && rails.revision[CHUNKS as usize - 1] > 0);
                rails.reset();
                assert_eq!(rails.depth(0, side), 0.);
            }
        }
    }
    #[test]
    fn containment_and_finish() {
        let mut rails = Rails::default();
        for steer in [-1., 1.] {
            let mut c = Car::default();
            let mut max_lane = 0f32;
            for _ in 0..36000 {
                c.drive(
                    Drive {
                        gas: true,
                        steer,
                        ..Default::default()
                    },
                    LENGTH,
                    Some(&mut rails),
                );
                max_lane = max_lane.max(c.lane.abs());
                assert!(c.lane.abs() < 10.);
            }
            assert!(max_lane > 7.);
        }
        let mut c = Car {
            meters: LENGTH - 0.1,
            speed: 20.,
            ..Default::default()
        };
        c.tick(Drive::default());
        assert!(c.meters >= LENGTH);
        let t = c.seconds;
        c.tick(Drive::default());
        assert_eq!(t, c.seconds);
    }
    #[test]
    fn brake_priority() {
        let mut c = Car::default();
        for _ in 0..60 {
            c.tick(Drive {
                gas: true,
                ..Default::default()
            });
        }
        assert!(c.speed > 10.);
        for _ in 0..60 {
            c.tick(Drive {
                gas: true,
                brake: true,
                ..Default::default()
            });
        }
        assert_eq!(c.speed, 0.);
    }
}
