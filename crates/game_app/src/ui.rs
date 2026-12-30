use super::*;
use Phase::*;
pub struct RaceUi;
impl Plugin for RaceUi {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, layout)
            .add_systems(PreUpdate, input.after(bevy::input::InputSystem))
            .add_systems(Update, display);
    }
}
#[derive(Component, Clone, Copy, PartialEq)]
enum Item {
    Brand,
    Circuit,
    Title,
    Start,
    Left,
    Right,
    Gas,
    Brake,
    Speed,
    Clock,
    Pause,
    Retry,
}
use Item::*;

const ACCENT: Color = Color::srgb(0.82, 1., 0.22);
const DARK: Color = Color::srgba(0.025, 0.05, 0.09, 0.89);

#[derive(Component)]
struct Panel(Item, [f32; 4]);

fn layout(mut commands: Commands) {
    for (item, rect, size) in [
        (Brand, [4., 6., 22., 10.], 21.),
        (Circuit, [4., 53., 28., 8.], 13.),
        (Title, [4., 61., 28., 14.], 27.),
        (Start, [4., 78., 28., 15.], 21.),
        (Left, [3., 72., 13., 21.], 32.),
        (Right, [17., 72., 13., 21.], 32.),
        (Gas, [84., 64., 13., 29.], 18.),
        (Brake, [70., 72., 13., 21.], 15.),
        (Speed, [40., 80., 20., 12.], 22.),
        (Clock, [4., 6., 31., 10.], 17.),
        (Pause, [82., 6., 15., 10.], 15.),
        (Retry, [4., 36., 28., 12.], 16.),
    ] {
        let [x, y, w, h] = rect;
        commands
            .spawn((
                Panel(item, rect),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(x),
                    top: Val::Percent(y),
                    width: Val::Percent(w),
                    height: Val::Percent(h),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(DARK),
                BorderRadius::all(Val::Px(7.)),
            ))
            .with_child((
                item,
                Text::new(""),
                TextFont {
                    font_size: size,
                    ..default()
                },
                TextColor(Color::WHITE),
            ));
    }
}
fn visible(i: Item, p: Phase) -> bool {
    match i {
        Retry => p == Paused,
        Brand | Circuit | Title | Start => p != Driving,
        _ => p == Driving,
    }
}
fn input(
    window: Single<&Window>,
    touch: Res<Touches>,
    panels: Query<&Panel>,
    mut s: ResMut<Session>,
) {
    s.controls = default();
    if !window.focused {
        if s.phase == Driving {
            s.phase = Paused;
        }
        return;
    }
    let size = window.size();
    let hit = |pos: Vec2| {
        let pos = pos / size * 100.;
        panels.iter().find_map(|Panel(i, [x, y, w, h])| {
            (visible(*i, s.phase) && pos.x >= *x && pos.x < x + w && pos.y >= *y && pos.y < y + h)
                .then_some(*i)
        })
    };
    let mut drive = Drive::default();
    for finger in touch.iter() {
        match hit(finger.position()) {
            Some(Left) => drive.steer -= 1.,
            Some(Right) => drive.steer += 1.,
            Some(Gas) => drive.gas = true,
            Some(Brake) => drive.brake = true,
            _ => (),
        }
    }
    drive.steer = drive.steer.clamp(-1., 1.);
    let action = touch.iter_just_pressed().find_map(|f| hit(f.position()));
    s.controls = drive;
    match action {
        Some(Pause) => s.phase = Paused,
        Some(Start | Retry) => {
            if s.phase != Paused || action == Some(Retry) {
                s.car = default();
            }
            s.phase = Driving;
        }
        _ => (),
    }
}
fn display(
    window: Single<&Window>,
    mut scale: ResMut<UiScale>,
    s: Res<Session>,
    mut panels: Query<(&Panel, &mut Node, &mut BackgroundColor)>,
    mut labels: Query<(&Item, &mut Text, &mut TextColor)>,
) {
    let factor = (window.width() / 800.).min(window.height() / 400.);
    if factor > 0. && scale.0 != factor {
        scale.0 = factor;
    }
    let active = |i| match i {
        Start | Brand => true,
        Gas => s.controls.gas,
        Brake => s.controls.brake,
        Left => s.controls.steer < 0.,
        Right => s.controls.steer > 0.,
        _ => false,
    };
    for (panel, mut node, mut bg) in &mut panels {
        let mode = if visible(panel.0, s.phase) {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != mode {
            node.display = mode;
        }
        let color = if active(panel.0) { ACCENT } else { DARK };
        if bg.0 != color {
            bg.0 = color;
        }
    }
    for (i, mut label, mut fg) in &mut labels {
        if !visible(*i, s.phase) {
            continue;
        }
        let color = if active(*i) {
            Color::BLACK
        } else if *i == Circuit {
            ACCENT
        } else {
            Color::WHITE
        };
        if fg.0 != color {
            fg.0 = color;
        }
        let text = match i {
            Brand => "LET'S RACE",
            Circuit => "01    /    HARBOR OVAL",
            Title => match s.phase {
                Paused => "PAUSED",
                Finish => {
                    let v = format!("{:.2} SEC", s.car.seconds);
                    if label.0 != v {
                        label.0 = v;
                    }
                    continue;
                }
                _ => "HOT LAP",
            },
            Start => match s.phase {
                Paused => "RESUME   >",
                Finish => "RETRY   >",
                _ => "START   >",
            },
            Retry => "RESTART",
            Pause => "PAUSE",
            Left => "<",
            Right => ">",
            Gas => "GAS",
            Brake => "BRAKE",
            Speed | Clock => {
                let v = if *i == Speed {
                    format!("{:03.0} KM/H", s.car.speed * 3.6)
                } else {
                    format!(
                        "1 / 1     {:.1} s     {:.0}%",
                        s.car.seconds,
                        (100. * s.car.meters / LENGTH).min(100.)
                    )
                };
                if label.0 != v {
                    label.0 = v;
                }
                continue;
            }
        };
        if label.0 != text {
            label.0 = text.into();
        }
    }
}
