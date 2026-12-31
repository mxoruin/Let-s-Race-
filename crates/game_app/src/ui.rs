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
pub(super) enum Item {
    Credits,
    Brand,
    Circuit,
    Title,
    Start,
    Settings,
    Paint,
    Previous,
    Next,
    Garage,
    Stats,
}
use Item::*;

use theme::{BLACK, GOLD, WHITE};
use transitions::{Effect, Transition};
#[derive(Component)]
pub(super) struct Panel(Item, [f32; 4]);

fn layout(mut commands: Commands) {
    for (item, rect, size) in [
        (Credits, [4., 19., 18., 9.], 12.),
        (Brand, [4., 6., 22., 10.], 21.),
        (Circuit, [4., 83., 24., 11.], 12.),
        (Title, [77., 21., 20., 9.], 16.),
        (Stats, [77., 30., 20., 14.], 13.),
        (Previous, [4., 53., 7., 14.], 28.),
        (Next, [89., 53., 7., 14.], 28.),
        (Paint, [29., 83., 32., 11.], 14.),
        (Garage, [4., 65., 24., 11.], 15.),
        (Start, [73., 82., 24., 12.], 19.),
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
                BackgroundColor(BLACK.with_alpha(0.89)),
                BorderRadius::all(Val::Px(1.)),
            ))
            .with_child((
                item,
                Text::new(""),
                TextFont {
                    font_size: size,
                    ..default()
                },
                TextColor(WHITE),
            ));
    }
}
fn visible(i: Item, p: Phase) -> bool {
    match i {
        Credits | Paint | Stats | Previous | Next => p == Grid,
        Garage => p == Finish,
        Brand | Circuit | Title | Start | Settings => matches!(p, Grid | Finish),
    }
}
pub(super) fn input(
    mut nav: ResMut<Transition>,
    mut ceremony: ResMut<victory::Ceremony>,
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
    if nav.busy() || !window.focused {
        *swipe = None;
        gestures.clear();
        *settings_finger = None;
        if !window.focused && s.phase == Driving {
            s.phase = Paused;
        }
        return;
    }
    if s.phase == Finish && !ceremony.dismissed {
        gestures.clear();
        *settings_finger = None;
        if touch.iter_just_pressed().next().is_some() && ceremony.ready() {
            ceremony.dismissed = true;
            settings::call("clickSound");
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
    if matches!(phase, Driving | Paused) {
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
        nav.start(phase, Effect::Settings, &options);
        return;
    }
    if action.is_some() {
        settings::call("clickSound");
    }
    if s.preparing {
        return;
    }
    match action {
        Some(Credits) => settings::call("credits"),
        Some(Paint | Previous | Next) => {
            if action == Some(Paint) {
                s.paint = (s.paint + 1) % 3;
            } else {
                s.model = (s.model + if action == Some(Previous) { 2 } else { 1 }) % 3;
                s.paint = 0;
            }
            settings::save_garage(&s);
        }
        Some(Garage) => nav.start(Grid, Effect::Warp, &options),
        Some(Start) => nav.start(
            Driving,
            if phase == Grid {
                Effect::Warp
            } else {
                Effect::Push
            },
            &options,
        ),
        _ => (),
    }
}
fn display(
    nav: Res<Transition>,
    s: Res<Session>,
    mut panels: Query<(&Panel, &mut Node, &mut BackgroundColor, &mut Transform)>,
    mut labels: Query<(&Item, &mut Text, &mut TextColor)>,
) {
    let active = |i| matches!(i, Start | Brand);
    for (panel, mut node, mut bg, mut tr) in &mut panels {
        let mode = if visible(panel.0, s.phase) {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != mode {
            node.display = mode;
        }
        let color = if active(panel.0) {
            GOLD
        } else {
            BLACK.with_alpha(0.89)
        };
        let scale = Vec3::splat(1. + nav.zoom);
        let left = Val::Percent(panel.1[0] + nav.offset.x * 100.);
        let top = Val::Percent(panel.1[1] - nav.offset.y * 100.);
        if node.left != left {
            node.left = left;
        }
        if node.top != top {
            node.top = top;
        }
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
        let color = if active(*i) {
            BLACK
        } else if *i == Circuit {
            GOLD
        } else {
            WHITE
        };
        if fg.0 != color {
            fg.0 = color;
        }
        let text = match i {
            Settings => "SETTINGS",
            Credits => "CAR CREDITS",
            Brand => "LET'S RACE",
            Circuit => "PINE RIDGE  8.45 KM",
            Garage => "GARAGE",
            Previous => "<",
            Next => ">",
            Stats if s.imported => fleet::BADGES[s.model],
            Stats => scenery::cars::BADGES[s.model],
            Paint => [
                if s.imported {
                    "PAINT   /   ORIGINAL   >"
                } else {
                    scenery::cars::PAINTS[s.model]
                },
                "PAINT   /   EMBER   >",
                "PAINT   /   ICE   >",
            ][s.paint],
            Title => match s.phase {
                Finish => {
                    let v = format!("{:.2} SEC", s.car.seconds);
                    if label.0 != v {
                        label.0 = v;
                    }
                    continue;
                }
                _ => scenery::cars::BRANDS[s.model],
            },
            Start if s.preparing => "LOADING",
            Start => match s.phase {
                Finish => "RETRY   >",
                _ => "START   >",
            },
        };
        if label.0 != text {
            label.0 = text.into();
        }
    }
}
