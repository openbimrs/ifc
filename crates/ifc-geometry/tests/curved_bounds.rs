//! Exact bounds of bodies with curved profiles and surfaces (#826).
//!
//! Every shape is bounded in the product's own frame, against numbers worked
//! out by hand, and in a product turned about a skew axis at survey
//! coordinates, against a mesh a tenth of a millimetre fine: its
//! vertices lie on the surface, so the exact box holds them all and is at
//! most the mesh's chord error larger.
#![cfg(feature = "compile-reference-backend")]

use axiolid_core::{Aabb, Point3, Tolerance};
use ifc_geometry::compile::{
    compile_product_mesh, product_bounds, product_local_bounds, BoundsSource, ProductBounds,
};
use ifc_geometry::error::GeometryResult;
use ifc_model::{Codec, EntityId, Model};
use ifc_step::StepCodec;

const PRODUCT: EntityId = EntityId(20);
const FINE: f64 = 1e-4;

/// A product whose Body is `#100`, defined with whatever it needs by `body`.
fn model(body: &str) -> Model {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;
#1=IFCPROJECT('0YvctVUKr0kugbFTf53O01',$,'P',$,$,$,$,(#3),#2);
#2=IFCUNITASSIGNMENT((#4,#5));
#3=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-5,#8,$);
#4=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#5=IFCSIUNIT(*,.PLANEANGLEUNIT.,$,.RADIAN.);
#7=IFCCARTESIANPOINT((0.,0.,0.));
#8=IFCAXIS2PLACEMENT3D(#7,$,$);
#9=IFCDIRECTION((0.,0.,1.));
#10=IFCCARTESIANPOINT((4000.,-7000.,12.));
#11=IFCDIRECTION((1.,2.,2.));
#12=IFCDIRECTION((2.,1.,-2.));
#13=IFCAXIS2PLACEMENT3D(#10,#11,#12);
#14=IFCLOCALPLACEMENT($,#13);
#15=IFCDIRECTION((0.,1.,0.));
#16=IFCAXIS1PLACEMENT(#7,#15);
#17=IFCCARTESIANPOINT((1.,0.));
#18=IFCAXIS2PLACEMENT2D(#17,$);
#20=IFCBUILDINGELEMENTPROXY('0YvctVUKr0kugbFTf53O20',$,$,$,$,#14,#21,$,$);
#21=IFCPRODUCTDEFINITIONSHAPE($,$,(#22));
#22=IFCSHAPEREPRESENTATION(#3,'Body','SolidModel',(#100));
{body}
ENDSEC;\nEND-ISO-10303-21;\n"
    );
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

fn local(model: &Model) -> GeometryResult<Option<ProductBounds>> {
    product_local_bounds(model, PRODUCT, Tolerance::MILLIMETRE)
}

/// The greatest difference between two boxes along any axis.
fn apart(a: Aabb, b: Aabb) -> f64 {
    (a.min - b.min)
        .abs()
        .max((a.max - b.max).abs())
        .max_element()
}

/// `body` has the box `low` to `high` in its own frame, exactly, and agrees
/// with its fine mesh in the world.
fn assert_exact(name: &str, body: &str, low: [f64; 3], high: [f64; 3]) {
    let model = model(body);
    let own = local(&model).expect(name).expect("a body");
    assert_eq!(own.source, BoundsSource::Exact, "{name}");
    let expected = Aabb {
        min: Point3::from_array(low),
        max: Point3::from_array(high),
    };
    assert!(apart(own.aabb, expected) < 1e-12, "{name}: {:?}", own.aabb);

    let world = product_bounds(&model, PRODUCT, Tolerance::MILLIMETRE)
        .expect(name)
        .expect("a body");
    assert_eq!(world.source, BoundsSource::Exact, "{name}");
    let fine = Tolerance::new(FINE, Tolerance::MILLIMETRE.angular()).expect("a tolerance");
    let mesh = compile_product_mesh(&model, PRODUCT, fine)
        .expect(name)
        .expect("a body")
        .bounds();
    assert!(
        apart(world.aabb, mesh) < 1.1 * FINE,
        "{name}: {world:?} {mesh:?}"
    );
    let held = (world.aabb.min - mesh.min).max(mesh.max - world.aabb.max);
    assert!(held.max_element() < 1e-9, "{name}: {held}");
}

#[test]
fn extrusions_of_round_profiles() {
    let extruded = |profile: &str| format!("#100=IFCEXTRUDEDAREASOLID(#101,#8,#9,3.);\n{profile}");
    assert_exact(
        "circle",
        &extruded("#101=IFCCIRCLEPROFILEDEF(.AREA.,$,$,0.2);"),
        [-0.2, -0.2, 0.0],
        [0.2, 0.2, 3.0],
    );
    assert_exact(
        "hollow circle beside the origin",
        &extruded("#101=IFCCIRCLEHOLLOWPROFILEDEF(.AREA.,$,#18,0.2,0.01);"),
        [0.8, -0.2, 0.0],
        [1.2, 0.2, 3.0],
    );
    assert_exact(
        "ellipse turned by its position",
        &extruded(
            "#101=IFCELLIPSEPROFILEDEF(.AREA.,$,#102,0.3,0.1);
#102=IFCAXIS2PLACEMENT2D(#103,#104);
#103=IFCCARTESIANPOINT((0.,0.));
#104=IFCDIRECTION((0.,1.));",
        ),
        [-0.1, -0.3, 0.0],
        [0.1, 0.3, 3.0],
    );
    // Turned by 30 degrees: the corner circles of radius 0.2 stand at
    // (+-0.8, +-0.3) before the turn.
    let (sin, cos) = 30f64.to_radians().sin_cos();
    let (x, y) = (0.8 * cos + 0.3 * sin + 0.2, 0.8 * sin + 0.3 * cos + 0.2);
    assert_exact(
        "rounded rectangle turned by its position",
        &extruded(&format!(
            "#101=IFCROUNDEDRECTANGLEPROFILEDEF(.AREA.,$,#102,2.,1.,0.2);
#102=IFCAXIS2PLACEMENT2D(#103,#104);
#103=IFCCARTESIANPOINT((0.,0.));
#104=IFCDIRECTION(({cos:?},{sin:?}));"
        )),
        [-x, -y, 0.0],
        [x, y, 3.0],
    );
}

/// The first arc bulges from (1, 0) to (1, 1) through (1.5, 0.5). The second
/// is a quarter circle about (0, 0) from (0, 1) to (-1, 0): it passes its
/// leftmost point only at its end and its topmost at its start.
#[test]
fn extrusions_of_outlines_with_arcs() {
    assert_exact(
        "arcs",
        "#100=IFCEXTRUDEDAREASOLID(#101,#8,#9,3.);
#101=IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,#102);
#102=IFCINDEXEDPOLYCURVE(#103,(IFCLINEINDEX((1,2)),IFCARCINDEX((2,3,4)),IFCLINEINDEX((4,5)),IFCARCINDEX((5,6,7)),IFCLINEINDEX((7,1))),$);
#103=IFCCARTESIANPOINTLIST2D(((0.,0.),(1.,0.),(1.5,0.5),(1.,1.),(0.,1.),(-0.7071067811865476,0.7071067811865476),(-1.,0.)));",
        [-1.0, 0.0, 0.0],
        [1.5, 1.0, 3.0],
    );
}

#[test]
fn a_tapered_extrusion_reaches_as_far_as_its_larger_end() {
    assert_exact(
        "tapered",
        "#100=IFCEXTRUDEDAREASOLIDTAPERED(#101,#8,#9,3.,#102);
#101=IFCCIRCLEPROFILEDEF(.AREA.,$,$,0.2);
#102=IFCCIRCLEPROFILEDEF(.AREA.,$,$,0.3);",
        [-0.3, -0.3, 0.0],
        [0.3, 0.3, 3.0],
    );
}

/// Turning about +y sends +x to -z: a point at x = r lies at
/// (r cos t, y, -r sin t).
#[test]
fn revolutions() {
    let turned = |angle: f64, profile: &str| {
        format!("#100=IFCREVOLVEDAREASOLID(#101,#8,#16,{angle:?});\n#101={profile}")
    };
    let rectangle = "IFCRECTANGLEPROFILEDEF(.AREA.,$,#18,0.2,0.4);";
    let circle = "IFCCIRCLEPROFILEDEF(.AREA.,$,#18,0.1);";
    let degrees = |angle: f64| angle.to_radians();
    assert_exact(
        "quarter ring",
        &turned(degrees(90.0), rectangle),
        [0.0, -0.2, -1.1],
        [1.1, 0.2, 0.0],
    );
    assert_exact(
        "bend of 100 degrees",
        &turned(degrees(100.0), circle),
        [1.1 * degrees(100.0).cos(), -0.1, -1.1],
        [1.1, 0.1, 0.0],
    );
    assert_exact(
        "three quarters of a torus",
        &turned(degrees(270.0), circle),
        [-1.1, -0.1, -1.1],
        [1.1, 0.1, 1.1],
    );
    assert_exact(
        "full ring",
        &turned(degrees(360.0), rectangle),
        [-1.1, -0.2, -1.1],
        [1.1, 0.2, 1.1],
    );
}

/// The profile stands on the other side of the axis: the axis is x = 3.
#[test]
fn a_revolution_about_an_axis_beyond_its_profile() {
    assert_exact(
        "quarter ring about x = 3",
        "#100=IFCREVOLVEDAREASOLID(#101,#8,#102,1.5707963267948966);
#101=IFCRECTANGLEPROFILEDEF(.AREA.,$,#18,0.2,0.4);
#102=IFCAXIS1PLACEMENT(#103,#15);
#103=IFCCARTESIANPOINT((3.,0.,0.));",
        [0.9, -0.2, 0.0],
        [3.0, 0.2, 2.1],
    );
}

#[test]
fn primitives_and_their_union() {
    let csg = |primitive: &str| format!("#100=IFCCSGSOLID(#101);\n#101={primitive}");
    for (name, primitive, low, high) in [
        (
            "cylinder",
            "IFCRIGHTCIRCULARCYLINDER(#8,2.,0.5);",
            [-0.5, -0.5, 0.0],
            [0.5, 0.5, 2.0],
        ),
        (
            "cone",
            "IFCRIGHTCIRCULARCONE(#8,2.,0.5);",
            [-0.5, -0.5, 0.0],
            [0.5, 0.5, 2.0],
        ),
        ("sphere", "IFCSPHERE(#8,0.5);", [-0.5; 3], [0.5; 3]),
        (
            "pyramid",
            "IFCRECTANGULARPYRAMID(#8,2.,1.,3.);",
            [-1.0, -0.5, 0.0],
            [1.0, 0.5, 3.0],
        ),
        (
            "union",
            "IFCBOOLEANRESULT(.UNION.,#102,#103);
#102=IFCRIGHTCIRCULARCYLINDER(#8,2.,0.5);
#103=IFCSPHERE(#8,0.75);",
            [-0.75; 3],
            [0.75, 0.75, 2.0],
        ),
    ] {
        assert_exact(name, &csg(primitive), low, high);
    }
}

/// The operator turns the column by 90 degrees about z after stretching it
/// by 2 along its x, so the ellipse is long in y, and moves it by (5, 0, 0).
#[test]
fn a_mapped_column_stretched_along_one_axis() {
    assert_exact(
        "mapped",
        "#100=IFCMAPPEDITEM(#101,#102);
#101=IFCREPRESENTATIONMAP(#8,#103);
#102=IFCCARTESIANTRANSFORMATIONOPERATOR3DNONUNIFORM(#15,#104,#105,2.,#9,1.,1.);
#103=IFCSHAPEREPRESENTATION(#3,'Body','SweptSolid',(#106));
#104=IFCDIRECTION((-1.,0.,0.));
#105=IFCCARTESIANPOINT((5.,0.,0.));
#106=IFCEXTRUDEDAREASOLID(#107,#8,#9,3.);
#107=IFCCIRCLEPROFILEDEF(.AREA.,$,$,0.2);",
        [4.8, -0.4, 0.0],
        [5.2, 0.4, 3.0],
    );
}

/// Not known from the numbers alone: a cut, and a steel section.
#[test]
fn the_rest_is_still_measured_on_the_mesh() {
    for body in [
        "#100=IFCBOOLEANRESULT(.DIFFERENCE.,#102,#103);
#102=IFCRIGHTCIRCULARCYLINDER(#8,2.,0.5);
#103=IFCSPHERE(#8,0.75);",
        "#100=IFCEXTRUDEDAREASOLID(#101,#8,#9,3.);
#101=IFCISHAPEPROFILEDEF(.AREA.,$,$,0.2,0.3,0.01,0.015,0.02,$,$);",
    ] {
        let bounds = local(&model(body)).expect("bounds").expect("a body");
        assert_eq!(bounds.source, BoundsSource::Tessellated);
    }
}

/// A profile on both sides of its axis sweeps through itself, and a wall as
/// thick as the radius leaves no hollow: neither is read as a sound solid.
#[test]
fn unsound_numbers_are_left_to_the_compiler() {
    for body in [
        "#100=IFCREVOLVEDAREASOLID(#101,#8,#16,1.);
#101=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,0.2,0.4);",
        "#100=IFCEXTRUDEDAREASOLID(#101,#8,#9,3.);
#101=IFCCIRCLEHOLLOWPROFILEDEF(.AREA.,$,$,0.2,0.3);",
    ] {
        if let Ok(bounds) = local(&model(body)) {
            assert_eq!(
                bounds.expect("a body").source,
                BoundsSource::Tessellated,
                "{body}"
            );
        }
    }
}
