//! Offline RGBE loader and split-sum GGX environment prefilter for mobile.
use glam::Vec3;
use std::{
    f32::consts::{PI, TAU},
    fs,
    io::BufReader,
    path::Path,
};
fn oct(x: usize, y: usize, n: usize) -> Vec3 {
    let p = (glam::Vec2::new(x as f32, y as f32) + 0.5) * (2. / n as f32) - 1.;
    let h = 1. - p.abs().element_sum();
    let q = p - p.signum() * (-h).max(0.);
    Vec3::new(q.x, h, q.y).normalize()
}
fn encode(v: Vec3, data: &mut Vec<u8>) {
    data.extend(
        v.to_array()
            .map(|c| (c.max(0.).sqrt() * 63.75).round() as u8),
    );
    data.push(255);
}
pub fn run(out: &Path) {
    let path = "../../public/dusk.hdr";
    println!("cargo:rerun-if-changed={path}");
    let hdr =
        image::codecs::hdr::HdrDecoder::new(BufReader::new(fs::File::open(path).unwrap())).unwrap();
    let meta = hdr.metadata();
    let (w, h) = (meta.width as usize, meta.height as usize);
    assert_eq!(w, 2 * h);
    let pixels: Vec<_> = hdr
        .read_image_hdr()
        .unwrap()
        .into_iter()
        .map(|c| Vec3::from(c.0))
        .collect();
    let lum = |v: Vec3| v.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    let (i, &peak) = pixels[..w * h / 2]
        .iter()
        .enumerate()
        .max_by(|a, b| lum(*a.1).total_cmp(&lum(*b.1)))
        .unwrap();
    let elev = PI * (0.5 - ((i / w) as f32 + 0.5) / h as f32);
    let sun = Vec3::new(
        0.072f32.atan().sin() * elev.cos(),
        elev.sin(),
        -0.072f32.atan().cos() * elev.cos(),
    );
    let offset = ((i % w) as f32 + 0.5) / w as f32 - 0.072f32.atan() / TAU;
    let tint = peak / peak.max_element();
    let mean = pixels[w * h / 4..w * h / 2]
        .iter()
        .map(|&v| lum(v).min(lum(peak) * 0.01))
        .sum::<f32>()
        / (w * h / 4) as f32;
    let exposure = 0.22 / mean;
    println!(
        "HDR peak {peak:?} tint {tint:?} elevation {} mean {mean}",
        elev.to_degrees()
    );
    fs::write(
        out.join("sun.rs"),
        format!(
            "pub const SUN:[f32;3]={:?};pub const TINT:[f32;3]={:?};",
            sun.to_array(),
            tint.to_array()
        ),
    )
    .unwrap();
    let lookup = |v: Vec3| {
        let x = ((v.x.atan2(-v.z) / TAU + offset).rem_euclid(1.) * w as f32) as usize % w;
        let y = ((v.y.clamp(-1., 1.).acos() / PI * h as f32) as usize).min(h - 1);
        pixels[y * w + x] * exposure
    };
    let mut sky = Vec::new();
    for y in 0..1024 {
        for x in 0..1024 {
            encode(lookup(oct(x, y, 1024)), &mut sky);
        }
    }
    fs::write(out.join("sky.bin"), sky).unwrap();
    let mut probes = Vec::new();
    for rough in [0.05f32, 0.34, 0.68, 1.] {
        let count = if rough < 0.1 { 16 } else { 64 };
        let mut kernel = Vec::new();
        for k in 0..count {
            let u = (k as f32 + 0.5) / count as f32;
            let phi = k as f32 * 2.399963;
            let z = if rough == 1. {
                (1. - u).sqrt()
            } else {
                2. * (1. - u) / (1. - u + rough.powi(4) * u) - 1.
            };
            if z <= 0. {
                continue;
            }
            let r = (1. - z * z).sqrt();
            kernel.push((
                Vec3::new(phi.cos() * r, phi.sin() * r, z),
                if rough == 1. { 1. } else { z },
            ));
        }
        for y in 0..256 {
            for x in 0..256 {
                let n = oct(x, y, 256);
                let (t, b) = n.any_orthonormal_pair();
                let mut sum = Vec3::ZERO;
                let mut weight = 0.;
                for &(v, a) in &kernel {
                    let ray = n * v.z + t * v.x + b * v.y;
                    sum += lookup(ray).min(Vec3::splat(if rough < 0.1 { 16. } else { 3. })) * a;
                    weight += a;
                }
                encode(sum / weight, &mut probes);
            }
        }
    }
    fs::write(out.join("probes.bin"), probes).unwrap();
}
