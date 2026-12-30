//! Deterministic, renderer-independent handling for the test oval.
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
}
#[derive(Default, Clone, Copy)]
pub struct Car {
    pub speed: f32,
    pub lane: f32,
    pub meters: f32,
    pub seconds: f32,
    pub lateral: f32,
}
impl Car {
    pub fn tick(&mut self, input: Drive) {
        self.advance(input, LENGTH);
    }
    pub fn advance(&mut self, input: Drive, finish: f32) {
        if self.meters >= finish {
            return;
        }
        let dt = 1. / HZ as f32;
        let thrust = if input.brake {
            -24.
        } else if input.gas {
            11.
        } else {
            -2.5
        };
        self.speed = (self.speed + dt * (thrust - 0.003 * self.speed * self.speed)).max(0.);
        let bend = self.meters % (LENGTH / 2.) >= STRAIGHT;
        let drift = if bend {
            self.speed * self.speed * 0.003
        } else {
            0.
        };
        self.lateral += (input.steer * 8. - drift - self.lateral) * dt * 7.;
        self.lane += self.lateral * dt * self.speed.min(1.);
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
                brake: false,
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
                steer: 0.,
            });
        }
        assert_eq!(c.speed, 0.);
    }
}
