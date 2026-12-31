use super::*;

// Sample the same world-space noise as evening.wgsl at the tyre contact patches.
pub(crate) fn hash(p: Vec2) -> f32 {
    let p = p - ((p + Vec2::splat(256.)) / 512.).floor() * 512.;
    let q = Vec3::new(p.x * 0.1031, p.y * 0.1030, p.x * 0.0973);
    let mut q = q - q.floor();
    q += Vec3::splat(q.dot(Vec3::new(q.y, q.z, q.x) + Vec3::splat(33.33)));
    (((q.x + q.y) * q.z).fract() * 255.).round() / 255.
}
fn noise(p: Vec2) -> f32 {
    let c = p.floor();
    let f = p - c;
    let t = f * f * (Vec2::splat(3.) - 2. * f);
    let row = |v| hash(c + v) * (1. - t.x) + hash(c + v + Vec2::X) * t.x;
    row(Vec2::ZERO) * (1. - t.y) + row(Vec2::Y) * t.y
}
fn water(d: f32, lane: f32) -> f32 {
    let (x, z, _) = course(d, lane);
    let p = Vec2::new(x, z);
    ((noise(p * 0.39) * 0.76 + noise(p * 2.7) * 0.24 - 0.51) / 0.18).clamp(0., 1.)
}

pub fn update(s: Res<Session>, mut last: Local<Option<i32>>, mut orbit: Local<f32>) {
    let c = s.car;
    let phase = match s.phase {
        Phase::Grid => 0,
        Phase::Driving => 1,
        Phase::Paused => 2,
        Phase::Finish => 3,
    };
    let wet = if s.phase == Phase::Driving {
        water(c.meters, c.lane - 0.9).max(water(c.meters, c.lane + 0.9))
    } else {
        0.
    };
    if s.phase == Phase::Grid && (*orbit - s.orbit).abs() > 0.35 {
        settings::call("orbitSound");
        *orbit = s.orbit;
    }
    // One JNI word. The audio thread interpolates between telemetry updates.
    let word = phase
        | ((c.speed.abs() * 3.6).round() as i32) << 2
        | ((s.controls.gas as i32) << 10)
        | ((s.controls.brake as i32) << 11)
        | (((if s.controls.handbrake {
            31.
        } else {
            (c.lateral.abs() * 2.).min(31.)
        }) as i32)
            << 12)
        | (((wet * 15.) as i32) << 17)
        | (((c.lane.abs() > 6.2) as i32) << 21)
        | (((c.meters.max(0.) / LENGTH) as i32) << 22)
        | ((((s.paint + s.model) % 3) as i32) << 25)
        | (((s.controls.steer != 0.) as i32) << 27)
        | (((c.hit > 0.) as i32) << 28)
        | ((c.gear.max(0) as i32) << 29);
    if *last != Some(word) {
        settings::audio(word);
        *last = Some(word);
    }
}
