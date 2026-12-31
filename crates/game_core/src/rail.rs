use super::*;
// One shared sample at each joint, including the last-to-first chunk seam.
pub const FENCE: f32 = 10.;
const SAMPLES: usize = CHUNKS as usize * 32;
#[derive(Clone)]
pub struct Rails {
    depths: Vec<[u8; 2]>,
    pub revision: [u32; CHUNKS as usize],
}
impl Default for Rails {
    fn default() -> Self {
        Self {
            depths: vec![[0; 2]; SAMPLES],
            revision: [0; CHUNKS as usize],
        }
    }
}
impl Rails {
    pub fn reset(&mut self) {
        self.depths.fill([0; 2]);
        for v in &mut self.revision {
            *v = v.wrapping_add(1);
        }
    }
    pub fn depth(&self, j: i32, side: f32) -> f32 {
        self.depths[j.rem_euclid(SAMPLES as i32) as usize][(side > 0.) as usize] as f32 * 0.01
    }
    fn distance(&self, m: f32, side: f32) -> f32 {
        let x = m / 4.;
        let i = x.floor() as i32;
        let t = x - i as f32;
        FENCE + self.depth(i, side) * (1. - t) + self.depth(i + 1, side) * t
    }
    fn bend(&mut self, m: f32, side: f32, strength: f32) {
        let center = (m / 4.).round() as i32;
        for j in center - 2..=center + 2 {
            let w = (1. - (m - j as f32 * 4.).abs() / 9.).max(0.);
            let i = j.rem_euclid(SAMPLES as i32) as usize;
            let value = &mut self.depths[i][(side > 0.) as usize];
            let next = value
                .saturating_add((strength * 100. * w * w) as u8)
                .min(105);
            if *value != next {
                *value = next;
                self.revision[i / 32] += 1;
                if i % 32 == 0 {
                    self.revision[(i / 32 + CHUNKS as usize - 1) % CHUNKS as usize] += 1;
                }
            }
        }
    }
}
impl Car {
    pub(super) fn travel(&mut self, input: Drive, dt: f32, mut rails: Option<&mut Rails>) {
        let v = self.speed;
        let old = heading(self.meters);
        let slope = (heading(self.meters + 1.) - heading(self.meters - 1.)) * 0.5;
        // Steering assist damps sensitivity at speed. It never follows the course.
        let grip = if input.handbrake { 1.45 } else { 1. };
        let rate = (v * 0.084).clamp(-1.36, 1.36) * grip / (1. + input.assist * v.abs() * 0.008);
        self.angle -= input.steer * rate * dt;
        let (sin, cos) = self.angle.sin_cos();
        self.lateral = -v * sin + self.rebound;
        self.rebound *= 0.91;
        self.meters += dt * v * cos / (1. + slope * self.lane).max(0.65);
        self.lane += dt * self.lateral;
        // Subtract the tangent change so the world heading is invariant without input.
        self.angle += old - heading(self.meters);
        self.angle = self.angle.sin().atan2(self.angle.cos());
        self.hit = (self.hit - dt).max(0.);
        let (sin, cos) = self.angle.sin_cos();
        let mut contact = None;
        let mut overlap = 0.;
        for (corner, (x, z)) in [(-1.06, -2.2), (1.06, -2.2), (-1.06, 2.2), (1.06, 2.2)]
            .into_iter()
            .enumerate()
        {
            let along = x * sin - z * cos;
            let offset = self.lane + x * cos + z * sin + 0.5 * slope * along * along;
            let side = offset.signum();
            let m = self.meters + along;
            let limit = rails.as_ref().map_or(FENCE, |r| r.distance(m, side));
            let penetration = offset.abs() - limit;
            if penetration > overlap {
                overlap = penetration;
                contact = Some((corner, side, m));
            }
        }
        if let Some((corner, side, m)) = contact {
            self.lane -= side * (overlap + 0.025);
            let normal = (self.lateral * side).max(0.);
            if normal > 0. {
                let impact = (normal * 0.85 + v.abs() * 0.15 - 2.).max(0.);
                if self.hit == 0. && impact > 0. {
                    self.hit = 0.24;
                    let strength = (impact / 24.).min(1.);
                    self.dents[corner] = (self.dents[corner] + strength * 0.55).min(0.64);
                    if cos.abs() > 0.8 {
                        // A glancing scrape continues down the same flank.
                        let flank = corner ^ 2;
                        self.dents[flank] = (self.dents[flank] + strength * 0.19).min(0.64);
                    }
                    if let Some(r) = rails.as_mut() {
                        r.bend(m, side, strength);
                    }
                }
                // Bounce laterally, without snapping the nose to the track tangent.
                // A head-on hit needs steering or reverse to recover.
                self.rebound = -side * (normal * 0.68).min(11.);
                self.speed *= cos * cos * 0.80;
                if normal > 0.6 * v.abs() {
                    self.speed = 0.;
                }
                if normal > 3. && sin.abs() < 0.5 {
                    let rear = corner >= 2;
                    let kick = side * if rear { -1. } else { 1. } * (normal * 0.006).min(0.085);
                    self.angle += kick;
                }
            }
        }
        if self.lane.abs() > 7. {
            self.speed *= 0.997;
        }
    }
}
