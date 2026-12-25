//! Open profiles along arcs, splines and composites (#452).
#![cfg(feature = "compile-reference-backend")]

use std::f64::consts::PI;

use axiolid_core::Tolerance;
use axiolid_curve::Curve2;
use axiolid_model::{CurveRelation, GeometryNode, TrimSelector};
use ifc_geometry::compile::{compile_product_mesh, compile_product_mesh_reported, MeshClosure};
use ifc_geometry::lower::{lower_open_profile_node, LoweredGeometry, LoweringSession};
use ifc_geometry::{units, GeometryError};
use ifc_model::{Codec, EntityId, Model};
use ifc_step::StepCodec;

/// A model whose product extrudes profile `#100` by 1 m; metres and radians.
fn model(profile: &str) -> Model {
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
#8=IFCSIUNIT(*,.PLANEANGLEUNIT.,$,.RADIAN.);
#20=IFCBUILDINGELEMENTPROXY('1YvctVUKr0kugbFTf53O9L',$,'P',$,$,#21,#22,$,$);
#21=IFCLOCALPLACEMENT($,#4);
#22=IFCPRODUCTDEFINITIONSHAPE($,$,(#23));
#23=IFCSHAPEREPRESENTATION(#2,'Body','SweptSolid',(#24));
#24=IFCEXTRUDEDAREASOLID(#100,#4,#7,1.);
{profile}
{PIECES}
ENDSEC;\nEND-ISO-10303-21;\n"
    );
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

/// #101 a quarter circle of 2 m from (2, 0) to (0, 2); #102 the same and a
/// straight 1 m on from (0, 2) to (-1, 2); #103 that walked backwards; #104 a
/// parabola; #105 a whole circle.
const PIECES: &str =
    "#101=IFCTRIMMEDCURVE(#110,(IFCPARAMETERVALUE(0.)),(IFCPARAMETERVALUE(1.5707963267948966)),.T.,.PARAMETER.);
#102=IFCCOMPOSITECURVE((#120,#121),.F.);
#103=IFCCOMPOSITECURVE((#122,#123),.F.);
#104=IFCBSPLINECURVEWITHKNOTS(2,(#130,#131,#132),.PARABOLIC_ARC.,.F.,.F.,(3,3),(0.,1.),.UNSPECIFIED.);
#105=IFCCIRCLE(#111,2.);
#110=IFCCIRCLE(#111,2.);
#111=IFCAXIS2PLACEMENT2D(#112,$);
#112=IFCCARTESIANPOINT((0.,0.));
#120=IFCCOMPOSITECURVESEGMENT(.CONTINUOUS.,.T.,#101);
#121=IFCCOMPOSITECURVESEGMENT(.DISCONTINUOUS.,.T.,#124);
#122=IFCCOMPOSITECURVESEGMENT(.CONTINUOUS.,.F.,#124);
#123=IFCCOMPOSITECURVESEGMENT(.DISCONTINUOUS.,.F.,#101);
#124=IFCPOLYLINE((#125,#126));
#125=IFCCARTESIANPOINT((0.,2.));
#126=IFCCARTESIANPOINT((-1.,2.));
#130=IFCCARTESIANPOINT((0.,0.));
#131=IFCCARTESIANPOINT((1.,2.));
#132=IFCCARTESIANPOINT((2.,0.));";

fn open(curve: u64) -> Result<LoweredGeometry, GeometryError> {
    let model = model(&format!(
        "#100=IFCARBITRARYOPENPROFILEDEF(.CURVE.,$,#{curve});"
    ));
    let scale = units::resolve(&model).expect("units");
    let mut session = LoweringSession::new(&model, &scale);
    let root = lower_open_profile_node(&mut session, EntityId(100))?;
    // The graph admits only a bounded open 2D path.
    Ok(session.finish(root).expect("the graph validates"))
}

fn path(lowered: &LoweredGeometry) -> &GeometryNode {
    let Some(GeometryNode::OpenProfile(profile)) = lowered.graph.get(lowered.root) else {
        panic!("an open profile")
    };
    lowered.graph.get(profile.path).expect("its path")
}

/// Start and end parameters and whether a piece runs with its basis.
fn trims(node: &GeometryNode) -> (f64, f64, bool) {
    let GeometryNode::CurveRelation(CurveRelation::Trimmed {
        start,
        end,
        sense_agreement,
        ..
    }) = node
    else {
        panic!("a trim: {node:?}")
    };
    let (&[TrimSelector::Parameter(a)], &[TrimSelector::Parameter(b)]) =
        (start.as_slice(), end.as_slice())
    else {
        panic!("by parameters")
    };
    (a, b, *sense_agreement)
}

#[test]
fn an_open_profile_keeps_its_exact_path() {
    let arc = open(101).expect("lowers");
    assert_eq!(trims(path(&arc)), (0.0, PI / 2.0, true));

    let spline = open(104).expect("lowers");
    assert!(matches!(
        path(&spline),
        GeometryNode::Curve2(Curve2::BSpline(_))
    ));

    for (curve, arc_at, expected) in [
        (102, 0, (0.0, PI / 2.0, true)),
        (103, 1, (PI / 2.0, 0.0, false)),
    ] {
        let chain = open(curve).expect("lowers");
        let GeometryNode::CurveRelation(CurveRelation::Composite { segments }) = path(&chain)
        else {
            panic!("a chain")
        };
        assert_eq!(segments.len(), 2);
        let piece = chain.graph.get(segments[arc_at].curve).expect("a piece");
        assert_eq!(trims(piece), expected);
    }
}

#[test]
fn a_closed_path_is_no_open_profile() {
    let error = open(105).expect_err("a whole circle");
    assert!(
        matches!(&error, GeometryError::Degenerate { entity, .. } if *entity == EntityId(105)),
        "{error:?}"
    );
}

/// A band of 0.2 m along a path, 1 m high, is closed and has the volume of its
/// length: the sides once faced inwards (axiolid/kernel#543, #749).
#[test]
fn a_centre_line_makes_a_closed_band() {
    let parabola = {
        // x = 2t, y = 4t(1 - t), by Simpson's rule.
        let speed = |t: f64| (4.0 + (4.0 - 8.0 * t).powi(2)).sqrt();
        let n = 1000;
        let sum: f64 = (0..=n)
            .map(|i| {
                let weight = if i == 0 || i == n {
                    1.0
                } else {
                    2.0 + 2.0 * f64::from(i % 2)
                };
                weight * speed(f64::from(i) / f64::from(n))
            })
            .sum();
        sum / (3.0 * f64::from(n))
    };
    let bars = "#140=IFCPOLYLINE((#130,#141));\n#141=IFCCARTESIANPOINT((1.,0.));
#142=IFCPOLYLINE((#130,#141,#143));\n#143=IFCCARTESIANPOINT((1.,1.));";
    for (curve, length) in [
        (140, 1.0),
        (142, 2.0),
        (101, PI),
        (102, PI + 1.0),
        (103, PI + 1.0),
        (104, parabola),
    ] {
        let model = model(&format!(
            "#100=IFCCENTERLINEPROFILEDEF(.AREA.,$,#{curve},0.2);\n{bars}"
        ));
        let mesh = compile_product_mesh_reported(&model, EntityId(20), Tolerance::MILLIMETRE)
            .unwrap_or_else(|error| panic!("#{curve}: {error}"))
            .expect("a Body");
        assert_eq!(mesh.closure, MeshClosure::Solid, "#{curve}");
        let (triangles, _) = mesh.mesh.indices.as_chunks::<3>();
        let volume: f64 = triangles
            .iter()
            .map(|triangle| {
                let [a, b, c] = triangle.map(|index| mesh.mesh.positions[index as usize]);
                a.dot(b.cross(c)) / 6.0
            })
            .sum();
        let expected = 0.2 * length;
        assert!(
            (volume - expected).abs() < 2e-3,
            "#{curve}: {volume} is not {expected}"
        );
    }
}

#[test]
fn a_closed_centre_line_is_refused() {
    let model = model("#100=IFCCENTERLINEPROFILEDEF(.AREA.,$,#105,0.2);");
    let error =
        compile_product_mesh(&model, EntityId(20), Tolerance::MILLIMETRE).expect_err("a circle");
    assert!(
        matches!(&error, GeometryError::Degenerate { entity, .. } if *entity == EntityId(105)),
        "{error:?}"
    );
}
