//! Convert embedded GLB scenes to one indexed mobile mesh on a worker thread.
//! Base colours are sampled at vertices. No external URI is resolved.
use glam::{Mat4, Vec3};
use std::{collections::HashMap, io::Cursor, path::Path};
#[derive(Default)]
pub struct Model {
    pub race: Option<Box<Model>>,
    pub points: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
    pub paint: Vec<(usize, f32)>,
}
fn texture(source: gltf::Image, blob: &[u8]) -> Option<image::RgbaImage> {
    let gltf::image::Source::View { view, .. } = source.source() else {
        return None;
    };
    let bytes = blob.get(view.offset()..view.offset().checked_add(view.length())?)?;
    let mut reader = image::io::Reader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::io::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 << 20);
    reader.limits(limits);
    let decoded = reader.decode().ok()?;
    Some(if decoded.width().max(decoded.height()) > 768 {
        decoded.thumbnail(768, 768).into_rgba8()
    } else {
        decoded.into_rgba8()
    })
}
pub fn load(path: &Path, id: &str) -> Option<Model> {
    if path.metadata().ok()?.len() > 128 << 20 {
        return None;
    }
    let file = gltf::Gltf::open(path).ok()?;
    let blob = file.blob.as_deref()?;
    if file.buffers().len() != 1 || file.images().len() > 64 {
        return None;
    }
    let scene = file.default_scene().or_else(|| file.scenes().next())?;
    let mut stack: Vec<_> = scene.nodes().map(|n| (n, Mat4::IDENTITY)).collect();
    let mut batches = Vec::new();
    let mut visited = 0;
    let mut count = 0;
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = -lo;
    let turn = if matches!(id, "bmw_m4" | "bugatti_divo") {
        Mat4::from_scale(Vec3::new(-1., 1., -1.))
    } else {
        Mat4::IDENTITY
    };
    while let Some((node, parent)) = stack.pop() {
        visited += 1;
        if visited > 16384 {
            return None;
        }
        let transform = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        stack.extend(node.children().map(|child| (child, transform)));
        let Some(mesh) = node.mesh() else { continue };
        for primitive in mesh.primitives() {
            if primitive.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }
            let matrix = turn * transform;
            let reader = primitive.reader(|_| Some(blob));
            let points = reader.read_positions()?;
            count += points.len();
            if count > 1_500_000 {
                return None;
            }
            for p in points {
                let v = matrix.transform_point3(p.into());
                if !v.is_finite() {
                    return None;
                }
                lo = lo.min(v);
                hi = hi.max(v);
            }
            batches.push((primitive, matrix));
        }
    }
    let size = hi - lo;
    if !size.is_finite() || size.min_element() <= 0. {
        return None;
    }
    let center = Vec3::new((hi.x + lo.x) * 0.5, lo.y, (hi.z + lo.z) * 0.5);
    let scale = (4.48 / size.z).min(2.22 / size.x).min(1.55 / size.y);
    let mut out = Model::default();
    let mut race = Model::default();
    let mut coarse = HashMap::new();
    let mut textures = HashMap::new();
    let mut used = 0usize;
    let mut cells = HashMap::new();
    for (primitive, matrix) in batches {
        let mat = primitive.material();
        let pbr = mat.pbr_metallic_roughness();
        let name = mat.name().unwrap_or("").to_ascii_lowercase();
        // Use the body material only. Countach Material.003 is detail geometry.
        let paint = match id {
            "bmw_m4" => name == "bbmw_m4competitiong82tnr0_2021painttnr_material_004",
            "bugatti_divo" => name == "bbugatti_divo_2019paint_material1",
            "lamborghini_countach" => name == "material.012",
            _ => false,
        };
        let glass = matches!(mat.alpha_mode(), gltf::material::AlphaMode::Blend)
            && pbr.base_color_factor()[3] < 0.6
            && !name.contains("red");
        let mut base = Vec3::from_slice(&pbr.base_color_factor());
        if glass {
            base = Vec3::new(0.012, 0.023, 0.044);
        }
        let reader = primitive.reader(|_| Some(blob));
        let mut normals = reader.read_normals();
        let normal_matrix = matrix.inverse().transpose();
        let info = pbr.base_color_texture();
        let mut uv = info
            .as_ref()
            .and_then(|t| reader.read_tex_coords(t.tex_coord()))
            .map(|t| t.into_f32());
        let bitmap = if let Some(info) = info {
            let source = info.texture().source();
            let key = source.index();
            if !textures.contains_key(&key) {
                if used > 48 << 20 {
                    return None;
                }
                let tex = texture(source, blob)?;
                used += tex.len();
                textures.insert(key, tex);
            }
            textures.get(&key)
        } else {
            None
        };
        // Preserve material boundaries and paint masks in the chase-camera mesh.
        coarse.clear();
        let base_vertex = out.points.len();
        let mut remap = Vec::new();
        let mut map = Vec::new();
        cells.clear();
        for raw in reader.read_positions()? {
            let p = (matrix.transform_point3(raw.into()) - center) * scale;
            let normal = normals
                .as_mut()
                .and_then(|v| v.next())
                .map(|n| {
                    normal_matrix
                        .transform_vector3(n.into())
                        .normalize_or_zero()
                })
                .unwrap_or(Vec3::Y);
            let coords = uv.as_mut().and_then(|v| v.next());
            // Merge nearby points inside one material only. Preserve silhouette and sharp creases.
            let key = (
                (p * 68.).round().as_ivec3(),
                (normal * 1.3).round().as_ivec3(),
            );
            if let Some(&v) = cells.get(&key) {
                map.push(v);
                continue;
            }
            let mut color = base;
            if let (Some(tex), Some([u, v])) = (bitmap, coords) {
                let x = ((u.rem_euclid(1.) * tex.width() as f32) as u32).min(tex.width() - 1);
                let y = ((v.rem_euclid(1.) * tex.height() as f32) as u32).min(tex.height() - 1);
                let [r, g, b, _] = tex.get_pixel(x, y).0;
                let albedo = Vec3::new(r as f32, g as f32, b as f32) / 255.;
                color *= albedo * albedo;
            }
            let light = 0.52
                + 0.38 * normal.y
                + 0.12 * normal.x.abs()
                + 0.22 * normal.dot(Vec3::new(0.4, 0.6, -0.65)).max(0.);
            let rgb = (color.max(Vec3::splat(0.007)) * light + Vec3::from(mat.emissive_factor()))
                .min(Vec3::ONE);
            let index = out.points.len();
            if paint {
                out.paint.push((index, light));
            }
            let race_index = *coarse
                .entry((p * 22.).round().as_ivec3())
                .or_insert_with(|| {
                    let idx = race.points.len();
                    race.points.push(p.to_array());
                    race.normals.push(normal.to_array());
                    if paint {
                        race.paint.push((idx, light));
                    }
                    race.colors.push([
                        rgb.x,
                        rgb.y,
                        rgb.z,
                        if glass {
                            3.
                        } else if paint {
                            2.
                        } else {
                            1.
                        },
                    ]);
                    idx as u32
                });
            remap.push(race_index);
            out.points.push(p.to_array());
            out.normals.push(normal.to_array());
            out.colors.push([
                rgb.x,
                rgb.y,
                rgb.z,
                if glass {
                    3.
                } else if paint {
                    2.
                } else {
                    1.
                },
            ]);
            map.push(index as u32);
            cells.insert(key, index as u32);
        }
        let mut triangle = [0; 3];
        let indices: Box<dyn Iterator<Item = u32> + '_> = match reader.read_indices() {
            Some(data) => Box::new(data.into_u32()),
            None => Box::new(0..map.len() as u32),
        };
        for (i, j) in indices.enumerate() {
            if i > 6_000_000 || out.indices.len() > 6_000_000 {
                return None;
            }
            triangle[i % 3] = *map.get(j as usize)?;
            if i % 3 == 2 {
                let [a, b, c] = triangle;
                if a != b && a != c && b != c {
                    out.indices.extend(triangle);
                    let reduced = triangle.map(|v| remap[v as usize - base_vertex]);
                    let [a, b, c] = reduced;
                    if a != b && a != c && b != c {
                        race.indices.extend(reduced);
                    }
                }
            }
        }
    }
    if out.indices.is_empty() {
        return None;
    }
    if !race.indices.is_empty() {
        remove_repeated_faces(&mut race.indices);
        out.race = Some(Box::new(race));
    }
    Some(out)
}

// Position clustering can collapse several faces onto the exact same
// three vertices. The car is opaque and two-sided. Preserve draw order
// and the last winding for equal depth, including after dents.
fn remove_repeated_faces(indices: &mut Vec<u32>) {
    let mut seen = std::collections::HashSet::new();
    let mut dst = indices.len();
    for src in (0..indices.len()).step_by(3).rev() {
        let mut key = [indices[src], indices[src + 1], indices[src + 2]];
        key.sort_unstable();
        if seen.insert(key) {
            dst -= 3;
            indices.copy_within(src..src + 3, dst);
        }
    }
    indices.drain(..dst);
}

#[test]
fn retain_final_winding_and_distinct_vertex_ids() {
    let mut ids = vec![1, 2, 3, 4, 2, 3, 3, 1, 2, 2, 1, 3];
    remove_repeated_faces(&mut ids);
    assert_eq!(ids, [4, 2, 3, 2, 1, 3]);
}
