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
    Settings,
    Fps,
    Paint,
    Garage,
    Stats,
}
use Item::*;

const ACCENT: Color = Color::srgb(0.855, 0.812, 0.624);
const DARK: Color = Color::srgba(0.043, 0.047, 0.055, 0.89);

#[derive(Component)]
struct Panel(Item, [f32; 4]);

fn layout(mut commands: Commands) {
    for (item, rect, size) in [
        (Brand, [4., 6., 22., 10.], 21.),
        (Circuit, [4., 83., 24., 11.], 14.),
        (Title, [77., 24., 20., 10.], 18.),
        (Stats, [77., 34., 20., 16.], 13.),
        (Paint, [29., 83., 32., 11.], 14.),
        (Garage, [4., 65., 24., 11.], 15.),
        (Start, [73., 82., 24., 12.], 19.),
        (Left, [3., 72., 13., 21.], 32.),
        (Right, [17., 72., 13., 21.], 32.),
        (Gas, [84., 64., 13., 29.], 18.),
        (Brake, [70., 72., 13., 21.], 15.),
        (Speed, [76., 6., 21., 13.], 21.),
        (Clock, [4., 6., 31., 10.], 17.),
        (Pause, [4., 18., 14., 9.], 14.),
        (Retry, [4., 36., 28., 12.], 16.),
        (Settings, [78., 6., 19., 10.], 15.),
        (Fps, [43., 6., 14., 8.], 13.),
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
                BorderRadius::all(Val::Px(1.)),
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
        Paint | Stats => p == Grid,
        Garage => matches!(p, Paused | Finish),
        Brand | Circuit | Title | Start | Settings => p != Driving,
        Fps => true,
        _ => p == Driving,
    }
}
fn input(
    window: Single<&Window>,
    touch: Res<Touches>,
    mut gestures: EventReader<bevy::input::touch::TouchInput>,
    mut swipe: Local<Option<(u64, f32)>>,
    panels: Query<&Panel>,
    mut s: ResMut<Session>,
    options: Res<settings::Options>,
) {
    s.controls = default();
    if !window.focused {
        if s.phase == Driving {
            s.phase = Paused;
        }
        return;
    }
    let size = window.size();
    let phase = s.phase;
    let hit = |pos: Vec2| {
        let pos = pos / size * 100.;
        panels.iter().find_map(|Panel(i, [x, y, w, h])| {
            (visible(*i, phase) && pos.x >= *x && pos.x < x + w && pos.y >= *y && pos.y < y + h)
                .then_some(*i)
        })
    };
    let mut drive = Drive::default();
    use bevy::input::touch::TouchPhase;
    for event in gestures.read() {
        if phase != Grid {
            *swipe = None;
            continue;
        }
        if event.phase == TouchPhase::Started && hit(event.position).is_none() {
            *swipe = Some((event.id, event.position.x));
        }
        if let Some((id, last)) = *swipe {
            if event.id == id {
                s.orbit -= (event.position.x - last) / size.x * 5.;
                *swipe = match event.phase {
                    TouchPhase::Canceled | TouchPhase::Ended => None,
                    _ => Some((id, event.position.x)),
                };
            }
        }
    }
    for finger in touch.iter() {
        match hit(finger.position()) {
            Some(Left) => drive.steer -= 1.,
            Some(Right) => drive.steer += 1.,
            Some(Gas) => drive.gas = true,
            Some(Brake) => drive.brake = true,
            _ => (),
        }
    }
    drive.steer = drive.steer.clamp(-1., 1.) * options.steer;
    let action = touch.iter_just_pressed().find_map(|f| hit(f.position()));
    let open = touch
        .iter_just_released()
        .any(|f| hit(f.start_position()) == Some(Settings) && hit(f.position()) == Some(Settings));
    s.controls = drive;
    if open {
        settings::call("showSettings");
        return;
    }
    match action {
        Some(Paint) => s.paint = (s.paint + 1) % 3,
        Some(Garage) => {
            s.phase = Grid;
            s.car = default();
        }
        Some(Pause) => s.phase = Paused,
        Some(Start | Retry) => {
            if s.phase != Paused || action == Some(Retry) {
                s.car = default();
                s.laps = options.laps;
                settings::call("startSound");
            }
            s.phase = Driving;
        }
        _ => (),
    }
}
fn display(
    options: Res<settings::Options>,
    time: Res<Time<Real>>,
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
        let mode = if visible(panel.0, s.phase) && (panel.0 != Fps || options.fps) {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != mode {
            node.display = mode;
        }
        let mut color = if active(panel.0) { ACCENT } else { DARK };
        if matches!(panel.0, Gas | Brake | Left | Right) {
            color = color.with_alpha(options.opacity);
        }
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
            Settings => "SETTINGS",
            Fps => {
                if options.fps {
                    label.0 = format!("{:.0} FPS", 1. / time.delta_secs().max(0.001));
                }
                continue;
            }
            Brand => "LET'S RACE",
            Circuit => "01   /   PINE RIDGE",
            Garage => "GARAGE",
            Stats => "TOP   218 KM/H\n0-100   2.7 S",
            Paint => [
                "PAINT   /   ONYX   >",
                "PAINT   /   EMBER   >",
                "PAINT   /   ICE   >",
            ][s.paint],
            Title => match s.phase {
                Paused => "PAUSED",
                Finish => {
                    let v = format!("{:.2} SEC", s.car.seconds);
                    if label.0 != v {
                        label.0 = v;
                    }
                    continue;
                }
                _ => "VANTA  GT",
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
                        "{} / {}     {:.1} s     {:.0}%",
                        (s.car.meters / LENGTH) as usize + 1,
                        s.laps,
                        s.car.seconds,
                        (100. * s.car.meters / (LENGTH * s.laps as f32)).min(100.)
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
