use super::*;
#[derive(Resource, Default)]
pub struct Data {
    pub rpm: f32,
    pub speed: i32,
    pub gear: i32,
    pub lap: i32,
    pub progress: i32,
    frame_us: i32,
    download_kb: i32,
}
pub fn collect(
    s: Res<Session>,
    mut d: ResMut<Data>,
    time: Res<Time<Real>>,
    mut samples: Local<(f32, u32)>,
) {
    if s.phase != Phase::Driving {
        *samples = (0., 0);
        d.frame_us = 0;
        return;
    }
    if d.download_kb == 0 {
        d.download_kb = settings::activity_int("downloadKB");
    }
    d.speed = (s.car.speed.abs() * 3.6).round() as i32;
    d.gear = s.car.gear as i32;
    d.rpm += (s.car.rpm / 7500. - d.rpm) * (time.delta_secs() * 12.).min(1.);
    d.lap = 1 + (s.car.meters.max(0.) / LENGTH) as i32;
    d.progress = (100. * s.car.meters / (LENGTH * s.laps as f32)).clamp(0., 100.) as i32;
    samples.0 += time.delta_secs();
    samples.1 += 1;
    if samples.0 >= 0.5 {
        d.frame_us = (samples.0 * 1_000_000. / samples.1 as f32).round() as i32;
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
            Position => d.progress,
            Fps => d.frame_us,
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
            Position => write!(label.0, "RUN  {}%", d.progress),
            Fps => {
                if value > 0 {
                    let _ = writeln!(
                        label.0,
                        "{:.1} FPS   {:.1} ms",
                        1_000_000. / value as f32,
                        value as f32 / 1000.
                    );
                } else {
                    label.0.push_str("-- FPS   -- ms\n");
                }
                write!(label.0, "DL  {:.2} MB", d.download_kb as f64 / 1000.)
            }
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
    for (_, mut node) in &mut markers {
        let p = icons::map_point(s.car.meters);
        let left = Val::Px((p.x * 114. - 4.5).round());
        let top = Val::Px((p.y * 69. - 4.5).round());
        if node.left != left {
            node.left = left;
        }
        if node.top != top {
            node.top = top;
        }
    }
}
