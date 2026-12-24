//! glTF 2.0, as one `.gltf` with its buffer inside or as a `.glb`.
//!
//! One node per product, with its placement as the node's matrix and its mesh
//! relative to it, so a building keeps its precision wherever its site is.
//! glTF is Y-up and in metres; a root node turns IFC's Z up. `extras` carry
//! the STEP id, class and `GlobalId`.

use crate::error::{CliError, CliResult};
use crate::export::Item;
use crate::json::Json;

/// The document with its buffer as a data URI.
pub(crate) fn text(items: &[Item]) -> CliResult<Vec<u8>> {
    let (document, _) = document(items, true)?;
    Ok(document.compact().into_bytes())
}

/// The binary container: a header, the JSON chunk and the buffer.
pub(crate) fn binary(items: &[Item]) -> CliResult<Vec<u8>> {
    let (document, buffer) = document(items, false)?;
    let mut json = document.compact().into_bytes();
    // Each chunk ends on a 4-byte boundary, JSON padded with spaces.
    json.resize(json.len().next_multiple_of(4), b' ');
    let chunks = if buffer.is_empty() { 1 } else { 2 };
    let length = 12 + 8 * chunks + json.len() + buffer.len();
    let mut out = Vec::with_capacity(length);
    out.extend(b"glTF");
    out.extend(2u32.to_le_bytes());
    out.extend(size(length)?.to_le_bytes());
    out.extend(size(json.len())?.to_le_bytes());
    out.extend(b"JSON");
    out.extend(json);
    if !buffer.is_empty() {
        out.extend(size(buffer.len())?.to_le_bytes());
        out.extend(b"BIN\0");
        out.extend(buffer);
    }
    Ok(out)
}

/// A length as the format's 32-bit field.
fn size(length: usize) -> CliResult<u32> {
    u32::try_from(length).map_err(|_| {
        CliError::Unsupported(
            "the meshes exceed the 4 GiB a glTF binary can hold; export a selection".to_owned(),
        )
    })
}

fn count(value: usize) -> Json {
    Json::uint(value as u64)
}

fn document(items: &[Item], inline: bool) -> CliResult<(Json, Vec<u8>)> {
    const ARRAY_BUFFER: i64 = 34_962;
    const ELEMENT_ARRAY_BUFFER: i64 = 34_963;
    const FLOAT: i64 = 5126;
    const UNSIGNED_INT: i64 = 5125;
    let mut buffer: Vec<u8> = Vec::new();
    let (mut nodes, mut meshes) = (Vec::new(), Vec::new());
    let (mut accessors, mut views) = (Vec::new(), Vec::new());
    let mut materials: Vec<Json> = Vec::new();
    let view = |offset: usize, length: usize, target: i64| {
        Json::object([
            ("buffer", Json::Int(0)),
            ("byteOffset", count(offset)),
            ("byteLength", count(length)),
            ("target", Json::Int(target)),
        ])
    };
    for item in items {
        let mesh = &item.mesh;
        let (mut min, mut max) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for point in mesh.positions.as_chunks::<3>().0 {
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
        let corner = |corner: [f32; 3]| {
            Json::Array(corner.map(|value| Json::Real(f64::from(value))).to_vec())
        };
        let offset = buffer.len();
        buffer.extend(mesh.positions.iter().flat_map(|value| value.to_le_bytes()));
        views.push(view(offset, buffer.len() - offset, ARRAY_BUFFER));
        accessors.push(Json::object([
            ("bufferView", count(views.len() - 1)),
            ("componentType", Json::Int(FLOAT)),
            ("count", count(mesh.positions.len() / 3)),
            ("type", Json::str("VEC3")),
            ("min", corner(min)),
            ("max", corner(max)),
        ]));
        let offset = buffer.len();
        buffer.extend(mesh.indices.iter().flat_map(|value| value.to_le_bytes()));
        views.push(view(offset, buffer.len() - offset, ELEMENT_ARRAY_BUFFER));
        accessors.push(Json::object([
            ("bufferView", count(views.len() - 1)),
            ("componentType", Json::Int(UNSIGNED_INT)),
            ("count", count(mesh.indices.len())),
            ("type", Json::str("SCALAR")),
        ]));
        let mut primitive = vec![
            (
                "attributes",
                Json::object([("POSITION", count(accessors.len() - 2))]),
            ),
            ("indices", count(accessors.len() - 1)),
        ];
        if let Ok(Some(colour)) = &mesh.colour {
            let material = material(colour);
            let index = materials
                .iter()
                .position(|known| *known == material)
                .unwrap_or_else(|| {
                    materials.push(material);
                    materials.len() - 1
                });
            primitive.push(("material", count(index)));
        }
        let mut fields = vec![("primitives", Json::Array(vec![Json::object(primitive)]))];
        if let Some(name) = &item.name {
            fields.push(("name", Json::str(name)));
        }
        meshes.push(Json::object(fields));

        let mut node = vec![
            (
                "name",
                Json::str(item.name.clone().unwrap_or_else(|| item.id.to_string())),
            ),
            ("mesh", count(meshes.len() - 1)),
        ];
        let matrix = ifc::column_major(&mesh.world);
        // The default is left out, as the format recommends.
        if matrix != ifc::column_major(&ifc::geometry::Transform::identity()) {
            node.push((
                "matrix",
                Json::Array(matrix.iter().copied().map(Json::Real).collect()),
            ));
        }
        let mut extras = vec![
            ("id", Json::uint(item.id.0)),
            ("class", Json::str(&item.class)),
        ];
        if let Some(global_id) = &item.global_id {
            extras.push(("globalId", Json::str(global_id)));
        }
        node.push(("extras", Json::object(extras)));
        nodes.push(Json::object(node));
    }

    let mut root = vec![
        ("name", Json::str("IFC (Z up)")),
        (
            "rotation",
            // A quarter turn back about X: Z up becomes Y up.
            Json::Array(
                [
                    -std::f64::consts::FRAC_1_SQRT_2,
                    0.0,
                    0.0,
                    std::f64::consts::FRAC_1_SQRT_2,
                ]
                .map(Json::Real)
                .to_vec(),
            ),
        ),
    ];
    if !nodes.is_empty() {
        root.push((
            "children",
            Json::Array((0..nodes.len()).map(count).collect()),
        ));
    }
    let root_index = nodes.len();
    nodes.push(Json::object(root));

    let mut document = vec![
        (
            "asset",
            Json::object([
                ("version", Json::str("2.0")),
                (
                    "generator",
                    Json::str(concat!("openbim-ifc ", env!("CARGO_PKG_VERSION"))),
                ),
            ]),
        ),
        ("scene", Json::Int(0)),
        (
            "scenes",
            Json::Array(vec![Json::object([(
                "nodes",
                Json::Array(vec![count(root_index)]),
            )])]),
        ),
        ("nodes", Json::Array(nodes)),
    ];
    // The format forbids an empty array, so an empty model names none.
    for (key, values) in [
        ("meshes", meshes),
        ("materials", materials),
        ("accessors", accessors),
        ("bufferViews", views),
    ] {
        if !values.is_empty() {
            document.push((key, Json::Array(values)));
        }
    }
    if !buffer.is_empty() {
        let mut fields = vec![("byteLength", count(buffer.len()))];
        if inline {
            fields.push((
                "uri",
                Json::Str(format!(
                    "data:application/octet-stream;base64,{}",
                    base64(&buffer)
                )),
            ));
        }
        document.push(("buffers", Json::Array(vec![Json::object(fields)])));
    }
    Ok((Json::object(document), buffer))
}

/// A surface colour as an unlit-looking PBR material. IFC shades both sides
/// of a face unless a style says otherwise.
fn material(colour: &ifc::SurfaceColour) -> Json {
    // glTF factors are linear; IFC colours are display values.
    let linear = |value: f64| {
        if value <= 0.040_45 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    let alpha = 1.0 - colour.transparency.unwrap_or(0.0).clamp(0.0, 1.0);
    let mut factor = colour
        .rgb
        .map(|value| Json::Real(linear(value.clamp(0.0, 1.0))))
        .to_vec();
    factor.push(Json::Real(alpha));
    let mut fields = vec![
        (
            "pbrMetallicRoughness",
            Json::object([
                ("baseColorFactor", Json::Array(factor)),
                ("metallicFactor", Json::Real(0.0)),
                ("roughnessFactor", Json::Real(1.0)),
            ]),
        ),
        ("doubleSided", Json::Bool(true)),
    ];
    if alpha < 1.0 {
        fields.push(("alphaMode", Json::str("BLEND")));
    }
    Json::object(fields)
}

/// RFC 4648 base64, padded.
fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let at = |index: usize| u32::from(chunk.get(index).copied().unwrap_or(0));
        let group = at(0) << 16 | at(1) << 8 | at(2);
        for digit in 0..4 {
            if digit <= chunk.len() {
                let value = group >> (18 - 6 * digit) & 63;
                out.push(char::from(DIGITS[value as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::base64;

    #[test]
    fn base64_follows_the_rfc_test_vectors() {
        for (plain, encoded) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(plain.as_bytes()), encoded);
        }
        assert_eq!(base64(&[0xfb, 0xff]), "+/8=");
    }
}
