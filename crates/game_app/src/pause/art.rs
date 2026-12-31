use super::*;
use bevy::render::{
    render_asset::RenderAssetUsages,
    render_resource::{Extent3d, TextureDimension, TextureFormat},
};
pub fn texture(images: &mut Assets<Image>, kind: usize) -> ImageNode {
    let (w, h) = match kind {
        4 | 5 => (256, 1),
        6 => (128, 32),
        _ => (64, 64),
    };
    let mut data = Vec::with_capacity(w * h * 4);
    for j in 0..h {
        for i in 0..w {
            let u = (i as f32 + 0.5) / w as f32;
            let v = (j as f32 + 0.5) / h as f32;
            let x = 24. * u;
            let y = 24. * v;
            let radius = (x - 12.).hypot(y - 12.);
            let alpha = match kind {
                0 => {
                    if x >= 8. && (y - 12.).abs() < (19. - x) * 0.64 {
                        1.
                    } else {
                        0.
                    }
                }
                1 => {
                    if ((radius - 8.).abs() < 0.95 && !(x < 8. && y > 11. && y < 17.))
                        || ((x - 4.).abs() < 0.95 && (4.0..12.).contains(&y))
                        || ((y - 11.).abs() < 0.95 && (3.0..11.).contains(&x))
                    {
                        1.
                    } else {
                        0.
                    }
                }
                2 => {
                    if [(9., 6.), (15., 12.), (8., 18.)].iter().any(|&(a, b)| {
                        let d = (x - a).hypot(y - b);
                        (d - 2.).abs() < 0.9
                            || d > 2. && (y - b).abs() < 0.9 && (3.0..21.).contains(&x)
                    }) {
                        1.
                    } else {
                        0.
                    }
                }
                3 => {
                    if ((x - 5.).abs() < 1. && (3.0..21.).contains(&y))
                        || ((4.0..12.).contains(&x) && ((y - 12.).abs() - 8.).abs() < 1.)
                        || ((10.0..22.).contains(&x) && (y - 12.).abs() < 1.)
                        || (x >= 16. && ((y - 12.).abs() + x - 21.).abs() < 1.2)
                    {
                        1.
                    } else {
                        0.
                    }
                }
                4 => {
                    let stops = [
                        (0., 251.),
                        (0.22, 240.),
                        (0.42, 192.),
                        (0.72, 85.),
                        (1., 102.),
                    ];
                    let pair = stops.windows(2).find(|p| u <= p[1].0).unwrap();
                    let [(a, b), (c, d)] = [pair[0], pair[1]];
                    (b + (d - b) * (u - a) / (c - a)) / 255.
                }
                5 => (1. - u / 0.9).max(0.),
                6 => (1. - (u + v * 0.08 - 0.54).abs() * 5.).max(0.),
                _ => unreachable!(),
            };
            data.extend([255, 255, 255, (alpha * 255.) as u8]);
        }
    }
    ImageNode::new(images.add(Image::new(
        Extent3d {
            width: w as u32,
            height: h as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )))
}
