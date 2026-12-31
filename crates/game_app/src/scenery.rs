//! Shared vehicle, garage and streamed outdoor meshes.
use super::*;
use crate::weather::Surface;
use bevy::render::mesh::MeshAabb;
use bevy::render::{
    mesh::Indices, render_asset::RenderAssetUsages, render_resource::PrimitiveTopology,
};
use std::f32::consts::TAU;

#[derive(Default)]
struct Batch {
    points: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}
impl Batch {
    fn face(&mut self, p: [Vec3; 4], rgb: u32, light: f32) {
        let start = self.points.len() as u32;
        let c = Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8).to_linear();
        for v in p {
            self.points.push(v.to_array());
            self.colors
                .push([c.red * light, c.green * light, c.blue * light, 1.]);
        }
        self.indices.extend([0, 1, 2, 0, 2, 3].map(|i| start + i));
    }
    fn block(&mut self, pos: [f32; 3], dims: [f32; 3], rgb: u32) {
        let c = Vec3::from_array(pos);
        let h = Vec3::from_array(dims) * 0.5;
        let [x, y, z] = [Vec3::X, Vec3::Y, Vec3::Z].map(|a| a * h);
        for (u, v, n, l) in [(x, z, y, 1.), (y, x, z, 0.67), (z, y, x, 0.8)] {
            for sign in [-1., 1.] {
                self.face(
                    [u + v, u - v, -u - v, -u + v].map(|d| c + d + n * sign),
                    rgb,
                    if sign > 0. { l } else { l * 0.76 },
                );
            }
        }
    }
    fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}
const INK: u32 = 0x111823;
const RED: u32 = 0xaa3031;
const WHITE: u32 = 0xfff9ea;

fn coupe(paint: usize) -> Batch {
    let mut m = Batch::default();
    let body = [0x333743, 0xe64221, 0xcbd6e3][paint];
    let rim = [0x9162ef, 0xf6bd72, 0x59748b][paint];
    // Loft the shoulder line and sill along the length of the car.
    let sections = [
        (-2.24, 0.82, 0.64),
        (-2.07, 0.97, 0.77),
        (-1.43, 1.02, 0.87),
        (-0.9, 0.99, 0.89),
        (0.52, 0.98, 0.88),
        (1.4, 1.03, 0.94),
        (2.03, 0.99, 0.9),
        (2.23, 0.9, 0.78),
    ];
    for span in sections.windows(2) {
        for side in [-1., 1.] {
            let profile = |(z, w, h): (f32, f32, f32)| {
                let v = |x, y| Vec3::new(side * w * x, y, z);
                [
                    v(0., 0.17),
                    v(0.94, 0.17),
                    v(1., 0.25),
                    v(0.97, h * 0.68),
                    v(1., h * 0.87),
                    v(0.99, h * 0.91),
                    v(0.9, h),
                    v(0., h),
                ]
            };
            let a = profile(span[0]);
            let b = profile(span[1]);
            for (j, light) in [0.2, 0.32, 0.6, 1.2, 2.4, 0.8, 1.5].into_iter().enumerate() {
                m.face([a[j], a[j + 1], b[j + 1], b[j]], body, light);
            }
        }
    }
    m.block([0., 0.41, -2.208], [1.68, 0.46, 0.08], body);
    m.block([0., 0.49, 2.20], [1.83, 0.59, 0.07], body);
    for i in 0..28 {
        let v = |j: i32| {
            let a = j as f32 * TAU / 28.;
            Vec3::new(1.35 * a.cos(), 0.016, 2.54 * a.sin())
        };
        let c = Vec3::Y * 0.016;
        m.face([c, v(i), v(i + 1), c], 0x21232a, 1.);
    }
    let lower = |x: f32, z: f32| Vec3::new(x * 0.91, 0.85, z * 1.52 + 0.12);
    let upper = |x: f32, z: f32| Vec3::new(x * 0.72, 1.32, z * 0.67 + 0.19);
    for s in [-1., 1.] {
        m.face(
            [lower(s, -1.), lower(s, 1.), upper(s, 1.), upper(s, -1.)],
            0x182439,
            1.,
        );
        m.face(
            [lower(-1., s), lower(1., s), upper(1., s), upper(-1., s)],
            0x293f55,
            1.,
        );
        m.block([s * 0.65, 0.595, -2.26], [0.37, 0.053, 0.04], WHITE);
        m.block([s * 1.06, 0.94, -0.65], [0.24, 0.11, 0.2], body);
        m.block([s * 0.69, 0.32, 2.25], [0.32, 0.13, 0.06], 0x677080);
        m.block([s * 0.71, 0.94, 1.92], [0.07, 0.26, 0.15], INK);
        for z in [-1.4, 1.4] {
            for i in 0..16 {
                let v = |j: i32, x: f32, r: f32| {
                    let a = j as f32 * TAU / 16.;
                    Vec3::new(s * x, 0.4 + r * a.cos(), z + r * a.sin())
                };
                m.face(
                    [
                        v(i, 0.8, 0.4),
                        v(i, 1.07, 0.4),
                        v(i + 1, 1.07, 0.4),
                        v(i + 1, 0.8, 0.4),
                    ],
                    INK,
                    0.8,
                );
                if i % 2 == 0 {
                    m.face(
                        [
                            v(i, 1.09, 0.04),
                            v(i, 1.09, 0.27),
                            v(i + 1, 1.09, 0.27),
                            v(i, 1.09, 0.04),
                        ],
                        rim,
                        0.84,
                    );
                }
                for (x, r, col) in [
                    (1.07, 0.4, INK),
                    (1.075, 0.285, rim),
                    (1.08, 0.23, INK),
                    (1.085, 0.08, rim),
                ] {
                    m.face(
                        [v(i, x, 0.), v(i, x, r), v(i + 1, x, r), v(i, x, 0.)],
                        col,
                        1.,
                    );
                }
            }
        }
    }
    m.block([0., 1.34, 0.19], [1.46, 0.06, 1.4], body);
    m.block([0., 1.09, 1.92], [2.15, 0.08, 0.32], INK);
    m.block([0., 0.65, 2.21], [1.92, 0.23, 0.05], INK);
    m.block([0., 0.7, 2.25], [1.8, 0.07, 0.04], 0xff2331);
    m.block([0., 0.48, -2.21], [1.1, 0.22, 0.04], INK);
    m
}
#[derive(Component)]
pub struct Track;
#[derive(Component)]
pub struct Chunk(i32, usize, u32);
pub fn refresh(
    chunks: Query<(Entity, &Chunk)>,
    mut backdrop: Single<&mut Transform, With<Track>>,
    mut commands: Commands,
    track: Single<Entity, With<Track>>,
    options: Res<settings::Options>,
    s: Res<Session>,
    mut car: Single<&mut Mesh3d, (With<Vehicle>, Without<Track>)>,
    mut paint: Local<(usize, [f32; 4])>,
    mut mesh: Single<&mut Mesh3d, With<Track>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut previous: Local<Option<(bool, usize)>>,
    mut surfaces: ResMut<Assets<Surface>>,
    material: Single<&MeshMaterial3d<Surface>, With<Track>>,
) {
    if *paint != (s.paint, s.car.dents) {
        let mut body = coupe(s.paint);
        for ([x, y, z], color) in body.points.iter_mut().zip(body.colors.iter_mut()) {
            if *y < 0.08 || y.abs() > 1.12 {
                continue;
            }
            let end = if *z < 0. { 0 } else { 2 };
            let damage = s.car.dents[end + (*x > 0.) as usize];
            if damage == 0. {
                continue;
            }
            // Displace shared corner vertices together, crease the bumper and scuff its finish.
            let crush = damage * (x.abs() * 1.25).min(1.) * ((z.abs() - 0.7) / 1.55).clamp(0., 1.);
            *z -= z.signum() * crush * 0.68;
            *x -= x.signum() * crush * (0.62 + 0.2 * (*y * 23.).sin());
            *y += crush * 0.12 * (*y * 19.).cos();
            for c in &mut color[..3] {
                *c = *c * (1. - crush) + crush * 0.25;
            }
        }
        car.0 = meshes.add(body.mesh());
        *paint = (s.paint, s.car.dents);
    }
    let grid = s.phase == Phase::Grid;
    let wanted = game_core::window(s.car.meters);
    let mut loaded = [false; 7];
    for (entity, Chunk(index, detail, revision)) in &chunks {
        if !grid && *detail == options.detail && *revision == s.rails.revision[*index as usize] {
            if let Some(slot) = wanted.iter().position(|v| v == index) {
                loaded[slot] = true;
                continue;
            }
        }
        commands.entity(entity).despawn();
    }
    if grid {
        backdrop.translation = Vec3::ZERO;
    } else {
        let (x, z, _) = course(s.car.meters, 0.);
        backdrop.translation = Vec3::new(x, 0., z);
        for (index, ready) in wanted.into_iter().zip(loaded) {
            if ready {
                continue;
            }
            let part = circuit(options.detail, index, &s.rails).mesh();
            let bounds = part.compute_aabb().unwrap();
            commands.spawn((
                Chunk(index, options.detail, s.rails.revision[index as usize]),
                bounds,
                Mesh3d(meshes.add(part)),
                MeshMaterial3d(material.0.clone()),
            ));
        }
    }
    if *previous != Some((grid, options.detail)) {
        if let Some(surface) = surfaces.get_mut(&material.0) {
            surface.outdoors = if grid { 0. } else { 1. };
        }
        let scene = if grid { garage::build() } else { sky() }.mesh();
        // Bevy only auto-computes bounds for entities without an Aabb.
        // Replace the garage bounds before the next visibility pass.
        commands
            .entity(*track)
            .insert(scene.compute_aabb().expect("scene has vertices"));
        mesh.0 = meshes.add(scene);
        *previous = Some((grid, options.detail));
    }
}
mod garage;
fn sky() -> Batch {
    let mut b = Batch::default();
    // Opaque sky enclosure. Vertex alpha tags sky and asphalt for the shader.
    b.block([0., 0., 0.], [960.; 3], WHITE);
    for c in &mut b.colors {
        c[3] = 0.;
    }
    b.block([0., -0.6, 0.], [900., 1., 900.], 0x688644);
    b
}
fn circuit(detail: usize, index: i32, rails: &game_core::Rails) -> Batch {
    let mut b = Batch::default();
    let sector = index / (game_core::CHUNKS / 3);
    let canopy = match sector {
        1 => [0x5e3428, 0x96421f, 0xcb702e],
        2 => [0x183339, 0x2d5150, 0x4c7161],
        _ => [0x254828, 0x385c30, 0x50703c],
    };
    for i in index * 32..(index + 1) * 32 {
        let p = |j: i32, w: f32, h: f32| {
            let w = if w.abs() == 10. {
                w + w.signum() * rails.depth(j, w.signum())
            } else {
                w
            };
            let (x, z, _) = course(j as f32 * 4., w);
            Vec3::new(x, h, z)
        };
        let road_start = b.colors.len();
        let mut strip = |w, h, u, v, c| {
            b.face(
                [p(i, w, h), p(i, u, v), p(i + 1, u, v), p(i + 1, w, h)],
                c,
                1.,
            )
        };
        strip(-7., 0., 7., 0., 0x57595c);
        if i % 4 == 0 {
            strip(-0.09, 0.009, 0.09, 0.009, 0xaab2bc);
        }
        for s in [-1., 1.] {
            strip(
                s * 6.2,
                0.005,
                s * 7.,
                0.005,
                if i % 2 == 0 { RED } else { WHITE },
            );
            strip(s * 6., 0.004, s * 6.16, 0.004, WHITE);
            strip(s * 7., 0., s * 10., 0., 0x779343);
            strip(s * 10., 0., s * 34., 5., 0x577734);
            for (h, color) in [
                (0.24, 0x47535f),
                (0.48, 0xb3c2c7),
                (0.72, 0x526576),
                (0.96, 0xc7d4df),
            ] {
                strip(s * 10., h, s * 10., h + 0.24, color);
            }
        }
        for c in &mut b.colors[road_start..road_start + 4] {
            c[3] = 0.5;
        }
        for side in [-1., 1.] {
            if i % 2 == 0 {
                let post = p(i, side * 10., 0.6);
                b.block(post.to_array(), [0.15, 1.25, 0.15], 0x3c4653);
            }
            let m = i as f32 * 4.;
            let turn = game_core::heading(m + 52.) - game_core::heading(m);
            // Countdown to the hairpin with three, two and one white bars.
            let local = m - sector as f32 * (LENGTH / 3.);
            let remaining = (1140. - local) as i32;
            if matches!(remaining, 40 | 80 | 120) {
                let base = p(i, side * 10., 2.);
                let rot = Quat::from_rotation_y(game_core::heading(m));
                let at = |x, y, z| base + rot * Vec3::new(x, y, z);
                b.face(
                    [
                        at(-0.65, -0.7, 0.),
                        at(0.65, -0.7, 0.),
                        at(0.65, 0.7, 0.),
                        at(-0.65, 0.7, 0.),
                    ],
                    RED,
                    1.2,
                );
                for n in 0..remaining / 40 {
                    let y = 0.36 - n as f32 * 0.42;
                    b.face(
                        [
                            at(-0.48, y, 0.03),
                            at(0.48, y, 0.03),
                            at(0.48, y + 0.19, 0.03),
                            at(-0.48, y + 0.19, 0.03),
                        ],
                        WHITE,
                        1.6,
                    );
                }
            }
            if i % 5 == 0 && turn * side > 0.34 {
                // Black and amber direction boards on the outside of tight bends.
                let origin = p(i, side * 10., 2.);
                let rot = Quat::from_rotation_y(game_core::heading(m) - side * 0.38);
                let point = |x: f32, y: f32, z: f32| origin + rot * Vec3::new(x * side, y, z);
                b.face(
                    [
                        point(-1., -0.65, 0.),
                        point(1., -0.65, 0.),
                        point(1., 0.65, 0.),
                        point(-1., 0.65, 0.),
                    ],
                    INK,
                    1.,
                );
                for x in [-0.85, 0.] {
                    for y in [-0.55, 0.55] {
                        b.face(
                            [
                                point(x, 0., 0.035),
                                point(x + 0.36, 0., 0.035),
                                point(x + 0.82, y, 0.035),
                                point(x + 0.46, y, 0.035),
                            ],
                            0xffb521,
                            1.8,
                        );
                    }
                }
            }
            for row in 0..=detail {
                if row == 0 && detail == 0 && i % 2 != 0 {
                    continue;
                }
                let seed = (i * 41 + row as i32 * 83) % 107;
                let d = 13. + row as f32 * 7. + (seed % 5) as f32;
                let base = p(i, d * side, (d - 10.) * 0.19);
                let height = if sector == 1 {
                    4. + (seed % 6) as f32
                } else {
                    5. + (seed % 11) as f32
                };
                b.block(
                    (base + Vec3::Y * 1.6).to_array(),
                    [0.31, 3.8, 0.31],
                    0x392c22,
                );
                for k in 0..3 {
                    let center = base + Vec3::Y * (1.55 + height * k as f32 * 0.21);
                    let top = center + Vec3::Y * (height * 0.54);
                    let radius = height * (0.25 - k as f32 * 0.045);
                    let point = |j: i32| {
                        let a = j as f32 * TAU / 6. + seed as f32;
                        center + Vec3::new(a.cos(), 0., a.sin()) * radius
                    };
                    for j in 0..6 {
                        b.face(
                            [point(j), point(j + 1), top, top],
                            canopy[k],
                            0.55 + 0.42 * (j as f32 + seed as f32).sin() + row as f32 * 0.12,
                        );
                    }
                }
            }
        }
    }
    if index != 0 {
        return b;
    }
    for i in 0..24 {
        for j in 0..2 {
            b.block(
                [i as f32 * 0.5 - 5.75, 0.01, -4. - j as f32 * 0.5],
                [0.5, 0.01, 0.5],
                if (i + j) % 2 == 0 { WHITE } else { INK },
            );
        }
    }
    for s in [-1., 1.] {
        b.block([s * 10.65, 3.8, -4.], [0.55, 7.6, 0.55], INK);
    }
    b.block([0., 7.6, -4.], [22., 1.2, 0.66], INK);
    for i in -4..=4 {
        b.block(
            [i as f32 * 1.7, 7.6, -3.65],
            [1.3, 0.28, 0.04],
            theme::GOLD_RGB,
        );
    }
    b
}
pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<Surface>>,
) {
    let paint = mats.add(Surface { outdoors: 0. });
    commands.spawn((Track, Mesh3d::default(), MeshMaterial3d(paint.clone())));
    commands.spawn((
        Vehicle,
        Mesh3d(meshes.add(coupe(0).mesh())),
        MeshMaterial3d(paint),
    ));
    commands.spawn((
        Camera3d::default(),
        Msaa::Off,
        bevy::core_pipeline::tonemapping::Tonemapping::None,
    ));
}
