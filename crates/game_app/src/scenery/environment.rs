//! Two world-aligned octahedral reflection probes, each with a sharp and
//! a rough lobe. Bake once at startup instead of rendering six cameras.
use super::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
const N: usize = 256;

fn direction(x: usize, y: usize) -> Vec3 {
    let p = (Vec2::new(x as f32, y as f32) + 0.5) * (2. / N as f32) - 1.;
    let h = 1. - p.abs().element_sum();
    let q = p - p.signum() * (-h).max(0.);
    Vec3::new(q.x, h, q.y).normalize()
}

fn radiance(v: Vec3, outside: bool) -> Vec3 {
    let warm = Vec3::new(1., 0.62, 0.32);
    let cool = Vec3::new(0.78, 0.89, 1.);
    if v.y < -0.08 {
        return Vec3::splat(0.06);
    }
    if outside {
        let az = v.x * 19. + v.z * 11.;
        let trees = 0.12 + 0.07 * az.sin() + 0.055 * (az * 3.7).sin();
        let sun = Vec3::new(0.072, 0.118, -1.).normalize();
        let glow = (v.dot(sun) - 1.) * 85.;
        let mut sky = cool * (0.95 - 0.64 * v.y) + warm * (0.45 + 5. * glow.exp());
        if v.y < trees {
            sky *= 0.12;
        }
        // Breaks in the canopy and streaks of sunset cloud.
        let band = (v.y - 0.51 - 0.13 * v.x + 0.06 * (v.z * 6.).sin()).abs();
        sky + warm * (1. - (band * 27.).min(1.)) * 2.4 + warm * (glow * 22.).exp() * 11.
    } else {
        let mut room = Vec3::splat(0.11 + 0.13 * v.y);
        if v.y > 0.1 {
            let x = v.x / v.y;
            let z = v.z / v.y;
            let gap = ((x.abs() - 0.52).abs()).min((x.abs() - 1.6).abs());
            if z.abs() < 2.8 && gap < 0.064 {
                room += cool * 9.;
            }
            if (z + 0.78).abs() < 0.052 && x.abs() < 1.65 {
                room += warm * 6.;
            }
        }
        if v.x.abs() > 0.58 && (v.y - 0.23).abs() < 0.095 {
            room += cool * 3.5;
        }
        room
    }
}

pub(super) fn atlas() -> Image {
    let mut bytes = Vec::with_capacity(N * N * 16);
    for outside in [false, true] {
        let mut sharp = Vec::with_capacity(N * N);
        for y in 0..N {
            for x in 0..N {
                sharp.push(radiance(direction(x, y), outside));
            }
        }
        let mut rough = sharp.clone();
        // Separable running box filter, repeated for a broad base-paint response.
        let mut temp = vec![Vec3::ZERO; N * N];
        for _ in 0..2 {
            for axis in 0..2 {
                for row in 0..N {
                    let idx = |i: i32| {
                        let i = i.clamp(0, N as i32 - 1) as usize;
                        if axis == 0 {
                            row * N + i
                        } else {
                            i * N + row
                        }
                    };
                    let mut sum = Vec3::ZERO;
                    for j in -9..=9 {
                        sum += rough[idx(j)];
                    }
                    for i in 0..N as i32 {
                        temp[idx(i)] = sum / 19.;
                        sum += rough[idx(i + 10)] - rough[idx(i - 9)];
                    }
                }
                std::mem::swap(&mut rough, &mut temp);
            }
        }
        for row in 0..N {
            for source in [&sharp, &rough] {
                for v in &source[row * N..(row + 1) * N] {
                    // RGB square-root encoding keeps bright light strips in an RGBA8 atlas.
                    bytes.extend(
                        v.to_array()
                            .map(|c| (c.max(0.).sqrt() * 63.75).round() as u8),
                    );
                    bytes.push(255);
                }
            }
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: (2 * N) as u32,
            height: (2 * N) as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        bytes,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler =
        bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor::linear());
    image
}
