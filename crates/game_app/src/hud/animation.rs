use super::*;
pub fn animate(
    s: Res<Session>,
    o: Res<settings::Options>,
    controls: Res<controls::Controls>,
    time: Res<Time<Real>>,
    mut panels: Query<(
        &Panel,
        &mut Transform,
        &mut BackgroundColor,
        &mut BorderColor,
        &mut Motion,
    )>,
    mut labels: Query<(&Label, &mut TextColor, &mut Motion, &mut Node), Without<Panel>>,
    mut symbols: Query<(&Symbol, &mut ImageNode, &mut Transform), Without<Panel>>,
) {
    if s.phase != Phase::Driving {
        return;
    }
    let dt = time.delta_secs();
    for (Panel(p), mut tr, mut bg, mut edge, mut m) in &mut panels {
        let held = controls.down(*p) || controls.touched & (1 << (*p as u32)) != 0;
        let pressure = if held {
            1.
        } else {
            (m.pressed - dt / 0.16).max(0.)
        };
        if m.pressed != pressure {
            m.pressed = pressure;
        }
        let fill = match p {
            Wheel => Color::NONE,
            Divider => MUTED,
            Rpm => BLACK,
            Gear => BLACK.with_alpha(0.85),
            _ if interactive(*p) => SURFACE.mix(&GOLD, pressure).with_alpha(o.opacity),
            _ => PANEL.with_alpha(0.73),
        };
        if bg.0 != fill {
            bg.0 = fill;
        }
        let border = EDGE.mix(&GOLD, pressure);
        if edge.0 != border {
            edge.0 = border;
        }
        let scale = Vec3::splat(
            1. - 0.065 * pressure * pressure + 0.014 * (pressure * std::f32::consts::TAU).sin(),
        );
        if tr.scale != scale {
            tr.scale = scale;
        }
    }
    for (Symbol(p), mut img, mut tr) in &mut symbols {
        let color = if *p == Wheel {
            if controls.down(Wheel) {
                GOLD
            } else {
                WHITE.with_alpha(o.opacity)
            }
        } else if controls.down(*p) {
            BLACK
        } else {
            WHITE.with_alpha(if *p == Map { 1. } else { o.opacity })
        };
        if img.color != color {
            img.color = color;
        }
        if *p == Wheel {
            let rot = Quat::from_rotation_z(controls.steer.clamp(-1., 1.) * 2.45);
            if tr.rotation != rot {
                tr.rotation = rot;
            }
        }
    }
    for (Label(p), mut fg, mut m, mut node) in &mut labels {
        if m.pulse > 0. {
            m.pulse = (m.pulse - dt / 0.21).max(0.);
        }
        let color = if controls.down(*p) {
            BLACK
        } else if *p == Gear {
            GOLD.with_alpha(1. - m.pulse * 0.68)
        } else {
            WHITE.mix(&GOLD, m.pulse)
        };
        if fg.0 != color {
            fg.0 = color;
        }
        if matches!(p, Gear | Position) {
            let y = Val::Px(8. * m.pulse * m.pulse * m.dir);
            if node.top != y {
                node.top = y;
            }
        }
    }
}
