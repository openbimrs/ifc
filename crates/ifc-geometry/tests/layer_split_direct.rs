//! Layers of an extrusion stated as extrusions (#707): which bodies are cut
//! without a boolean, and that the parts are the same solids.
#![cfg(feature = "compile-reference-backend")]

use axiolid_core::Tolerance;
use axiolid_mesh::TriMesh;
use axiolid_model::{GeometryNode, SolidOperation};
use ifc_geometry::compile::{compile_product_layer_meshes, compile_product_mesh, MeshClosure};
use ifc_geometry::lower::{lower_product_layers, LayerBody, LayerCut, LoweringSession, NetOptions};
use ifc_geometry::units;
use ifc_model::{Codec, EntityId, Model};
use ifc_step::StepCodec;

const WALL: EntityId = EntityId(10);

/// A wall at (5, 7, 1), turned a quarter about z, whose Body holds `item`.
fn wall(item: &str, data: &str) -> Model {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
         FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;
#1=IFCPROJECT('0YvctVUKr0kugbFTf53O9L',$,'P',$,$,$,$,(#2),#3);
#2=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#4,$);
#3=IFCUNITASSIGNMENT((#5));
#4=IFCAXIS2PLACEMENT3D(#6,$,$);
#5=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#6=IFCCARTESIANPOINT((0.,0.,0.));
#7=IFCDIRECTION((0.,0.,1.));
#8=IFCDIRECTION((0.,1.,0.));
#10=IFCWALL('1YvctVUKr0kugbFTf53O10',$,'W',$,$,#11,#12,$,$);
#11=IFCLOCALPLACEMENT($,#14);
#12=IFCPRODUCTDEFINITIONSHAPE($,$,(#13));
#13=IFCSHAPEREPRESENTATION(#2,'Body','SweptSolid',({item}));
#14=IFCAXIS2PLACEMENT3D(#15,#7,#8);
#15=IFCCARTESIANPOINT((5.,7.,1.));
{data}
ENDSEC;\nEND-ISO-10303-21;\n"
    );
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

fn volume(mesh: &TriMesh) -> f64 {
    let Some(&base) = mesh.positions.first() else {
        return 0.0;
    };
    mesh.triangles()
        .map(|t| {
            let [a, b, c] = t.map(|i| mesh.positions[i as usize] - base);
            a.dot(b.cross(c)) / 6.0
        })
        .sum()
}

/// Booleans in the graph of the split.
fn booleans(model: &Model, cut: &LayerCut, body: LayerBody) -> usize {
    let scale = units::resolve(model).expect("units");
    let mut session = LoweringSession::new(model, &scale);
    let layered = lower_product_layers(&mut session, WALL, cut, body)
        .expect("lowers")
        .expect("a body");
    let roots = layered.parts.into_iter().flatten().collect();
    session
        .finish_roots(roots)
        .expect("finishes")
        .graph
        .iter()
        .filter(|(_, node)| {
            matches!(
                node,
                GeometryNode::SolidOperation(SolidOperation::Boolean { .. })
            )
        })
        .count()
}

/// Split without a boolean, into `expected` cubic metres per layer.
#[track_caller]
fn direct(model: &Model, cut: &LayerCut, expected: &[f64]) {
    assert_eq!(booleans(model, cut, LayerBody::Gross), 0, "no boolean");
    volumes(model, cut, expected);
}

#[track_caller]
fn volumes(model: &Model, cut: &LayerCut, expected: &[f64]) {
    let split =
        compile_product_layer_meshes(model, WALL, cut, LayerBody::Gross, Tolerance::MILLIMETRE)
            .expect("splits")
            .expect("a body");
    assert_eq!(split.parts.len(), expected.len());
    let mut total = 0.0;
    for (part, expected) in split.parts.iter().zip(expected) {
        let part = part.as_ref().expect("a layer with thickness");
        assert_eq!(part.closure, MeshClosure::Solid);
        let found = volume(&part.mesh);
        assert!((found - expected).abs() < 1e-9, "{found}, not {expected}");
        total += found;
    }
    let body = compile_product_mesh(model, WALL, Tolerance::MILLIMETRE)
        .expect("compiles")
        .expect("a body");
    assert!((total - volume(&body)).abs() < 1e-9, "the parts add up");
}

/// A 4 m long, 3 m high wall mitred at 45 degrees at its right end, drawn
/// clockwise: at depth y its length is `4 - y`.
const MITRED: &str = "#20=IFCEXTRUDEDAREASOLID(#21,$,#7,3.);
#21=IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,#22);
#22=IFCPOLYLINE((#23,#24,#25,#26,#23));
#23=IFCCARTESIANPOINT((0.,0.));
#24=IFCCARTESIANPOINT((0.,0.4));
#25=IFCCARTESIANPOINT((3.6,0.4));
#26=IFCCARTESIANPOINT((4.,0.));";

#[test]
fn a_mitred_wall_is_cut_along_its_sweep() {
    let model = wall("#20", MITRED);
    let across = LayerCut::new([0.0, 1.0, 0.0], vec![0.0, 0.1, 0.3, 0.4]);
    // Trapezia: (length at both sides) / 2 x thickness x height.
    direct(
        &model,
        &across,
        &[3.95 * 0.1 * 3.0, 3.8 * 0.2 * 3.0, 3.65 * 0.1 * 3.0],
    );
    // The same stack counted from the other face.
    let back = LayerCut::new([0.0, -1.0, 0.0], vec![-0.4, -0.3, -0.1, 0.0]);
    direct(
        &model,
        &back,
        &[3.65 * 0.1 * 3.0, 3.8 * 0.2 * 3.0, 3.95 * 0.1 * 3.0],
    );
}

/// Planes parallel to the profile shorten the sweep, whatever the profile, up
/// or down, and when the sweep leans.
#[test]
fn a_slab_is_cut_across_its_sweep() {
    let slab = |direction: &str, depth: &str| {
        wall(
            "#20",
            &format!(
                "#20=IFCEXTRUDEDAREASOLID(#21,$,#22,{depth});
#21=IFCRECTANGLEHOLLOWPROFILEDEF(.AREA.,$,$,4.,2.,0.5,$,$);
#22=IFCDIRECTION(({direction}));"
            ),
        )
    };
    let area = 8.0 - 3.0;
    let up = LayerCut::new([0.0, 0.0, 1.0], vec![0.0, 0.1, 0.3]);
    direct(&slab("0.,0.,1.", "0.3"), &up, &[area * 0.1, area * 0.2]);
    // Down by 0.3 m, sheared: 0.5 m along (0.8, 0, -0.6).
    let down = LayerCut::new([0.0, 0.0, 1.0], vec![-0.3, -0.2, 0.0]);
    direct(
        &slab("0.8,0.,-0.6", "0.5"),
        &down,
        &[area * 0.1, area * 0.2],
    );
}

/// A mapped wall at twice its size is cut where the enlarged body is.
#[test]
fn a_scaled_wall_is_cut_in_the_product_frame() {
    let model = wall(
        "#30",
        &format!(
            "{MITRED}
#30=IFCMAPPEDITEM(#31,#33);
#31=IFCREPRESENTATIONMAP(#4,#32);
#32=IFCSHAPEREPRESENTATION(#2,'Body','SweptSolid',(#20));
#33=IFCCARTESIANTRANSFORMATIONOPERATOR3D($,$,#34,2.,$);
#34=IFCCARTESIANPOINT((0.,1.,0.));"
        ),
    );
    let cut = LayerCut::new([0.0, 1.0, 0.0], vec![1.0, 1.2, 1.8]);
    direct(
        &model,
        &cut,
        &[8.0 * 3.95 * 0.1 * 3.0, 8.0 * 3.75 * 0.3 * 3.0],
    );
}

/// What only a boolean can decide still goes to it, with the same volumes.
#[test]
fn every_other_body_is_cut_by_booleans() {
    // An L profile, which a plane may leave in two pieces.
    let l = wall(
        "#20",
        "#20=IFCEXTRUDEDAREASOLID(#21,$,#7,3.);
#21=IFCLSHAPEPROFILEDEF(.AREA.,$,$,0.4,0.4,0.1,$,$,$);",
    );
    let across = LayerCut::new([0.0, 1.0, 0.0], vec![-0.2, -0.1, 0.2]);
    assert_eq!(booleans(&l, &across, LayerBody::Gross), 2);
    volumes(&l, &across, &[0.4 * 0.1 * 3.0, 0.1 * 0.3 * 3.0]);

    // Planes that lean against the sweep.
    let mitred = wall("#20", MITRED);
    let leaning = LayerCut::new([0.0, 0.6, 0.8], vec![0.0, 1.2, 3.0]);
    assert_eq!(booleans(&mitred, &leaning, LayerBody::Gross), 2);

    // A plane on the wall's own face leaves a layer with no volume.
    let outside = LayerCut::new([0.0, 1.0, 0.0], vec![0.0, 0.4, 0.5]);
    let split = compile_product_layer_meshes(
        &mitred,
        WALL,
        &outside,
        LayerBody::Gross,
        Tolerance::MILLIMETRE,
    )
    .expect("splits")
    .expect("a body");
    assert!(split.parts[1]
        .as_ref()
        .expect("a part")
        .mesh
        .indices
        .is_empty());
}

/// A net body with no opening is its gross body, cut the same way.
#[test]
fn a_net_wall_without_openings_is_cut_directly() {
    let model = wall("#20", MITRED);
    let cut = LayerCut::new([0.0, 1.0, 0.0], vec![0.0, 0.1, 0.4]);
    assert_eq!(
        booleans(&model, &cut, LayerBody::Net(NetOptions::default())),
        0
    );
}
