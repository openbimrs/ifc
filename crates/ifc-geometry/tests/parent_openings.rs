//! `NetOptions::parent_openings` (#456): the openings of a wall cut from the
//! parts it is aggregated from.
#![cfg(feature = "compile-reference-backend")]

use axiolid_core::Tolerance;
use axiolid_mesh::TriMesh;
use ifc_geometry::compile::{
    compile_product_item_meshes_net, compile_product_mesh_net_with_options, default_backend,
};
use ifc_geometry::lower::NetOptions;
use ifc_geometry::GeometryError;
use ifc_model::{Codec, EntityId, Model};
use ifc_step::StepCodec;

const TOL: Tolerance = Tolerance::MILLIMETRE;
const OUTER: EntityId = EntityId(30);
const INNER: EntityId = EntityId(40);
const LINTEL: EntityId = EntityId(50);

/// A 4 x 3 m wall at (10, 0, 0) without a body, in an outer leaf 0.1 m thick,
/// an inner leaf 0.2 m thick that is a part of an intermediate assembly, and a
/// lintel above both. A 1 x 1 m window opening runs through both leaves.
fn wall(extra: &str) -> Model {
    let part = |id: u64, x: f64, y: f64, z: f64, width: f64, depth: f64, height: f64| {
        let [place, shape, rep, solid, profile, at, point] = [1, 2, 3, 4, 5, 6, 7].map(|n| id + n);
        format!(
            "#{id}=IFCBUILDINGELEMENTPART('1YvctVUKr0kugbFTf53P{id}',$,'part',$,$,#{place},#{shape},$,$);
#{place}=IFCLOCALPLACEMENT(#11,#{at});
#{shape}=IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep}));
#{rep}=IFCSHAPEREPRESENTATION(#2,'Body','SweptSolid',(#{solid}));
#{solid}=IFCEXTRUDEDAREASOLID(#{profile},$,#7,{height:?});
#{profile}=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,{width:?},{depth:?});
#{at}=IFCAXIS2PLACEMENT3D(#{point},$,$);
#{point}=IFCCARTESIANPOINT(({x:?},{y:?},{z:?}));
"
        )
    };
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
#10=IFCWALL('1YvctVUKr0kugbFTf53O10',$,'Wall',$,$,#11,$,$,$);
#11=IFCLOCALPLACEMENT($,#12);
#12=IFCAXIS2PLACEMENT3D(#13,$,$);
#13=IFCCARTESIANPOINT((10.,0.,0.));
#20=IFCELEMENTASSEMBLY('1YvctVUKr0kugbFTf53O20',$,'Inner',$,$,#11,$,$,$,$);
#21=IFCRELAGGREGATES('2YvctVUKr0kugbFTf53O21',$,$,$,#10,(#30,#20,#50));
#22=IFCRELAGGREGATES('2YvctVUKr0kugbFTf53O22',$,$,$,#20,(#40));
{outer}{inner}{lintel}
#60=IFCOPENINGELEMENT('1YvctVUKr0kugbFTf53O60',$,'Window',$,$,#61,#62,$,$);
#61=IFCLOCALPLACEMENT(#11,#66);
#62=IFCPRODUCTDEFINITIONSHAPE($,$,(#63));
#63=IFCSHAPEREPRESENTATION(#2,'Body','SweptSolid',(#64));
#64=IFCEXTRUDEDAREASOLID(#65,$,#7,1.);
#65=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,1.,1.);
#66=IFCAXIS2PLACEMENT3D(#67,$,$);
#67=IFCCARTESIANPOINT((2.,0.15,1.));
#70=IFCRELVOIDSELEMENT('2YvctVUKr0kugbFTf53O70',$,$,$,#10,#60);
{extra}
ENDSEC;\nEND-ISO-10303-21;\n",
        outer = part(30, 2.0, 0.05, 0.0, 4.0, 0.1, 3.0),
        inner = part(40, 2.0, 0.2, 0.0, 4.0, 0.2, 3.0),
        lintel = part(50, 2.0, 0.15, 3.0, 4.0, 0.3, 0.5),
    );
    StepCodec
        .read_bytes(text.as_bytes())
        .expect("fixture parses")
}

fn volume(mesh: &TriMesh) -> f64 {
    let base = mesh.positions[0];
    mesh.triangles()
        .map(|t| {
            let [a, b, c] = t.map(|i| mesh.positions[i as usize] - base);
            a.dot(b.cross(c)) / 6.0
        })
        .sum()
}

fn net(model: &Model, part: EntityId, options: NetOptions) -> Result<f64, GeometryError> {
    compile_product_mesh_net_with_options(&default_backend(), model, part, options, TOL)
        .map(|net| volume(&net.expect("a body").mesh))
}

#[track_caller]
fn close(found: f64, expected: f64) {
    assert!((found - expected).abs() < 1e-9, "{found}, not {expected}");
}

#[test]
fn a_window_is_cut_from_the_parts_only_when_asked() {
    let model = wall("");
    let asked = NetOptions::default().with_parent_openings(true);
    // Leaves of 0.1 and 0.2 m, 12 m2 each, less 1 m2; the inner one is two
    // aggregations below the wall. The window does not reach the lintel.
    for (part, gross, cut) in [(OUTER, 1.2, 1.1), (INNER, 2.4, 2.2), (LINTEL, 0.6, 0.6)] {
        close(net(&model, part, NetOptions::default()).unwrap(), gross);
        close(net(&model, part, asked).unwrap(), cut);
        let items = compile_product_item_meshes_net(&model, part, asked, TOL)
            .unwrap()
            .expect("a body");
        close(items.items.iter().map(|item| volume(&item.mesh)).sum(), cut);
    }
}

/// An opening that voids the wall and, in a file that names two hosts, the
/// part is cut from the part once.
#[test]
fn an_opening_of_both_is_cut_once() {
    let model = wall("#71=IFCRELVOIDSELEMENT('2YvctVUKr0kugbFTf53O71',$,$,$,#30,#60);");
    let asked = NetOptions::default().with_parent_openings(true);
    close(net(&model, OUTER, asked).unwrap(), 1.1);
}

#[test]
fn a_part_of_itself_is_refused() {
    let model = wall("#23=IFCRELAGGREGATES('2YvctVUKr0kugbFTf53O23',$,$,$,#40,(#10));");
    let asked = NetOptions::default().with_parent_openings(true);
    assert!(
        matches!(
            net(&model, INNER, asked),
            Err(GeometryError::CyclicChain { .. })
        ),
        "a cycle has no wholes"
    );
    close(net(&model, INNER, NetOptions::default()).unwrap(), 2.4);
}
