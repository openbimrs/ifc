//! `IfcAnnotationFillArea` as a planar surface and as its boundaries (#642,
//! #710), and the IFC2X3 crane rail section (#459).
#![cfg(feature = "compile-reference-backend")]

use std::f64::consts::PI;

use axiolid_core::Tolerance;
use axiolid_mesh::TriMesh;
use ifc_geometry::compile::{
    compile_product_curves, compile_product_mesh, compile_product_mesh_for, CompiledPolyline,
    MeshClosure,
};
use ifc_geometry::{GeometryError, RepresentationPurpose};
use ifc_model::{Codec, EntityId, Model};
use ifc_step::StepCodec;

const TOL: Tolerance = Tolerance::MILLIMETRE;
const NOTE: EntityId = EntityId(10);
const FILL: EntityId = EntityId(30);

fn parse(schema: &str, data: &str) -> Model {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
         FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('{schema}'));\n\
         ENDSEC;\nDATA;
#1=IFCPROJECT('0YvctVUKr0kugbFTf53O9L',$,'P',$,$,$,$,(#2),#3);
#2=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#4,$);
#3=IFCUNITASSIGNMENT((#5));
#4=IFCAXIS2PLACEMENT3D(#6,$,$);
#5=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);
#6=IFCCARTESIANPOINT((0.,0.,0.));
#7=IFCDIRECTION((0.,0.,1.));
{data}
ENDSEC;\nEND-ISO-10303-21;\n"
    );
    StepCodec
        .read_bytes(text.as_bytes())
        .expect("fixture parses")
}

/// An annotation at (10, 0, 0) m whose items are `items`.
fn note(schema: &str, items: &str, data: &str) -> Model {
    parse(
        schema,
        &format!(
            "#10=IFCANNOTATION('1YvctVUKr0kugbFTf53O9L',$,'Fill',$,$,#11,#12);
#11=IFCLOCALPLACEMENT($,#13);
#12=IFCPRODUCTDEFINITIONSHAPE($,$,(#16));
#13=IFCAXIS2PLACEMENT3D(#14,$,$);
#14=IFCCARTESIANPOINT((10000.,0.,0.));
#16=IFCSHAPEREPRESENTATION(#2,'Annotation','Annotation2D',({items}));
{data}"
        ),
    )
}

/// 4 x 3 m with a circular hole of radius 0.5 m about (1, 1), in 2D.
const FLAT: &str = "#30=IFCANNOTATIONFILLAREA(#31,(#40));
#31=IFCPOLYLINE((#32,#33,#34,#35,#32));
#32=IFCCARTESIANPOINT((0.,0.));
#33=IFCCARTESIANPOINT((4000.,0.));
#34=IFCCARTESIANPOINT((4000.,3000.));
#35=IFCCARTESIANPOINT((0.,3000.));
#40=IFCCIRCLE(#41,500.);
#41=IFCAXIS2PLACEMENT2D(#42,$);
#42=IFCCARTESIANPOINT((1000.,1000.));";

fn mesh(model: &Model) -> Result<(TriMesh, MeshClosure), GeometryError> {
    compile_product_mesh_for(model, NOTE, RepresentationPurpose::Annotation, TOL)
        .map(|mesh| mesh.expect("an area"))
        .map(|mesh| (mesh.mesh, mesh.closure))
}

fn area(mesh: &TriMesh) -> f64 {
    mesh.triangles()
        .map(|t| {
            let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
            0.5 * (b - a).cross(c - a).length()
        })
        .sum()
}

#[test]
fn a_fill_area_is_a_planar_surface_without_its_inner_boundaries() {
    for schema in ["IFC2X3", "IFC4", "IFC4X3_ADD2"] {
        let (mesh, closure) = mesh(&note(schema, "#30", FLAT)).expect("compiles");
        assert_eq!(closure, MeshClosure::Surface);
        let expected = 12.0 - PI * 0.25;
        let found = area(&mesh);
        // The hole is chorded within a millimetre.
        assert!(
            found >= expected && found - expected <= PI * 1e-3,
            "{schema}: {found}, expected {expected}"
        );
        let bounds = mesh.bounds();
        assert_eq!(bounds.min.to_array(), [10.0, 0.0, 0.0]);
        assert_eq!(bounds.max.to_array(), [14.0, 3.0, 0.0]);
    }
}

/// 3D boundaries state their plane: level at 2.5 m, and a wall-like area
/// turned 45 degrees about z and standing upright.
#[test]
fn a_3d_fill_area_lies_in_the_plane_of_its_boundary() {
    let level = "#30=IFCANNOTATIONFILLAREA(#31,$);
#31=IFCINDEXEDPOLYCURVE(#32,(IFCLINEINDEX((1,2,3)),IFCARCINDEX((3,4,1))),.F.);
#32=IFCCARTESIANPOINTLIST3D(((0.,0.,2500.),(2000.,0.,2500.),(2000.,2000.,2500.),(0.,2000.,2500.)));";
    let (found, _) = mesh(&note("IFC4", "#30", level)).expect("compiles");
    // Half a 2 m square and half the disc over its diagonal.
    let expected = 2.0 + PI;
    assert!((area(&found) - expected).abs() < 1e-2, "{}", area(&found));
    assert!(found.positions.iter().all(|p| p.z == 2.5));

    let upright = "#30=IFCANNOTATIONFILLAREA(#31,$);
#31=IFCPOLYLINE((#32,#33,#34,#35,#32));
#32=IFCCARTESIANPOINT((0.,0.,0.));
#33=IFCCARTESIANPOINT((3000.,3000.,0.));
#34=IFCCARTESIANPOINT((3000.,3000.,1000.));
#35=IFCCARTESIANPOINT((0.,0.,1000.));";
    let (found, _) = mesh(&note("IFC4", "#30", upright)).expect("compiles");
    assert!((area(&found) - 3.0 * 2.0_f64.sqrt()).abs() < 1e-9);
    for p in &found.positions {
        assert!((p.x - 10.0 - p.y).abs() < 1e-9, "in its plane: {p:?}");
    }
    let bounds = found.bounds();
    assert!((bounds.max - bounds.min).to_array()[2] - 1.0 < 1e-9);
}

#[test]
fn a_boundary_without_one_plane_is_refused_by_name() {
    let bent = "#30=IFCANNOTATIONFILLAREA(#31,$);
#31=IFCPOLYLINE((#32,#33,#34,#35,#32));
#32=IFCCARTESIANPOINT((0.,0.,0.));
#33=IFCCARTESIANPOINT((1000.,0.,0.));
#34=IFCCARTESIANPOINT((1000.,1000.,0.));
#35=IFCCARTESIANPOINT((0.,1000.,500.));";
    let line = bent
        .replace("(1000.,1000.,0.)", "(2000.,0.,0.)")
        .replace("(0.,1000.,500.)", "(3000.,0.,0.)");
    let mixed = format!("{}\n#36=IFCPOLYLINE((#32,#33,#34,#32));", FLAT)
        .replace("(#31,(#40))", "(#31,(#50))")
        + "\n#50=IFCPOLYLINE((#51,#52,#53,#51));
#51=IFCCARTESIANPOINT((100.,100.,0.));
#52=IFCCARTESIANPOINT((200.,100.,0.));
#53=IFCCARTESIANPOINT((100.,200.,0.));";
    for (what, data, reason) in [
        ("bent", bent.to_owned(), "leave their plane"),
        ("collinear", line, "no area"),
        ("mixed", mixed, "mix 2D and 3D"),
    ] {
        match mesh(&note("IFC4", "#30", &data)).expect_err(what) {
            GeometryError::Degenerate { entity, detail, .. } => {
                assert_eq!(entity, FILL, "{what}");
                assert!(detail.contains(reason), "{what}: {detail}");
            }
            other => panic!("{what}: {other:?}"),
        }
    }
}

fn ends(polyline: &CompiledPolyline) -> ([f64; 3], usize, bool) {
    (
        polyline.points[0].to_array(),
        polyline.points.len(),
        polyline.closed,
    )
}

/// The curves reader returns a fill area's boundaries beside the curves,
/// also from a mapped plan symbol.
#[test]
fn the_curves_reader_returns_the_boundaries() {
    let data = format!(
        "{FLAT}
#60=IFCPOLYLINE((#32,#34));
#70=IFCMAPPEDITEM(#71,#73);
#71=IFCREPRESENTATIONMAP(#4,#72);
#72=IFCSHAPEREPRESENTATION(#2,'Annotation','Annotation2D',(#30,#60));
#73=IFCCARTESIANTRANSFORMATIONOPERATOR3D($,$,#74,1.,$);
#74=IFCCARTESIANPOINT((0.,5000.,0.));"
    );
    let read = |items| {
        compile_product_curves(
            &note("IFC4", items, &data),
            NOTE,
            RepresentationPurpose::Annotation,
            TOL,
        )
        .expect("compiles")
        .expect("a representation")
    };
    let own = read("#60,#30");
    assert_eq!(
        own.polylines.len(),
        1,
        "the boundaries are not curves of it"
    );
    assert_eq!(own.skipped.len(), 1);
    let [area] = own.fill_areas.as_slice() else {
        panic!("{own:?}")
    };
    assert_eq!(area.item, FILL);
    assert_eq!(area.outer.curve, Some(EntityId(31)));
    assert_eq!(ends(&area.outer), ([10.0, 0.0, 0.0], 5, true));
    assert_eq!(area.outer.deviation.bound, 0.0);
    let [hole] = area.inner.as_slice() else {
        panic!("{area:?}")
    };
    assert_eq!(hole.curve, Some(EntityId(40)));
    assert!(hole.closed && hole.deviation.bound <= TOL.linear());

    let mapped = read("#70");
    assert_eq!(mapped.polylines.len(), 1);
    assert!(
        mapped.skipped.is_empty(),
        "not an item of the representation"
    );
    let [area] = mapped.fill_areas.as_slice() else {
        panic!("{mapped:?}")
    };
    assert_eq!(ends(&area.outer), ([10.0, 5.0, 0.0], 5, true));
    assert_eq!(area.inner.len(), 1);
}

/// DIN 536 A100: h1 95, b2 200, b1 100, web 60; the slope change and depths
/// as the figure names them.
fn rail(radius: &str) -> Model {
    parse(
        "IFC2X3",
        &format!(
            "#10=IFCBUILDINGELEMENTPROXY('1YvctVUKr0kugbFTf53O9L',$,'Rail',$,$,#11,#12,$,$);
#11=IFCLOCALPLACEMENT($,#4);
#12=IFCPRODUCTDEFINITIONSHAPE($,$,(#16));
#16=IFCSHAPEREPRESENTATION(#2,'Body','SweptSolid',(#17));
#17=IFCEXTRUDEDAREASOLID(#18,#4,#7,1000.);
#18=IFCCRANERAILASHAPEPROFILEDEF(.AREA.,'A100',#19,95.,200.,{radius},100.,45.5,40.,60.,100.,12.,30.,17.,41.);
#19=IFCAXIS2PLACEMENT2D(#20,$);
#20=IFCCARTESIANPOINT((0.,0.));"
        ),
    )
}

/// The outline's area in m2: head, head slope, web, and the base in its two
/// slopes, each a trapezium of the figure.
fn rail_area(radius: f64) -> f64 {
    let head = 100.0 * 40.0 + (100.0 + 60.0) / 2.0 * 5.5;
    let web = 60.0 * (95.0 - 45.5 - 30.0);
    let base = 100.0 * (17.0 + 12.0) / 2.0 // outside BaseWidth4, both sides
        + 40.0 * (17.0 + 30.0) / 2.0 // from BaseWidth4 to the web
        + 60.0 * 30.0;
    let rounding = 2.0 * (1.0 - PI / 4.0) * radius * radius;
    (head + web + base - rounding) * 1e-6
}

#[test]
fn a_crane_rail_has_the_outline_of_the_figure() {
    for (radius, value) in [("$", 0.0), ("10.", 10.0)] {
        let mesh = compile_product_mesh(&rail(radius), NOTE, TOL)
            .expect("compiles")
            .expect("a body");
        let base = mesh.positions[0];
        let volume: f64 = mesh
            .triangles()
            .map(|t| {
                let [a, b, c] = t.map(|i| mesh.positions[i as usize] - base);
                a.dot(b.cross(c)) / 6.0
            })
            .sum();
        let expected = rail_area(value);
        // Rounded edges are chorded within a millimetre over 2 x 15.7 mm.
        assert!(
            volume <= expected + 1e-12
                && expected - volume <= if value > 0.0 { 3.2e-5 } else { 1e-12 },
            "radius {radius}: {volume}, expected {expected}"
        );
        let bounds = mesh.bounds();
        assert!((bounds.min - axiolid_core::Vec3::new(-0.1, -0.0475, 0.0)).length() < 1e-12);
        assert!((bounds.max - axiolid_core::Vec3::new(0.1, 0.0475, 1.0)).length() < 1e-12);
    }
}

#[test]
fn a_crane_rail_that_does_not_fit_itself_is_degenerate() {
    let error = compile_product_mesh(&rail("60."), NOTE, TOL).expect_err("refused");
    assert!(
        matches!(&error, GeometryError::Degenerate { entity, .. } if *entity == EntityId(18)),
        "{error:?}"
    );
}
