use super::*;
use bevy::render::{mesh::VertexAttributeValues, primitives::Aabb};

// Keep the full-detail bounds even when a smaller mesh is selected.
#[derive(Component, Clone)]
pub(crate) struct Levels {
    handles: [Handle<Mesh>; 3],
    triangles: [usize; 3],
    band: usize,
    cliff: bool,
}

impl Levels {
    pub(super) fn new(meshes: &mut Assets<Mesh>, variants: [Mesh; 3], cliff: bool) -> Self {
        let triangles = variants.each_ref().map(|m| m.indices().unwrap().len() / 3);
        Self {
            handles: variants.map(|m| meshes.add(m)),
            triangles,
            band: 0,
            cliff,
        }
    }
    pub(super) fn full(&self) -> Handle<Mesh> {
        self.handles[0].clone()
    }
    pub(super) fn ids(&self) -> impl Iterator<Item = AssetId<Mesh>> + '_ {
        self.handles.iter().map(Handle::id)
    }
}

// Compact the existing attributes together so UV seams and authored
// normals are retained. The source indices always refer to full detail.
pub(super) fn subset(source: &Mesh, mut indices: Vec<u16>) -> Mesh {
    let mut lookup = vec![u16::MAX; source.count_vertices()];
    let mut keep = Vec::new();
    for i in &mut indices {
        let old = *i as usize;
        if lookup[old] == u16::MAX {
            lookup[old] = keep.len() as u16;
            keep.push(old);
        }
        *i = lookup[old];
    }
    let mut mesh = source.clone();
    for (_, values) in mesh.attributes_mut() {
        match values {
            VertexAttributeValues::Float32x2(a) => *a = keep.iter().map(|&i| a[i]).collect(),
            VertexAttributeValues::Float32x3(a) => *a = keep.iter().map(|&i| a[i]).collect(),
            VertexAttributeValues::Float32x4(a) => *a = keep.iter().map(|&i| a[i]).collect(),
            _ => unreachable!("unexpected scenery vertex format"),
        }
    }
    mesh.insert_indices(Indices::U16(indices));
    mesh
}

pub(super) fn trees(source: Mesh, mut stream: &[u8], blossom: bool) -> [Mesh; 3] {
    let bounds = source.compute_aabb().unwrap();
    let mut next = |scale: f32| {
        let len = u32::from_le_bytes(stream[..4].try_into().unwrap()) as usize;
        let (faces, rest) = stream[4..].split_at(len * 2);
        stream = rest;
        let mut mesh = subset(
            &source,
            faces
                .chunks_exact(2)
                .map(|p| u16::from_le_bytes([p[0], p[1]]))
                .collect(),
        );
        if blossom {
            // The baker emits independent blossom cards first. Expand the
            // retained cards around their centres within the original crown.
            let Some(VertexAttributeValues::Float32x2(uv)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
            else {
                unreachable!()
            };
            let n = uv.iter().take_while(|v| v[0] < 4.).count();
            let Some(VertexAttributeValues::Float32x3(points)) =
                mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
            else {
                unreachable!()
            };
            let c = Vec3::from(bounds.center);
            let h = Vec3::from(bounds.half_extents);
            for quad in points[..n].chunks_exact_mut(4) {
                let center = quad.iter().map(|&p| Vec3::from(p)).sum::<Vec3>() * 0.25;
                for p in quad {
                    *p = center
                        .lerp(Vec3::from(*p), scale)
                        .clamp(c - h, c + h)
                        .to_array();
                }
            }
        }
        mesh
    };
    let mid = next(1.38);
    let far = next(2.05);
    [source, mid, far].map(|m| indexing::mesh(m, "tree"))
}

pub(crate) fn select(
    camera: Single<&Transform, (With<Camera3d>, Without<Mirror>)>,
    mut objects: Query<(&Transform, &Aabb, &mut Mesh3d, &mut Levels, &Visibility)>,
    capture: Res<crate::visuals::Capture>,
    mut last: Local<u8>,
) {
    let eye = camera.translation;
    let report = capture.frame.is_some() && *last != capture.settled && capture.settled == 32;
    *last = capture.settled;
    let mut counts = [0usize; 3];
    let (mut original, mut selected) = (0, 0);
    for (transform, bounds, mut mesh, mut levels, visibility) in &mut objects {
        if *visibility == Visibility::Hidden {
            continue;
        }
        let delta = eye - transform.transform_point(bounds.center.into());
        // Cliff vertices are in world space. Measure to the nearest point
        // of the chunk so a long rock face stays detailed beside the car.
        let distance = if levels.cliff {
            (delta.abs() - Vec3::from(bounds.half_extents))
                .max(Vec3::ZERO)
                .length_squared()
        } else {
            delta.length_squared()
        };
        let band = levels.band;
        let near: f32 = if band == 0 { 92. } else { 82. };
        let far: f32 = if band == 2 { 178. } else { 194. };
        let target = if distance < near * near {
            0
        } else if distance < far * far {
            1
        } else {
            2
        };
        if target != band {
            mesh.0 = levels.handles[target].clone();
            levels.band = target;
        }
        if report {
            counts[target] += 1;
            original += levels.triangles[0];
            selected += levels.triangles[target];
        }
    }
    if report {
        info!("LR_LOD active={counts:?} full={original} selected={selected}");
    }
}
