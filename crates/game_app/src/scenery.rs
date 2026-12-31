//! Shared vehicle, garage and streamed outdoor meshes.
use super::*;
use crate::weather::{Layer, Surface};
#[derive(Resource)]
pub struct RoadMaterial(Handle<Surface>);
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
        for v in p.into_iter().take(if p[2] == p[3] { 3 } else { 4 }) {
            self.points.push(v.to_array());
            self.colors
                .push([c.red * light, c.green * light, c.blue * light, 1.]);
        }
        self.indices.extend([start, start + 1, start + 2]);
        if p[2] != p[3] {
            self.indices.extend([start, start + 2, start + 3]);
        }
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
        let indices = if self.points.len() <= 65536 {
            Indices::U16(self.indices.into_iter().map(|i| i as u16).collect())
        } else {
            Indices::U32(self.indices)
        };
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(indices)
    }
}
const INK: u32 = 0x111823;
const RED: u32 = 0xaa3031;
const WHITE: u32 = 0xfff9ea;

pub mod cars;
#[derive(Component)]
pub struct Track;
#[derive(Component)]
pub struct Chunk(i32, usize, u32);
type Section = (Mesh, Option<Mesh>);
fn section(index: i32, detail: usize, rails: &game_core::Rails) -> Section {
    (
        circuit(detail, index, rails).mesh(),
        cliffs::side(index).map(|side| cliffs::mesh(index, side, detail)),
    )
}

// Keep at most one future section. Only the main thread uploads meshes.
// A changed rail revision, restart or preset change invalidates the snapshot.
#[derive(Resource, Default)]
pub struct Ahead {
    key: Option<(i32, usize, u32)>,
    task: Option<bevy::tasks::Task<Section>>,
    ready: Option<Section>,
}
pub fn prefetch(s: Res<Session>, o: Res<settings::Options>, mut ahead: ResMut<Ahead>) {
    if s.phase == Phase::Grid {
        if ahead.key.is_some() {
            *ahead = Ahead::default();
        }
        return;
    }
    if let Some(task) = ahead.task.as_mut() {
        if let Some(section) = bevy::tasks::block_on(bevy::tasks::poll_once(task)) {
            ahead.ready = Some(section);
            ahead.task = None;
        }
    }
    let index = (game_core::window(s.car.meters)[6] + 1) % game_core::CHUNKS;
    let detail = o.detail;
    let key = Some((index, detail, s.rails.revision[index as usize]));
    if ahead.key != key {
        let rails = s.rails.clone();
        ahead.key = key;
        ahead.ready = None;
        ahead.task = Some(
            bevy::tasks::AsyncComputeTaskPool::get()
                .spawn(async move { section(index, detail, &rails) }),
        );
    }
}

pub fn refresh(
    chunks: Query<(Entity, &Chunk)>,
    mut backdrop: Single<&mut Transform, With<Track>>,
    mut commands: Commands,
    track: Single<Entity, With<Track>>,
    options: Res<settings::Options>,
    s: Res<Session>,
    mut car: Single<&mut Mesh3d, (With<Vehicle>, Without<Track>)>,
    fleet: Res<crate::fleet::Fleet>,
    mut paint: Local<(usize, usize, [f32; 4], bool, bool)>,
    mut mesh: Single<&mut Mesh3d, With<Track>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut previous: Local<Option<(bool, usize)>>,
    mut surfaces: ResMut<Assets<Surface>>,
    mut ahead: ResMut<Ahead>,
    road_material: Res<RoadMaterial>,
    layers: Query<&MeshMaterial3d<Surface>, Or<(With<Track>, With<Vehicle>)>>,
) {
    let race = s.phase != Phase::Grid;
    if !s.preparing && *paint != (s.model, s.paint, s.car.dents, s.imported, race) {
        let mut source_normals = None;
        let mut body = if let Some(model) = &fleet.active {
            let model = if race {
                model.race.as_deref().unwrap_or(model)
            } else {
                model
            };
            if s.paint == 1 {
                source_normals = Some(&model.normals);
            }
            let mut colors = model.colors.clone();
            if s.paint != 0 {
                let [r, g, b] = if s.paint == 1 {
                    [0.9, 0.045, 0.012]
                } else {
                    [0.86, 0.93, 1.]
                };
                for &(i, l) in &model.paint {
                    colors[i] = [r * l, g * l, b * l, if s.paint == 1 { 4. } else { 2. }];
                }
            }
            Batch {
                points: model.points.clone(),
                indices: model.indices.clone(),
                colors,
            }
        } else {
            cars::build(s.model, s.paint)
        };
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
        let lamp_coords: Vec<[f32; 2]> = body.points.iter().map(|&[x, _, z]| [x, z]).collect();
        let geometry = if s.paint == 1 {
            // Object-space flake coordinates stay glued to the metal as the car turns.
            let uv: Vec<[f32; 2]> = body
                .points
                .iter()
                .map(|&[x, y, z]| [x + 0.73 * y, z - 0.57 * y])
                .collect();
            let mut mesh = body
                .mesh()
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv);
            if let Some(normals) = source_normals {
                mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals.clone());
            } else {
                mesh.compute_normals();
            }
            mesh
        } else {
            body.mesh()
        };
        car.0 = meshes.add(geometry.with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, lamp_coords));
        *paint = (s.model, s.paint, s.car.dents, s.imported, race);
    }
    let grid = s.phase == Phase::Grid;
    let wanted = game_core::window(s.car.meters);
    let mut loaded = [false; 7];
    for (entity, Chunk(index, detail, revision)) in &chunks {
        if !grid && *detail == options.detail {
            if let Some(slot) = wanted.iter().position(|v| v == index) {
                let current = s.rails.revision[*index as usize];
                if current != *revision {
                    // A fence impact changes the road batch only. Keep the cliff child.
                    let road = circuit(*detail, *index, &s.rails).mesh();
                    commands.entity(entity).insert((
                        Chunk(*index, *detail, current),
                        road.compute_aabb().unwrap(),
                        Mesh3d(meshes.add(road)),
                    ));
                }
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
            let key = Some((index, options.detail, s.rails.revision[index as usize]));
            let cached = if ahead.key == key {
                ahead.ready.take()
            } else {
                None
            };
            let (part, rock) = cached.unwrap_or_else(|| section(index, options.detail, &s.rails));
            let bounds = part.compute_aabb().unwrap();
            commands
                .spawn((
                    Chunk(index, options.detail, s.rails.revision[index as usize]),
                    bounds,
                    Mesh3d(meshes.add(part)),
                    MeshMaterial3d(road_material.0.clone()),
                ))
                .with_children(|parent| {
                    if let Some(rock) = rock {
                        parent.spawn((
                            rock.compute_aabb().unwrap(),
                            Mesh3d(meshes.add(rock)),
                            MeshMaterial3d(road_material.0.clone()),
                        ));
                    }
                });
        }
    }
    if *previous != Some((grid, options.detail)) {
        for layer in &layers {
            let handle = &layer.0;
            let Some(surface) = surfaces.get_mut(handle) else {
                continue;
            };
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
mod cliffs;
mod environment;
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
            if cliffs::side(index) == Some(side) {
                continue;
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
                // Alternate clusters of blossom trees with the deeper pine rows.
                // The three crowns share the road batch and its shadow pass.
                if row == 0 && (i / 18) % 3 != 1 {
                    let angle = seed as f32 * 0.71;
                    let size = 0.85 + (seed % 7) as f32 * 0.045;
                    for k in 0..3 {
                        let a = angle + k as f32 * 2.35;
                        let spread = if k == 2 { 0.35 } else { 1.28 };
                        let center = base
                            + Vec3::new(
                                a.cos() * spread * size,
                                3.55 + k as f32 * 0.72,
                                a.sin() * spread * size,
                            );
                        let radius = size * (1.9 + k as f32 * 0.1);
                        let top = center + Vec3::Y * radius * 0.76;
                        let bottom = center - Vec3::Y * radius * 0.65;
                        let point = |j: i32| {
                            let theta = a + (j % 5) as f32 * TAU / 5.;
                            center
                                + Vec3::new(theta.cos(), 0.12 * (theta * 3.).sin(), theta.sin())
                                    * radius
                        };
                        for j in 0..5 {
                            let u = point(j);
                            let v = point(j + 1);
                            b.face(
                                [u, v, top, top],
                                [0xef94ac, 0xffbbca, 0xffdae0][k],
                                0.87 + 0.12 * (a + j as f32).sin(),
                            );
                            b.face(
                                [v, u, bottom, bottom],
                                [0xba5979, 0xdc7997, 0xf299ae][k],
                                0.77,
                            );
                        }
                    }
                    continue;
                }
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
    device: Res<bevy::render::renderer::RenderDevice>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<Surface>>,
    mut images: ResMut<Assets<Image>>,
) {
    let beams = crate::weather::Beams::new(&device);
    let paint = mats.add(Surface {
        layer: Layer::Vehicle,
        outdoors: 0.,
        cracks: images.add(cliffs::normal_map()),
        environment: images.add(environment::atlas()),
        sky: images.add(environment::baked(
            include_bytes!(concat!(env!("OUT_DIR"), "/sky.bin")),
            1024,
        )),
        filtered: images.add(environment::baked(
            include_bytes!(concat!(env!("OUT_DIR"), "/probes.bin")),
            256,
        )),
        headlights: beams.buffer.clone(),
        lattice: images.add(environment::lattice()),
        ground: images.add(environment::beam_ground()),
        rain: images.add(environment::rain()),
        road_ambient: environment::road_ambient(),
        sun: Vec3::from(environment::SUN).extend(0.),
        tint: Vec3::from(environment::TINT).extend(1.),
    });
    commands.insert_resource(beams);
    let base = mats.get(&paint).unwrap().clone();
    commands.insert_resource(RoadMaterial(mats.add(Surface {
        outdoors: 1.,
        layer: Layer::Course,
        ..base.clone()
    })));
    let backdrop = mats.add(Surface {
        layer: Layer::Backdrop,
        ..base
    });
    commands.insert_resource(bevy::pbr::DirectionalLightShadowMap { size: 768 });
    commands.spawn((
        DirectionalLight {
            color: Color::linear_rgb(
                environment::TINT[0],
                environment::TINT[1],
                environment::TINT[2],
            ),
            shadows_enabled: true,
            shadow_normal_bias: 0.6,
            ..default()
        },
        bevy::pbr::CascadeShadowConfigBuilder {
            num_cascades: 1,
            maximum_distance: 72.,
            ..default()
        }
        .build(),
        Transform::from_translation(environment::SUN.into()).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Track,
        bevy::pbr::NotShadowCaster,
        Mesh3d::default(),
        MeshMaterial3d(backdrop),
    ));
    commands.spawn((
        Vehicle,
        bevy::pbr::NotShadowCaster,
        Mesh3d(meshes.add(cars::build(0, 0).mesh())),
        MeshMaterial3d(paint),
    ));
    commands.spawn((
        Camera3d::default(),
        Msaa::Off,
        bevy::pbr::ShadowFilteringMethod::Hardware2x2,
        bevy::core_pipeline::tonemapping::Tonemapping::None,
    ));
}
