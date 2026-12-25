//! Wavefront OBJ with its material library.
//!
//! OBJ has no placements, so vertices are written in world coordinates, Z up
//! and in metres, at double precision. Each product is an object named
//! `GlobalId class name`.

use std::fmt::Write as _;
use std::path::Path;

use crate::export::Item;

/// The `.obj` text and the `.mtl` text it refers to as `library`.
pub(crate) fn write(items: &[Item], library: &Path) -> (String, String) {
    let library = library
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut object = format!(
        "# openbim-ifc {}, metres, Z up\n",
        env!("CARGO_PKG_VERSION")
    );
    let mut material = String::from("# openbim-ifc\n");
    let _ = writeln!(object, "mtllib {library}");
    // The uncoloured material; a product after a coloured one needs one.
    let mut known: Vec<([f64; 3], f64)> = vec![([0.8; 3], 1.0)];
    let mut first = 1u64;
    for item in items {
        let mesh = &item.mesh;
        let title = [
            item.global_id.as_deref().unwrap_or_default(),
            &item.class,
            item.name.as_deref().unwrap_or_default(),
        ]
        .join(" ");
        // One line, whatever the name holds.
        let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
        let _ = writeln!(object, "o {title}");
        let look = match &mesh.colour {
            Ok(Some(colour)) => (colour.rgb, 1.0 - colour.transparency.unwrap_or(0.0)),
            _ => known[0],
        };
        let index = known
            .iter()
            .position(|entry| *entry == look)
            .unwrap_or_else(|| {
                known.push(look);
                known.len() - 1
            });
        let _ = writeln!(object, "usemtl colour{index}");
        let m = ifc::column_major(&mesh.world);
        for point in mesh.positions.as_chunks::<3>().0 {
            let [px, py, pz] = [point[0], point[1], point[2]].map(f64::from);
            let [x, y, z] =
                [0, 1, 2].map(|row| m[row] * px + m[4 + row] * py + m[8 + row] * pz + m[12 + row]);
            let _ = writeln!(object, "v {x:.6} {y:.6} {z:.6}");
        }
        for triangle in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] =
                [triangle[0], triangle[1], triangle[2]].map(|index| first + u64::from(index));
            let _ = writeln!(object, "f {a} {b} {c}");
        }
        first += (mesh.positions.len() / 3) as u64;
    }
    for (index, ([r, g, b], alpha)) in known.iter().enumerate() {
        let _ = writeln!(material, "newmtl colour{index}\nKd {r} {g} {b}\nd {alpha}");
    }
    (object, material)
}
