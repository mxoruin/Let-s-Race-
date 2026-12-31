use super::*;
#[derive(Resource, Default)]
pub struct Data {
    pub rpm: f32,
    pub speed: i32,
    pub gear: i32,
    pub lap: i32,
    pub place: i32,
    pub fps: i32,
}
pub fn collect(
    s: Res<Session>,
    mut d: ResMut<Data>,
    time: Res<Time<Real>>,
    mut samples: Local<(f32, u32)>,
) {
    if s.phase != Phase::Driving {
        *samples = (0., 0);
        return;
    }
    d.speed = (s.car.speed.abs() * 3.6).round() as i32;
    d.gear = s.car.gear as i32;
    d.rpm += (s.car.rpm / 7500. - d.rpm) * (time.delta_secs() * 12.).min(1.);
    d.lap = 1 + (s.car.meters.max(0.) / LENGTH) as i32;
    d.place = 1 + s.rivals[..s.count]
        .iter()
        .filter(|r| r.meters > s.car.meters)
        .count() as i32;
    samples.0 += time.delta_secs();
    samples.1 += 1;
    if samples.0 >= 0.5 {
        d.fps = (samples.1 as f32 / samples.0).round() as i32;
        *samples = (0., 0);
    }
}
pub fn tachometer(
    data: Res<Data>,
    mut last: Local<Option<usize>>,
    mut segments: Query<(&Segment, &mut BackgroundColor)>,
) {
    let lit = (data.rpm * 15.).round() as usize;
    if *last == Some(lit) {
        return;
    }
    *last = Some(lit);
    for (Segment(i), mut bg) in &mut segments {
        let c = if *i >= lit {
            EDGE
        } else if *i >= 13 {
            WHITE
        } else {
            GOLD
        };
        if bg.0 != c {
            bg.0 = c;
        }
    }
}
pub fn readouts(
    s: Res<Session>,
    d: Res<Data>,
    mut labels: Query<(&Label, &mut Text, &mut Motion)>,
) {
    if s.phase != Phase::Driving {
        return;
    }
    for (Label(p), mut label, mut motion) in &mut labels {
        let value = match p {
            Speed => d.speed,
            Lap => d.lap * 10 + s.laps as i32,
            Position => d.place * 10 + s.count as i32 + 1,
            Fps => d.fps,
            Gear => d.gear,
            _ => continue,
        };
        if value == motion.last && !label.0.is_empty() {
            continue;
        }
        if matches!(p, Lap | Position | Gear) {
            motion.dir = if value > motion.last { 1. } else { -1. };
            motion.pulse = 1.;
        }
        motion.last = value;
        use std::fmt::Write;
        label.0.clear();
        let _ = match p {
            Speed => write!(label.0, "{:03} KM/H", value),
            Lap => write!(label.0, "LAP  {} / {}", d.lap, s.laps),
            Position => write!(label.0, "POS  {} / {}", d.place, s.count + 1),
            Fps => write!(label.0, "{} FPS", value),
            Gear => label
                .0
                .write_str(["R", "N", "1", "2", "3", "4", "5", "6", "7"][(value + 1) as usize]),
            _ => Ok(()),
        };
    }
}
pub fn minimap(s: Res<Session>, mut markers: Query<(&Marker, &mut Node)>) {
    if s.phase != Phase::Driving {
        return;
    }
    for (Marker(id), mut node) in &mut markers {
        let mode = if *id <= s.count {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != mode {
            node.display = mode;
        }
        if *id > s.count {
            continue;
        }
        let car = if *id == 0 { s.car } else { s.rivals[*id - 1] };
        let (x, z, _) = course(car.meters, car.lane);
        let r = if *id == 0 { 4.5 } else { 2.5 };
        let dz = z + 54.;
        let left = Val::Px((57. - (dz + dz.clamp(-54., 54.)) * 0.25 - r).round());
        let top = Val::Px((34.5 + (x - 44.) * 0.25 - r).round());
        if node.left != left {
            node.left = left;
        }
        if node.top != top {
            node.top = top;
        }
    }
}
