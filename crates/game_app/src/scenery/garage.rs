use super::*;
const STEEL: u32 = 0x34383e;
const BRASS: u32 = crate::theme::GOLD_RGB;

pub(super) fn build(props: &mut Props) -> Batch {
    let mut m = Batch::default();
    // Subtle pools of light on a scored concrete slab.
    for i in -16..16 {
        for j in -16..16 {
            let x = i as f32 * 0.5;
            let z = j as f32 * 0.5;
            let p = Vec3::new(x, 0., z);
            let dx = Vec3::X * 0.5;
            let dz = Vec3::Z * 0.5;
            let light = 0.22
                + 0.9 * (-0.047 * (x * x + z * z)).exp()
                + 0.035 * ((17 * i + 31 * j) as f32).sin();
            m.face([p, p + dx, p + dx + dz, p + dz], 0x99928a, light);
        }
    }
    props.block([0., 5., 0.], [16., 0.2, 16.], STEEL);
    for i in -4..=4 {
        let x = i as f32 * 1.9;
        props.block([x, 0.001, 0.], [0.012, 0.001, 16.], 0x555458);
        props.block([0., 0.001, x], [16., 0.001, 0.012], 0x555458);
        props.block([x, 4.6, 0.], [0.18, 0.45, 16.], INK);
        props.block([x, 4.35, 0.], [0.09, 0.05, 12.], WHITE);
    }
    for s in [-1., 1.] {
        props.block([s * 2.35, 0.004, 0.], [0.08, 0.004, 6.6], WHITE);
        props.block([0., 0.004, s * 3.3], [4.78, 0.004, 0.08], WHITE);
        for i in -5..=5 {
            props.block(
                [i as f32 * 0.37, 0.005, s * 3.52],
                [0.23, 0.003, 0.15],
                BRASS,
            );
        }
    }
    for wall in 0..4 {
        let mut panel = |x: f32, y: f32, z: f32, w: f32, h: f32, d: f32, color: u32| {
            let z = z - 7.9;
            let (pos, dims) = match wall {
                0 => ([x, y, z], [w, h, d]),
                1 => ([-z, y, x], [d, h, w]),
                2 => ([-x, y, -z], [w, h, d]),
                _ => ([z, y, -x], [d, h, w]),
            };
            props.block(pos, dims, color);
        };
        panel(0., 2.5, 0., 16., 5., 0.15, 0x897e70);
        panel(0., 0.48, 0.1, 16., 0.96, 0.13, STEEL);
        panel(0., 1.02, 0.18, 16., 0.07, 0.06, BRASS);
        for i in -2..=2 {
            let x = i as f32 * 3.7;
            panel(x, 2.4, 0.23, 0.28, 4.8, 0.43, STEEL);
            panel(x, 1.8, 0.46, 0.06, 3.35, 0.04, WHITE);
        }
        for x in [-5.55, 5.55] {
            panel(x, 1.9, 0.24, 3.31, 3.8, 0.16, INK);
            for j in 0..17 {
                panel(
                    x,
                    0.13 + j as f32 * 0.215,
                    0.34,
                    3.19,
                    0.196,
                    0.05,
                    0x52575d,
                );
            }
        }
        panel(-1.85, 2.34, 0.2, 3.17, 2.6, 0.18, INK);
        panel(
            -1.85,
            2.34,
            0.32,
            2.9,
            2.38,
            0.08,
            if wall % 2 == 0 { 0xa23e24 } else { 0x336271 },
        );
        for i in 0..3 {
            for j in 0..28 {
                panel(
                    -2.87 + i as f32 * 0.63 + j as f32 * 0.027,
                    1.52 + j as f32 * 0.059,
                    0.39,
                    0.39,
                    0.061,
                    0.02,
                    if i == 2 { BRASS } else { WHITE },
                );
            }
        }
        panel(1.86, 1.9, 0.4, 3.16, 3.8, 0.46, INK);
        for i in 0..4 {
            let y = i as f32 * 0.83;
            panel(1.86, y + 0.14, 0.75, 3.14, 0.085, 0.67, 0x707582);
            for j in 0..6 {
                panel(
                    0.61 + j as f32 * 0.49,
                    y + 0.49,
                    0.74,
                    0.38,
                    0.61,
                    0.6,
                    if (i + j) % 5 == 0 { 0x91251c } else { 0x343439 },
                );
            }
        }
        panel(-2.65, 0.51, 0.91, 1.46, 1.02, 0.75, 0xae3027);
        for j in 0..5 {
            panel(
                -2.65,
                0.21 + j as f32 * 0.16,
                1.31,
                1.3,
                0.028,
                0.04,
                0xcacccd,
            );
        }
        panel(0., 4.02, 0.41, 13.8, 0.12, 0.18, WHITE);
    }
    m
}
