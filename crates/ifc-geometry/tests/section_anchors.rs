//! Where every parameterised section lies about its `Position`, and how large
//! it is (#747).
//!
//! IFC2X3 TC1 and IFC4 ADD2 TC1 put the origin at the centre of the bounding
//! box of every family. Extents and areas are derived by hand from the
//! published figures; radii and slopes are left out so that they are exact.
#![cfg(feature = "compile-reference-backend")]

use axiolid_core::Tolerance;
use axiolid_mesh::TriMesh;
use ifc_geometry::compile::compile_product_mesh;
use ifc_geometry::GeometryError;
use ifc_model::{Codec, EntityId};
use ifc_step::StepCodec;

/// The section extruded by 1 m along z, at the origin.
fn body(schema: &str, profile: &str) -> Result<TriMesh, GeometryError> {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
         FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('{schema}'));\nENDSEC;\nDATA;
#1=IFCPROJECT('0YvctVUKr0kugbFTf53O9L',$,'P',$,$,$,$,(#2),#3);
#2=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#4,$);
#3=IFCUNITASSIGNMENT((#5));
#4=IFCAXIS2PLACEMENT3D(#6,$,$);
#5=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#6=IFCCARTESIANPOINT((0.,0.,0.));
#7=IFCDIRECTION((0.,0.,1.));
#10=IFCBUILDINGELEMENTPROXY('1YvctVUKr0kugbFTf53O10',$,'P',$,$,#11,#12,$,$);
#11=IFCLOCALPLACEMENT($,#4);
#12=IFCPRODUCTDEFINITIONSHAPE($,$,(#13));
#13=IFCSHAPEREPRESENTATION(#2,'Body','SweptSolid',(#14));
#14=IFCEXTRUDEDAREASOLID(#15,#4,#7,1.);
#15={profile};
#16=IFCAXIS2PLACEMENT2D(#17,#18);
#17=IFCCARTESIANPOINT((1.,2.));
#18=IFCDIRECTION((0.,1.));
ENDSEC;\nEND-ISO-10303-21;\n"
    );
    let model = StepCodec.read_bytes(text.as_bytes()).expect("parses");
    compile_product_mesh(&model, EntityId(10), Tolerance::MILLIMETRE)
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

/// `(IFC4 parameters after Position, width, height, area)`; depths are 0.4 m.
const SECTIONS: [(&str, &str, f64, f64, f64); 12] = [
    ("IFCRECTANGLEPROFILEDEF", "0.3,0.4", 0.3, 0.4, 0.12),
    (
        "IFCISHAPEPROFILEDEF",
        "0.3,0.4,0.05,0.05,$,$,$",
        0.3,
        0.4,
        2.0 * 0.015 + 0.3 * 0.05,
    ),
    (
        "IFCASYMMETRICISHAPEPROFILEDEF",
        "0.3,0.4,0.05,0.05,$,0.2,0.05,$,$,$,$,$",
        0.3,
        0.4,
        0.015 + 0.01 + 0.3 * 0.05,
    ),
    (
        "IFCLSHAPEPROFILEDEF",
        "0.4,0.3,0.05,$,$,$",
        0.3,
        0.4,
        0.4 * 0.05 + 0.25 * 0.05,
    ),
    // Without a Width the legs are equal.
    (
        "IFCLSHAPEPROFILEDEF",
        "0.4,$,0.05,$,$,$",
        0.4,
        0.4,
        0.4 * 0.05 + 0.35 * 0.05,
    ),
    (
        "IFCTSHAPEPROFILEDEF",
        "0.4,0.3,0.05,0.05,$,$,$,$,$",
        0.3,
        0.4,
        0.015 + 0.35 * 0.05,
    ),
    (
        "IFCUSHAPEPROFILEDEF",
        "0.4,0.3,0.05,0.05,$,$,$",
        0.3,
        0.4,
        0.4 * 0.05 + 2.0 * 0.25 * 0.05,
    ),
    (
        "IFCCSHAPEPROFILEDEF",
        "0.4,0.3,0.05,0.1,$",
        0.3,
        0.4,
        0.4 * 0.05 + 2.0 * 0.25 * 0.05 + 2.0 * 0.05 * 0.05,
    ),
    // Both flanges measured over the web: 2 x 0.3 less the web counted twice.
    (
        "IFCZSHAPEPROFILEDEF",
        "0.4,0.3,0.05,0.05,$,$",
        0.55,
        0.4,
        0.4 * 0.05 + 2.0 * 0.25 * 0.05,
    ),
    (
        "IFCTRAPEZIUMPROFILEDEF",
        "0.3,0.1,0.4,0.1",
        0.3,
        0.4,
        0.2 * 0.4,
    ),
    // The top overhangs the bottom to the right, and to the left.
    (
        "IFCTRAPEZIUMPROFILEDEF",
        "0.3,0.1,0.4,0.4",
        0.5,
        0.4,
        0.2 * 0.4,
    ),
    (
        "IFCTRAPEZIUMPROFILEDEF",
        "0.3,0.1,0.4,-0.2",
        0.5,
        0.4,
        0.2 * 0.4,
    ),
];

#[test]
fn every_section_is_centred_on_its_bounding_box() {
    for (family, parameters, width, height, area) in SECTIONS {
        let at_origin = body("IFC4", &format!("{family}(.AREA.,$,$,{parameters})"))
            .unwrap_or_else(|error| panic!("{family}: {error}"));
        let (min, max) = (at_origin.bounds().min, at_origin.bounds().max);
        let expected = axiolid_core::Vec3::new(width / 2.0, height / 2.0, 1.0);
        assert!(
            (max - expected).length() < 1e-12 && (min + expected.with_z(0.0)).length() < 1e-12,
            "{family}({parameters}): {min:?} to {max:?}"
        );
        let found = volume(&at_origin);
        assert!(
            (found - area).abs() < 1e-12,
            "{family}({parameters}): area {found}, not {area}"
        );

        // Position (1, 2), turned a quarter: width and height swap.
        let placed = body("IFC4", &format!("{family}(.AREA.,$,#16,{parameters})"))
            .unwrap_or_else(|error| panic!("{family}: {error}"));
        let centre = (placed.bounds().min + placed.bounds().max) / 2.0;
        let size = placed.bounds().max - placed.bounds().min;
        assert!(
            (centre - axiolid_core::Vec3::new(1.0, 2.0, 0.5)).length() < 1e-12
                && (size - axiolid_core::Vec3::new(height, width, 1.0)).length() < 1e-12,
            "{family}({parameters}) at Position: {centre:?}, {size:?}"
        );
    }
}

/// IFC2X3 states the same origin; its records end in the centre of gravity,
/// which is a property and moves nothing.
#[test]
fn the_ifc2x3_records_lie_the_same() {
    for (profile, width) in [
        (
            "IFCLSHAPEPROFILEDEF(.AREA.,$,#4,0.4,0.3,0.05,$,$,$,-0.05,-0.08)",
            0.3,
        ),
        (
            "IFCUSHAPEPROFILEDEF(.AREA.,$,#4,0.4,0.3,0.05,0.05,$,$,$,-0.04)",
            0.3,
        ),
        (
            "IFCCSHAPEPROFILEDEF(.AREA.,$,#4,0.4,0.3,0.05,0.1,$,-0.02)",
            0.3,
        ),
    ] {
        let profile = profile.replace("#4,", "#19,")
            + ";\n#19=IFCAXIS2PLACEMENT2D(#20,$);\n#20=IFCCARTESIANPOINT((0.,0.))";
        let bounds = body("IFC2X3", &profile).expect("compiles").bounds();
        assert!(
            (bounds.max.x - width / 2.0).abs() < 1e-12,
            "{profile}: {bounds:?}"
        );
        assert!(
            (bounds.min.x + width / 2.0).abs() < 1e-12,
            "{profile}: {bounds:?}"
        );
        assert!((bounds.max.y - 0.2).abs() < 1e-12, "{profile}: {bounds:?}");
    }
}

#[test]
fn a_z_flange_no_wider_than_its_web_is_degenerate() {
    let error = body(
        "IFC4",
        "IFCZSHAPEPROFILEDEF(.AREA.,$,$,0.4,0.05,0.05,0.05,$,$)",
    )
    .expect_err("refused");
    assert!(
        matches!(&error, GeometryError::Degenerate { entity, .. } if *entity == EntityId(15)),
        "{error:?}"
    );
}
