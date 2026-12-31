//! Build-time HDR maps plus the garage's local strip-light probe.
include!(concat!(env!("OUT_DIR"), "/sun.rs"));
use super::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
const N: usize = 256;

fn direction(x: usize, y: usize) -> Vec3 {
    let p = (Vec2::new(x as f32, y as f32) + 0.5) * (2. / N as f32) - 1.;
    let h = 1. - p.abs().element_sum();
    let q = p - p.signum() * (-h).max(0.);
    Vec3::new(q.x, h, q.y).normalize()
}

fn radiance(v: Vec3) -> Vec3 {
    let warm = Vec3::new(1., 0.62, 0.32);
    let cool = Vec3::new(0.78, 0.89, 1.);
    if v.y < -0.08 {
        return Vec3::splat(0.06);
    }
    {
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
    {
        let mut sharp = Vec::with_capacity(N * N);
        for y in 0..N {
            for x in 0..N {
                sharp.push(radiance(direction(x, y)));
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
            height: N as u32,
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
// Match the bilinear centre sample of the diffuse slice at oct_uv(+Y).
pub fn road_ambient() -> Vec4 {
    let bytes = include_bytes!(concat!(env!("OUT_DIR"), "/probes.bin"));
    let mut c = Vec3::ZERO;
    for y in [895, 896] {
        for x in [127, 128] {
            let i = (y * 256 + x) * 4;
            c += Vec3::new(bytes[i] as f32, bytes[i + 1] as f32, bytes[i + 2] as f32);
        }
    }
    c /= 4. * 255.;
    (c * c * 16.).extend(0.)
}

pub(super) fn baked(bytes: &[u8], width: u32) -> Image {
    let mut image = Image::new(
        Extent3d {
            width,
            height: 1024,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        bytes.to_vec(),
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler =
        bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor::linear());
    image
}

fn lookup(width: u32, height: u32, sample: impl Fn(u32, u32) -> f32) -> Image {
    let bytes = (0..width * height)
        .map(|i| (sample(i % width, i / width) * 255.).round() as u8)
        .collect();
    let mut image = Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        bytes,
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = bevy::image::ImageSampler::linear();
    image
}

// One screen-height of falling streaks. Wrapping at both edges keeps the
// diagonal motion continuous even on ultrawide displays.
pub fn rain() -> Image {
    let mut pixels = vec![0u8; 1024 * 512];
    let mut seed = 37591u32;
    for _ in 0..340 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let x = (seed >> 22) as usize;
        let y = ((seed >> 13) & 511) as usize;
        let len = 4 + (seed & 3) as i32;
        for dy in -len..=len {
            for dx in -1i32..=1 {
                let i = ((y as i32 + dy) & 511) as usize * 1024 + ((x as i32 + dx) & 1023) as usize;
                let t = dy.abs() as f32 / len as f32;
                let strength = if dx == 0 { 255. } else { 72. };
                pixels[i] = pixels[i].max((strength * (1. - t * t * (3. - 2. * t))) as u8);
            }
        }
    }
    Image::new(
        Extent3d {
            width: 1024,
            height: 512,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    )
}

pub fn lattice() -> Image {
    use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
    let mut image = lookup(512, 512, |x, y| {
        crate::audio::hash(Vec2::new(x as f32, y as f32))
    });
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

// Ground section of the twin cones. Square-root encoding preserves dim tails.
pub fn beam_ground() -> Image {
    lookup(256, 512, |x, y| {
        let d = y as f32 * 43. / 511.;
        let spread = 0.36 + d * 0.24;
        let lateral = x as f32 * (0.72 + spread * 3.) / 255.;
        let cone = |s: f32| (-1.6 * ((lateral - s) / spread).powi(2)).exp();
        let dy = (-0.58 + d * 0.044) / (0.17 + d * 0.095);
        let t = ((d - 24.) / 19.).clamp(0., 1.);
        ((cone(0.72) + cone(-0.72)) * (-dy * dy).exp() * (1. - t * t * (3. - 2. * t))
            / (2. + d * d * 0.008))
            .sqrt()
    })
}
