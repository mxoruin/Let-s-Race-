//! Offline, periodic height fields. All distances in metres.
// Brick module 220 x 75 mm including a 10 mm joint, paving module 400 mm.
const N: usize = 256;
const SCALE: [(f32, f32); 7] = [
    (1.76, 1.2),
    (2.4, 2.4),
    (1., 1.),
    (2., 2.),
    (2., 2.),
    (1.6, 1.6),
    (0.5, 0.5),
];
fn hash(x: i32, y: i32) -> f32 {
    let mut v = (x as u32).wrapping_mul(0x9e3779b9) ^ (y as u32).wrapping_mul(0x85ebca6b);
    v = (v ^ (v >> 16)).wrapping_mul(0x7feb352d);
    v = (v ^ (v >> 15)).wrapping_mul(0x846ca68b);
    (v ^ (v >> 16)) as f32 / u32::MAX as f32
}
fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn noise(u: f32, v: f32, n: i32) -> f32 {
    let x = u * n as f32;
    let y = v * n as f32;
    let a = x.floor() as i32;
    let b = y.floor() as i32;
    let f = |i: i32, j: i32| hash((a + i).rem_euclid(n), (b + j).rem_euclid(n));
    let t = smooth(x - a as f32);
    let s = smooth(y - b as f32);
    ((1. - t) * f(0, 0) + t * f(1, 0)) * (1. - s) + ((1. - t) * f(0, 1) + t * f(1, 1)) * s
}
fn edge(t: f32) -> f32 {
    (t - t.round()).abs()
}
fn height(k: usize, u: f32, v: f32) -> f32 {
    let grain = noise(u, v, 241) - 0.5;
    let pores = noise(u, v, 70) - 0.5;
    let cloud = noise(u, v, 6) - 0.5;
    // Broken fault lines rather than closed contours of a noise field.
    let bend = cloud * 0.19 + (noise(u, v, 23) - 0.5) * 0.041 + pores * 0.014;
    let fault = edge(u + v + bend).min(edge(v - u + 0.38 - bend) * 1.5);
    let crack = (1. - smooth(fault * 108.)) * smooth((noise(u, v, 4) - 0.39) * 4.);
    let scratch = (1. - smooth(edge(v * 11. + u * 2. + cloud * 0.2) * 24.))
        * smooth((noise(u, v, 12) - 0.57) * 6.);
    match k {
        0 => {
            let row = (v * 16.).floor() as i32;
            let col = u * 8. + 0.5 * (row & 1) as f32;
            let joint = (edge(col) * 0.22).min(edge(v * 16.) * 0.075);
            let face = smooth((joint - 0.002 + pores * 0.002) / 0.006);
            let block = hash((col.floor() as i32).rem_euclid(8), row.rem_euclid(16));
            face * (0.78 + 0.19 * block) + grain * 0.09 + pores * 0.066
        }
        1 => {
            0.62 + 0.16 * cloud + 0.17 * grain + 0.16 * pores
                - 0.38 * crack * smooth(cloud * 3. + 0.5)
        }
        2 => 0.78 + grain * 0.055 + pores * 0.05 + cloud * 0.08 - scratch * 0.55,
        3 => 0.56 + grain * 0.58 + pores * 0.25 + cloud * 0.13 - crack * 0.35,
        4 => 0.78 + cloud * 0.12 + pores * 0.023 - scratch * 0.09,
        5 => {
            0.1 + 0.7 * smooth((edge(u * 4.).min(edge(v * 4.)) * 0.4 - 0.002) / 0.009)
                + grain * 0.09
                + pores * 0.12
                + cloud * 0.09
        }
        _ => 0.8 + grain * 0.04 + pores * 0.02 + cloud * 0.03 - scratch * 0.7,
    }
    .clamp(0., 1.)
}
fn byte(x: f32) -> u8 {
    (255. * x.clamp(0., 1.)).round() as u8
}
fn mips(mut data: Vec<[u8; 4]>, out: &mut Vec<u8>) {
    let mut n = N;
    loop {
        out.extend(data.iter().flatten().copied());
        if n == 1 {
            break;
        }
        let mut next = Vec::with_capacity(n * n / 4);
        for y in (0..n).step_by(2) {
            for x in (0..n).step_by(2) {
                let i = y * n + x;
                next.push(std::array::from_fn(|c| {
                    (([i, i + 1, i + n, i + n + 1]
                        .iter()
                        .map(|&j| data[j][c] as u16)
                        .sum::<u16>()
                        + 2)
                        / 4) as u8
                }));
            }
        }
        n /= 2;
        data = next;
    }
}
pub fn bake() -> Vec<u8> {
    let mut out = Vec::new();
    let mut course = Vec::new();
    let mut city = Vec::new();
    for (k, (w, h)) in SCALE.into_iter().enumerate() {
        let field: Vec<_> = (0..N * N)
            .map(|i| height(k, (i % N) as f32 / N as f32, (i / N) as f32 / N as f32))
            .collect();
        let mut color = Vec::new();
        let mut surface = Vec::new();
        for y in 0..N {
            for x in 0..N {
                let sample = |i: usize, j: usize| field[((y + j) % N) * N + (x + i) % N];
                let a = sample(0, 0);
                let depth = [0.009, 0.004, 0.0007, 0.0035, 0.00025, 0.009, 0.00028][k];
                let dx = (sample(N - 1, 0) - sample(1, 0)) * depth * N as f32 / (2. * w);
                let dy = (sample(0, N - 1) - sample(0, 1)) * depth * N as f32 / (2. * h);
                let len = (1. + dx * dx + dy * dy).sqrt();
                let cavity = ((sample(2, 0) + sample(N - 2, 0) + sample(0, 2) + sample(0, N - 2))
                    * 0.25
                    - a)
                    .max(0.);
                let ao = (1. - cavity * 0.9 - (0.52 - a).max(0.) * 0.45).max(0.38);
                let rough = [0.91, 0.89, 0.56, 0.95, 0.18, 0.92, 0.45][k]
                    - a * [0.17, 0.18, 0.28, 0.21, 0.14, 0.19, 0.16][k]
                    + cavity * 0.2;
                let rgb = match k {
                    0 => [0.19 + 0.21 * a, 0.17 - 0.044 * a, 0.15 - 0.081 * a],
                    1 | 5 => [0.186 + 0.16 * a, 0.185 + 0.156 * a, 0.18 + 0.15 * a],
                    3 => [0.05 + 0.043 * a, 0.051 + 0.045 * a, 0.054 + 0.046 * a],
                    4 => [0.025 + 0.025 * a, 0.048 + 0.037 * a, 0.075 + 0.049 * a],
                    _ => [0.42 + 0.34 * a; 3],
                };
                color.push([byte(rgb[0]), byte(rgb[1]), byte(rgb[2]), byte(a)]);
                surface.push([
                    byte(0.5 + 0.5 * dx / len),
                    byte(0.5 + 0.5 * dy / len),
                    byte(rough),
                    byte(ao),
                ]);
            }
        }
        // Course layers 14..18 share the original normal, height and AO mip chains.
        if k != 6 {
            mips(
                color
                    .iter()
                    .zip(&surface)
                    .map(|(c, d)| [d[0], d[1], c[3], d[3]])
                    .collect(),
                if k == 0 || k == 4 {
                    &mut city
                } else {
                    &mut course
                },
            );
        }
        mips(color, &mut out);
        mips(surface, &mut out);
    }
    out.extend(course);
    out.extend(city);
    out
}
#[test]
fn periodic_and_scaled() {
    for k in 0..7 {
        for i in 0..64 {
            let x = i as f32 / 64.;
            assert!((height(k, x, 0.) - height(k, x, 1.)).abs() < 0.0001);
            assert!((height(k, 0., x) - height(k, 1., x)).abs() < 0.0001);
        }
    }
    let door = 2.1_f32;
    assert!((SCALE[0].0 / 8. - 0.01 - 0.21).abs() < 1e-6);
    assert!((door / (SCALE[0].1 / 16.) - 28.).abs() < 1e-5);
    assert!((door / (SCALE[5].0 / 4.) - 5.25).abs() < 1e-5);
    let data = bake();
    assert_eq!(data.len(), 20 * 4 * (4 * N * N - 1) / 3);
    for layer in 0..7 {
        for p in data[layer * 2 * data.len() / 20..][..N * N * 4].chunks_exact(4) {
            assert!(p[..3].iter().all(|&v| v <= 204));
            if layer == 3 {
                assert!(p[..3].iter().all(|&v| (13..=26).contains(&v)));
            }
        }
    }
}

#[test]
fn course_channels_match_all_mips() {
    let data = bake();
    let stride = data.len() / 20;
    for (i, k) in [1, 2, 3, 5, 0, 4].into_iter().enumerate() {
        for j in (0..stride).step_by(4) {
            let c = 2 * k * stride + j;
            let d = c + stride;
            let p = (14 + i) * stride + j;
            assert_eq!(
                data[p..p + 4],
                [data[d], data[d + 1], data[c + 3], data[d + 3]]
            );
        }
    }
}
