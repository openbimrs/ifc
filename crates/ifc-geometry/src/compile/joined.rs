//! A mesh whose triangles share their vertices.

use std::collections::HashMap;

use axiolid_mesh::TriMesh;

/// `mesh` with every vertex of the same coordinates once. Exporters repeat a
/// vertex for each face to give it that face's normal, and no edge of such a
/// mesh is shared; no point moves here, so neither does the volume.
pub(super) fn joined(mesh: &TriMesh) -> TriMesh {
    let mut joined = mesh.clone();
    joined.positions.clear();
    let mut places: HashMap<[u64; 3], u32> = HashMap::with_capacity(mesh.positions.len());
    let index: Vec<u32> = mesh
        .positions
        .iter()
        .map(|p| {
            // `+ 0.0` turns a negative zero into zero.
            let key = [p.x, p.y, p.z].map(|value| (value + 0.0).to_bits());
            *places.entry(key).or_insert_with(|| {
                joined.positions.push(*p);
                u32::try_from(joined.positions.len() - 1).unwrap_or(u32::MAX)
            })
        })
        .collect();
    for corner in &mut joined.indices {
        *corner = index[*corner as usize];
    }
    joined
}
