//! Each leaf item of a Body with the openings subtracted (#665).
//!
//! The wall #10, turned and moved, has two items: a core 4 x 0.2 x 3 (#30,
//! 2.4 m3) and a cladding 4 x 0.05 x 3 in front of it (#40, 0.6 m3), the
//! cladding reached through a map. The door #20, 1 x 2 and deeper than both, is
//! cut from each; the niche #50, 1 x 0.1 x 1 from the back, reaches the core
//! only.
#![cfg(feature = "compile-reference-backend")]

use axiolid_core::Tolerance;
use axiolid_mesh::TriMesh;
use ifc_geometry::compile::{
    compile_product_item_meshes, compile_product_item_meshes_net, compile_product_mesh_net,
    ItemNetMeshes,
};
use ifc_geometry::error::{GeometryError, GeometryResult};
use ifc_geometry::lower::NetOptions;
use ifc_model::{Codec, EntityId, Model};
use ifc_step::StepCodec;

const TOL: Tolerance = Tolerance::MILLIMETRE;
const WALL: EntityId = EntityId(10);

const BASE: &str = "#1=IFCPROJECT('0YvctVUKr0kugbFTf53O9L',$,'P',$,$,$,$,(#2),#3);
#2=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#4,$);
#3=IFCUNITASSIGNMENT((#5));
#4=IFCAXIS2PLACEMENT3D(#6,$,$);
#5=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#6=IFCCARTESIANPOINT((0.,0.,0.));
#7=IFCDIRECTION((0.,0.,1.));
#8=IFCAXIS2PLACEMENT2D(#9,$);
#9=IFCCARTESIANPOINT((0.,0.));
#10=IFCWALL('1YvctVUKr0kugbFTf53O9L',$,'Wall',$,$,#11,#12,$,$);
#11=IFCLOCALPLACEMENT($,#13);
#12=IFCPRODUCTDEFINITIONSHAPE($,$,(#16));
#13=IFCAXIS2PLACEMENT3D(#14,#7,#15);
#14=IFCCARTESIANPOINT((100.,50.,3.));
#15=IFCDIRECTION((0.6,0.8,0.));
#16=IFCSHAPEREPRESENTATION(#2,'Body','SolidModel',(#30,#45));
#30=IFCEXTRUDEDAREASOLID(#31,#4,#7,3.);
#31=IFCRECTANGLEPROFILEDEF(.AREA.,$,#8,4.,0.2);
#40=IFCEXTRUDEDAREASOLID(#41,#42,#7,3.);
#41=IFCRECTANGLEPROFILEDEF(.AREA.,$,#8,4.,0.05);
#42=IFCAXIS2PLACEMENT3D(#43,$,$);
#43=IFCCARTESIANPOINT((0.,0.125,0.));
#44=IFCSHAPEREPRESENTATION(#2,'Body','SweptSolid',(#40));
#45=IFCMAPPEDITEM(#46,#47);
#46=IFCREPRESENTATIONMAP(#4,#44);
#47=IFCCARTESIANTRANSFORMATIONOPERATOR3D($,$,#6,1.,$);
";

const OPENINGS: &str =
    "#20=IFCOPENINGELEMENT('2YvctVUKr0kugbFTf53O20',$,'Door',$,$,#21,#22,$,.OPENING.);
#21=IFCLOCALPLACEMENT(#11,#23);
#22=IFCPRODUCTDEFINITIONSHAPE($,$,(#26));
#23=IFCAXIS2PLACEMENT3D(#24,$,$);
#24=IFCCARTESIANPOINT((-1.,0.,0.));
#26=IFCSHAPEREPRESENTATION(#2,'Body','SweptSolid',(#27));
#27=IFCEXTRUDEDAREASOLID(#28,#4,#7,2.);
#28=IFCRECTANGLEPROFILEDEF(.AREA.,$,#8,1.,0.6);
#29=IFCRELVOIDSELEMENT('3YvctVUKr0kugbFTf53O29',$,$,$,#10,#20);
#50=IFCOPENINGELEMENT('2YvctVUKr0kugbFTf53O50',$,'Niche',$,$,#51,#52,$,.RECESS.);
#51=IFCLOCALPLACEMENT(#11,#53);
#52=IFCPRODUCTDEFINITIONSHAPE($,$,(#56));
#53=IFCAXIS2PLACEMENT3D(#54,$,$);
#54=IFCCARTESIANPOINT((1.,-0.05,1.));
#56=IFCSHAPEREPRESENTATION(#2,'Body','SweptSolid',(#57));
#57=IFCEXTRUDEDAREASOLID(#58,#4,#7,1.);
#58=IFCRECTANGLEPROFILEDEF(.AREA.,$,#8,1.,0.1);
#59=IFCRELVOIDSELEMENT('3YvctVUKr0kugbFTf53O59',$,$,$,#10,#50);
";

fn parse(data: &str) -> Model {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
         FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\n\
         ENDSEC;\nDATA;\n{data}ENDSEC;\nEND-ISO-10303-21;\n"
    );
    StepCodec
        .read_bytes(text.as_bytes())
        .expect("fixture parses")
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

fn net(model: &Model) -> GeometryResult<ItemNetMeshes> {
    compile_product_item_meshes_net(model, WALL, NetOptions::default(), TOL)
        .map(|net| net.expect("a body"))
}

#[test]
fn every_opening_is_cut_from_every_item() {
    let model = parse(&format!("{BASE}{OPENINGS}"));
    let net = net(&model).expect("compiles");
    assert_eq!(net.openings, [EntityId(20), EntityId(50)]);
    let items: Vec<_> = net
        .items
        .iter()
        .map(|item| (item.item.0, item.mapped_by.clone()))
        .collect();
    assert_eq!(items, [(30, vec![]), (40, vec![EntityId(45)])]);
    // Core: 2.4 - 1 x 0.2 x 2 - 1 x 0.1 x 1. Cladding: 0.6 - 1 x 0.05 x 2.
    for (item, expected) in net.items.iter().zip([1.9, 0.5]) {
        let volume = volume(&item.mesh);
        assert!((volume - expected).abs() < 1e-9, "{}: {volume}", item.item);
    }
    let whole = compile_product_mesh_net(&model, WALL, TOL)
        .expect("compiles")
        .expect("a body");
    let (sum, whole) = (
        net.items.iter().map(|i| volume(&i.mesh)).sum::<f64>(),
        volume(&whole.mesh),
    );
    assert!((sum - whole).abs() < 1e-9, "{sum} against {whole}");
    // World coordinates, as the gross item meshes.
    let gross = compile_product_item_meshes(&model, WALL, TOL)
        .expect("compiles")
        .expect("a body");
    for (net, gross) in net.items.iter().zip(&gross) {
        let (net, gross) = (net.mesh.bounds(), gross.mesh.bounds());
        assert!((net.min - gross.min).length() < 1e-9);
        assert!((net.max - gross.max).length() < 1e-9);
    }
}

#[test]
fn without_openings_the_items_are_the_gross_ones() {
    let model = parse(BASE);
    let net = net(&model).expect("compiles");
    let gross = compile_product_item_meshes(&model, WALL, TOL)
        .expect("compiles")
        .expect("a body");
    assert!(net.openings.is_empty());
    assert_eq!(net.items.len(), gross.len());
    for (net, gross) in net.items.iter().zip(&gross) {
        assert_eq!((net.item, &net.mapped_by), (gross.item, &gross.mapped_by));
        assert_eq!(net.mesh, gross.mesh, "bit for bit");
        assert_eq!(net.closure, gross.closure);
    }
}

#[test]
fn a_refusal_names_the_opening_or_the_item() {
    let broken = OPENINGS.replace("'SweptSolid',(#27)", "'SweptSolid',(#99)");
    let error = net(&parse(&format!("{BASE}{broken}"))).expect_err("refused");
    assert!(
        matches!(error, GeometryError::OpeningNotSubtracted { host, opening, .. }
            if host == WALL && opening == EntityId(20)),
        "{error:?}"
    );
    // A surface item of a voided host is no operand of a cut.
    let surface = BASE.replace("(#30,#45)", "(#30,#60)");
    let model = parse(&format!(
        "{surface}{OPENINGS}#60=IFCSHELLBASEDSURFACEMODEL((#61));
#61=IFCOPENSHELL((#62));
#62=IFCFACE((#63));
#63=IFCFACEOUTERBOUND(#64,.T.);
#64=IFCPOLYLOOP((#65,#66,#67));
#65=IFCCARTESIANPOINT((0.,1.,0.));
#66=IFCCARTESIANPOINT((1.,1.,0.));
#67=IFCCARTESIANPOINT((0.,1.,1.));
"
    ));
    let error = net(&model).expect_err("refused");
    assert!(
        matches!(&error, GeometryError::Unsupported { entity, .. } if *entity == EntityId(60)),
        "{error:?}"
    );
}
