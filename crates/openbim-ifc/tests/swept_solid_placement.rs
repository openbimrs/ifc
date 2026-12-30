//! A sweep along a directrix stands where its product stands (#827).
//!
//! The directrix lies in the solid's own frame, so `Position` and the
//! placement of the product each apply once.
#![cfg(all(feature = "mesh", feature = "ifc4", feature = "step"))]

use ifc::{product_meshes_with, Codec, EntityId, Model, ProductMeshOptions, StepCodec};

const PLAIN: EntityId = EntityId(20);
const POSITIONED: EntityId = EntityId(30);
const MAPPED: EntityId = EntityId(40);

/// Three bars of 0.1 x 0.1 m along 1 m of the solid's Y axis, in a product
/// that stands at (10, 20, 0) and is turned by 90 degrees: one without
/// `Position`, one with, and one through an `IfcMappedItem`.
///
/// `sweep` is the entity type and `last` its attribute after `EndParam`.
fn model(schema: &str, sweep: &str, last: &str) -> Model {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('{schema}'));\nENDSEC;\nDATA;
#1=IFCPROJECT('0YvctVUKr0kugbFTf53O01',$,'P',$,$,$,$,(#3),#2);
#2=IFCUNITASSIGNMENT((#4));
#3=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-5,#8,$);
#4=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#7=IFCCARTESIANPOINT((0.,0.,0.));
#8=IFCAXIS2PLACEMENT3D(#7,$,$);
#9=IFCDIRECTION((0.,0.,1.));
#10=IFCDIRECTION((0.,1.,0.));
#11=IFCCARTESIANPOINT((10.,20.,0.));
#12=IFCAXIS2PLACEMENT3D(#11,#9,#10);
#13=IFCLOCALPLACEMENT($,#12);
#14=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,0.1,0.1);
#15=IFCCARTESIANPOINT((0.,1.,0.));
#16=IFCPOLYLINE((#7,#15));
#17=IFCPLANE(#8);
#20=IFCBUILDINGELEMENTPROXY('0YvctVUKr0kugbFTf53O20',$,'Plain',$,$,#13,#21,$,$);
#21=IFCPRODUCTDEFINITIONSHAPE($,$,(#22));
#22=IFCSHAPEREPRESENTATION(#3,'Body','AdvancedSweptSolid',(#23));
#23={sweep}(#14,$,#16,$,$,{last});
#30=IFCBUILDINGELEMENTPROXY('0YvctVUKr0kugbFTf53O30',$,'Positioned',$,$,#13,#31,$,$);
#31=IFCPRODUCTDEFINITIONSHAPE($,$,(#32));
#32=IFCSHAPEREPRESENTATION(#3,'Body','AdvancedSweptSolid',(#33));
#33={sweep}(#14,#34,#16,$,$,{last});
#34=IFCAXIS2PLACEMENT3D(#35,#9,#10);
#35=IFCCARTESIANPOINT((1.,2.,3.));
#40=IFCBUILDINGELEMENTPROXY('0YvctVUKr0kugbFTf53O40',$,'Mapped',$,$,#13,#41,$,$);
#41=IFCPRODUCTDEFINITIONSHAPE($,$,(#42));
#42=IFCSHAPEREPRESENTATION(#3,'Body','MappedRepresentation',(#43));
#43=IFCMAPPEDITEM(#44,#45);
#44=IFCREPRESENTATIONMAP(#8,#22);
#45=IFCCARTESIANTRANSFORMATIONOPERATOR3D($,$,#46,$,$);
#46=IFCCARTESIANPOINT((5.,0.,0.));
ENDSEC;\nEND-ISO-10303-21;\n"
    );
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

/// The mesh of `product` lies between `low` and `high` in the product's
/// frame.
fn assert_box(model: &Model, product: EntityId, low: [f64; 3], high: [f64; 3]) {
    let mesh = product_meshes_with(model, Some(&[product]), ProductMeshOptions::default())
        .remove(0)
        .1
        .expect("meshes");
    for axis in 0..3 {
        let values = || mesh.positions.iter().skip(axis).step_by(3).copied();
        let least = f64::from(values().fold(f32::INFINITY, f32::min));
        let most = f64::from(values().fold(f32::NEG_INFINITY, f32::max));
        assert!(
            (least - low[axis]).abs() < 1e-5 && (most - high[axis]).abs() < 1e-5,
            "{product:?} axis {axis}: {least}..{most}, expected {}..{}",
            low[axis],
            high[axis]
        );
    }
}

fn assert_placed_once(model: &Model) {
    assert_box(model, PLAIN, [-0.05, 0.0, -0.05], [0.05, 1.0, 0.05]);
    // Position maps (x, y, z) to (1 - y, 2 + x, 3 + z).
    assert_box(model, POSITIONED, [0.0, 1.95, 2.95], [1.0, 2.05, 3.05]);
    assert_box(model, MAPPED, [4.95, 0.0, -0.05], [5.05, 1.0, 0.05]);
}

#[test]
fn a_fixed_reference_sweep_is_placed_once() {
    assert_placed_once(&model("IFC4", "IFCFIXEDREFERENCESWEPTAREASOLID", "#9"));
}

#[test]
fn a_surface_curve_sweep_is_placed_once() {
    assert_placed_once(&model("IFC4", "IFCSURFACECURVESWEPTAREASOLID", "#17"));
}

#[cfg(feature = "ifc4x3")]
#[test]
fn a_directrix_derived_sweep_is_placed_once() {
    assert_placed_once(&model(
        "IFC4X3_ADD2",
        "IFCDIRECTRIXDERIVEDREFERENCESWEPTAREASOLID",
        "#9",
    ));
}
