//! Profile boundaries that are one closed curve, and ellipse and B-spline
//! pieces of a composite (#452). Every profile is extruded by 1 m, so the
//! volume is its area, compared with the closed form.
#![cfg(feature = "compile-reference-backend")]

use std::f64::consts::PI;

use axiolid_core::Tolerance;
use axiolid_mesh::TriMesh;
use ifc_geometry::compile::compile_product_mesh;
use ifc_geometry::GeometryError;
use ifc_model::{Codec, EntityId};
use ifc_step::StepCodec;

/// The profile `#100` extruded by 1 m; angles in degrees, lengths in metres.
fn body(profile: &str) -> Result<TriMesh, GeometryError> {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
         FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;
#1=IFCPROJECT('0YvctVUKr0kugbFTf53O9L',$,'P',$,$,$,$,(#2),#3);
#2=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#4,$);
#3=IFCUNITASSIGNMENT((#5,#8));
#4=IFCAXIS2PLACEMENT3D(#6,$,$);
#5=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#6=IFCCARTESIANPOINT((0.,0.,0.));
#7=IFCDIRECTION((0.,0.,1.));
#8=IFCCONVERSIONBASEDUNIT(#9,.PLANEANGLEUNIT.,'DEGREE',#10);
#9=IFCDIMENSIONALEXPONENTS(0,0,0,0,0,0,0);
#10=IFCMEASUREWITHUNIT(IFCPLANEANGLEMEASURE(0.017453292519943295),#11);
#11=IFCSIUNIT(*,.PLANEANGLEUNIT.,$,.RADIAN.);
#20=IFCBUILDINGELEMENTPROXY('1YvctVUKr0kugbFTf53O9L',$,'P',$,$,#21,#22,$,$);
#21=IFCLOCALPLACEMENT($,#4);
#22=IFCPRODUCTDEFINITIONSHAPE($,$,(#23));
#23=IFCSHAPEREPRESENTATION(#2,'Body','SweptSolid',(#24));
#24=IFCEXTRUDEDAREASOLID(#100,#4,#7,1.);
#200=IFCAXIS2PLACEMENT2D(#201,#202);
#201=IFCCARTESIANPOINT((3.,1.));
#202=IFCDIRECTION((0.,1.));
#203=IFCAXIS2PLACEMENT2D(#204,$);
#204=IFCCARTESIANPOINT((0.,0.));
{profile}
ENDSEC;\nEND-ISO-10303-21;\n"
    );
    let model = StepCodec.read_bytes(text.as_bytes()).expect("parses");
    compile_product_mesh(&model, EntityId(20), Tolerance::MILLIMETRE)
        .map(|mesh| mesh.expect("a body"))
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

/// Chords within a millimetre of the curve: the area is off by no more than
/// the boundary's length times that.
#[track_caller]
fn has_area(profile: &str, area: f64, length: f64) -> TriMesh {
    let mesh = body(profile).unwrap_or_else(|error| panic!("{profile}: {error}"));
    let found = volume(&mesh);
    assert!(
        (found - area).abs() <= length * 1e-3,
        "{found}, not {area}\n{profile}"
    );
    mesh
}

const CLOSED: &str = "#100=IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,#101);";

#[test]
fn a_whole_circle_or_ellipse_is_a_boundary() {
    has_area(&format!("{CLOSED}\n#101=IFCCIRCLE(#200,1.);"), PI, 2.0 * PI);
    let mesh = has_area(&format!("{CLOSED}\n#101=IFCELLIPSE(#200,2.,0.5);"), PI, 9.0);
    // Turned a quarter: the long axis runs along y, about (3, 1).
    let (min, max) = (mesh.bounds().min, mesh.bounds().max);
    for (found, expected) in [(min.x, 2.5), (max.x, 3.5), (min.y, -1.0), (max.y, 3.0)] {
        assert!((found - expected).abs() < 1e-3, "{min:?} to {max:?}");
    }
    // A hole of another shape.
    has_area(
        "#100=IFCARBITRARYPROFILEDEFWITHVOIDS(.AREA.,$,#101,(#102));
#101=IFCCIRCLE(#200,2.);
#102=IFCELLIPSE(#200,1.,0.5);",
        4.0 * PI - 0.5 * PI,
        4.0 * PI + 5.0,
    );
}

#[test]
fn a_circle_trimmed_all_the_way_round_is_a_boundary() {
    has_area(
        &format!(
            "{CLOSED}
#101=IFCTRIMMEDCURVE(#102,(IFCPARAMETERVALUE(90.)),(IFCPARAMETERVALUE(450.)),.F.,.PARAMETER.);
#102=IFCCIRCLE(#200,1.);"
        )
        .replace(",.F.,", ",.T.,"),
        PI,
        2.0 * PI,
    );
}

/// Half an ellipse and its long axis, by parameters and by points.
#[test]
fn a_trimmed_ellipse_is_a_segment() {
    for trims in [
        "(IFCPARAMETERVALUE(0.)),(IFCPARAMETERVALUE(180.)),.T.,.PARAMETER.",
        "(#105),(#106),.T.,.CARTESIAN.",
        // Backwards along the lower half, met by the same axis reversed.
        "(#105),(#106),.F.,.CARTESIAN.",
    ] {
        has_area(
            &format!(
                "{CLOSED}
#101=IFCCOMPOSITECURVE((#110,#111),.F.);
#110=IFCCOMPOSITECURVESEGMENT(.CONTINUOUS.,.T.,#102);
#111=IFCCOMPOSITECURVESEGMENT(.CONTINUOUS.,.T.,#104);
#102=IFCTRIMMEDCURVE(#103,{trims});
#103=IFCELLIPSE(#203,2.,0.5);
#104=IFCPOLYLINE((#106,#105));
#105=IFCCARTESIANPOINT((2.,0.));
#106=IFCCARTESIANPOINT((-2.,0.));"
            ),
            PI / 2.0,
            9.0,
        );
    }
}

/// A closed uniform quadratic over the square (+-1, +-1) and a full circle as
/// a rational quadratic.
#[test]
fn a_closed_spline_is_a_boundary() {
    // Each control triangle (corner to edge midpoints) loses a third of its
    // area to the parabola: 4 - 4 x (1/2) / 3.
    has_area(
        &format!(
            "{CLOSED}
#101=IFCBSPLINECURVEWITHKNOTS(2,(#111,#112,#113,#114,#111,#112),.UNSPECIFIED.,.T.,.F.,(1,1,1,1,1,1,1,1,1),(0.,1.,2.,3.,4.,5.,6.,7.,8.),.UNIFORM_KNOTS.);
#111=IFCCARTESIANPOINT((-1.,-1.));
#112=IFCCARTESIANPOINT((1.,-1.));
#113=IFCCARTESIANPOINT((1.,1.));
#114=IFCCARTESIANPOINT((-1.,1.));"
        ),
        4.0 - 4.0 * 0.5 / 3.0,
        8.0,
    );
    let w = std::f64::consts::FRAC_1_SQRT_2;
    has_area(
        &format!(
            "{CLOSED}
#101=IFCRATIONALBSPLINECURVEWITHKNOTS(2,(#111,#112,#113,#114,#115,#116,#117,#118,#111),.CIRCULAR_ARC.,.T.,.F.,(3,2,2,2,3),(0.,1.,2.,3.,4.),.UNSPECIFIED.,(1.,{w},1.,{w},1.,{w},1.,{w},1.));
#111=IFCCARTESIANPOINT((1.,0.));
#112=IFCCARTESIANPOINT((1.,1.));
#113=IFCCARTESIANPOINT((0.,1.));
#114=IFCCARTESIANPOINT((-1.,1.));
#115=IFCCARTESIANPOINT((-1.,0.));
#116=IFCCARTESIANPOINT((-1.,-1.));
#117=IFCCARTESIANPOINT((0.,-1.));
#118=IFCCARTESIANPOINT((1.,-1.));"
        ),
        PI,
        2.0 * PI,
    );
}

/// A parabola over its chord, whole and trimmed to its first half.
#[test]
fn a_spline_piece_joins_a_polyline() {
    let profile = |parent: &str, end: &str| {
        format!(
            "{CLOSED}
#101=IFCCOMPOSITECURVE((#110,#111),.F.);
#110=IFCCOMPOSITECURVESEGMENT(.CONTINUOUS.,.T.,#104);
#111=IFCCOMPOSITECURVESEGMENT(.CONTINUOUS.,.F.,{parent});
#102=IFCTRIMMEDCURVE(#103,(IFCPARAMETERVALUE(0.)),(IFCPARAMETERVALUE(0.5)),.T.,.PARAMETER.);
#103=IFCBSPLINECURVEWITHKNOTS(2,(#112,#113,#114),.PARABOLIC_ARC.,.F.,.F.,(3,3),(0.,1.),.UNSPECIFIED.);
#104=IFCPOLYLINE((#112,{end}));
#112=IFCCARTESIANPOINT((0.,0.));
#113=IFCCARTESIANPOINT((1.,2.));
#114=IFCCARTESIANPOINT((2.,0.));
#115=IFCCARTESIANPOINT((1.,0.));
#116=IFCCARTESIANPOINT((1.,1.));"
        )
    };
    // y = x (2 - x): 4/3 over the whole chord, 2/3 over half of it.
    has_area(&profile("#103", "#114"), 4.0 / 3.0, 5.0);
    has_area(&profile("#102", "#115,#116"), 2.0 / 3.0, 4.0);
}

#[test]
fn what_does_not_close_or_is_not_stated_is_refused() {
    let half = body(&format!(
        "{CLOSED}
#101=IFCTRIMMEDCURVE(#102,(IFCPARAMETERVALUE(0.)),(IFCPARAMETERVALUE(180.)),.T.,.PARAMETER.);
#102=IFCCIRCLE(#200,1.);"
    ))
    .expect_err("half a circle bounds nothing");
    assert!(
        matches!(&half, GeometryError::Degenerate { entity, .. } if *entity == EntityId(101)),
        "{half:?}"
    );
    let outside = body(&format!(
        "{CLOSED}
#101=IFCTRIMMEDCURVE(#102,(IFCPARAMETERVALUE(0.)),(IFCPARAMETERVALUE(2.)),.T.,.PARAMETER.);
#102=IFCBSPLINECURVEWITHKNOTS(2,(#112,#113,#114),.PARABOLIC_ARC.,.F.,.F.,(3,3),(0.,1.),.UNSPECIFIED.);
#112=IFCCARTESIANPOINT((0.,0.));
#113=IFCCARTESIANPOINT((1.,2.));
#114=IFCCARTESIANPOINT((2.,0.));"
    ))
    .expect_err("past the last knot");
    assert!(matches!(outside, GeometryError::Degenerate { .. }));
    // An endless line and a tilted conic state no boundary.
    for (record, named) in [
        ("#101=IFCLINE(#204,#102);\n#102=IFCVECTOR(#202,1.);", 101),
        ("#101=IFCCIRCLE(#4,1.);", 4),
    ] {
        let error = body(&format!("{CLOSED}\n{record}")).expect_err(record);
        assert!(
            matches!(&error, GeometryError::Unsupported { entity, .. } if *entity == EntityId(named)),
            "{error:?}"
        );
    }
}
