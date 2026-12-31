//! Native navigation. Commit exactly once behind an opaque frame.
use super::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::{
    render_asset::RenderAssetUsages,
    render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::sync::{
    atomic::{AtomicU8, Ordering},
    Arc,
};
use theme::*;

// Each reveal owns its own acknowledgement. An older frame in flight
// cannot release the next scene's cover.
#[derive(Resource, Default, Clone, ExtractResource)]
pub(crate) struct Reveal(pub Option<Arc<AtomicU8>>);

pub struct Navigation;
impl Plugin for Navigation {
    fn build(&self, app: &mut App) {
        app.init_resource::<Transition>()
            .init_resource::<Reveal>()
            .add_plugins(ExtractResourcePlugin::<Reveal>::default())
            .add_systems(Startup, spawn)
            .add_systems(PreUpdate, step.after(settings::sync).before(ui::input))
            .add_systems(Update, draw);
    }
}
#[derive(Clone, Copy, PartialEq, Default)]
pub enum Effect {
    #[default]
    Fade,
    Settings,
    Warp,
    Push,
    Resume,
}
impl Effect {
    fn durations(self) -> (f32, f32) {
        match self {
            Self::Fade => (220., 280.),
            Self::Settings => (0., 0.),
            Self::Warp => (190., 230.),
            Self::Push => (250., 350.),
            Self::Resume => (150., 0.),
        }
    }
}
#[derive(Resource, Default)]
pub struct Transition {
    target: Option<Phase>,
    effect: Effect,
    elapsed: f32,
    reverse: bool,
    incoming: bool,
    waiting: f32,

    pub cover: f32,
    pub zoom: f32,
    pub offset: Vec2,
}
impl Transition {
    pub fn busy(&self) -> bool {
        self.target.is_some()
    }
    pub fn start(&mut self, target: Phase, e: Effect, o: &settings::Options) {
        if self.busy() {
            return;
        }
        *self = Self {
            target: Some(target),
            effect: if o.low && !matches!(e, Effect::Resume | Effect::Settings) {
                Effect::Fade
            } else {
                e
            },
            reverse: target == Phase::Grid,

            ..default()
        };
        if self.dialog_open() {
            settings::call("showSettings");
        }
    }
    pub fn dialog_open(&self) -> bool {
        self.effect == Effect::Settings
    }
    pub fn pause_alpha(&self) -> f32 {
        if self.effect == Effect::Resume {
            1. - self.cover
        } else {
            1.
        }
    }
}
fn step(
    capture: Res<visuals::Capture>,
    cache: Res<scenery::Ahead>,
    mut t: ResMut<Transition>,
    mut reveal: ResMut<Reveal>,
    mut s: ResMut<Session>,
    o: Res<settings::Options>,
    time: Res<Time<Real>>,
    window: Single<&Window>,
) {
    if capture.frame.is_some() {
        return;
    }
    if !t.busy() && s.phase == Phase::Driving && s.car.meters >= LENGTH * s.laps as f32 {
        t.start(Phase::Finish, Effect::Fade, &o);
    }
    let Some(target) = t.target else { return };
    // The dialog owns the entire fade. Keep the scene stable underneath it.
    if t.dialog_open() {
        if !window.focused {
            t.incoming = true;
        } else if t.incoming || t.elapsed > 2. {
            *t = default();
        } else {
            t.elapsed += time.delta_secs();
        }
        return;
    }
    if !window.focused {
        reveal.0 = None;
        if s.phase == Phase::Driving {
            s.phase = Phase::Paused;
        }
        *t = default();
        return;
    }
    let (out, entry) = t.effect.durations();
    if let Some(ready) = &reveal.0 {
        t.waiting += time.delta_secs();
        // Mesh uploads and visibility extraction can precede the first
        // request for a cliff pipeline. Allow that work to enter the queue.
        if ready.load(Ordering::Acquire) < 6 && t.waiting < 5.0 {
            return;
        }
        reveal.0 = None;
    }
    t.elapsed += time.delta_secs().min(0.05) * 1000.;
    if !t.incoming && (o.reduced || t.elapsed >= out) {
        if target == Phase::Driving
            && t.effect != Effect::Resume
            && !cache.starting_grid_ready(o.detail)
            && t.elapsed < out + 2000.
        {
            t.cover = 1.;
            return;
        }
        t.incoming = true;
        t.elapsed = 0.;
        if target == Phase::Grid || target == Phase::Driving && t.effect != Effect::Resume {
            s.car = default();
            s.rails.reset();
            s.laps = o.laps;
            s.camera = o.camera as usize;
            if target == Phase::Driving {
                settings::call("ignition");
                reveal.0 = Some(Arc::new(AtomicU8::new(0)));
            }
        }
        s.phase = target;
    }
    if (o.reduced && reveal.0.is_none()) || t.incoming && t.elapsed >= entry {
        *t = default();
        return;
    }
    let k = if t.incoming {
        (1. - t.elapsed / entry).powi(3)
    } else {
        (t.elapsed / out).powi(2)
    };
    t.cover = k;
    let direction = if t.reverse ^ t.incoming { -k } else { k };
    match t.effect {
        Effect::Warp => t.offset.x = direction * 0.05,

        Effect::Push => t.zoom = if t.incoming { -0.03 * k } else { 0.08 * k },
        _ => (),
    }
}
#[derive(Component)]
struct Cover(bool);
#[derive(Resource)]
pub struct WarpTexture(pub Handle<Image>);
fn spawn(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let mut pixels = Vec::with_capacity(256 * 128 * 4);
    for j in 0..128 {
        for i in 0..256 {
            let y = (j as f32 - 63.5) / 128.;
            let x = (i as f32 - 127.5) / 256.;
            let d = (x + 0.1 * y).abs();
            let a = (-d * 25.).exp().max(if y.abs() < 0.005 {
                (1. - x.abs() * 2.).max(0.)
            } else {
                0.
            });
            let c = if y.abs() < 0.005 && x.abs() < 0.05 {
                WHITE
            } else {
                GOLD
            };
            pixels.extend(c.with_alpha(a).to_srgba().to_u8_array());
        }
    }
    let texture = images.add(Image::new(
        Extent3d {
            width: 256,
            height: 128,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    ));
    commands.insert_resource(WarpTexture(texture.clone()));
    for warp in [false, true] {
        let mut layer = commands.spawn((
            Cover(warp),
            GlobalZIndex(if warp { 501 } else { 500 }),
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                width: Val::Percent(100.),
                height: Val::Percent(100.),
                top: Val::ZERO,
                ..default()
            },
            BackgroundColor(Color::NONE),
        ));
        if warp {
            layer.insert(ImageNode::new(texture.clone()));
        }
    }
}
fn draw(
    t: Res<Transition>,
    mut layers: Query<(
        &Cover,
        &mut Node,
        &mut BackgroundColor,
        Option<&mut ImageNode>,
    )>,
) {
    if !t.is_changed() {
        return;
    }
    for (Cover(warp), mut node, mut bg, image) in &mut layers {
        if !t.busy()
            || t.dialog_open()
            || t.effect == Effect::Resume
            || *warp && t.effect != Effect::Warp
        {
            node.display = Display::None;
            continue;
        }
        node.display = Display::Flex;
        if let Some(mut img) = image {
            let u = (t.elapsed + if t.incoming { 190. } else { 0. }) / 420.;
            node.left =
                Val::Percent((u * u * (3. - 2. * u) - 0.5) * if t.reverse { -300. } else { 300. });
            img.color = Color::WHITE.with_alpha((u.min(1. - u) / 0.35).min(1.));
        } else {
            bg.0 = BLACK.with_alpha(t.cover);
        }
    }
}
