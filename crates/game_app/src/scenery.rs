//! Shared vehicle, garage and streamed outdoor meshes.
use super::*;
mod instances;
pub(crate) mod lod;
pub(crate) use instances::Library;
pub mod sakura;
use crate::weather::Surface;
use instances::{Props, Shape};
#[derive(Resource)]
pub struct RoadMaterial(Handle<Surface>, Handle<Surface>, [Handle<sakura::Tree>; 2]);
#[derive(Resource, Default)]
pub(crate) struct CarMaterials([Handle<Surface>; 3]);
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
    // Every circuit quad is horizontal or a vertical rail. Cache its
    // horizontal normal components once, including after a fence impact.
    fn circuit_mesh(self) -> Mesh {
        let mut normals = Vec::with_capacity(self.points.len());
        for (q, quad) in self.points.chunks_exact(4).enumerate() {
            if self.colors[q * 4][3] == 0.5 {
                // Asphalt carries cross-road distance for grime and wheel tracks.
                normals.extend([[-7., 0.], [7., 0.], [7., 0.], [-7., 0.]]);
                continue;
            }
            let edge = Vec3::from(quad[3]) - Vec3::from(quad[0]);
            let n = if quad[1][1] == quad[0][1] {
                [0., 0.]
            } else {
                Vec2::new(-edge.z, edge.x).normalize_or_zero().to_array()
            };
            normals.extend([n; 4]);
        }
        indexing::mesh(
            self.mesh()
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, normals),
            "road",
        )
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
#[derive(Component)]
pub(crate) struct Mounted(Entity, Entity, Option<Entity>);
type Section = (Mesh, Option<[Mesh; 3]>, Props, Props);
fn section(index: i32, detail: usize, rails: &game_core::Rails) -> Section {
    let mut props = Props::default();
    let mut mounted = Props::default();
    (
        circuit(detail, index, rails, Some(&mut props), &mut mounted).circuit_mesh(),
        cliffs::side(index).map(|side| cliffs::mesh(index, side, detail)),
        props,
        mounted,
    )
}

mod cache;
pub use cache::{prefetch, Ahead};

pub fn refresh(
    chunks: Query<(Entity, &Chunk, &Mounted)>,
    mut library: ResMut<Library>,
    mut track: Single<(Entity, &mut Mesh3d, &mut Transform), With<Track>>,
    mut commands: Commands,
    options: Res<settings::Options>,
    s: Res<Session>,
    mut car: Single<(&mut Mesh3d, &mut MeshMaterial3d<Surface>), (With<Vehicle>, Without<Track>)>,
    fleet: Res<crate::fleet::Fleet>,
    car_mats: Res<CarMaterials>,
    mut paint: Local<(usize, usize, [f32; 4], bool, bool)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut previous: Local<Option<(bool, usize)>>,
    mut surfaces: ResMut<Assets<Surface>>,
    mut ahead: ResMut<Ahead>,
    road_material: Res<RoadMaterial>,
    layers: Query<&MeshMaterial3d<Surface>, With<Track>>,
) {
    if library.tree != road_material.2 {
        library.tree = road_material.2.clone();
    }
    let race = s.phase != Phase::Grid;
    let same_geometry = paint.0 == s.model
        && (s.imported || paint.1 == s.paint)
        && paint.2 == s.car.dents
        && paint.3 == s.imported
        && paint.4 == race;
    if !s.preparing && !same_geometry {
        let mut source_normals = None;
        let mut body = if let Some(model) = &fleet.active {
            let model = if race {
                model.race.as_deref().unwrap_or(model)
            } else {
                model
            };
            source_normals = Some(&model.normals);
            let mut colors = model.colors.clone();
            for &(i, light) in &model.paint {
                colors[i] = [light, light, light, 1.4];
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
        car.0 .0 = meshes.add(vehicle_mesh(body, source_normals));
        *paint = (s.model, paint.1, s.car.dents, s.imported, race);
    }
    if !s.preparing && paint.1 != s.paint {
        car.1 .0 = car_mats.0[s.paint].clone();
        paint.1 = s.paint;
    }
    let grid = s.phase == Phase::Grid;
    // Keep the last complete view while a settings change prepares the new map.
    if !grid && !ahead.ready(options.detail) {
        return;
    }
    let wanted = game_core::window(s.car.meters);
    let mut loaded = [false; 7];
    let mut recycle = Vec::new();
    for (entity, Chunk(index, detail, revision), old) in &chunks {
        if !grid && *detail == options.detail {
            if let Some(slot) = wanted.iter().position(|v| v == index) {
                let current = s.rails.revision[*index as usize];
                if current != *revision {
                    // A fence impact changes the road batch only. Keep the cliff child.
                    let mut mounted = Props::default();
                    let road =
                        circuit(*detail, *index, &s.rails, None, &mut mounted).circuit_mesh();
                    library.recycle(old.0);
                    let group = library.spawn(
                        &mut commands,
                        &mut meshes,
                        mounted,
                        &road_material.0,
                        entity,
                        false,
                    );
                    commands.entity(entity).insert((
                        Chunk(*index, *detail, current),
                        Mounted(group, old.1, old.2),
                        road.compute_aabb().unwrap(),
                        Mesh3d(meshes.add(road)),
                    ));
                }
                loaded[slot] = true;
                continue;
            }
        }
        if grid {
            library.forget(old.0);
            library.forget(old.1);
            commands.entity(entity).despawn();
        } else {
            library.recycle(old.0);
            library.recycle(old.1);
            recycle.push((entity, old.2));
        }
    }
    if grid {
        track.2.translation = Vec3::ZERO;
    } else {
        let (x, z, _) = course(s.car.meters, 0.);
        track.2.translation = Vec3::new(x, 0., z);
        for (index, ready) in wanted.into_iter().zip(loaded) {
            if ready {
                continue;
            }
            let (part, rock, props, mounted) = ahead.take_section(index, options.detail, &s.rails);
            let (entity, previous_rock) = recycle
                .pop()
                .unwrap_or_else(|| (commands.spawn_empty().id(), None));
            commands.entity(entity).insert((
                Chunk(index, options.detail, s.rails.revision[index as usize]),
                part.compute_aabb().unwrap(),
                Mesh3d(meshes.add(part)),
                MeshMaterial3d(road_material.0.clone()),
            ));
            let cliff = if let Some(rock) = rock {
                let id = previous_rock.unwrap_or_else(|| commands.spawn(ChildOf(entity)).id());
                let bounds = rock[0].compute_aabb().unwrap();
                let levels = lod::Levels::new(&mut meshes, rock, true);
                commands.entity(id).insert((
                    bounds,
                    Mesh3d(levels.full()),
                    levels,
                    MeshMaterial3d(road_material.0.clone()),
                ));
                Some(id)
            } else {
                if let Some(id) = previous_rock {
                    commands.entity(id).despawn();
                }
                None
            };
            let fixed = library.spawn(
                &mut commands,
                &mut meshes,
                props,
                &road_material.0,
                entity,
                false,
            );
            let group = library.spawn(
                &mut commands,
                &mut meshes,
                mounted,
                &road_material.0,
                entity,
                false,
            );
            commands.entity(entity).insert(Mounted(group, fixed, cliff));
        }
    }
    if *previous != Some((grid, options.detail)) {
        let (track_entity, mesh, _) = &mut *track;
        for layer in &layers {
            let handle = &layer.0;
            let Some(surface) = surfaces.get_mut(handle) else {
                continue;
            };
            surface.outdoors = if grid { 0. } else { 1. };
        }
        library.clear_garage(&mut commands);
        let scene = if grid {
            let mut props = Props::default();
            let floor = garage::build(&mut props);
            library.spawn(
                &mut commands,
                &mut meshes,
                props,
                &road_material.1,
                *track_entity,
                true,
            );
            floor
        } else {
            sky()
        }
        .mesh();
        let scene = indexing::mesh(scene, if grid { "garage" } else { "sky" });
        // Bevy only auto-computes bounds for entities without an Aabb.
        // Replace the garage bounds before the next visibility pass.
        commands
            .entity(*track_entity)
            .insert(scene.compute_aabb().expect("scene has vertices"));
        mesh.0 = meshes.add(scene);
        *previous = Some((grid, options.detail));
    }
}
pub(crate) mod cliffs;
pub(crate) mod environment;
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
pub(crate) fn planting(i: i32, detail: usize) -> bool {
    i % 5 == 2 && i % 8 != 0 && (detail != 0 || i % 2 == 0)
}
fn circuit(
    detail: usize,
    index: i32,
    rails: &game_core::Rails,
    mut props: Option<&mut Props>,
    mounted: &mut Props,
) -> Batch {
    let mut b = Batch::default();
    let sector = index / (game_core::CHUNKS / 3);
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
            );
            let tag = if c == 0x797477 {
                5.
            } else if c == 0x666569 {
                1.5
            } else if h != v {
                2.
            } else {
                1.
            };
            for color in b.colors.iter_mut().rev().take(4) {
                color[3] = tag;
            }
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
            strip(s * 7., 0., s * 10., 0., 0x666569);
            strip(s * 10., 0., s * 34., 0., 0x797477);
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
                mounted.place(
                    Shape::Box(0x3c4653),
                    post,
                    Vec3::new(0.15, 1.25, 0.15),
                    game_core::heading(i as f32 * 4.),
                );
            }
            let m = i as f32 * 4.;
            let turn = game_core::heading(m + 52.) - game_core::heading(m);
            // Countdown to the hairpin with three, two and one white bars.
            let local = m - sector as f32 * (LENGTH / 3.);
            let remaining = (1140. - local) as i32;
            if matches!(remaining, 40 | 80 | 120) {
                let base = p(i, side * 10., 2.);
                mounted.place(
                    Shape::Countdown(remaining / 40),
                    base,
                    Vec3::ONE,
                    game_core::heading(m),
                );
            }
            if i % 5 == 0 && turn * side > 0.34 {
                mounted.place(
                    Shape::Chevron(side > 0.),
                    p(i, side * 10., 2.),
                    Vec3::ONE,
                    game_core::heading(m) - side * 0.38,
                );
            }
            if props.is_none() {
                continue;
            }
            if cliffs::side(index) == Some(side) {
                continue;
            }
            if !planting(i, detail) {
                continue;
            }
            let seed = (i * 41) % 107;
            let d = 13.5;
            let base = p(i, d * side, 0.);
            let angle = seed as f32 * 0.71;
            if (i / 18) % 3 != 1 {
                props.as_deref_mut().unwrap().place(
                    Shape::Sakura,
                    base,
                    Vec3::ONE,
                    angle + side * 0.93,
                );
            } else {
                props.as_deref_mut().unwrap().place(
                    Shape::Oak((seed % 3) as usize),
                    base,
                    Vec3::ONE,
                    angle,
                );
            }
        }
    }
    let Some(props) = props else {
        return b;
    };
    if index != 0 {
        return b;
    }
    for i in 0..12 {
        props.place(
            Shape::Checker,
            Vec3::new(i as f32 - 6., 0.018, -3.75),
            Vec3::ONE,
            0.,
        );
    }
    for s in [-1., 1.] {
        props.block([s * 10.65, 3.8, -4.], [0.55, 7.6, 0.55], INK);
    }
    props.block([0., 7.6, -4.], [22., 1.2, 0.66], INK);
    for i in -4..=4 {
        props.block(
            [i as f32 * 1.7, 7.6, -3.65],
            [1.3, 0.28, 0.04],
            theme::GOLD_RGB,
        );
    }
    b
}
#[derive(Component)]
pub(crate) struct Mirror(Handle<Image>);

fn mirror_size(w: &Window) -> bevy::render::render_resource::Extent3d {
    bevy::render::render_resource::Extent3d {
        width: w.physical_width().div_ceil(2).max(1),
        height: w.physical_height().div_ceil(2).max(1),
        depth_or_array_layers: 1,
    }
}
pub(crate) fn reflect_camera(
    window: Single<&Window>,
    state: Res<Session>,
    primary: Single<(&Camera, &Transform, &Projection), (With<Camera3d>, Without<Mirror>)>,
    mut reflected: Single<(&Mirror, &mut Camera, &mut Transform, &mut Projection)>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<Surface>>,
) {
    let (main, t, p) = *primary;
    let (mirror, cam, pose, lens) = &mut *reflected;
    let active = crate::visuals::AUDIT.load(std::sync::atomic::Ordering::Relaxed) != 1
        && main.is_active
        && state.phase != Phase::Grid
        && t.translation.y > 0.01;
    if cam.is_active != active {
        cam.is_active = active;
    }
    if !active {
        return;
    }
    let size = mirror_size(&window);
    if images
        .get(&mirror.0)
        .is_some_and(|im| im.texture_descriptor.size != size)
    {
        images.get_mut(&mirror.0).unwrap().texture_descriptor.size = size;
        // Image replacement invalidates the sampled view held by each material.
        for (_, surface) in materials.iter_mut() {
            surface.reflection = mirror.0.clone();
        }
    }
    let flip = Vec3::new(1., -1., 1.);
    // Keep a right-handed camera basis by flipping vertical screen coordinates.
    **pose = Transform::from_translation(t.translation * flip)
        .looking_to(*t.forward() * flip, -*t.up() * flip);
    if let (Projection::Perspective(a), Projection::Perspective(b)) = (p, &mut **lens) {
        b.fov = a.fov;
        b.near = a.near;
        b.far = a.far;
    }
}

pub fn setup(
    window: Single<&Window>,
    device: Res<bevy::render::renderer::RenderDevice>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<Surface>>,
    mut car_mats: ResMut<CarMaterials>,
    mut trees: ResMut<Assets<sakura::Tree>>,
    mut images: ResMut<Assets<Image>>,
) {
    let beams = crate::weather::Beams::new(&device);
    let finishes = images.add(crate::weather::finishes());
    commands.insert_resource(crate::weather::FinishMaps(finishes.clone()));
    use bevy::render::{
        camera::RenderTarget,
        render_resource::{TextureDimension, TextureFormat, TextureUsages},
    };
    let mut image = Image::new_uninit(
        mirror_size(&window),
        TextureDimension::D2,
        TextureFormat::Rgba16Float,
        default(),
    );
    image.texture_descriptor.usage =
        TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT;
    image.sampler = bevy::image::ImageSampler::linear();
    let reflection = images.add(image);
    commands.spawn((
        Mirror(reflection.clone()),
        Camera3d::default(),
        Camera {
            order: -1,
            hdr: true,
            is_active: false,
            target: RenderTarget::Image(reflection.clone().into()),
            ..default()
        },
        Msaa::Off,
        bevy::core_pipeline::tonemapping::Tonemapping::None,
        bevy::pbr::ShadowFilteringMethod::Hardware2x2,
    ));
    let paint = mats.add(Surface {
        reflection,
        finishes,
        layer: weather::Kind::Vehicle,
        paint: weather::Paint::Pearl,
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

    car_mats.0 = [
        (weather::Paint::Pearl, 0.),
        (weather::Paint::Red, 1.),
        (weather::Paint::Ice, 2.),
    ]
    .map(|(paint, variant)| {
        mats.add(Surface {
            paint,
            road_ambient: base.road_ambient.with_w(variant),
            ..base.clone()
        })
    });
    let road = mats.add(Surface {
        outdoors: 1.,
        layer: weather::Kind::Course,
        paint: base.paint,
        ..base.clone()
    });
    let backdrop = mats.add(Surface {
        layer: weather::Kind::Backdrop,
        paint: base.paint,
        ..base
    });
    commands.insert_resource(RoadMaterial(
        road,
        backdrop.clone(),
        [false, true].map(|oak| trees.add(sakura::material(&mut images, oak))),
    ));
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
        Mesh3d(meshes.add(vehicle_mesh(cars::build(0, 0), None))),
        MeshMaterial3d(paint),
    ));
    commands.spawn((
        Camera3d {
            depth_texture_usages: (bevy::render::render_resource::TextureUsages::RENDER_ATTACHMENT
                | bevy::render::render_resource::TextureUsages::TEXTURE_BINDING)
                .into(),
            ..default()
        },
        Msaa::Off,
        bevy::pbr::ShadowFilteringMethod::Hardware2x2,
        crate::visuals::output(),
    ));
}

// The startup vehicle and imported models must use the same shader inputs.
fn vehicle_mesh(body: Batch, source_normals: Option<&Vec<[f32; 3]>>) -> Mesh {
    let lamp_coords: Vec<[f32; 2]> = body.points.iter().map(|&[x, _, z]| [x, z]).collect();
    let geometry = {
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
    };
    let mesh = geometry.with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, lamp_coords);
    // Imported models are indexed once by the GLB worker before damage.
    if source_normals.is_some() {
        mesh
    } else {
        indexing::mesh(mesh, "fallback")
    }
}
