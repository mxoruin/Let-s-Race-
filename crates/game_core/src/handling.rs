use super::{Car, Drive};

impl Car {
    // Arcade tyre model. Both half-steps operate in body space. No road heading input.
    pub(super) fn handling(&mut self, input: Drive, dt: f32, accel: f32) {
        let v = self.speed.abs();
        let rolling = ((v - 3.) / 10.).clamp(0., 1.);
        let steer = input.steer.clamp(-1.55, 1.55);
        let assist = input.assist.clamp(0., 1.);
        let rack = (self.speed * 0.084).clamp(-1.36, 1.36) / (1. + assist * v * 0.008);
        let drive = input.gas && !input.brake && self.gear > 0;
        let h = dt * 0.5;
        for _ in 0..2 {
            let lock = if input.handbrake && self.speed > 0. {
                rolling
            } else {
                0.
            };
            self.rear_lock +=
                (lock - self.rear_lock) * h * if lock > self.rear_lock { 19. } else { 6.5 };
            let counter = (steer * self.slip) < 0.;
            let slide = (self.slip.abs() * 3.6).min(1.);
            let power = if drive && !counter { slide * 0.33 } else { 0. };
            let loose = (self.rear_lock + power).min(1.);
            let yaw = steer * rack * (1. + 0.48 * self.rear_lock)
                - self.slip * (1. - self.rear_lock) * (1.8 + assist * 1.6);
            self.yaw_rate += (yaw - self.yaw_rate) * h * if counter { 22. } else { 16. };
            let turn = self.yaw_rate * h;
            self.angle -= turn;
            // A locked rear axle resists changes of travel direction. Opposite
            // lock and lifting off the throttle let the tyres hook up again.
            let load = (self.yaw_rate.abs() * v - 28.).max(0.) / 56.;
            let breakaway = rolling * (0.14 + 0.78 * loose + load.min(0.52)).min(0.97);
            let bite = if counter { 8. } else { 12. - 11. * loose };
            self.slip = ((self.slip + turn * breakaway) * (1. - h * bite)).clamp(-0.74, 0.74);
            if v < 0.25 {
                self.slip = 0.;
                self.yaw_rate = 0.;
            }
            let rear = (self.slip + 1.35 * self.yaw_rate / v.max(5.)).abs();
            let scrub = ((rear - 0.085) * 4.4).clamp(0., 1.);
            self.skid += (rolling * scrub.max(self.rear_lock) - self.skid) * h * 12.;
            self.lean += ((self.yaw_rate * self.speed / 30.).clamp(-1., 1.) - self.lean) * h * 8.;
            self.pitch += ((accel / 16.).clamp(-1., 1.) - self.pitch) * h * 9.;
            self.trail += ((0.82 * self.slip + 0.085 * self.yaw_rate).clamp(-0.62, 0.62)
                - self.trail)
                * h
                * 11.;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slide_and_catch() {
        for sign in [-1., 1.] {
            let mut c = Car {
                speed: 29.,
                gear: 4,
                ..Default::default()
            };
            for _ in 0..19 {
                c.tick(Drive {
                    steer: sign * 0.85,
                    handbrake: true,
                    ..Default::default()
                });
            }
            let peak = c.slip * sign;
            println!("entry slip {} degrees, skid {}", peak.to_degrees(), c.skid);
            assert!(peak > 0.20 && c.skid > 0.6 && c.hit == 0.);
            let mut coast = c;
            for _ in 0..9 {
                c.tick(Drive {
                    steer: -sign * 0.75,
                    ..Default::default()
                });
                coast.tick(Drive::default());
            }
            assert!(c.slip.abs() < coast.slip.abs() && c.slip.abs() < peak * 0.55);
            for _ in 0..50 {
                c.tick(Drive::default());
            }
            assert!(c.slip.abs() < 0.01 && c.skid < 0.02);
        }
    }
    #[test]
    fn no_stationary_slide() {
        let mut c = Car::default();
        for _ in 0..120 {
            c.tick(Drive {
                steer: 1.,
                handbrake: true,
                ..Default::default()
            });
        }
        assert_eq!((c.angle, c.slip, c.skid), (0., 0., 0.));
    }
}
