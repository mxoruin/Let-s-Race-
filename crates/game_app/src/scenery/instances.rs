//! Bevy batches identical mesh/material handles into instanced draws per view.
//! The chunk owns its instances, so streaming removes the entire group at once.
use super::*;
use bevy::render::primitives::Aabb;
use std::collections::HashMap;
#[derive(Clone, Copy, Hash, Eq, PartialEq, Debug)]
pub(super) enum Shape {
    Box(u32),
    Checker,
    Oak(usize),
    Sakura,
    Countdown(i32),
    Chevron(bool),
}
#[derive(Default, Clone)]
pub(super) struct Props(pub Vec<(Shape, Transform)>);
impl Props {
    pub fn place(&mut self, shape: Shape, pos: Vec3, scale: Vec3, yaw: f32) {
        self.0.push((
            shape,
            Transform::from_translation(pos)
                .with_scale(scale)
                .with_rotation(Quat::from_rotation_y(yaw)),
        ));
    }
    pub fn block(&mut self, pos: [f32; 3], dims: [f32; 3], color: u32) {
        self.place(Shape::Box(color), pos.into(), dims.into(), 0.);
    }
}
#[derive(Resource, Default)]
pub(crate) struct Library {
    pub(crate) radii: HashMap<AssetId<Mesh>, f32>,
    pub(super) tree: [Handle<sakura::Tree>; 2],
    handles: HashMap<Shape, (Handle<Mesh>, Aabb)>,
    levels: HashMap<Shape, lod::Levels>,
    garage: Option<Entity>,
    slots: HashMap<Entity, Vec<(Entity, Shape)>>,
    free: Vec<Entity>,
}
impl Library {
    pub(super) fn recycle(&mut self, group: Entity) {
        self.free.push(group);
    }
    pub(super) fn forget(&mut self, group: Entity) {
        self.slots.remove(&group);
    }
    pub(super) fn warm(&mut self, meshes: &mut Assets<Mesh>, props: &Props) {
        for &(shape, _) in &props.0 {
            self.template(meshes, shape);
        }
    }
    fn template(&mut self, meshes: &mut Assets<Mesh>, shape: Shape) -> &(Handle<Mesh>, Aabb) {
        self.handles.entry(shape).or_insert_with(|| {
            // Render-only meshes leave the main world after the first frame.
            // Keep the local bounds for every later streamed instance.
            let mesh = shape.mesh();
            let bounds = mesh.compute_aabb().expect("nonempty prop");
            // Fit a yaw-invariant cylinder from actual vertices before
            // render-only data leaves the main world. A box diagonal
            // substantially overestimates round tree crowns.
            let radius = if matches!(shape, Shape::Sakura | Shape::Oak(_)) {
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                    .and_then(|a| a.as_float3())
                    .map(|positions| {
                        let center = Vec3::from(bounds.center).xz();
                        positions
                            .iter()
                            .map(|p| Vec3::from(*p).xz().distance_squared(center))
                            .fold(0., f32::max)
                            .sqrt()
                    })
            } else {
                None
            };
            let handle = if let Some(r) = radius {
                let stream: &[u8] = match shape {
                    Shape::Sakura => include_bytes!("../../sakura/tree.lod"),
                    Shape::Oak(i) => [
                        &include_bytes!("../../sakura/oak0.lod")[..],
                        &include_bytes!("../../sakura/oak1.lod")[..],
                        &include_bytes!("../../sakura/oak2.lod")[..],
                    ][i],
                    _ => unreachable!(),
                };
                let levels = lod::Levels::new(
                    meshes,
                    lod::trees(mesh, stream, shape == Shape::Sakura),
                    false,
                );
                for id in levels.ids() {
                    self.radii.insert(id, r);
                }
                let full = levels.full();
                self.levels.insert(shape, levels);
                full
            } else {
                meshes.add(indexing::mesh(mesh, "prop"))
            };
            (handle, bounds)
        })
    }
    pub(super) fn spawn(
        &mut self,
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
        props: Props,
        material: &Handle<Surface>,
        parent: Entity,
        garage: bool,
    ) -> Entity {
        let group = self.free.pop().unwrap_or_else(|| {
            commands
                .spawn((Transform::default(), Visibility::Inherited, ChildOf(parent)))
                .id()
        });
        let mut slots = self.slots.remove(&group).unwrap_or_default();
        let count = props.0.len();
        if garage {
            self.garage = Some(group);
        }
        let mut walls = [None; 5];
        for (i, (shape, transform)) in props.0.into_iter().enumerate() {
            // Separate the four garage walls and the centre bay for group visibility.
            let area = if garage {
                let p = transform.translation;
                let side = if p.z < -6. {
                    0
                } else if p.x > 6. {
                    1
                } else if p.z > 6. {
                    2
                } else if p.x < -6. {
                    3
                } else {
                    4
                };
                *walls[side].get_or_insert_with(|| {
                    commands
                        .spawn((Transform::default(), Visibility::Inherited, ChildOf(group)))
                        .id()
                })
            } else {
                group
            };
            let (handle, bounds) = self.template(meshes, shape).clone();
            let id = if i < slots.len() {
                slots[i].1 = shape;
                slots[i].0
            } else {
                let id = commands.spawn(ChildOf(area)).id();
                if !garage {
                    slots.push((id, shape));
                }
                id
            };
            let mut e = commands.entity(id);
            e.insert((Mesh3d(handle), transform, bounds, Visibility::Inherited));
            if matches!(shape, Shape::Sakura | Shape::Oak(_)) {
                e.insert(self.levels[&shape].clone());
                e.remove::<MeshMaterial3d<Surface>>().insert(MeshMaterial3d(
                    self.tree[usize::from(shape != Shape::Sakura)].clone(),
                ));
            } else {
                e.remove::<(MeshMaterial3d<sakura::Tree>, lod::Levels)>()
                    .insert(MeshMaterial3d(material.clone()));
            }
            if garage {
                e.insert(bevy::pbr::NotShadowCaster);
            }
        }
        if !garage {
            for (id, shape) in slots.iter_mut().skip(count) {
                *shape = Shape::Box(0);
                commands.entity(*id).insert(Visibility::Hidden);
            }
            self.slots.insert(group, slots);
        }
        group
    }
    pub(super) fn clear_garage(&mut self, commands: &mut Commands) {
        if let Some(e) = self.garage.take() {
            commands.entity(e).despawn();
        }
    }
}
impl Shape {
    fn mesh(self) -> Mesh {
        let mut b = Batch::default();

        match self {
            Shape::Box(color) => b.block([0.; 3], [1.; 3], color),
            Shape::Checker => {
                for i in 0..2 {
                    for j in 0..2 {
                        let p = Vec3::new(i as f32 * 0.5, 0., -(j as f32) * 0.5);
                        let x = 0.5 * Vec3::X;
                        let z = -0.5 * Vec3::Z;
                        b.face(
                            [p, p + x, p + x + z, p + z],
                            if i == j { WHITE } else { INK },
                            1.,
                        );
                    }
                }
            }
            Shape::Countdown(bars) => {
                let at = |x, y, z| Vec3::new(x, y, z);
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
                for n in 0..bars {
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
            Shape::Chevron(right) => {
                let side = if right { 1. } else { -1. };
                let point = |x: f32, y: f32, z: f32| Vec3::new(x * side, y, z);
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
            Shape::Sakura => return sakura::mesh(include_bytes!("../../sakura/tree.bin")),
            Shape::Oak(i) => {
                return sakura::mesh(
                    [
                        &include_bytes!("../../sakura/oak0.bin")[..],
                        &include_bytes!("../../sakura/oak1.bin")[..],
                        &include_bytes!("../../sakura/oak2.bin")[..],
                    ][i],
                )
            }
        }
        b.mesh()
    }
}
