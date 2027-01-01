//! Seeded, road-relative city. Shared GPU templates, one instance stream per part.
mod occlusion;
mod render;
mod shapes;
use super::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::tasks::{block_on, poll_once, AsyncComputeTaskPool, Task};
use std::sync::Arc;
use Kind::*;
#[repr(usize)]
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Tower,
    Wall,
    Window,
    Frame,
    Ledge,
    Balcony,
    Pipe,
    Door,
    Sign,
    Lamp,
    Wire,
    Roof,
    Stripe,
    FlatFrame,
}
const KINDS: [Kind; 14] = [
    Tower, Wall, Window, Frame, Ledge, Balcony, Pipe, Door, Sign, Lamp, Wire, Roof, Stripe,
    FlatFrame,
];
type Record = [f32; 16];
#[derive(Default)]
struct Batches([Vec<Record>; KINDS.len()]);
#[derive(Resource, Default, Clone, ExtractResource)]
struct VisibleCity(Option<Arc<CityWindow>>);
pub struct Avenue;
impl Plugin for Avenue {
    fn build(&self, app: &mut App) {
        app.init_resource::<VisibleCity>()
            .add_plugins(ExtractResourcePlugin::<VisibleCity>::default())
            .add_systems(Startup, prepare)
            .add_systems(
                PostUpdate,
                occlusion::cull.after(bevy::render::view::VisibilitySystems::CheckVisibility),
            )
            .add_systems(Update, stream);
        app.init_resource::<tyre_fx::Spray>()
            .add_plugins(ExtractResourcePlugin::<tyre_fx::Spray>::default())
            .add_systems(PostUpdate, tyre_fx::collect);
        render::install(app);
    }
}
const STEP: f32 = 32.;
const AREAS: i32 = game_core::CHUNKS * 4;
#[derive(Default)]
struct District {
    close: Batches,
    blocks: Batches,
    skyline: Batches,
    street: Batches,
}
struct Plot {
    center: Vec3,
    yaw: f32,
    w: f32,
    d: f32,
    floors: i32,
    layer: i32,
    seed: u32,
}
struct Rng(u32);
impl Rng {
    fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / 16777216.
    }
}
fn point(m: f32, offset: f32) -> Vec3 {
    let (x, z, _) = course(m, offset);
    Vec3::new(x, 0., z)
}
fn districts() -> Vec<District> {
    let mut areas: Vec<_> = (0..AREAS)
        .map(|i| {
            let mut district = District::default();
            district.street.street(i as f32 * STEP);
            district
        })
        .collect();
    let route: Vec<_> = (0..AREAS * 8).map(|i| point(i as f32 * 4., 0.)).collect();
    let mut occupied: Vec<(Vec3, f32)> = vec![];
    // Reserve the entire circuit, including the opposite side of every hairpin.
    // Circumscribed plot circles also keep independently rotated blocks apart.
    let mut rng = Rng(0x4c525f31);
    for layer in 0..3 {
        for a in 0..AREAS {
            for side in [-1., 1.] {
                if layer == 0 && scenery::cliffs::side(a / 4) == Some(side) {
                    continue;
                }
                let m = a as f32 * STEP + 13. + rng.unit() * 6.;
                let w = 16. + rng.unit() * 6.;
                let d = 9. + rng.unit() * 4.;
                let radius = (w * w + d * d).sqrt() * 0.5 + 1.6;
                let offset = [27., 57., 92.][layer] + rng.unit() * 3.;
                let center = point(m, side * offset);
                let yaw = game_core::heading(m) - side * std::f32::consts::FRAC_PI_2
                    + (rng.unit() - 0.5) * 0.08;
                let floors = [5, 10, 14][layer] + (rng.unit() * [6., 9., 15.][layer]) as i32;
                if route
                    .iter()
                    .any(|q| q.distance_squared(center) < (radius + 13.).powi(2))
                    || occupied
                        .iter()
                        .any(|(q, r)| q.distance_squared(center) < (radius + r).powi(2))
                {
                    continue;
                }
                occupied.push((center, radius));
                let plot = Plot {
                    center,
                    yaw,
                    w,
                    d,
                    floors,
                    layer: layer as i32,
                    seed: rng.0,
                };
                let district = &mut areas[a as usize];
                plot.build(&mut district.close, 0.);
                plot.build(&mut district.blocks, 160.);
                plot.build(&mut district.skyline, 288.);
            }
        }
    }
    areas
}

impl Plot {
    fn build(&self, b: &mut Batches, distance: f32) {
        let Self {
            center,
            yaw,
            w,
            d,
            floors,
            layer,
            seed,
        } = *self;
        let mut rng = Rng(seed);
        let full = layer == 0 && distance < 145.;
        let medium = layer <= 1 && distance < 270.;
        let h = 4.2 + floors as f32 * 3.25;
        let palette = [
            0x998477, 0xb7aa96, 0x697584, 0x89695b, 0x586579, 0xb5b6b1, 0x635c61,
        ];
        let stone = palette[(seed as usize >> 8) % palette.len()];
        let steel = 0x323d49;
        let trim = 0xc6b69e;
        let accent = [0xdaa15e, 0x4ea2ab, 0xc65849, 0x677ac5][seed as usize % 4];
        let rot = Quat::from_rotation_y(yaw);
        let z = d * 0.5;
        let mut part = |kind: Kind,
                        x: f32,
                        y: f32,
                        depth: f32,
                        sx: f32,
                        sy: f32,
                        sz: f32,
                        color: u32,
                        lit: f32| {
            b.place(
                kind,
                center + rot * Vec3::new(x, y, depth),
                Vec3::new(sx, sy, sz),
                yaw,
                0.,
                color,
                lit,
            );
        };
        part(
            Tower,
            0.,
            h * 0.5 - 0.4,
            0.,
            w,
            h + 0.8,
            d,
            if layer < 2 { stone } else { 0x535e70 },
            0.,
        );
        if !medium {
            return;
        }
        part(Roof, 0., h + 0.2, 0., w + 0.5, 0.42, d + 0.5, trim, 0.);
        part(
            Roof,
            w * 0.19,
            h + 1.2,
            0.,
            w * 0.38,
            2.,
            d * 0.65,
            steel,
            0.,
        );
        if !full && layer != 0 {
            for i in 0..floors {
                part(
                    Stripe,
                    0.,
                    5.8 + i as f32 * 3.25,
                    z + 0.06,
                    w - 1.6,
                    1.86,
                    0.12,
                    0x42566c,
                    0.,
                );
            }
            return;
        }
        let cols = (w / 3.1).floor() as i32;
        let bay = (w - 1.4) / cols as f32;
        for i in 0..floors {
            let y = 4.2 + 3.25 * i as f32;
            part(Ledge, 0., y, z + 0.19, w + 0.28, 0.23, 0.55, trim, 0.);
            for j in 0..cols {
                let x = (j as f32 - (cols - 1) as f32 * 0.5) * bay;
                let lit = rng.unit() < 0.22;
                part(
                    Wall,
                    x,
                    y + 1.61,
                    z + 0.06,
                    bay - 0.045,
                    3.13,
                    0.14,
                    stone,
                    0.,
                );
                part(
                    Window,
                    x,
                    y + 1.64,
                    z + 0.155,
                    bay * 0.72,
                    2.1,
                    0.06,
                    if lit { 0xffcd85 } else { 0x324359 },
                    if lit { 0.85 } else { 0. },
                );
                part(
                    if full { Frame } else { FlatFrame },
                    x,
                    y + 1.64,
                    z + 0.235,
                    bay * 0.76,
                    2.2,
                    0.14,
                    steel,
                    0.,
                );
                if full && i % 2 == 0 && j % 3 == 1 {
                    part(
                        Balcony,
                        x,
                        y + 0.72,
                        z + 0.75,
                        bay * 0.96,
                        1.05,
                        1.22,
                        steel,
                        0.,
                    );
                }
            }
        }
        for side in [-1., 1.] {
            part(
                Pipe,
                side * (w * 0.5 - 0.31),
                h / 2.,
                z + 0.23,
                0.23,
                h,
                0.23,
                steel,
                0.,
            );
            part(
                Window,
                side * w * 0.315,
                1.79,
                z + 0.08,
                w * 0.32,
                3.38,
                0.15,
                0x334456,
                0.,
            );
        }
        part(Door, 0., 1.05, z + 0.12, 3.55, 2.1, 0.26, 0x213040, 0.);
        part(Sign, 0., 3.52, z + 0.46, 5.6, 0.98, 0.42, accent, 0.65);
    }
}
impl Batches {
    fn place(&mut self, k: Kind, p: Vec3, s: Vec3, yaw: f32, pitch: f32, rgb: u32, lit: f32) {
        let c = Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8).to_linear();
        // Store the rotation once per instance. Only cables have pitch, so
        // their small sine fits in the otherwise unused wall flag channel.
        let (sin, cos) = yaw.sin_cos();
        self.0[k as usize].push([
            p.x,
            p.y,
            p.z,
            cos,
            s.x,
            s.y,
            s.z,
            sin,
            c.red,
            c.green,
            c.blue,
            lit,
            match k {
                Tower | Wall if matches!(rgb, 0x998477 | 0x89695b | 0x635c61) => 0.,
                Tower | Wall | Ledge => 1.,
                Window | Stripe | Door => 4.,
                _ => 2.,
            },
            (p.x * 1.72 + p.z * 2.39).sin(),
            if matches!(k, Pipe | Wire) { 1. } else { 0. },
            if k == Wall { 1. } else { pitch.sin() },
        ]);
    }
    fn street(&mut self, m: f32) {
        for side in [-1., 1.] {
            let p = point(m, side * 13.);
            let yaw = game_core::heading(m) - side * std::f32::consts::FRAC_PI_2;
            self.place(Lamp, p, Vec3::ONE, yaw, 0., 0x36414d, 0.);
            let q = point(m + STEP, side * 13.);
            let cable = |t: f32| p.lerp(q, t) + Vec3::Y * (7.2 - 2.8 * t * (1. - t));
            for i in 0..6 {
                let start = cable(i as f32 / 6.);
                let end = cable((i + 1) as f32 / 6.);
                let v = end - start;
                self.place(
                    Wire,
                    (start + end) * 0.5,
                    Vec3::new(v.length() + 0.02, 0.045, 0.045),
                    (-v.z).atan2(v.x),
                    (v.y / v.length()).asin(),
                    0x17202b,
                    0.,
                );
            }
        }
    }
}
// One copy of each LOD record. Windows only index shared data, including
// the two districts behind the car and those across the lap seam.
struct Pool {
    records: Vec<Record>,
    bounds: Vec<bevy::render::primitives::Sphere>,
}
struct CityWindow {
    pool: Arc<Pool>,
    ids: [Vec<u32>; KINDS.len()],
    capacity: usize,
}
impl CityWindow {
    fn towers(&self) -> impl Iterator<Item = &Record> {
        self.ids[Tower as usize]
            .iter()
            .map(|&id| &self.pool.records[id as usize])
    }
}
fn preload() -> Vec<Arc<CityWindow>> {
    let mut pool = Pool {
        records: vec![],
        bounds: vec![],
    };
    let areas: Vec<_> = districts()
        .into_iter()
        .map(|d| {
            [d.close, d.blocks, d.skyline, d.street].map(|b| {
                let mut ranges = std::array::from_fn::<_, { KINDS.len() }, _>(|_| 0..0);
                for (k, items) in b.0.into_iter().enumerate() {
                    let start = pool.records.len() as u32;
                    for item in items {
                        pool.bounds.push(bevy::render::primitives::Sphere {
                            center: Vec3::from_slice(&item).into(),
                            radius: if KINDS[k] == Lamp {
                                9.
                            } else {
                                Vec3::from_slice(&item[4..]).length() * 0.6 + 0.05
                            },
                        });
                        pool.records.push(item);
                    }
                    ranges[k] = start..pool.records.len() as u32;
                }
                ranges
            })
        })
        .collect();
    let pool = Arc::new(pool);
    let mut capacity = 0;
    let windows: Vec<_> = (0..AREAS)
        .map(|a| {
            let ids: [Vec<u32>; KINDS.len()] = std::array::from_fn(|k| {
                let mut ids = Vec::new();
                for offset in -2..=12 {
                    let district = &areas[(a + offset).rem_euclid(AREAS) as usize];
                    let lod = match offset {
                        ..=2 => 0,
                        3..=8 => 1,
                        _ => 2,
                    };
                    ids.extend(district[lod][k].clone());
                    if offset <= 6 {
                        ids.extend(district[3][k].clone());
                    }
                }
                ids.shrink_to_fit();
                ids
            });
            capacity = capacity.max(ids.iter().map(Vec::len).sum::<usize>());
            ids
        })
        .collect();
    info!(
        "CityCache ready={} records={} peak_window={capacity}",
        windows.len(),
        pool.records.len()
    );
    windows
        .into_iter()
        .map(|ids| {
            Arc::new(CityWindow {
                pool: pool.clone(),
                ids,
                capacity,
            })
        })
        .collect()
}
type Windows = Vec<Arc<CityWindow>>;
#[derive(Resource)]
pub(crate) struct Map {
    task: Option<Task<Windows>>,
    data: Windows,
    area: Option<usize>,
}
impl Map {
    pub(crate) fn ready(&self) -> bool {
        self.data.len() == AREAS as usize
    }
}
fn prepare(mut commands: Commands) {
    commands.insert_resource(Map {
        task: Some(AsyncComputeTaskPool::get().spawn(async { preload() })),
        data: vec![],
        area: None,
    });
}
fn stream(s: Res<Session>, mut map: ResMut<Map>, mut visible: ResMut<VisibleCity>) {
    if let Some(task) = map.task.as_mut() {
        if let Some(data) = block_on(poll_once(task)) {
            map.data = data;
            map.task = None;
        }
    }
    let area = (s.phase != Phase::Grid)
        .then(|| ((s.car.meters / STEP).floor() as i32).rem_euclid(AREAS) as usize);
    if map.area == area || !map.ready() {
        return;
    }
    visible.0 = area.map(|a| map.data[a].clone());
    map.area = area;
}
