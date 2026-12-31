//! Original compact body lofts. Local coordinates in metres, nose at -Z.
use super::*;
pub const BRANDS: [&str; 3] = ["BMW", "LAMBORGHINI", "BUGATTI"];
pub const BADGES: [&str; 3] = [
    "M4  /  G82\n01   OF   03",
    "AVENTADOR\n02   OF   03",
    "CHIRON\n03   OF   03",
];
pub const NAMES: [&str; 3] = ["BMW M4", "LAMBORGHINI AVENTADOR", "BUGATTI CHIRON"];
pub const PAINTS: [&str; 3] = [
    "PAINT   /   ISLE GREEN   >",
    "PAINT   /   SOLAR   >",
    "PAINT   /   AZURE   >",
];
const RUBBER: u32 = 0x141519;
const DARK: u32 = 0x090c11;
const GLASS: u32 = 0x182338;
const ALLOY: u32 = 0xb6b8bf;
const LED: u32 = 0xf5ffff;
const TAIL: u32 = 0xff1629;
const AXLE: f32 = 1.36;
// z, half beam, shoulder height, crown height, greenhouse width
type Station = [f32; 5];
const M4: &[Station] = &[
    [-2.22, 0.83, 0.69, 0.77, 0.72],
    [-2.05, 0.95, 0.75, 0.83, 0.78],
    [-1.42, 0.99, 0.85, 0.91, 0.8],
    [-0.86, 0.95, 0.88, 0.94, 0.79],
    [-0.22, 0.93, 0.91, 1.36, 0.65],
    [0.06, 0.94, 0.92, 1.42, 0.64],
    [0.56, 0.96, 0.94, 1.41, 0.65],
    [0.94, 1., 0.96, 1.32, 0.67],
    [1.53, 1.01, 0.98, 1.04, 0.78],
    [1.99, 0.96, 0.94, 1., 0.8],
    [2.22, 0.88, 0.88, 0.96, 0.77],
];
const AVENTADOR: &[Station] = &[
    [-2.22, 0.81, 0.38, 0.47, 0.68],
    [-2., 0.96, 0.55, 0.57, 0.72],
    [-1.53, 1.01, 0.79, 0.72, 0.73],
    [-1.23, 1., 0.8, 0.8, 0.77],
    [-0.24, 0.94, 0.81, 1.12, 0.61],
    [0.12, 0.92, 0.81, 1.16, 0.61],
    [0.66, 1., 0.86, 1.13, 0.64],
    [1.02, 1.05, 0.9, 1.02, 0.68],
    [1.59, 1.06, 0.91, 0.96, 0.71],
    [1.95, 1.02, 0.9, 0.93, 0.78],
    [2.22, 0.91, 0.81, 0.87, 0.74],
];
const CHIRON: &[Station] = &[
    [-2.22, 0.8, 0.53, 0.58, 0.62],
    [-2.08, 0.94, 0.64, 0.69, 0.75],
    [-1.8, 1., 0.77, 0.77, 0.79],
    [-1.36, 1.03, 0.84, 0.84, 0.83],
    [-1.03, 1., 0.84, 0.85, 0.8],
    [-0.26, 0.96, 0.82, 1.19, 0.66],
    [0.03, 0.96, 0.84, 1.24, 0.64],
    [0.4, 0.99, 0.87, 1.23, 0.65],
    [0.86, 1.02, 0.89, 1.12, 0.7],
    [1.38, 1.05, 0.93, 0.99, 0.74],
    [1.86, 1., 0.87, 0.92, 0.78],
    [2.22, 0.89, 0.75, 0.83, 0.74],
];

fn surface(b: &mut Batch, p: [Vec3; 4], rgb: u32, light: f32) {
    let first = b.colors.len();
    b.face(p, rgb, light);
    for c in &mut b.colors[first..] {
        c[3] = if rgb == GLASS {
            3.
        } else if rgb == 0xe64221 {
            4.
        } else {
            2.
        };
    }
}
fn profile([z, w, h, roof, top]: Station, s: f32) -> [Vec3; 13] {
    let p = |x, y| Vec3::new(s * x, y, z);
    let dz = (z.abs() - AXLE).abs();
    let sill = if dz < 0.403 {
        0.36 + (0.403 * 0.403 - dz * dz).sqrt()
    } else {
        0.125
    };
    let edge = h.max(sill + 0.02);
    let side = |t| sill + (edge - sill) * t;
    let crown = |t| edge + (roof - edge) * t;
    [
        p(0., 0.11),
        p(w * 0.91, sill),
        p(w * 0.98, side(0.1)),
        p(w * 0.96, side(0.28)),
        p(w, side(0.7)),
        p(w, side(0.86)),
        p(w * 0.985, edge),
        p(w * 0.93, edge + 0.02),
        p(w * 0.9, crown(0.12) + 0.01),
        p(top + 0.04, crown(0.9)),
        p(top, roof - 0.017),
        p(top * 0.8, roof + 0.005),
        p(0., roof + 0.026),
    ]
}
fn shell(b: &mut Batch, id: usize, paint: u32) {
    let stations = [M4, AVENTADOR, CHIRON][id];
    for pair in stations.windows(2) {
        let [a, d] = [pair[0], pair[1]];
        let steps = ((d[0] - a[0]) * 26.).ceil() as usize;
        let sample =
            |j: usize| std::array::from_fn(|i| a[i] + (d[i] - a[i]) * j as f32 / steps as f32);
        for j in 0..steps {
            let z = sample(j)[0];
            for s in [-1., 1.] {
                let lo = profile(sample(j), s);
                let hi = profile(sample(j + 1), s);
                for k in 0..12 {
                    let window = match id {
                        0 => z > -0.78 && z < 1.17 && (z - 0.57).abs() > 0.047,
                        1 => z > -1.05 && z < 0.61,
                        _ => z > -0.93 && z < 0.65,
                    };
                    let windshield = match id {
                        0 => (-0.84..-0.22).contains(&z) || (0.92..1.52).contains(&z),
                        1 => (-1.23..-0.24).contains(&z) || (0.7..1.7).contains(&z),
                        _ => (-1.02..-0.26).contains(&z) || (0.47..1.47).contains(&z),
                    };
                    let rgb = if k == 0 || k == 1 && id != 0 {
                        DARK
                    } else if k == 8 && window || k >= 10 && windshield {
                        GLASS
                    } else if id == 2 && z > 0.45 && k < 8 {
                        0x101b36
                    } else if id == 1 && k == 3 && (0.26..0.94).contains(&z) {
                        INK
                    } else {
                        paint
                    };
                    let points = [lo[k], lo[k + 1], hi[k + 1], hi[k]];
                    surface(
                        b,
                        points,
                        rgb,
                        [
                            0.25, 0.48, 0.83, 0.65, 0.9, 1.05, 1.22, 1., 0.8, 0.87, 1., 1.04,
                        ][k],
                    );
                }
            }
        }
    }
    for station in [stations[0], *stations.last().unwrap()] {
        for s in [-1., 1.] {
            let edge = profile(station, s);
            for k in 1..12 {
                let center = Vec3::new(0., 0.11, station[0]);
                surface(b, [edge[k], edge[k + 1], center, center], paint, 0.86);
            }
        }
    }
}
fn wheel(b: &mut Batch, s: f32, z: f32, id: usize) {
    let point = |x: f32, r: f32, a: f32| Vec3::new(x * s, 0.365 + r * a.sin(), z + r * a.cos());
    let rim = [0x999fad, 0x646974, 0xc0c6ce][id];
    let count = [10, 5, 8][id];
    for i in 0..36 {
        let a = TAU * i as f32 / 36.;
        let d = a + TAU / 36.;
        for (x, r, u, v, c) in [
            (0.73, 0.365, 0.97, 0.365, RUBBER),
            (0.97, 0.365, 1.012, 0.335, 0x222328),
            (1.012, 0.335, 1.013, 0.294, RUBBER),
            (1.013, 0.294, 1.02, 0.28, rim),
            (1.02, 0.28, 1.02, 0.254, INK),
            (1.02, 0.254, 1.02, 0.232, DARK),
            (1.02, 0.232, 1.02, 0., 0x4a4b51),
            (1.04, 0.069, 1.04, 0., INK),
        ] {
            b.face(
                [
                    point(x, r, a),
                    point(u, v, a),
                    point(u, v, d),
                    point(x, r, d),
                ],
                c,
                0.8 + 0.22 * a.sin(),
            );
        }
    }
    b.block(
        [s * 1.022, 0.37, z + 0.176],
        [0.008, 0.19, 0.069],
        if id == 2 { 0x0080ff } else { 0xdb291b },
    );
    for j in 0..count {
        let a = TAU * j as f32 / count as f32;
        for sign in [-1., 1.] {
            let v = |r, t: f32| point(1.034, r, a + sign * t);
            b.face(
                [v(0.046, 0.), v(0.06, 0.27), v(0.282, 0.18), v(0.282, 0.075)],
                rim,
                0.85 + 0.25 * a.cos(),
            );
        }
    }
}
fn ends(b: &mut Batch, id: usize, s: f32) {
    let front = |x, y, d| Vec3::new(s * x, y, -2.222 - d);
    let rear = |x, y, d| Vec3::new(s * x, y, 2.222 + d);

    let mut bar = |back: bool, x: f32, y: f32, u: f32, v: f32, thick: f32, d: f32, c: u32| {
        let f = |x, y| if back { rear(x, y, d) } else { front(x, y, d) };
        b.face(
            [f(x, y), f(u, v), f(u, v + thick), f(x, y + thick)],
            c,
            if c == LED || c == TAIL { 2.8 } else { 1. },
        );
    };
    bar(true, 0., 0.12, 0.84, 0.13, 0.22, 0.012, DARK);
    match id {
        0 => {
            bar(false, 0.021, 0.18, 0.358, 0.19, 0.53, 0.006, ALLOY);
            bar(false, 0.037, 0.2, 0.342, 0.21, 0.49, 0.012, DARK);
            for i in 0..7 {
                let y = 0.235 + i as f32 * 0.065;
                bar(false, 0.05, y, 0.327, y, 0.012, 0.017, 0x41444d);
            }
            bar(false, 0.43, 0.2, 0.79, 0.17, 0.2, 0.012, DARK);
            bar(false, 0.375, 0.55, 0.824, 0.61, 0.115, 0.011, INK);
            for x in [0.41, 0.6] {
                let y = 0.566 + (x - 0.41) * 0.14;
                bar(false, x, y + 0.047, x + 0.053, y, 0.025, 0.02, LED);
                bar(false, x + 0.053, y, x + 0.153, y + 0.026, 0.025, 0.02, LED);
            }
            bar(true, 0.34, 0.67, 0.875, 0.73, 0.108, 0.014, 0x550c17);
            bar(true, 0.35, 0.71, 0.855, 0.782, 0.034, 0.019, TAIL);
            bar(true, 0.69, 0.73, 0.855, 0.738, 0.02, 0.022, TAIL);
        }
        1 => {
            bar(false, 0.03, 0.135, 0.79, 0.135, 0.18, 0.008, DARK);
            bar(false, 0.26, 0.27, 0.43, 0.135, 0.05, 0.02, 0xcacdd2);
            bar(true, 0., 0.42, 0.91, 0.48, 0.265, 0.006, DARK);
            for x in [0.24, 0.45, 0.66] {
                bar(true, x, 0.574, x + 0.09, 0.59, 0.023, 0.018, TAIL);
                for dy in [-0.074, 0.074] {
                    bar(true, x + 0.09, 0.59, x + 0.2, 0.59 + dy, 0.022, 0.019, TAIL);
                }
            }
        }
        _ => {
            bar(false, 0., 0.14, 0.79, 0.17, 0.165, 0.008, DARK);
            bar(false, 0.34, 0.405, 0.8, 0.452, 0.09, 0.01, DARK);
            for i in 0..4 {
                let x = 0.375 + i as f32 * 0.102;
                bar(
                    false,
                    x,
                    0.4 + x * 0.1,
                    x + 0.071,
                    0.408 + x * 0.1,
                    0.049,
                    0.02,
                    LED,
                );
            }
            bar(true, 0., 0.33, 0.872, 0.36, 0.32, 0.008, DARK);
            bar(true, 0., 0.585, 0.875, 0.608, 0.036, 0.016, TAIL);
            for i in 0..14 {
                let v = |n: i32, r: f32| {
                    let a = 2.3 * n as f32 / 14.;
                    front(0.255 * r * a.sin(), 0.337 + 0.268 * r * a.cos(), 0.027)
                };
                b.face(
                    [v(i, 1.), v(i + 1, 1.), v(i + 1, 0.91), v(i, 0.91)],
                    ALLOY,
                    1.,
                );
                b.face(
                    [
                        v(i, 0.91),
                        v(i + 1, 0.91),
                        front(0., 0.18, 0.027),
                        front(0., 0.18, 0.027),
                    ],
                    DARK,
                    1.,
                );
            }
        }
    }
    if id == 1 {
        let lamp = |x: f32, t: f32| Vec3::new(s * x, 0.507 + t * 0.282, -2.235 + t * 0.432);
        b.face(
            [
                lamp(0.38, 0.),
                lamp(0.76, 0.),
                lamp(0.927, 1.),
                lamp(0.73, 0.89),
            ],
            DARK,
            1.,
        );
        for (x, t, u, v) in [
            (0.48, 0.06, 0.71, 0.37),
            (0.71, 0.37, 0.79, 0.82),
            (0.71, 0.37, 0.805, 0.23),
        ] {
            b.face(
                [
                    lamp(x, t) + Vec3::Y * 0.009,
                    lamp(u, v) + Vec3::Y * 0.009,
                    lamp(u + 0.043, v) + Vec3::Y * 0.009,
                    lamp(x + 0.043, t) + Vec3::Y * 0.009,
                ],
                LED,
                2.,
            );
        }
    }
    for x in if id == 1 { [0.07, 0.21] } else { [0.47, 0.655] } {
        for i in 0..16 {
            let f = |j: i32, r: f32| {
                let a = j as f32 * TAU / 16.;
                rear(x + r * a.cos(), 0.235 + r * a.sin(), 0.06)
            };
            b.face(
                [f(i, 0.067), f(i + 1, 0.067), f(i + 1, 0.052), f(i, 0.052)],
                ALLOY,
                0.8,
            );
        }
    }
}
pub(super) fn build(id: usize, paint: usize) -> Batch {
    let mut b = Batch::default();
    let color = [[0x086653, 0xffaf08, 0x1265d1][id], 0xe64221, 0xd7e1eb][paint];
    shell(&mut b, id, color);
    // Recessed plate surround and small race number on the rear.
    let y = [0.526, 0.386, 0.445][id];
    b.block([0., y, 2.24], [0.476, 0.129, 0.036], INK);
    b.block([0., y, 2.26], [0.43, 0.097, 0.008], 0xd0cec2);
    for i in -3..=3 {
        b.block(
            [i as f32 * 0.05, y, 2.267],
            [if i % 2 == 0 { 0.033 } else { 0.018 }, 0.055, 0.006],
            INK,
        );
    }
    if id == 2 {
        for j in -5..=5 {
            let x = j as f32 * 0.036;
            b.block([x, 0.32, -2.253], [0.008, 0.295, 0.006], 0x383949);
        }
        b.block([0., 0.512, -2.262], [0.113, 0.052, 0.011], RED);
    }
    if id == 0 {
        for j in 0..24 {
            let at = |i: i32, r: f32| {
                let a = i as f32 * TAU / 24.;
                Vec3::new(r * a.sin(), 0.765 + r * a.cos(), -2.243)
            };
            b.face(
                [
                    at(j, 0.052),
                    at(j + 1, 0.052),
                    at(j + 1, 0.039),
                    at(j, 0.039),
                ],
                INK,
                1.,
            );
            b.face(
                [at(j, 0.039), at(j + 1, 0.039), at(j, 0.), at(j, 0.)],
                if j / 6 % 2 == 0 { 0x2685cf } else { LED },
                1.,
            );
        }
    }
    b.block([0., 0.116, -2.187], [1.81, 0.046, 0.198], INK);
    b.block([0., 0.13, 2.16], [1.85, 0.065, 0.204], DARK);
    for i in -3..=3 {
        b.block([i as f32 * 0.125, 0.151, 2.221], [0.021, 0.153, 0.136], INK);
    }
    for s in [-1., 1.] {
        ends(&mut b, id, s);
        for z in [-AXLE, AXLE] {
            wheel(&mut b, s, z, id);
        }
        let y = [0.99, 0.88, 0.9][id];
        b.block([s * 0.974, y, -0.52], [0.238, 0.041, 0.071], DARK);
        b.block([s * 1.065, y + 0.034, -0.52], [0.179, 0.079, 0.14], color);
        b.block([s * 0.953, 0.137, 0.], [0.12, 0.073, 1.94], INK);
        if id == 0 {
            b.block([s * 0.974, 0.779, 0.41], [0.03, 0.038, 0.193], INK);
            b.block([s * 0.979, 0.59, -0.831], [0.051, 0.28, 0.082], DARK);
        } else if id == 1 {
            let p = |z, y| Vec3::new(s * (1.008 + 0.06 * z), y, z);
            b.face(
                [
                    p(-0.74, 0.22),
                    p(0.68, 0.742),
                    p(0.94, 0.732),
                    p(0.65, 0.23),
                ],
                DARK,
                1.,
            );
            b.face(
                [
                    p(-0.74, 0.22),
                    p(0.68, 0.742),
                    p(0.71, 0.762),
                    p(-0.72, 0.29),
                ],
                color,
                1.24,
            );
            b.block([s * 0.57, 1.02, 1.97], [0.042, 0.24, 0.182], INK);
        } else {
            let arc = |i: i32, r: f32| {
                let a = i as f32 / 28. * 3.55 - 1.6;
                Vec3::new(
                    s * (1.04 - 0.36 * a.sin().max(0.).powi(3)),
                    0.693 + r * a.sin(),
                    0.34 + r * 1.21 * a.cos(),
                )
            };
            for i in 0..28 {
                b.face(
                    [
                        arc(i, 0.505),
                        arc(i + 1, 0.505),
                        arc(i + 1, 0.55),
                        arc(i, 0.55),
                    ],
                    ALLOY,
                    1.,
                );
                b.face(
                    [
                        arc(i, 0.505),
                        arc(i + 1, 0.505),
                        Vec3::new(s * 0.98, 0.63, 0.29),
                        Vec3::new(s * 0.98, 0.63, 0.29),
                    ],
                    DARK,
                    1.,
                );
            }
        }
    }
    if id == 1 {
        b.block([0., 1.153, 1.99], [1.98, 0.05, 0.268], INK);
        for j in 0..6 {
            b.block(
                [0., 1.16 - j as f32 * 0.036, 0.74 + j as f32 * 0.159],
                [1.23, 0.042, 0.12],
                DARK,
            );
        }
    } else if id == 0 {
        b.block([0., 0.989, 2.148], [1.68, 0.048, 0.145], INK);
    }
    for i in 0..48 {
        let p = |n: i32| {
            let a = n as f32 * TAU / 48.;
            Vec3::new(1.26 * a.cos(), 0.016, 2.51 * a.sin())
        };
        let c = Vec3::Y * 0.016;
        b.face([p(i), p(i + 1), c, c], 0x18191c, 1.);
    }
    b
}
