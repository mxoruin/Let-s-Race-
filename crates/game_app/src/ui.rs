use super::*;
use Phase::*;
pub struct RaceUi;
impl Plugin for RaceUi {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, layout)
            .add_systems(
                PreUpdate,
                input
                    .after(bevy::input::InputSystem)
                    .before(hud::driving_input),
            )
            .add_systems(Update, display);
    }
}
#[derive(Component, Clone, Copy, PartialEq)]
enum Item {
    Brand,
    Circuit,
    Title,
    Start,
    Retry,
    Settings,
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
        (Retry, [4., 36., 28., 12.], 16.),
        (Settings, [78., 6., 19., 10.], 15.),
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
    }
}
fn input(
    window: Single<&Window>,
    touch: Res<Touches>,
    mut gestures: EventReader<bevy::input::touch::TouchInput>,
    mut swipe: Local<Option<(u64, f32)>>,
    mut settings_finger: Local<Option<u64>>,
    panels: Query<&Panel>,
    mut s: ResMut<Session>,
    options: Res<settings::Options>,
) {
    s.controls = default();
    if !window.focused {
        *settings_finger = None;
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
                s.orbit += (event.position.x - last) / size.x * 5.;
                *swipe = match event.phase {
                    TouchPhase::Canceled | TouchPhase::Ended => None,
                    _ => Some((id, event.position.x)),
                };
            }
        }
    }
    if phase == Driving {
        *settings_finger = None;
        return;
    }
    for finger in touch.iter_just_pressed() {
        if hit(finger.position()) == Some(Settings) {
            *settings_finger = Some(finger.id());
        }
    }
    let action = touch.iter_just_pressed().find_map(|f| hit(f.position()));
    let open = touch
        .iter_just_released()
        .any(|f| Some(f.id()) == *settings_finger && hit(f.position()) == Some(Settings));

    if open {
        *settings_finger = None;
        settings::call("showSettings");
        return;
    }
    if action.is_some() {
        settings::call("clickSound");
    }
    match action {
        Some(Paint) => s.paint = (s.paint + 1) % 3,
        Some(Garage) => {
            s.phase = Grid;
            s.car = default();
        }

        Some(Start | Retry) => {
            if s.phase != Paused || action == Some(Retry) {
                s.car = default();
                s.laps = options.laps;
                rivals::reset(&mut s, &options);
                settings::call("ignition");
            }
            s.phase = Driving;
        }
        _ => (),
    }
}
fn display(
    time: Res<Time<Real>>,
    mut fade: Local<f32>,
    s: Res<Session>,
    mut panels: Query<(&Panel, &mut Node, &mut BackgroundColor, &mut Transform)>,
    mut labels: Query<(&Item, &mut Text, &mut TextColor)>,
) {
    let active = |i| matches!(i, Start | Brand);
    *fade = if s.phase == Driving {
        0.
    } else {
        (*fade + time.delta_secs() / 0.16).min(1.)
    };
    for (panel, mut node, mut bg, mut tr) in &mut panels {
        let mode = if visible(panel.0, s.phase) {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != mode {
            node.display = mode;
        }
        let mut color = if active(panel.0) { ACCENT } else { DARK };
        if s.phase == Paused {
            color = color.with_alpha(color.alpha() * *fade);
        }
        let scale = Vec3::splat(if s.phase == Paused {
            0.94 + 0.06 * *fade
        } else {
            1.
        });
        if tr.scale != scale {
            tr.scale = scale;
        }
        if bg.0 != color {
            bg.0 = color;
        }
    }
    for (i, mut label, mut fg) in &mut labels {
        if !visible(*i, s.phase) {
            continue;
        }
        let mut color = if active(*i) {
            Color::BLACK
        } else if *i == Circuit {
            ACCENT
        } else {
            Color::WHITE
        };
        if s.phase == Paused {
            color = color.with_alpha(*fade);
        }
        if fg.0 != color {
            fg.0 = color;
        }
        let text = match i {
            Settings => "SETTINGS",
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
        };
        if label.0 != text {
            label.0 = text.into();
        }
    }
}
