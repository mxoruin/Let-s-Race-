//! Bevy batches identical mesh/material handles into instanced draws per view.
//! The chunk owns its instances, so streaming removes the entire group at once.
use super::*;
use bevy::render::primitives::Aabb;
use std::collections::HashMap;
#[derive(Clone, Copy, Hash, Eq, PartialEq, Debug)]
pub(super) enum Shape {
    Box(u32),
    Checker,
    Pine(i32),
    Distant(i32),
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
#[derive(Default)]
pub(crate) struct Library {
    handles: HashMap<Shape, (Handle<Mesh>, Aabb)>,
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
    pub(super) fn lod(
        &mut self,
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
        group: Entity,
        far: bool,
    ) {
        for &(entity, original) in &self.slots[&group] {
            let distant = match original {
                Shape::Pine(sector) => Shape::Distant(sector),
                Shape::Sakura => Shape::Distant(3),
                _ => continue,
            };
            let key = if far { distant } else { original };
            let (handle, bounds) = self.handles.entry(key).or_insert_with(|| {
                let mesh = key.mesh();
                let bounds = mesh.compute_aabb().unwrap();
                (meshes.add(mesh), bounds)
            });
            commands
                .entity(entity)
                .insert((Mesh3d(handle.clone()), *bounds));
        }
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
            let (handle, bounds) = self.handles.entry(shape).or_insert_with(|| {
                // Render-only meshes leave the main world after the first frame.
                // Keep the local bounds for every later streamed instance.
                let mesh = shape.mesh();
                let bounds = mesh.compute_aabb().expect("nonempty prop");
                (meshes.add(mesh), bounds)
            });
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
            e.insert((
                Mesh3d(handle.clone()),
                MeshMaterial3d(material.clone()),
                transform,
                *bounds,
                Visibility::Inherited,
            ));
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
        let base = Vec3::ZERO;
        match self {
            Shape::Box(color) => b.block([0.; 3], [1.; 3], color),
            Shape::Distant(sector) => {
                let (radius, height, color) = match sector {
                    0 => (2., 9.2, 0x385c30),
                    1 => (2., 9.2, 0x96421f),
                    2 => (2., 9.2, 0x2d5150),
                    _ => (2.9, 6.6, 0xffbbca),
                };
                let point = |i: i32| {
                    let a = (i % 5) as f32 * TAU / 5.;
                    Vec3::new(
                        radius * a.cos(),
                        if sector == 3 { 4. } else { 2. },
                        radius * a.sin(),
                    )
                };
                for i in 0..5 {
                    let top = Vec3::Y * height;
                    b.face([point(i), point(i + 1), top, top], color, 0.87);
                    b.face(
                        [point(i + 1), point(i), base, base],
                        if sector == 3 { 0xc56b87 } else { color },
                        0.55,
                    );
                }
            }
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
            Shape::Sakura => {
                b.block([0., 1.6, 0.], [0.31, 3.8, 0.31], 0x392c22);
                // Stagger blossom clusters around a branching crown. All trees
                // reuse this mesh and rotate with their seeded instance transform.
                for k in 0..22 {
                    let a = k as f32 * 2.39996;
                    let level = k as f32 / 21.;
                    let spread = 1.94 * (1. - level * level).sqrt();
                    let center = Vec3::new(
                        a.cos() * spread,
                        3.55 + level * 2.25 + 0.32 * (a * 3.1).sin(),
                        a.sin() * spread,
                    );
                    let radius = 1.04 + 0.27 * (a * 2.3).cos();
                    if k < 9 {
                        let root = Vec3::Y * (1.9 + level);
                        let side = Vec3::new(-a.sin(), 0., a.cos()) * 0.095;
                        b.face(
                            [
                                root - side,
                                root + side,
                                center + side * 0.3,
                                center - side * 0.3,
                            ],
                            0x513328,
                            0.74,
                        );
                    }
                    let ring = |i: i32, y: f32| {
                        let t = a + (i % 7) as f32 * TAU / 7. + y * 0.43;
                        center
                            + Vec3::new(t.cos(), y + 0.11 * (t * 3.).sin(), t.sin())
                                * radius
                                * (1. + 0.12 * (t * 5.).cos())
                    };
                    let top = center + Vec3::Y * radius * 0.81;
                    let bottom = center - Vec3::Y * radius * 0.72;
                    for i in 0..7 {
                        let u = ring(i, 0.28);
                        let v = ring(i + 1, 0.28);
                        let l = ring(i, -0.23);
                        let r = ring(i + 1, -0.23);
                        let glow = 0.73 + level * 0.26 + 0.11 * (a + i as f32).sin();
                        b.face([u, v, top, top], 0xffc7cf, glow);
                        b.face([l, r, v, u], 0xf292ad, glow);
                        b.face([r, l, bottom, bottom], 0xb55274, glow * 0.74);
                    }
                }
            }
            Shape::Pine(sector) => {
                b.block([0., 1.6, 0.], [0.31, 3.8, 0.31], 0x392c22);
                let height = 8.;
                let canopy = match sector {
                    1 => [0x5e3428, 0x96421f, 0xcb702e],
                    2 => [0x183339, 0x2d5150, 0x4c7161],
                    _ => [0x254828, 0x385c30, 0x50703c],
                };

                for k in 0..7 {
                    let center = base + Vec3::Y * (1.55 + k as f32);
                    let top = center + Vec3::Y * 2.8;
                    let radius = height * (0.25 - k as f32 * 0.028);
                    let point = |j: i32| {
                        let a = (j % 18) as f32 * TAU / 18. + k as f32 * 0.69;
                        let spread = if j % 2 == 0 { 1. } else { 0.62 };
                        center
                            + Vec3::new(a.cos() * spread, 0.22 * (5. * a).sin(), a.sin() * spread)
                                * radius
                    };
                    for j in 0..18 {
                        b.face(
                            [point(j), point(j + 1), top, top],
                            canopy[k / 3],
                            0.55 + 0.42 * (j as f32).sin(),
                        );
                    }
                }
            }
        }
        if matches!(self, Shape::Pine(_) | Shape::Distant(_) | Shape::Sakura) {
            for color in &mut b.colors {
                color[3] = 3.;
            }
        }
        b.mesh()
    }
}
