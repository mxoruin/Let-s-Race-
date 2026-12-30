//! Bake flat shading into two indexed meshes, one static and one moving.
use super::*;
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
const RED: u32 = 0xff4120;
const WHITE: u32 = 0xfff9ea;

fn coupe() -> Batch {
    let mut m = Batch::default();
    m.block([0., 0.015, 0.], [2.12, 0.01, 4.52], 0x212531);
    m.block([0., 0.31, 0.], [2.02, 0.26, 4.48], INK);
    m.block([0., 0.59, 0.], [2., 0.48, 4.4], RED);
    m.block([0., 0.8, 0.04], [1.84, 0.14, 4.05], 0xff5622);
    let lower = |x: f32, z: f32| Vec3::new(x * 0.91, 0.82, z * 1.52 + 0.12);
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
        m.block([s * 0.79, 0.68, -2.21], [0.39, 0.09, 0.04], WHITE);
        m.block([s * 1.06, 0.94, -0.65], [0.24, 0.11, 0.2], RED);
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
                for (x, r, col) in [
                    (1.07, 0.4, INK),
                    (1.075, 0.285, 0x535e6c),
                    (1.08, 0.23, INK),
                    (1.085, 0.08, RED),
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
    m.block([0., 1.34, 0.19], [1.46, 0.06, 1.4], RED);
    m.block([0., 1.09, 1.92], [2.15, 0.08, 0.32], INK);
    m.block([0., 0.65, 2.21], [1.92, 0.23, 0.05], INK);
    m.block([0., 0.7, 2.25], [1.8, 0.07, 0.04], 0xff2331);
    m.block([0., 0.48, -2.21], [1.1, 0.22, 0.04], INK);
    m
}
#[derive(Component)]
pub struct Track;
pub fn refresh(
    options: Res<settings::Options>,
    mut mesh: Single<&mut Mesh3d, With<Track>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut previous: Local<Option<usize>>,
) {
    if *previous != Some(options.detail) {
        mesh.0 = meshes.add(circuit(options.detail).mesh());
        *previous = Some(options.detail);
    }
}
fn circuit(detail: usize) -> Batch {
    let mut b = Batch::default();
    b.block([0., -0.6, 0.], [900., 1., 900.], 0x7db578);
    for i in 0..240 {
        let p = |j: i32, w: f32, h: f32| {
            let (x, z, _) = course(j as f32 * LENGTH / 240., w);
            Vec3::new(x, h, z)
        };
        let mut strip = |w, h, u, v, c| {
            b.face(
                [p(i, w, h), p(i, u, v), p(i + 1, u, v), p(i + 1, w, h)],
                c,
                1.,
            )
        };
        strip(-7., 0., 7., 0., 0x484f5e);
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
            strip(s * 7., 0., s * 10., 0., 0xbab5a6);
            strip(
                s * 10.,
                0.,
                s * 10.,
                1.15,
                if i % 12 < 4 { 0x079898 } else { 0x22334b },
            );
            strip(s * 10., 1.15, s * 10.4, 1.15, WHITE);
        }
        if i % [9, 3, 2][detail] == 0 {
            let a = p(i, -17. - (i % 7) as f32, 0.);
            let h = 3. + (i % 5) as f32;
            b.block([a.x, 1., a.z], [0.42, 2., 0.42], INK);
            b.block([a.x, h * 0.6, a.z], [2.5, h * 0.8, 2.5], 0x227867);
        }
        if i % [12, 6, 4][detail] == 0 {
            let a = p(i, -85. - (i % 17) as f32, 0.);
            let h = 8. + (i * 41 % 39) as f32;
            b.block(
                [a.x, h * 0.5, a.z],
                [16., h, 18.],
                if i % 4 == 0 { 0x6996b1 } else { 0x96bac9 },
            );
        }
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
        b.block([s * 8., 3., -4.], [0.55, 6., 0.55], INK);
    }
    b.block([0., 5.8, -4.], [17., 1.2, 0.66], INK);
    for i in -4..=4 {
        b.block([i as f32 * 1.7, 5.8, -3.65], [1.3, 0.28, 0.04], 0xcbfc43);
    }
    b
}
pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let paint = mats.add(StandardMaterial {
        unlit: true,
        cull_mode: None,
        ..default()
    });
    commands.spawn((Track, Mesh3d::default(), MeshMaterial3d(paint.clone())));
    commands.spawn((
        Vehicle,
        Mesh3d(meshes.add(coupe().mesh())),
        MeshMaterial3d(paint),
    ));
    commands.spawn((
        Camera3d::default(),
        Msaa::Off,
        bevy::core_pipeline::tonemapping::Tonemapping::None,
    ));
}
