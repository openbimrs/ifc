//! `export` (#460) through the built binary: the container, the placements,
//! the colours and what is left out.

mod support;

use serde_json::Value;
use support::{fixture, run};

const NET: &str = "synthetic-lowering/flush_openings_site_placements.ifc";
const COLOURS: &str = "synthetic-colour/material_colour.ifc";
const BINDINGS: &str = "synthetic-bindings/binding_geometry.ifc";

/// A path in a directory of its own, removed with the guard.
struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("openbim-ifc-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&path).expect("a scratch directory");
        Self(path)
    }
    fn file(&self, name: &str) -> String {
        self.0.join(name).display().to_string()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn word(bytes: &[u8], at: usize) -> usize {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes")) as usize
}

/// The JSON and binary chunks of a GLB, its lengths checked.
fn open_glb(path: &str) -> (Value, Vec<u8>) {
    let bytes = std::fs::read(path).expect("written");
    assert_eq!(&bytes[..4], b"glTF");
    assert_eq!((word(&bytes, 4), word(&bytes, 8)), (2, bytes.len()));
    let json = word(&bytes, 12);
    assert_eq!(&bytes[16..20], b"JSON");
    let document = serde_json::from_slice(&bytes[20..20 + json]).expect("JSON");
    let binary = 20 + json;
    assert_eq!(word(&bytes, binary) + binary + 8, bytes.len());
    assert_eq!(&bytes[binary + 4..binary + 8], b"BIN\0");
    (document, bytes[binary + 8..].to_vec())
}

/// Nodes of products, without the root.
fn products(document: &Value) -> Vec<&Value> {
    let nodes = document["nodes"].as_array().expect("nodes");
    nodes.iter().filter(|node| node["mesh"].is_u64()).collect()
}

#[test]
fn a_glb_holds_each_product_where_the_file_puts_it() {
    let scratch = Scratch::new("glb");
    let out = scratch.file("model.glb");
    let done = run(&["export", &fixture(BINDINGS), &out]);
    // The member's Body is a text: refused, named, and the run says so.
    assert_eq!(done.code, 1, "{}", done.stderr);
    assert!(
        done.stderr.contains("#65 IfcMember: not exported"),
        "{}",
        done.stderr
    );
    // The site is 5,403 km north.
    assert!(done.stderr.contains("32-bit"), "{}", done.stderr);

    let (document, buffer) = open_glb(&out);
    assert_eq!(document["asset"]["version"], "2.0");
    let nodes = products(&document);
    let classes: Vec<_> = nodes.iter().map(|n| n["extras"]["class"].clone()).collect();
    assert_eq!(classes, ["IfcWall", "IfcSlab"]);
    let wall = nodes[0];
    assert_eq!(wall["extras"]["id"], 36);
    assert_eq!(wall["extras"]["globalId"].as_str().map(str::len), Some(22));
    // Its placement is the matrix; its vertices stay beside the origin.
    let matrix = wall["matrix"].as_array().expect("a placement");
    assert!(matrix[13].as_f64().expect("a number") > 5_000_000.0);
    let primitive = &document["meshes"][0]["primitives"][0];
    let accessor = |at: &Value| &document["accessors"][at.as_u64().expect("an index") as usize];
    let positions = accessor(&primitive["attributes"]["POSITION"]);
    let near = |value: &Value, expected: f64| {
        let found = value.as_f64().expect("a number");
        assert!((found - expected).abs() < 1e-5, "{found}, not {expected}");
    };
    near(&positions["max"][0], 2.0);
    near(&positions["max"][2], 2.8);
    // Every view lies in the buffer.
    for view in document["bufferViews"].as_array().expect("views") {
        let end = view["byteOffset"].as_u64().unwrap() + view["byteLength"].as_u64().unwrap();
        assert!(end as usize <= buffer.len());
    }
    // One root turns Z up into Y up and holds both.
    let root = &document["nodes"][document["scenes"][0]["nodes"][0].as_u64().unwrap() as usize];
    assert_eq!(root["children"], serde_json::json!([0, 1]));
}

#[test]
fn colours_become_shared_materials() {
    let scratch = Scratch::new("colours");
    let out = scratch.file("model.gltf");
    let done = run(&["export", &fixture(COLOURS), &out]);
    assert!(done.code < 2, "{}", done.stderr);
    let document: Value =
        serde_json::from_slice(&std::fs::read(&out).expect("written")).expect("JSON");
    let materials = document["materials"].as_array().expect("materials");
    assert!(!materials.is_empty());
    let mut seen = materials.clone();
    seen.dedup();
    assert_eq!(seen.len(), materials.len());
    for material in materials {
        let factor = &material["pbrMetallicRoughness"]["baseColorFactor"];
        for value in factor.as_array().expect("RGBA") {
            assert!((0.0..=1.0).contains(&value.as_f64().expect("a number")));
        }
        assert_eq!(material["alphaMode"] == "BLEND", factor[3] != 1.0);
    }
    let uri = document["buffers"][0]["uri"].as_str().expect("inside");
    assert!(uri.starts_with("data:application/octet-stream;base64,"));
}

#[test]
fn openings_are_subtracted_unless_gross_and_never_drawn_unasked() {
    let scratch = Scratch::new("openings");
    let triangles = |name: &str, extra: &[&str]| {
        let out = scratch.file(name);
        let file = fixture(NET);
        let mut arguments = vec!["export", &file, &out];
        arguments.extend(extra);
        let done = run(&arguments);
        assert!(done.code < 2, "{}", done.stderr);
        let (document, _) = open_glb(&out);
        let count: u64 = document["meshes"]
            .as_array()
            .expect("meshes")
            .iter()
            .map(|mesh| {
                let at = mesh["primitives"][0]["indices"].as_u64().expect("an index");
                document["accessors"][at as usize]["count"]
                    .as_u64()
                    .expect("a count")
                    / 3
            })
            .sum();
        let classes: Vec<String> = products(&document)
            .iter()
            .map(|node| {
                node["extras"]["class"]
                    .as_str()
                    .expect("a class")
                    .to_owned()
            })
            .collect();
        (count, classes)
    };
    let (net, classes) = triangles("net.glb", &[]);
    assert!(
        classes.iter().all(|class| class != "IfcOpeningElement"),
        "{classes:?}"
    );
    let (gross, _) = triangles("gross.glb", &["--gross"]);
    assert!(net > gross, "{net} triangles net, {gross} gross");
    let (_, openings) = triangles("openings.glb", &["--select", "IfcOpeningElement"]);
    assert!(!openings.is_empty());
    assert!(openings.iter().all(|class| class == "IfcOpeningElement"));
}

#[test]
fn an_obj_states_world_coordinates_and_its_materials() {
    let scratch = Scratch::new("obj");
    let out = scratch.file("model.obj");
    let done = run(&["export", &fixture(BINDINGS), &out, "--select", "IfcWall"]);
    assert_eq!(done.code, 0, "{}", done.stderr);
    let object = std::fs::read_to_string(&out).expect("written");
    assert!(object.contains("mtllib model.mtl\n"));
    let library = std::fs::read_to_string(scratch.file("model.mtl")).expect("written");
    assert!(library.contains("newmtl colour0\n"));
    let north: Vec<f64> = object
        .lines()
        .filter_map(|line| line.strip_prefix("v "))
        .map(|line| {
            line.split(' ')
                .nth(1)
                .expect("y")
                .parse()
                .expect("a number")
        })
        .collect();
    assert!(!north.is_empty() && north.iter().all(|y| *y > 5_000_000.0));
    for index in object
        .lines()
        .filter_map(|line| line.strip_prefix("f "))
        .flat_map(|line| line.split(' '))
    {
        let index: usize = index.parse().expect("an index");
        assert!((1..=north.len()).contains(&index));
    }
    // Both files are protected.
    std::fs::remove_file(&out).expect("removed");
    let again = run(&["export", &fixture(BINDINGS), &out]);
    assert_eq!(again.code, 2);
    assert!(
        again.stderr.contains("model.mtl exists"),
        "{}",
        again.stderr
    );
}

#[test]
fn contexts_choose_the_shape_and_slips_are_refused() {
    let scratch = Scratch::new("contexts");
    let out = scratch.file("model.glb");
    let file = fixture(BINDINGS);
    let done = run(&[
        "export",
        &file,
        &out,
        "--context",
        "Plan",
        "--context",
        "Model",
    ]);
    assert!(done.stderr.contains("2 products"), "{}", done.stderr);
    for arguments in [
        vec!["export", &file, &out],
        vec!["export", &file, "-"],
        vec!["export", &file, "-", "--to", "obj"],
        vec!["export", &file, "model.stl"],
        vec!["export", &file, &out, "--force", "--context", "/"],
        vec!["export", &file, &out, "--force", "--select", "IfcWal"],
    ] {
        assert_eq!(run(&arguments).code, 2, "{arguments:?}");
    }
    // Nothing to draw is a file without meshes, not an empty array.
    let empty = scratch.file("empty.gltf");
    let done = run(&["export", &file, &empty, "--context", "Plan"]);
    assert_eq!(done.code, 0, "{}", done.stderr);
    let document: Value =
        serde_json::from_slice(&std::fs::read(&empty).expect("written")).expect("JSON");
    assert!(document.get("meshes").is_none() && document.get("buffers").is_none());
}
