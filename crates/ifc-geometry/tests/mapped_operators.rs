//! Mapped swept solids under operators that mirror or scale unevenly (#453):
//! volume, orientation and position of what the operator makes of a wedge.
#![cfg(feature = "compile-reference-backend")]

use axiolid_core::Tolerance;
use ifc_geometry::compile::{compile_product_mesh_reported, MeshClosure};
use ifc_model::{Codec, EntityId};
use ifc_step::StepCodec;

/// The right triangle (0,0) (2,0) (0,1), extruded by 3 m: 3 m3, and not its
/// own mirror image.
fn wedge(operator: &str) -> (f64, [f64; 3], [f64; 3], [f64; 3]) {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
         FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;
#1=IFCPROJECT('0YvctVUKr0kugbFTf53O01',$,'P',$,$,$,$,(#2),#3);
#2=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#4,$);
#3=IFCUNITASSIGNMENT((#5));
#4=IFCAXIS2PLACEMENT3D(#6,$,$);
#5=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#6=IFCCARTESIANPOINT((0.,0.,0.));
#7=IFCDIRECTION((0.,0.,1.));
#8=IFCDIRECTION((-1.,0.,0.));
#9=IFCDIRECTION((0.,1.,0.));
#10=IFCBUILDINGELEMENTPROXY('0YvctVUKr0kugbFTf53O10',$,'W',$,$,#11,#12,$,$);
#11=IFCLOCALPLACEMENT($,#4);
#12=IFCPRODUCTDEFINITIONSHAPE($,$,(#13));
#13=IFCSHAPEREPRESENTATION(#2,'Body','MappedRepresentation',(#14));
#14=IFCMAPPEDITEM(#15,#20);
#15=IFCREPRESENTATIONMAP(#4,#16);
#16=IFCSHAPEREPRESENTATION(#2,'Body','SweptSolid',(#17));
#17=IFCEXTRUDEDAREASOLID(#18,$,#7,3.);
#18=IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,#19);
#19=IFCPOLYLINE((#21,#22,#23,#21));
#20={operator};
#21=IFCCARTESIANPOINT((0.,0.));
#22=IFCCARTESIANPOINT((2.,0.));
#23=IFCCARTESIANPOINT((0.,1.));
ENDSEC;\nEND-ISO-10303-21;\n"
    );
    let model = StepCodec.read_bytes(text.as_bytes()).expect("parses");
    let compiled = compile_product_mesh_reported(&model, EntityId(10), Tolerance::MILLIMETRE)
        .expect("compiles")
        .expect("a body");
    assert_eq!(compiled.closure, MeshClosure::Solid, "{operator}");
    let mesh = compiled.mesh;
    let (mut volume, mut moment) = (0.0, [0.0; 3]);
    for t in mesh.triangles() {
        let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
        let part = a.dot(b.cross(c)) / 6.0;
        volume += part;
        let centre = (a + b + c) / 4.0;
        for (sum, value) in moment.iter_mut().zip(centre.to_array()) {
            *sum += part * value;
        }
    }
    let bounds = mesh.bounds();
    (
        volume,
        moment.map(|value| value / volume),
        bounds.min.to_array(),
        bounds.max.to_array(),
    )
}

#[test]
fn an_operator_makes_of_a_wedge_what_it_says() {
    // (operator, scale per axis, x mirrored)
    let uneven = "IFCCARTESIANTRANSFORMATIONOPERATOR3DNONUNIFORM";
    for (operator, scale, sign) in [
        (
            "IFCCARTESIANTRANSFORMATIONOPERATOR3D(#8,#9,#6,1.,#7)".to_owned(),
            [1.0, 1.0, 1.0],
            -1.0,
        ),
        (
            format!("{uneven}($,$,#6,2.,$,0.5,3.)"),
            [2.0, 0.5, 3.0],
            1.0,
        ),
        (
            format!("{uneven}(#8,#9,#6,2.,#7,0.5,3.)"),
            [2.0, 0.5, 3.0],
            -1.0,
        ),
    ] {
        let (volume, centre, min, max) = wedge(&operator);
        let expected = 3.0 * scale.iter().product::<f64>();
        // Positive: the mirrored one is turned right side out again.
        assert!(
            (volume - expected).abs() < 1e-9,
            "{operator}: {volume}, not {expected}"
        );
        // A triangle's centroid is a third along both legs.
        let centroid = [2.0 / 3.0 * scale[0] * sign, scale[1] / 3.0, 1.5 * scale[2]];
        let far = [2.0 * scale[0] * sign, scale[1], 3.0 * scale[2]];
        for k in 0..3 {
            assert!(
                (centre[k] - centroid[k]).abs() < 1e-9,
                "{operator}: centroid {centre:?}, not {centroid:?}"
            );
            assert!(
                (min[k] - far[k].min(0.0)).abs() < 1e-12,
                "{operator}: {min:?}"
            );
            assert!(
                (max[k] - far[k].max(0.0)).abs() < 1e-12,
                "{operator}: {max:?}"
            );
        }
    }
}
