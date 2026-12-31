use super::{course, settings, Drive, Phase, Session, LENGTH};
use bevy::prelude::*;
use game_core::layout::{Layout, Part, Part::*, PARTS};
mod animation;
mod controls;
mod icons;
mod telemetry;
pub use controls::input as driving_input;
pub struct Hud;
const GOLD: Color = Color::srgb_u8(218, 207, 159);
const WHITE: Color = Color::srgb_u8(242, 242, 239);
const PANEL: Color = Color::srgb_u8(21, 23, 24);
const EDGE: Color = Color::srgb_u8(76, 78, 80);
const BLACK: Color = Color::srgb_u8(13, 13, 15);
const SURFACE: Color = Color::srgb_u8(27, 31, 36);
const MUTED: Color = Color::srgb_u8(119, 119, 117);

impl Plugin for Hud {
    fn build(&self, app: &mut App) {
        app.init_resource::<Screen>()
            .init_resource::<controls::Controls>()
            .init_resource::<telemetry::Data>()
            .add_systems(Startup, spawn)
            .add_systems(
                PreUpdate,
                (customize.after(settings::sync), driving_input).chain(),
            )
            .add_systems(
                Update,
                (
                    telemetry::collect,
                    layout,
                    telemetry::readouts,
                    telemetry::minimap,
                    telemetry::tachometer,
                    animation::animate,
                )
                    .chain(),
            );
    }
}
#[derive(Component)]
struct Panel(Part);
#[derive(Component)]
struct Label(Part);
#[derive(Component)]
struct Symbol(Part);
#[derive(Component)]
struct Marker(usize);
#[derive(Component)]
struct Segment(usize);
#[derive(Component, Default)]
struct Motion {
    pressed: f32,
    pulse: f32,
    dir: f32,
    last: i32,
}

#[derive(Resource, Default)]
pub struct Screen {
    rects: [[f32; 4]; 19],
    scale: f32,
}
impl Screen {
    fn center(&self, p: Part) -> Vec2 {
        let [x, y, w, h] = self.rects[p as usize];
        Vec2::new(x + w / 2., y + h / 2.)
    }
    fn hit(&self, p: Part, v: Vec2) -> bool {
        let [x, y, w, h] = self.rects[p as usize];
        v.x >= x && v.y >= y && v.x <= x + w && v.y <= y + h
    }
}
fn customize(
    window: Single<&Window>,
    o: Res<settings::Options>,
    mut scale: ResMut<UiScale>,
    mut screen: ResMut<Screen>,
    mut previous: Local<Vec2>,
) {
    if window.size() == *previous && !o.is_changed() {
        return;
    }
    *previous = window.size();
    let [l, t, r, b] = o.safe.map(|n| n as f32 / window.scale_factor());
    let w = window.width() - l - r;
    let h = window.height() - t - b;
    if w < 1. || h < 1. {
        return;
    }
    let unit = (h / 400.).min(w / 632.);
    scale.0 = unit;
    screen.scale = unit;
    let config = Layout {
        width: w / unit,
        height: h / unit,
        size: o.size,
        offset: o.inset,
        lift: o.height,
        style: o.layout,
    };
    for p in PARTS {
        let [x, y, w, h] = config.rect(p);
        screen.rects[p as usize] = [x + l / unit, y + t / unit, w, h];
    }
}
fn enabled(p: Part, o: &settings::Options) -> bool {
    match p {
        Wheel => o.mode == 1,
        Left | Right => o.mode == 0,
        Tilt => o.mode == 2,
        Fps => o.fps,
        Down | Up => o.manual,
        _ => true,
    }
}
fn interactive(p: Part) -> bool {
    matches!(
        p,
        Gas | Brake | Camera | Pause | Wheel | Hand | Left | Right | Up | Down
    )
}
fn spawn(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let atlas = icons::atlas(&mut images);
    for p in PARTS {
        let border = if interactive(p) && p != Wheel || p == Gear {
            1.
        } else {
            0.
        };
        let mut entity = commands.spawn((
            Panel(p),
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(Val::Px(border)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor(EDGE),
            Motion::default(),
        ));
        if let Some(i) = icons::index(p) {
            let x = (i % 3) as f32 * 128.;
            let y = (i / 3) as f32 * 128.;
            let dim = if matches!(p, Wheel | Map) { 100. } else { 86. };
            entity.with_child((
                Symbol(p),
                ImageNode {
                    image: atlas.clone(),
                    rect: Some(Rect::new(x, y, x + 128., y + 128.)),
                    ..default()
                },
                Node {
                    width: Val::Percent(dim),
                    height: Val::Percent(dim),
                    ..default()
                },
            ));
        } else if !matches!(p, Divider | Rpm) {
            let (txt, size) = match p {
                Down => ("-", 25.),
                Up => ("+", 24.),
                Tilt => ("TILT", 14.),
                Gear => ("N", 23.),
                Speed => ("", 17.),
                _ => ("", 14.),
            };
            entity.with_child((
                Label(p),
                Text::new(txt),
                TextFont {
                    font_size: size,
                    ..default()
                },
                TextColor(WHITE),
                Motion::default(),
            ));
        }
        if p == Rpm {
            for i in 0..15 {
                entity.with_child((
                    Segment(i),
                    Node {
                        width: Val::Percent(5.85),
                        height: Val::Percent(100.),
                        margin: UiRect::horizontal(Val::Percent(0.39)),
                        ..default()
                    },
                    BackgroundColor(EDGE),
                ));
            }
        }
        if p == Map {
            for id in (0..6).rev() {
                let d = if id == 0 { 9. } else { 5. };
                entity.with_child((
                    Marker(id),
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Px(d),
                        height: Val::Px(d),
                        ..default()
                    },
                    BackgroundColor(if id == 0 { GOLD } else { WHITE }),
                    BorderRadius::MAX,
                ));
            }
        }
    }
}
fn layout(
    screen: Res<Screen>,
    o: Res<settings::Options>,
    s: Res<Session>,
    mut last: Local<Option<Phase>>,
    mut panels: Query<(&Panel, &mut Node)>,
) {
    if !screen.is_changed() && *last == Some(s.phase) {
        return;
    }
    *last = Some(s.phase);
    for (Panel(p), mut node) in &mut panels {
        let [x, y, w, h] = screen.rects[*p as usize];
        node.left = Val::Px(x);
        node.top = Val::Px(y);
        node.width = Val::Px(w);
        node.height = Val::Px(h);
        node.display = if s.phase == Phase::Driving && enabled(*p, &o) {
            Display::Flex
        } else {
            Display::None
        };
    }
}
