use super::*;
use bevy::render::{
    render_asset::RenderAssetUsages,
    render_resource::{Extent3d, TextureDimension, TextureFormat},
};
pub fn index(p: Part) -> Option<usize> {
    Some(match p {
        Wheel => 0,
        Gas => 1,
        Brake => 2,
        Hand => 3,
        Camera => 4,
        Pause => 5,
        Map => 6,
        Left => 7,
        Right => 8,
        _ => return None,
    })
}
pub fn map_point(m: f32) -> Vec2 {
    static BOUNDS: std::sync::OnceLock<(Vec2, Vec2)> = std::sync::OnceLock::new();
    let point = |d| {
        let (x, z, _) = course(d, 0.);
        Vec2::new(-z, x)
    };
    let (lo, hi) = *BOUNDS.get_or_init(|| {
        let mut lo = Vec2::ZERO;
        let mut hi = lo;
        for i in 0..1024 {
            let v = point(i as f32 * LENGTH / 1024.);
            lo = lo.min(v);
            hi = hi.max(v);
        }
        (lo, hi)
    });
    Vec2::splat(0.14) + (point(m) - lo) / (hi - lo) * 0.72
}
pub fn atlas(images: &mut Assets<Image>) -> Handle<Image> {
    let mut pixels = vec![0u8; 384 * 384 * 4];
    for tile in 0..9 {
        for j in 0..128 {
            for i in 0..128 {
                let x = (i as f32 - 63.5) / 64.;
                let y = (j as f32 - 63.5) / 64.;
                let a = x.abs();
                let b = y.abs();
                let r = x.hypot(y);
                let alpha = match tile {
                    0 if (0.826..0.95).contains(&r)
                        || r < 0.24
                        || r < 0.84 && ((y - a * 0.15).abs() < 0.065 || a < 0.075 && y > 0.) =>
                    {
                        255
                    }
                    0 if r < 0.96 => 58,
                    1 | 2
                        if a < 0.52
                            && b < 0.73
                            && (a > 0.46
                                || b > 0.68
                                || a < 0.38
                                    && b < 0.55
                                    && if tile == 1 {
                                        ((x + 1.) * 12.).cos() > 0.35
                                    } else {
                                        (y * 20.).cos() > 0.1
                                    }) =>
                    {
                        255
                    }
                    3 if (r > 0.42 && r < 0.51)
                        || (r > 0.62 && r < 0.71 && a > 0.46)
                        || (a < 0.055 && (y < 0.07 || y > 0.14) && b < 0.28) =>
                    {
                        255
                    }
                    4 if (a < 0.7 && b < 0.46 && (a > 0.62 || b > 0.38))
                        || (r > 0.20 && r < 0.29)
                        || (a < 0.32 && y < -0.39 && y > -0.59) =>
                    {
                        255
                    }
                    5 if a > 0.09 && a < 0.31 && b < 0.47 => 255,
                    7 | 8
                        if b < 0.39
                            && ((if tile == 7 { x } else { -x }) - b + 0.19).abs() < 0.09 =>
                    {
                        255
                    }
                    _ => 0,
                };
                let at = 4 * ((tile / 3 * 128 + j) * 384 + tile % 3 * 128 + i);
                let rgba = match tile {
                    0 if y < -0.8 && a < 0.042 && r < 0.96 => GOLD.to_srgba().to_u8_array(),
                    0 if (0.83..0.94).contains(&r) => [45, 49, 54, 243],
                    0 if r < 0.21 => {
                        if (a + y * 0.42).abs() < 0.042 && b < 0.125 {
                            GOLD.to_srgba().to_u8_array()
                        } else {
                            [24, 26, 32, 255]
                        }
                    }
                    0 if alpha == 58 => BLACK.with_alpha(104. / 255.).to_srgba().to_u8_array(),
                    0 if alpha > 0 => [206, 206, 200, 255],
                    _ => [255, 255, 255, alpha],
                };
                pixels[at..at + 4].copy_from_slice(&rgba);
            }
        }
    }
    for n in 0..2048 {
        let v = map_point(n as f32 * LENGTH / 2048.) * 128.;
        for y in -3..=3 {
            for x in -2..=2 {
                if x * x * 3 + y * y > 10 {
                    continue;
                }
                let at = 4 * ((256 + (v.y as i32 + y) as usize) * 384 + (v.x as i32 + x) as usize);
                pixels[at..at + 4].copy_from_slice(&[255, 255, 255, 206]);
            }
        }
    }
    images.add(Image::new(
        Extent3d {
            width: 384,
            height: 384,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    ))
}
