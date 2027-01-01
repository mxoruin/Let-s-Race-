//! Road-space rock cuts. Each run spans four streamed chunks.
use super::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

pub(crate) fn side(index: i32) -> Option<f32> {
    match index % 22 {
        14..=17 => Some(1.),
        7..=10 => Some(-1.),
        _ => None,
    }
}

fn ridge(x: f32, y: f32, period: i32) -> f32 {
    let sample = |i: i32, j: i32| {
        let mut n = (i.rem_euclid(period) as u32).wrapping_mul(0x9e3779b9)
            ^ (j.rem_euclid(period) as u32).wrapping_mul(0x85ebca6b);
        n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
        (n ^ (n >> 15)) as f32 / u32::MAX as f32
    };
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let smooth = |t: f32| t * t * (3. - 2. * t);
    let u = smooth(x - i as f32);
    let v = smooth(y - j as f32);
    let row = |k| sample(i, k) * (1. - u) + sample(i + 1, k) * u;
    1. - (2. * (row(j) * (1. - v) + row(j + 1) * v) - 1.).abs()
}

const ROWS: usize = 25;

// One ghost column on each end lets adjacent chunks use identical central differences.
pub(super) fn mesh(index: i32, side: f32, detail: usize) -> [Mesh; 3] {
    let cols = if detail == 2 { 256 } else { 128 };
    let mut grid = Vec::with_capacity((cols + 3) * ROWS);
    let local = match index % 22 {
        n @ 0..=3 => n,
        n @ 7..=10 => n - 7,
        n => n - 14,
    };
    for col in -1..=cols as i32 + 1 {
        let d = col as f32 * (game_core::CHUNK / cols as f32);
        let m = index as f32 * 128. + d;
        let t = local as f32 * 128. + d;
        let edge = (t.min(512. - t) / 26.).clamp(0., 1.);
        let crest = 12. + 5. * ridge(m / 18., 3.7, 4096) + 3. * ridge(m / 5., 8.4, 4096);
        let (x, z, yaw) = course(m, 0.);
        let lateral = Vec3::new(yaw.cos(), 0., -yaw.sin()) * side;
        for row in 0..ROWS {
            let v = row as f32 / (ROWS - 1) as f32;
            let h = v * crest;
            let u = m + 0.28 * h;
            let large = ridge(u / 7., h / 13., 4096);
            let medium = ridge(u / 2.6 + large * 0.55, h / 4.5, 4096);
            let fine = ridge(u / 1.1, h / 1.4 + medium * 0.3, 4096);
            let relief = 2.65 * large + 0.95 * medium + 0.38 * fine;
            let width = 16.5 + 0.23 * h + 5. * v.powi(8) - relief;
            let pos = Vec3::new(x, h - crest * (1. - edge) - 0.65, z) + lateral * width;
            grid.push((pos, [m / 5., v * 3.5], 0.48 + 0.12 * relief + 0.15 * fine));
        }
    }
    let mut b = Batch::default();
    let mut normals = Vec::new();
    let mut tangents = Vec::new();
    let mut uv = Vec::new();
    for c in 0..=cols {
        for r in 0..ROWS {
            let i = (c + 1) * ROWS + r;
            let (p, tex, shade) = grid[i];
            let along = grid[i + ROWS].0 - grid[i - ROWS].0;
            let up = grid[i + usize::from(r + 1 < ROWS)].0 - grid[i - usize::from(r > 0)].0;
            let n = along.cross(up).normalize_or_zero() * -side;
            normals.push(n.to_array());
            tangents.push(along.normalize().extend(-side).to_array());
            uv.push(tex);
            b.points.push(p.to_array());
            b.colors
                .push([0.38 * shade, 0.32 * shade, 0.29 * shade, 1.]);
            if c < cols && r + 1 < ROWS {
                let a = (c * ROWS + r) as u32;
                let d = a + ROWS as u32;
                b.indices.extend(if side > 0. {
                    [a, a + 1, d, d, a + 1, d + 1]
                } else {
                    [a, d, a + 1, d, d + 1, a + 1]
                });
            }
        }
    }
    let full = b
        .mesh()
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, tangents)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    // Keep full boundary columns shared between independently selected chunks.
    let coarse = |step: usize| {
        let mut faces = Vec::new();
        for col in (0..cols).step_by(step) {
            let left = if col == 0 { 1 } else { step };
            let right = if col + step == cols { 1 } else { step };
            let (mut l, mut r) = (0, 0);
            while l < ROWS - 1 || r < ROWS - 1 {
                let a = col * ROWS + l;
                let d = (col + step) * ROWS + r;
                let mut tri = if l < ROWS - 1 && (r == ROWS - 1 || l + left <= r + right) {
                    l += left;
                    [a, a + left, d]
                } else {
                    r += right;
                    [a, d + right, d]
                };
                if side < 0. {
                    tri.swap(1, 2);
                }
                faces.extend(tri.map(|v| v as u16));
            }
        }
        lod::subset(&full, faces)
    };
    let mid = coarse(2);
    let far = coarse(4);
    [full, mid, far].map(|m| indexing::mesh(m, "cliff"))
}

// Bake a seamless linear tangent-space map once. Thin valleys in the height
// field give opposite slopes on the two lips of each fissure.
pub(super) fn normal_map() -> Image {
    const N: usize = 256;
    let mut heights = vec![0.; N * N];
    for (i, h) in heights.iter_mut().enumerate() {
        let x = (i % N) as f32 / N as f32;
        let y = (i / N) as f32 / N as f32;
        let warp = ridge(x * 8., y * 8., 8);
        let seam = ridge(x * 9. + warp * 0.24, y * 9., 9);
        *h = -2.4 * ((seam - 0.92) / 0.08).max(0.).powi(2) + 0.4 * ridge(x * 53., y * 53., 53);
    }
    let mut bytes = Vec::with_capacity(N * N * 4);
    for y in 0..N {
        for x in 0..N {
            let sample = |x: usize, y: usize| heights[(y % N) * N + x % N];
            let n = Vec3::new(
                sample(x + N - 1, y) - sample(x + 1, y),
                sample(x, y + N - 1) - sample(x, y + 1),
                2.,
            )
            .normalize();
            bytes.extend(n.to_array().map(|v| ((v + 1.) * 127.5) as u8));
            bytes.push(255);
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: N as u32,
            height: N as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        bytes,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
        address_mode_u: bevy::image::ImageAddressMode::Repeat,
        address_mode_v: bevy::image::ImageAddressMode::Repeat,
        ..bevy::image::ImageSamplerDescriptor::linear()
    });
    image
}
