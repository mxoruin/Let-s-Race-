//! Finish-line ceremony. Keep two glyphs per reel and reuse the navigation light sweep.
use super::*;
use bevy::render::{
    render_asset::RenderAssetUsages,
    render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use theme::*;
pub struct Victory;
impl Plugin for Victory {
    fn build(&self, app: &mut App) {
        app.init_resource::<Ceremony>()
            .add_systems(PostStartup, spawn)
            .add_systems(Update, (tick, paint, reels).chain());
    }
}
#[derive(Resource, Default)]
pub struct Ceremony {
    pub dismissed: bool,
    age: f32,
    impact: bool,
    low: bool,
}
impl Ceremony {
    fn settle(&self) -> f32 {
        if self.low {
            1.34
        } else {
            1.67
        }
    }
    pub fn ready(&self) -> bool {
        self.age >= self.settle() + 0.85
    }
}
fn tick(
    s: Res<Session>,
    o: Res<settings::Options>,
    time: Res<Time<Real>>,
    window: Single<&Window>,
    mut c: ResMut<Ceremony>,
) {
    if s.phase != Phase::Finish {
        if c.age != 0. || c.dismissed {
            *c = default();
        }
        return;
    }
    if c.dismissed || !window.focused || c.age >= 3.2 {
        return;
    }
    if c.age == 0. {
        c.low = o.low;
    }
    c.age += if o.reduced {
        4.
    } else {
        time.delta_secs().min(0.1)
    };
    if !c.impact && c.age >= c.settle() {
        c.impact = true;
        settings::call("victoryImpact");
    }
}
#[derive(Component, Clone, Copy)]
enum Layer {
    Backdrop,
    Flash,
    Rank,
    Cell(usize),
    Dot,
    Subtitle,
    Rule(bool),
    Sweep,
    Footer,
    Hint,
}
use Layer::*;
#[derive(Component)]
struct Glyph(usize, usize);
fn node() -> Node {
    Node {
        position_type: PositionType::Absolute,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    }
}
fn mask(images: &mut Assets<Image>, flash: bool) -> Handle<Image> {
    let (w, h) = (128, if flash { 64 } else { 1 });
    let mut bytes = Vec::with_capacity(w * h * 4);
    for j in 0..h {
        for i in 0..w {
            let x = i as f32 / w as f32;
            let y = j as f32 / h as f32;
            let a = if flash {
                (1. - (x - 0.5).hypot(y - 0.5) * 1.85).max(0.)
            } else {
                1. - x
            };
            bytes.extend([255, 255, 255, (255. * a) as u8]);
        }
    }
    images.add(Image::new(
        Extent3d {
            width: w as u32,
            height: h as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        bytes,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    ))
}
fn spawn(
    mut commands: Commands,
    fonts: Res<Typefaces>,
    warp: Res<transitions::WarpTexture>,
    mut images: ResMut<Assets<Image>>,
) {
    let line = mask(&mut images, false);
    let glow = mask(&mut images, true);
    for layer in [
        Backdrop,
        Flash,
        Rank,
        Dot,
        Subtitle,
        Rule(true),
        Rule(false),
        Footer,
        Hint,
        Sweep,
    ]
    .into_iter()
    .chain((0..7).map(Cell))
    {
        let mut root = commands.spawn((
            layer,
            Node {
                display: Display::None,
                ..node()
            },
            GlobalZIndex(match layer {
                Backdrop => 100,
                Flash => 101,
                Sweep => 104,
                _ => 102,
            }),
        ));
        match layer {
            Backdrop => {
                root.insert(BackgroundColor(BLACK));
            }
            Flash => {
                root.insert(ImageNode::new(glow.clone()));
            }
            Sweep => {
                root.insert(ImageNode::new(warp.0.clone()));
            }
            Rule(left) => {
                root.insert(ImageNode {
                    flip_x: left,
                    ..ImageNode::new(line.clone())
                });
            }
            Cell(i) => {
                root.insert(Node {
                    display: Display::None,
                    overflow: Overflow::clip_y(),
                    ..node()
                });
                for j in 0..2 {
                    root.with_child((
                        Glyph(i, j),
                        Text::new(" "),
                        TextFont {
                            font: fonts.italic.clone(),
                            ..default()
                        },
                        TextLayout::new_with_justify(JustifyText::Center),
                        TextColor(WHITE),
                        Node {
                            width: Val::Percent(100.),
                            left: Val::ZERO,
                            ..node()
                        },
                    ));
                }
            }
            _ => {
                let label = match layer {
                    Rank => "0 1   ─   F I R S T   P L A C E",
                    Dot => ".",
                    Subtitle => "R A C E   C O M P L E T E D",
                    Footer => "L E T ' S   R A C E",
                    Hint => "TAP TO CONTINUE",
                    _ => unreachable!(),
                };
                root.insert((
                    Text::new(label),
                    TextFont {
                        font: if matches!(layer, Dot) {
                            fonts.italic.clone()
                        } else {
                            fonts.bold.clone()
                        },
                        ..default()
                    },
                    TextLayout::new_with_justify(JustifyText::Center),
                    TextColor(GOLD),
                ));
            }
        }
    }
}
fn ease(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(4)
}
fn paint(
    s: Res<Session>,
    c: Res<Ceremony>,
    o: Res<settings::Options>,
    w: Single<&Window>,
    scale: Res<UiScale>,
    mut last: Local<Option<Vec2>>,
    mut layers: Query<(
        &Layer,
        &mut Node,
        &mut Transform,
        Option<&mut TextFont>,
        Option<&mut TextColor>,
        Option<&mut ImageNode>,
    )>,
) {
    let active = s.phase == Phase::Finish && !c.dismissed;
    let size = w.size() / scale.0;
    if !active && last.is_none() {
        return;
    }
    if active && *last == Some(size) && !c.is_changed() && !o.is_changed() {
        return;
    }
    *last = active.then_some(size);
    let [l, t, r, b] = o.safe.map(|n| n as f32 / w.scale_factor() / scale.0);
    let mid = (size + Vec2::new(l - r, t - b)) * 0.5;
    let u = ((size.x - l - r) / 100.).min((size.y - t - b) / 40.);
    let after = c.age - c.settle();
    for (&part, mut n, mut tr, font, fg, img) in &mut layers {
        let pulse = after / 0.85;
        if !active
            || matches!(part, Sweep | Flash) && (c.low || o.reduced || !(0.0..1.).contains(&pulse))
        {
            n.display = Display::None;
            continue;
        }
        n.display = Display::Flex;
        let mut center = mid;
        let mut dim = size;
        let mut weight = 1.;
        let mut color = GOLD;
        let mut alpha = 1.;
        let mut zoom = 1.;
        match part {
            Backdrop => center = size * 0.5,
            Flash => alpha = 0.075 * (pulse * std::f32::consts::PI).sin(),
            Sweep => {
                center.x += (pulse * pulse * (3. - 2. * pulse) - 0.5) * 2.8 * size.x;
                color = Color::WHITE;
                alpha = 0.62 * (pulse.min(1. - pulse) / 0.35).min(1.);
            }
            Rank => {
                alpha = ease((c.age - 0.1) / 0.65);
                center.y += -10. * u + 12. * (1. - alpha);
                weight = 1.65;
                zoom = 1. + 0.16 * (1. - alpha);
            }
            Cell(i) => {
                center.x += [-26.5, -19.2, -12.5, -4.1, 5.0, 14.8, 24.0][i] * u;
                dim = Vec2::new(16., 14.) * u;
            }
            Dot => {
                alpha = ease(after / 0.35);
                center += Vec2::new(29.9 * u, 8. * (1. - alpha) + 0.1 * u);
                weight = 12.4;
                zoom = 0.5
                    + 0.5 * alpha
                    + 0.12 * (std::f32::consts::PI * (after / 0.35).clamp(0., 1.)).sin();
            }
            Rule(left) => {
                let k = ease((after - 0.1) / 0.65);
                dim = Vec2::new(21. * u * k, 1.3);
                center += Vec2::new(
                    (11.5 * u + dim.x * 0.5) * if left { -1. } else { 1. },
                    10. * u,
                );
                alpha = 0.56 * k;
            }
            Subtitle => {
                let k = ease(after / 0.5);
                alpha = 0.7 * k;
                color = CAPTION;
                center.y += 10. * u + 5. * (1. - k);
                weight = 1.1;
            }
            Footer => {
                color = CAPTION;
                alpha = 0.4 * ease(after / 0.6);
                weight = 0.8;
                center = size - Vec2::new(r.max(size.x * 0.025) + 44., b.max(size.y * 0.04) + 5.);
            }
            Hint => {
                color = CAPTION;
                alpha = 0.64 * ease((after - 0.85) / 0.45);
                weight = 1.05;
                center.y = size.y - b - 3. * u;
            }
        }
        if let Some(mut f) = font {
            f.font_size = (weight * u).max(7.);
            dim = Vec2::new(
                if matches!(part, Dot) { 7. * u } else { 40. * u },
                f.font_size * 1.2,
            );
        }
        tr.scale = Vec3::splat(zoom);
        n.width = Val::Px(dim.x);
        n.height = Val::Px(dim.y);
        n.left = Val::Px(center.x - dim.x * 0.5);
        n.top = Val::Px(center.y - dim.y * 0.5);
        if let Some(mut f) = fg {
            f.0 = color.with_alpha(alpha);
        }
        if let Some(mut im) = img {
            im.color = color.with_alpha(alpha);
        }
    }
}
fn reels(
    c: Res<Ceremony>,
    s: Res<Session>,
    o: Res<settings::Options>,
    w: Single<&Window>,
    scale: Res<UiScale>,
    mut last: Local<f32>,
    mut q: Query<(&Glyph, &mut Text, &mut TextColor, &mut Node, &mut TextFont)>,
) {
    if s.phase != Phase::Finish || c.dismissed {
        return;
    }
    let [l, t, r, b] = o.safe.map(|n| n as f32 / w.scale_factor() / scale.0);
    let size = w.size() / scale.0;
    let u = ((size.x - l - r) / 100.).min((size.y - t - b) / 40.);
    if !c.is_changed() && *last == u {
        return;
    }
    *last = u;
    for (&Glyph(i, j), mut label, mut tint, mut node, mut font) in &mut q {
        let delay = if c.low { 0. } else { i as f32 * 0.055 };
        let k = ((c.age - delay) / (0.95 + i as f32 * 0.065)).clamp(0., 1.);
        let distance = if c.low { 2 } else { 7 + i % 4 };
        let position = distance as f32 * (1. - (1. - k).powf(2.6));
        let index = position.floor() as usize + j;
        let y = index as f32 - position;
        let letter = b'A' + ((b"VICTORY"[i] - b'A') as usize + 26 + index - distance) as u8 % 26;
        if label.0.as_bytes() != [letter] {
            label.0.clear();
            label.0.push(letter as char);
        }
        font.font_size = 12.4 * u;
        node.top = Val::Px((y * 14. - 0.45) * u);
        tint.0 = WHITE.with_alpha((k * 3.).min(1.) * (1. - y.abs().powi(3)).max(0.));
    }
}
