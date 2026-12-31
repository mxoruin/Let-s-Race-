use super::*;
use art::texture;
#[derive(Component, Clone, Copy, PartialEq)]
pub(super) enum Piece {
    Shade,
    Mode,
    Title,
    Line,
    Choice(Action),
    Track,
    CarName,
    Stat(usize),
    Footer,
    Dim,
    Dialog,
    Question,
    Warning,
}
use Piece::*;
#[derive(Component)]
pub(super) struct Detail(Piece, Kind);
enum Kind {
    Label,
    Dot,
    Icon,
    Arrow,
    Metric(usize),
    Sweep,
    Ripple,
    Accent,
}
fn abs() -> Node {
    Node {
        position_type: PositionType::Absolute,
        ..default()
    }
}
pub(super) fn spawn(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    fonts: Res<Typefaces>,
) {
    let Typefaces { bold, italic } = &*fonts;
    for p in [
        Shade,
        Mode,
        Title,
        Line,
        Choice(Resume),
        Choice(Restart),
        Choice(Settings),
        Choice(Exit),
        Track,
        CarName,
        Stat(0),
        Stat(1),
        Stat(2),
        Footer,
        Dim,
        Dialog,
        Question,
        Warning,
        Choice(Cancel),
        Choice(Confirm),
    ] {
        let mut entity = commands.spawn((
            p,
            Node {
                display: Display::None,
                align_items: AlignItems::Center,
                justify_content: match p {
                    Track | CarName | Stat(_) | Footer => JustifyContent::FlexEnd,
                    Choice(Cancel | Confirm) => JustifyContent::Center,
                    _ => JustifyContent::FlexStart,
                },
                overflow: if matches!(p, Choice(_)) {
                    Overflow::clip()
                } else {
                    default()
                },
                ..abs()
            },
            GlobalZIndex(match p {
                Shade => 20,
                Dim => 30,
                Dialog => 31,
                Question | Warning | Choice(Cancel | Confirm) => 32,
                _ => 21,
            }),
            BackgroundColor(Color::NONE),
            BorderColor(Color::NONE),
        ));
        let (label, size) = match p {
            Shade | Line => {
                entity.insert(texture(&mut images, if p == Shade { 4 } else { 5 }));
                continue;
            }
            Dim => continue,
            Dialog => {
                entity.with_child((
                    Detail(p, Kind::Accent),
                    Node {
                        top: Val::ZERO,
                        width: Val::Percent(100.),
                        height: Val::Px(2.),
                        ..abs()
                    },
                    BackgroundColor(GOLD),
                ));
                continue;
            }
            Mode => ("S O L O   R A C E", 9.),
            Title => ("PAUSED", 45.),
            Track => ("0 1    /    P I N E   R I D G E", 9.),
            CarName => ("", 16.),
            Stat(i) => (["LAP", "RUN", "TIME"][i], 9.),
            Footer => ("L E T ' S    R A C E", 8.),
            Question => ("", 21.),
            Warning => ("", 11.),
            Choice(a) => (
                [
                    "Resume",
                    "Restart Race",
                    "Settings",
                    "Exit Race",
                    "CANCEL",
                    "",
                ][a as usize],
                11.,
            ),
        };
        let font = TextFont {
            font: if matches!(p, Title | CarName | Question) {
                italic.clone()
            } else {
                bold.clone()
            },
            font_size: size,
            ..default()
        };
        if let Choice(a) = p {
            entity.with_child((
                Detail(p, Kind::Ripple),
                abs(),
                BorderRadius::MAX,
                BackgroundColor(Color::NONE),
            ));
            if a == Resume {
                entity.with_child((
                    Detail(p, Kind::Sweep),
                    Node {
                        width: Val::Percent(100.),
                        height: Val::Percent(100.),
                        ..abs()
                    },
                    texture(&mut images, 6),
                ));
            }
            if !matches!(a, Cancel | Confirm) {
                entity.with_child((
                    Detail(p, Kind::Accent),
                    Node {
                        left: Val::ZERO,
                        width: Val::Px(2.),
                        ..abs()
                    },
                    BackgroundColor(GOLD),
                ));
                entity.with_child((
                    Detail(p, Kind::Icon),
                    Node {
                        width: Val::Px(17.),
                        height: Val::Px(17.),
                        margin: UiRect::horizontal(Val::Px(11.)),
                        ..default()
                    },
                    texture(&mut images, a as usize),
                ));
                entity.with_child((
                    Detail(p, Kind::Arrow),
                    abs(),
                    Text::new("›"),
                    TextFont {
                        font: bold.clone(),
                        font_size: 18.,
                        ..default()
                    },
                    TextColor(WHITE),
                ));
            }
        }
        entity.with_child((
            Detail(p, Kind::Label),
            Text::new(label),
            font.clone(),
            TextColor(WHITE),
            TextLayout::new_with_no_wrap(),
        ));
        if p == Title {
            entity.with_child((Detail(p, Kind::Dot), Text::new("."), font, TextColor(GOLD)));
        }
        if let Stat(i) = p {
            entity.with_child((
                Detail(p, Kind::Metric(i)),
                Node {
                    right: Val::ZERO,
                    top: Val::Px(15.),
                    ..abs()
                },
                Text::new(""),
                TextFont {
                    font: bold.clone(),
                    font_size: 19.,
                    ..default()
                },
                TextColor(WHITE),
                TextLayout::new_with_no_wrap(),
            ));
        }
    }
}
fn ease(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(4)
}
fn reveal(p: Piece, m: &Menu, o: &settings::Options) -> f32 {
    if o.reduced {
        return 1.;
    }
    let delay = if o.low {
        0.
    } else {
        match p {
            Mode => 0.,
            Title => 0.028,
            Line => 0.056,
            Choice(a) => 0.028 * (3 + a as usize) as f32,
            _ => 0.06,
        }
    };
    match p {
        Dim | Dialog | Question | Warning | Choice(Confirm | Cancel) => ease(m.dialog),
        Shade => ease(m.age / 0.2),
        Footer => ease(m.age / 0.28),
        _ => ease((m.age - delay) / 0.26),
    }
}
fn color(p: Piece) -> Color {
    match p {
        Choice(Resume | Confirm) => BLACK,
        Choice(Exit) => DANGER,
        Choice(_) => MENU_LABEL,
        Mode => STATUS,
        Track | Stat(_) | Warning | Footer => CAPTION,
        _ => WHITE,
    }
}
fn press(p: Piece, m: &Menu) -> f32 {
    if let Choice(a) = p {
        if m.finger.is_some_and(|(_, b)| a == b) {
            return 1.;
        }
        if let Some((b, _, t)) = m.pulse {
            if a == b {
                return 1. - ease(t / 0.18);
            }
        }
    }
    0.
}
fn bounds(p: Piece, l: &Layout, k: f32) -> Rect {
    let x = l.left;
    let y = l.origin();
    let u = l.unit;
    let r = l.right;
    let t = l.top;
    let d = l.modal();
    let block = |x, y, w, h| Rect::new(x, y, x + w, y + h);
    match p {
        Mode => block(x, y, l.width, 12.),
        Title => block(x, y + 1.6 * u, l.width, 7. * u),
        Line => block(x, y + 9.3 * u, l.width * k, 1.),
        Choice(a) => l.button(a),
        Track => block(r - 240., t, 240., 12.),
        CarName => block(r - 240., t + 15., 240., 25.),
        Stat(i) => {
            let end = r - [156., 88., 0.][i];
            block(end - 66., t + 56., 66., 12.)
        }
        Footer => block(r - 340., l.bottom - 40., 340., 40.),
        Dialog => d,
        Question => block(d.min.x + 2.5 * u, d.min.y + 2. * u, d.width() - 5. * u, 28.),
        Warning => block(
            d.min.x + 2.5 * u,
            d.min.y + 2. * u + 36.,
            d.width() - 5. * u,
            18.,
        ),
        Shade | Dim => unreachable!(),
    }
}

pub(super) fn render(
    m: Res<Menu>,
    s: Res<Session>,
    o: Res<settings::Options>,
    nav: Res<Transition>,
    w: Single<Ref<Window>>,
    scale: Res<UiScale>,
    mut shown: Local<bool>,
    mut q: Query<(
        &Piece,
        &mut Node,
        &mut Transform,
        &mut BackgroundColor,
        &mut BorderColor,
        Option<&mut ImageNode>,
    )>,
) {
    let active = s.phase == Phase::Paused;
    if !active && !*shown {
        return;
    }
    if active
        && *shown
        && !m.is_changed()
        && !nav.is_changed()
        && !scale.is_changed()
        && !o.is_changed()
        && !w.is_changed()
    {
        return;
    }
    *shown = active;
    let l = Layout::new(&w, scale.0, &o);
    for (&p, mut n, mut tr, mut bg, mut border, img) in &mut q {
        let modal = matches!(
            p,
            Dim | Dialog | Question | Warning | Choice(Confirm | Cancel)
        );
        if !active || modal && m.pending.is_none() {
            n.display = Display::None;
            continue;
        }
        n.display = Display::Flex;
        let k = reveal(p, &m, &o);
        let alpha = k * nav.pause_alpha();
        let pressed = press(p, &m);
        if matches!(p, Shade | Dim) {
            n.width = Val::Percent(100.);
            n.height = Val::Percent(100.);
            n.top = Val::ZERO;
            n.left = Val::ZERO;
        } else {
            let mut b = bounds(p, &l, k);
            let mut zoom = 1.;
            if !o.reduced {
                if modal {
                    zoom = 0.96 + 0.04 * k;
                    let center = l.mid + (b.center() - l.mid) * zoom + Vec2::Y * 10. * (1. - k);
                    b = Rect::from_center_size(center, b.size());
                } else if !o.low {
                    let shift = match p {
                        Track | CarName | Stat(_) => 8.,
                        Footer | Line => 0.,
                        _ => -14.,
                    };
                    b.min.x += shift * (1. - k);
                    b.max.x += shift * (1. - k);
                }
                zoom *= 1. - 0.035 * pressed;
            }
            tr.scale = Vec3::splat(zoom);
            n.left = Val::Px(b.min.x);
            n.top = Val::Px(b.min.y);
            n.width = Val::Px(b.width());
            n.height = Val::Px(b.height());
        }
        if let Some(mut img) = img {
            img.color = if p == Shade {
                BLACK.with_alpha(alpha)
            } else {
                GOLD.with_alpha(0.46 * alpha)
            };
        }
        let (fill, edge) = match p {
            Dim => (BLACK.with_alpha(0.76), Color::NONE),
            Dialog => (PANEL, GOLD.with_alpha(0.21)),
            Choice(Resume | Confirm) => (GOLD, GOLD),
            Choice(_) => (
                WHITE.with_alpha(0.023 + 0.05 * pressed),
                if pressed > 0. {
                    GOLD.with_alpha(0.58)
                } else {
                    WHITE.with_alpha(0.1)
                },
            ),
            _ => continue,
        };
        if p != Dim {
            n.border = UiRect::all(Val::Px(1.));
        }
        bg.0 = fill.with_alpha(fill.alpha() * alpha);
        border.0 = edge.with_alpha(edge.alpha() * alpha);
    }
}
pub(super) fn details(
    report: Res<crate::performance::Summary>,
    m: Res<Menu>,
    o: Res<settings::Options>,
    s: Res<Session>,
    nav: Res<Transition>,
    mut q: Query<(
        &Detail,
        &mut Node,
        &mut Transform,
        Option<&mut Text>,
        Option<&mut TextColor>,
        Option<&mut ImageNode>,
        Option<&mut BackgroundColor>,
    )>,
) {
    let menu_changed = m.is_changed() || nav.is_changed() || o.is_changed();
    if s.phase != Phase::Paused || (!menu_changed && !report.is_changed()) {
        return;
    }
    let restart = m.pending == Some(Restart);
    for (Detail(p, kind), mut n, mut tr, text, fg, img, bg) in &mut q {
        let p = *p;
        if !menu_changed && p != Footer {
            continue;
        }
        let alpha = reveal(p, &m, &o) * nav.pause_alpha();
        let mut c = color(p);
        let mut a = alpha;
        let press = press(p, &m);
        match kind {
            Kind::Label => {
                if p == Footer && !o.fps {
                    a *= 0.4;
                }
                let label = match p {
                    Footer if o.fps && !report.0.is_empty() => report.0.as_str(),
                    Footer => "L E T ' S    R A C E",
                    CarName if s.imported => crate::fleet::NAMES[s.model],
                    CarName => crate::scenery::cars::NAMES[s.model],
                    Question => {
                        if restart {
                            "RESTART RACE?"
                        } else {
                            "EXIT RACE?"
                        }
                    }
                    Warning => {
                        if restart {
                            "Your current progress will be lost."
                        } else {
                            "Leave this race and return to the garage?"
                        }
                    }
                    Choice(Confirm) => {
                        if restart {
                            "RESTART"
                        } else {
                            "EXIT RACE"
                        }
                    }
                    _ => "",
                };
                if !label.is_empty() {
                    let mut txt = text.unwrap();
                    if txt.0 != label {
                        txt.0 = label.into();
                    }
                }
            }
            Kind::Metric(i) => {
                c = WHITE;
                let mut txt = text.unwrap();
                if m.age == 0. || txt.0.is_empty() {
                    let secs = s.car.seconds as u32;
                    txt.0 = match i {
                        0 => format!(
                            "{}/{}",
                            1 + (s.car.meters.max(0.) / LENGTH) as usize,
                            s.laps
                        ),
                        1 => format!(
                            "{:.0}%",
                            (s.car.meters.max(0.) * 100. / (LENGTH * s.laps as f32)).floor()
                        ),
                        _ => format!("{:02}:{:02}", secs / 60, secs % 60),
                    };
                }
            }
            Kind::Dot => c = GOLD,
            Kind::Arrow => {
                a *= 0.45 + 0.55 * press;
                n.right = Val::Px(12. - if o.reduced { 0. } else { 3. * press });
            }
            Kind::Icon => tr.scale = Vec3::splat(if o.reduced { 1. } else { 1. - 0.12 * press }),
            Kind::Accent => {
                c = GOLD;
                if p != Dialog {
                    n.height = Val::Percent(100. * press);
                }
            }
            Kind::Sweep => {
                let t = (m.age - 0.428) / 0.85;
                if o.low || o.reduced || !(0.0..1.).contains(&t) {
                    n.display = Display::None;
                    continue;
                }
                n.display = Display::Flex;
                n.left = Val::Percent(300. * ease(t) - 150.);
                c = WHITE;
                a *= 0.3;
            }
            Kind::Ripple => {
                n.display = Display::None;
                if let Some((action, pos, t)) = m.pulse {
                    if p == Choice(action) && !o.low && !o.reduced {
                        n.display = Display::Flex;
                        let radius = 180. * ease(t / 0.42);
                        n.left = Val::Px(pos.x - radius);
                        n.top = Val::Px(pos.y - radius);
                        n.width = Val::Px(2. * radius);
                        n.height = Val::Px(2. * radius);
                        a *= 0.2 * (1. - t / 0.42);
                    }
                }
            }
        }
        let tint = c.with_alpha(a);
        if let Some(mut fg) = fg {
            if fg.0 != tint {
                fg.0 = tint;
            }
        }
        if let Some(mut img) = img {
            img.color = tint;
        }
        if matches!(kind, Kind::Accent | Kind::Ripple) {
            bg.unwrap().0 = tint;
        }
    }
}
