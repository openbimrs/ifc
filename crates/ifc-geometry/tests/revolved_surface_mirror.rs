//! An `IfcSurfaceOfRevolution` under a mirroring placement keeps its
//! parameterisation (#714): the part a trim or a face takes of it is the
//! mirror image of the part it takes unmirrored.
//!
//! The surface is the cone from radius 1 at z = 0 to radius 2 at z = 1 about
//! world Z, its generatrix at `u = 0` in the plane y = 0. The quarter
//! `u` in [0, 90 degrees] lies at x >= 0, y >= 0, and under a mirror in y at
//! x >= 0, y <= 0. The quarter turned the wrong way would come back to y >= 0.
#![cfg(feature = "compile-reference-backend")]

use axiolid_core::{Point3, Tolerance};
use axiolid_curve::Curve3;
use axiolid_mesh::TriMesh;
use axiolid_model::{GeometryNode, SurfaceRelation};
use ifc_geometry::compile::compile_product_mesh;
use ifc_geometry::lower::{lower_representation_item, LoweringSession};
use ifc_geometry::transform::Transform;
use ifc_geometry::units;
use ifc_model::{Codec, EntityId, Model};
use ifc_step::StepCodec;

const PROXY: EntityId = EntityId(10);
const CONE: EntityId = EntityId(20);

/// A proxy whose body is the quarter as an `IfcAdvancedFace` (#50), mapped by
/// an operator whose `Axis2` is `axis2`; the cone is #20.
fn model(schema: &str, axis2: &str) -> Model {
    let text = format!(
        "ISO-10303-21;
HEADER;
FILE_DESCRIPTION((''),'2;1');
FILE_NAME('','',(''),(''),'','','');
FILE_SCHEMA(('{schema}'));
ENDSEC;
DATA;
#1=IFCPROJECT('0YvctVUKr0kugbFTf53O9L',$,'P',$,$,$,$,(#2),#3);
#2=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#4,$);
#3=IFCUNITASSIGNMENT((#5,#6));
#4=IFCAXIS2PLACEMENT3D(#7,$,$);
#5=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#6=IFCSIUNIT(*,.PLANEANGLEUNIT.,$,.RADIAN.);
#7=IFCCARTESIANPOINT((0.,0.,0.));
#10=IFCBUILDINGELEMENTPROXY('1YvctVUKr0kugbFTf53O9L',$,'Quarter',$,$,#11,#12,$,$);
#11=IFCLOCALPLACEMENT($,#4);
#12=IFCPRODUCTDEFINITIONSHAPE($,$,(#13));
#13=IFCSHAPEREPRESENTATION(#2,'Body','MappedRepresentation',(#14));
#14=IFCMAPPEDITEM(#15,#17);
#15=IFCREPRESENTATIONMAP(#4,#16);
#16=IFCSHAPEREPRESENTATION(#2,'Body','SurfaceModel',(#52));
#17=IFCCARTESIANTRANSFORMATIONOPERATOR3D($,#18,#7,1.,$);
#18=IFCDIRECTION({axis2});
#20=IFCSURFACEOFREVOLUTION(#21,#25,#28);
#21=IFCARBITRARYOPENPROFILEDEF(.CURVE.,$,#22);
#22=IFCBSPLINECURVEWITHKNOTS(1,(#23,#24),.UNSPECIFIED.,.F.,.F.,(2,2),(0.,1.),.UNSPECIFIED.);
#23=IFCCARTESIANPOINT((1.,0.));
#24=IFCCARTESIANPOINT((2.,1.));
#25=IFCAXIS2PLACEMENT3D(#7,#26,#27);
#26=IFCDIRECTION((0.,-1.,0.));
#27=IFCDIRECTION((1.,0.,0.));
#28=IFCAXIS1PLACEMENT(#7,#29);
#29=IFCDIRECTION((0.,1.,0.));
#30=IFCCARTESIANPOINT((1.,0.,0.));
#31=IFCCARTESIANPOINT((0.,1.,0.));
#32=IFCCARTESIANPOINT((0.,2.,1.));
#33=IFCCARTESIANPOINT((2.,0.,1.));
#34=IFCCARTESIANPOINT((0.,0.,1.));
#35=IFCAXIS2PLACEMENT3D(#34,$,$);
#36=IFCCIRCLE(#4,1.);
#37=IFCCIRCLE(#35,2.);
#38=IFCPOLYLINE((#31,#32));
#39=IFCPOLYLINE((#30,#33));
#50=IFCADVANCEDFACE((#53),#20,.T.);
#51=IFCOPENSHELL((#50));
#52=IFCSHELLBASEDSURFACEMODEL((#51));
#53=IFCFACEOUTERBOUND(#54,.T.);
#54=IFCEDGELOOP((#61,#62,#63,#64));
#55=IFCVERTEXPOINT(#30);
#56=IFCVERTEXPOINT(#31);
#57=IFCVERTEXPOINT(#32);
#58=IFCVERTEXPOINT(#33);
#61=IFCORIENTEDEDGE(*,*,#71,.T.);
#62=IFCORIENTEDEDGE(*,*,#72,.T.);
#63=IFCORIENTEDEDGE(*,*,#73,.F.);
#64=IFCORIENTEDEDGE(*,*,#74,.F.);
#71=IFCEDGECURVE(#55,#56,#36,.T.);
#72=IFCEDGECURVE(#56,#57,#38,.T.);
#73=IFCEDGECURVE(#58,#57,#37,.T.);
#74=IFCEDGECURVE(#55,#58,#39,.T.);
ENDSEC;
END-ISO-10303-21;
"
    );
    StepCodec
        .read_bytes(text.as_bytes())
        .expect("fixture parses")
}

fn area(mesh: &TriMesh) -> f64 {
    mesh.triangles()
        .map(|t| {
            let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
            0.5 * (b - a).cross(c - a).length()
        })
        .sum()
}

/// The quarter on the `side` of y = 0: on the cone, filling its area,
/// reaching the far corner and nowhere on the other side.
fn assert_quarter(mesh: &TriMesh, side: f64, what: &str) {
    assert!(!mesh.positions.is_empty(), "{what}: empty");
    for p in &mesh.positions {
        assert!((p.x.hypot(p.y) - (1.0 + p.z)).abs() < 1e-9, "{what}: {p:?}");
        assert!(p.x > -1e-9 && p.y * side > -1e-9, "{what}: {p:?}");
    }
    let corner = mesh
        .positions
        .iter()
        .any(|p| (p.x.abs() + (p.y - 2.0 * side).abs() + (p.z - 1.0).abs()) < 1e-9);
    assert!(corner, "{what}: reaches (0, {}, 1)", 2.0 * side);
    // pi (r1 + r2) slant / 4
    let expected = std::f64::consts::PI * 3.0 * 2.0_f64.sqrt() / 4.0;
    let area = area(mesh);
    assert!((area - expected).abs() < 1e-2, "{what}: area {area}");
}

/// The neutral relation holds, at `u`, its generatrix turned right-handed by
/// `u` about `axis_direction`. Read there, `u` = 90 degrees must be the mirror
/// image of the unmirrored surface's.
#[test]
fn a_mirroring_frame_keeps_the_direction_of_u() {
    let model = model("IFC4", "(0.,1.,0.)");
    let mut mirror = Transform::identity();
    mirror.basis[1] = [0.0, -1.0, 0.0];
    for (frame, side) in [(Transform::identity(), 1.0), (mirror, -1.0)] {
        let scale = units::resolve(&model).expect("units");
        let mut session = LoweringSession::new(&model, &scale);
        let root = lower_representation_item(&mut session, CONE, frame).expect("lowers");
        let lowered = session.finish(root).expect("a valid graph");
        let Some(GeometryNode::SurfaceRelation(SurfaceRelation::Revolution {
            swept_curve,
            axis_origin,
            axis_direction,
        })) = lowered.graph.get(lowered.root)
        else {
            panic!("a revolution");
        };
        let Some(GeometryNode::Curve3(Curve3::BSpline(generatrix))) =
            lowered.graph.get(*swept_curve)
        else {
            panic!("a B-spline generatrix");
        };
        // The generatrix's end, (2, 0, 1), turned a quarter about the axis:
        // axis x (p - along) + along.
        let axis = axis_direction.normalize();
        let end = *generatrix.control_points.last().expect("two poles") - *axis_origin;
        let along = axis * axis.dot(end);
        let turned = *axis_origin + along + axis.cross(end - along);
        assert!(
            (turned - Point3::new(0.0, 2.0 * side, 1.0)).length() < 1e-12,
            "side {side}: {turned:?}"
        );
    }
}

#[test]
fn an_advanced_face_of_a_mirroring_mapped_item_is_the_mirrored_face() {
    for schema in ["IFC4", "IFC4X3_ADD2"] {
        for (axis2, side) in [("(0.,1.,0.)", 1.0), ("(0.,-1.,0.)", -1.0)] {
            let mesh = compile_product_mesh(&model(schema, axis2), PROXY, Tolerance::MILLIMETRE)
                .unwrap_or_else(|error| panic!("{schema}, side {side}: {error}"))
                .expect("a body");
            assert_quarter(&mesh, side, &format!("{schema}, side {side}"));
        }
    }
}
