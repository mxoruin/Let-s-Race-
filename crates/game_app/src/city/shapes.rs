use super::*;
// Local position and material multiplier, then normal and self illumination.
type Vertex = [f32; 8];
#[derive(Default)]
pub(super) struct MeshData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}
impl MeshData {
    fn quad(&mut self, points: [Vec3; 4], gain: f32, glow: f32) {
        let first = self.vertices.len() as u32;
        let n = (points[1] - points[0])
            .cross(points[2] - points[0])
            .normalize_or_zero();
        for p in points {
            self.vertices
                .push([p.x, p.y, p.z, gain, n.x, n.y, n.z, glow]);
        }
        self.indices
            .extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    }
    fn block(&mut self, p: [f32; 3], s: [f32; 3], gain: f32, glow: f32) {
        let c = Vec3::from_array(p);
        let [x, y, z] = s;
        for (u, v, n) in [
            (Vec3::X * x, Vec3::Y * y, Vec3::Z * z),
            (Vec3::Y * y, Vec3::Z * z, Vec3::X * x),
            (Vec3::Z * z, Vec3::X * x, Vec3::Y * y),
        ] {
            for sign in [-1., 1.] {
                let u = u * sign;
                self.quad(
                    [-u - v, u - v, u + v, -u + v].map(|a| c + (a + n * sign) * 0.5),
                    gain,
                    glow,
                );
            }
        }
    }
    // Eight-sided profiles give real bevels along exposed upright corners.
    fn bevel(&mut self, x: f32, y: f32, z: f32, r: f32) {
        let corners = [
            (-0.5 + r, -0.5),
            (0.5 - r, -0.5),
            (0.5, -0.5 + r),
            (0.5, 0.5 - r),
            (0.5 - r, 0.5),
            (-0.5 + r, 0.5),
            (-0.5, 0.5 - r),
            (-0.5, -0.5 + r),
        ];
        let at = |i: usize, h: f32| {
            let (u, v) = corners[i % 8];
            Vec3::new(u * x, h, v * z)
        };
        for i in 0..8 {
            self.quad([at(i, 0.), at(i, y), at(i + 1, y), at(i + 1, 0.)], 1., 0.);
        }
        // The small cap is inset by the bevel width.
        self.block(
            [0., y - 0.007, 0.],
            [x * (1. - r), 0.014, z * (1. - r)],
            1.,
            0.,
        );
    }
    pub fn shape(&mut self, k: Kind) {
        match k {
            Wall | Window | Stripe => {
                self.quad(
                    [
                        Vec3::new(-0.5, -0.5, 0.5),
                        Vec3::new(0.5, -0.5, 0.5),
                        Vec3::new(0.5, 0.5, 0.5),
                        Vec3::new(-0.5, 0.5, 0.5),
                    ],
                    1.,
                    0.,
                );
            }
            Frame | FlatFrame => {
                let mut rail = |x: f32, y: f32, w: f32, h: f32| {
                    if k == Frame {
                        self.block([x, y, 0.], [w, h, 1.], 1., 0.);
                    } else {
                        // Keep the five front faces at the original depth.
                        self.quad(
                            [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
                                .map(|(i, j)| Vec3::new(x + i * w * 0.5, y + j * h * 0.5, 0.5)),
                            1.,
                            0.,
                        );
                    }
                };
                for x in [-0.48, 0., 0.48] {
                    rail(x, 0., 0.036, 1.);
                }
                for y in [-0.48, 0.48] {
                    rail(0., y, 0.95, 0.04);
                }
            }
            Balcony => {
                self.block([0., -0.45, 0.], [1., 0.1, 1.], 2., 0.);
                self.block([0., 0.42, 0.47], [1., 0.06, 0.05], 2., 0.);
                for i in -3..=3 {
                    self.block([i as f32 * 0.16, 0., 0.47], [0.017, 0.86, 0.045], 1., 0.);
                }
            }
            Pipe => {
                let base = self.vertices.len();
                self.bevel(1., 1., 1., 0.29);
                for v in &mut self.vertices[base..] {
                    v[1] -= 0.5;
                }
            }
            Lamp => {
                self.bevel(0.2, 8.2, 0.2, 0.29);
                self.bevel(0.48, 0.72, 0.48, 0.17);
                self.block([0., 8.12, 0.8], [0.15, 0.14, 1.8], 1., 0.);
                self.block([0., 8.07, 1.6], [0.48, 0.18, 1.05], 1., 0.);
                self.block([0., 7.95, 1.6], [0.39, 0.09, 0.99], 0., 2.8);
            }
            Sign | Door | Ledge => {
                let base = self.vertices.len();
                self.bevel(1., 1., 1., 0.028);
                for v in &mut self.vertices[base..] {
                    v[1] -= 0.5;
                }
                if k == Sign {
                    for i in 0..4 {
                        let x = -0.26 + i as f32 * 0.17;
                        self.block([x, 0., 0.52], [0.045, 0.53, 0.08], 0., 1.55);
                        self.block([x + 0.052, 0.19, 0.52], [0.09, 0.14, 0.08], 0., 1.55);
                    }
                } else if k == Door {
                    for x in [-0.45, 0., 0.45] {
                        self.block([x, 0., 0.52], [0.028, 1., 0.09], 4., 0.);
                    }
                }
            }
            _ => self.block([0.; 3], [1.; 3], 1., 0.),
        }
    }
}
