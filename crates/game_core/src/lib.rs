//! Deterministic, renderer-independent handling for the test oval.
pub mod layout;
use std::f32::consts::PI;
pub const RADIUS: f32 = 44.;
pub const STRAIGHT: f32 = 108.;
pub const LENGTH: f32 = 2. * (STRAIGHT + PI * RADIUS);
pub const HZ: f64 = 60.;

// World X, Z and yaw. Negative Z is forward.
pub fn course(distance: f32, lane: f32) -> (f32, f32, f32) {
    let d = distance.rem_euclid(LENGTH);
    let half = LENGTH / 2.;
    let s = d % half;
    let a = ((s - STRAIGHT) / RADIUS).max(0.);
    let x = RADIUS - (RADIUS - lane) * a.cos();
    let z = -s.min(STRAIGHT) - (RADIUS - lane) * a.sin();
    if d < half {
        (x, z, -a)
    } else {
        (2. * RADIUS - x, -STRAIGHT - z, -PI - a)
    }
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
        let mut force = if powered && self.gear != 0 && kph < limit {
            if reverse {
                -5. * throttle
            } else {
                11. * throttle
            }
        } else {
            0.
        };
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
            * (self.speed.abs() - dt * (drag + if input.handbrake { 15. } else { 0. })).max(0.);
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
        let bend = self.meters.rem_euclid(LENGTH / 2.) >= STRAIGHT;
        let drift = if bend {
            self.speed * self.speed * 0.003
        } else {
            0.
        };
        self.lateral += (input.steer * (if input.handbrake { 12. } else { 8. })
            - drift * (1. - input.assist)
            - self.lateral)
            * dt
            * 7.;
        self.lane += self.lateral * dt * self.speed.abs().min(1.);
        if self.lane.abs() > 5.5 {
            self.speed *= 0.987;
            self.lane = self.lane.clamp(-5.5, 5.5);
        }
        self.meters += self.speed * dt;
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
    fn wall_and_finish() {
        let mut c = Car::default();
        for _ in 0..6000 {
            c.tick(Drive {
                gas: true,
                steer: -1.,
                ..Default::default()
            });
            assert!(c.lane.abs() <= 5.5);
        }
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
