//! Exact indexing after LOD generation. Never weld by position alone.
use bevy::{
    prelude::*,
    render::mesh::{Indices, VertexAttributeValues},
};
use std::collections::HashMap;

/// Preserve triangle order, omitting unused rows. Equality checks the entire
/// vertex even on a hash collision. Return source rows for all attribute streams.
pub fn remap<K: Eq + std::hash::Hash>(
    count: usize,
    indices: &mut [u32],
    key: impl Fn(usize) -> K,
) -> Vec<usize> {
    let mut ids = vec![u32::MAX; count];
    let mut unique = HashMap::with_capacity(count);
    let mut keep = Vec::with_capacity(count);
    for id in indices {
        let old = *id as usize;
        if ids[old] == u32::MAX {
            ids[old] = *unique.entry(key(old)).or_insert_with(|| {
                let next = keep.len() as u32;
                keep.push(old);
                next
            });
        }
        *id = ids[old];
    }
    keep
}

pub fn gather<T: Copy>(a: &mut Vec<T>, keep: &[usize]) {
    *a = keep.iter().map(|&i| a[i]).collect();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserve_corner_attributes_and_order() {
        // Position, normal, color, UV, tangent, secondary UV.
        let mut rows = vec![[0u32; 18]; 21];
        for i in 0..18 {
            rows[i + 1][i] = 1;
        }
        let mut ids = vec![19, 1, 2, 0, 2, 1];
        ids.extend(3..19);
        ids.extend([19, 0]);
        let original: Vec<_> = ids.iter().map(|&i| rows[i as usize]).collect();
        let keep = remap(rows.len(), &mut ids, |i| rows[i]);
        gather(&mut rows, &keep);
        assert_eq!(rows.len(), 19);
        assert_eq!(ids[0], ids[3]);
        for (id, expected) in ids.into_iter().zip(original) {
            assert_eq!(rows[id as usize], expected);
        }
    }

    #[test]
    fn large_mesh_keeps_wide_indices() {
        let mut ids: Vec<u32> = (0..=65536).chain([0, 65536]).collect();
        let keep = remap(65537, &mut ids, |i| i);
        assert_eq!(keep.len(), 65537);
        assert_eq!(ids.last(), Some(&65536));
    }
}

pub fn mesh(mut mesh: Mesh, kind: &str) -> Mesh {
    let count = mesh.count_vertices();
    if count == 0 {
        return mesh;
    }
    let stride = mesh.get_vertex_size() as usize;
    let bytes = mesh.create_packed_vertex_buffer_data();
    let mut indices = match mesh.remove_indices() {
        Some(Indices::U32(v)) => v,
        Some(Indices::U16(v)) => v.into_iter().map(u32::from).collect(),
        None => (0..count as u32).collect(),
    };
    let keep = remap(count, &mut indices, |i| {
        &bytes[i * stride..(i + 1) * stride]
    });
    // All current game attributes are vectors of two to four floats.
    for (_, values) in mesh.attributes_mut() {
        match values {
            VertexAttributeValues::Float32x2(a) => gather(a, &keep),
            VertexAttributeValues::Float32x3(a) => gather(a, &keep),
            VertexAttributeValues::Float32x4(a) => gather(a, &keep),
            _ => unreachable!("unexpected scene attribute"),
        }
    }
    if crate::visuals::INDEX_AUDIT.load(std::sync::atomic::Ordering::Relaxed) {
        info!(
            "LR_INDEX kind={kind} before={count} after={} corners={}",
            keep.len(),
            indices.len()
        );
    }
    mesh.insert_indices(if keep.len() <= 65536 {
        Indices::U16(indices.into_iter().map(|i| i as u16).collect())
    } else {
        Indices::U32(indices)
    });
    mesh
}
