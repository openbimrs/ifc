//! CSG trees and primitives (#641).

use ifc_geometry::solid::boolean::IfcBooleanOperator;
use ifc_geometry::{
    body_description, units, BodyKind, CsgOperand, CsgPrimitive, GeometryError, LocalSweepPath,
    ProfileParameters,
};
use ifc_model::{Codec, EntityId, Model};
use ifc_step::StepCodec;

use super::step::{close, metres, model, PRODUCT};

fn describe(model: &Model, product: EntityId) -> Result<CsgOperand, GeometryError> {
    let body = body_description(model, &units::resolve(model).expect("units"), product)?
        .expect("has a body");
    let item = body.sole_item().expect("one item");
    assert!(matches!(item.kind, BodyKind::Csg | BodyKind::CsgPrimitive));
    assert!(item.swept.is_none() && item.local_sweep.is_none());
    Ok(item.csg.clone().expect("a CSG item has its tree"))
}

/// The buildingSMART bath: an `IfcCsgSolid` of a 2000 x 800 x 800 mm block
/// less an extruded rounded rectangle at (1000, 400, 100) mm, mapped.
#[test]
fn the_bath_is_a_block_less_an_extrusion() {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/fixtures/ifclite-geometry/bath_csg_solid.ifc");
    let model = StepCodec.read_path(&path).expect("fixture parses");
    let CsgOperand::Boolean {
        item,
        operator,
        clipping,
        first,
        second,
        ..
    } = describe(&model, EntityId(225)).expect("describes")
    else {
        panic!("a boolean")
    };
    assert_eq!(item, EntityId(207), "the CSG solid is reported as its root");
    assert_eq!(operator, IfcBooleanOperator::Difference);
    assert!(!clipping);
    let CsgOperand::Primitive {
        item,
        primitive: CsgPrimitive::Block { x, y, z, .. },
        position,
        ..
    } = *first
    else {
        panic!("{first:?}")
    };
    assert_eq!(item, EntityId(200));
    assert!(close([x, y, z], [2.0, 0.8, 0.8]));
    assert!(position.is_identity(0.0));
    let CsgOperand::Swept { item, sweep, .. } = *second else {
        panic!("{second:?}")
    };
    assert_eq!(item, EntityId(206));
    assert!(matches!(
        sweep.profile.parameters,
        ProfileParameters::RoundedRectangle { .. }
    ));
    let position = sweep.position.expect("a Position");
    assert!(close(position.origin, [1.0, 0.4, 0.1]));
    let LocalSweepPath::Extrusion { depth, .. } = sweep.path else {
        panic!("{sweep:?}")
    };
    assert!(close([depth], [0.7]));
}

const PLACE: &str = "#101=IFCCARTESIANPOINT((1000.,2000.,3000.));
#102=IFCAXIS2PLACEMENT3D(#101,$,$);";

/// Every primitive with its dimensions named, not in slot order.
#[test]
fn every_primitive_states_its_dimensions_in_metres() {
    for (record, expected) in [
        ("IFCSPHERE(#102,500.)", "Sphere { radius: 0.5 }"),
        (
            "IFCRIGHTCIRCULARCYLINDER(#102,2000.,500.)",
            "RightCircularCylinder { height: 2.0, radius: 0.5 }",
        ),
        (
            "IFCRIGHTCIRCULARCONE(#102,2000.,500.)",
            "RightCircularCone { height: 2.0, bottom_radius: 0.5 }",
        ),
        (
            "IFCRECTANGULARPYRAMID(#102,4000.,2000.,500.)",
            "RectangularPyramid { x: 4.0, y: 2.0, height: 0.5 }",
        ),
    ] {
        let model = model(
            "IFC4",
            ".MILLI.",
            "1.,0.,0.",
            &format!("{PLACE}\n#103={record};"),
            "#103",
        );
        let CsgOperand::Primitive {
            primitive,
            position,
            ..
        } = describe(&model, PRODUCT).expect(record)
        else {
            panic!("{record}")
        };
        assert_eq!(format!("{primitive:?}"), expected);
        assert!(close(position.origin, [1.0, 2.0, 3.0]), "{record}");
    }
}

/// IFC2X3 puts a corner of the pyramid's base at `Position`, IFC4 its centre.
#[test]
fn a_pyramid_is_stated_about_the_centre_of_its_base() {
    for (schema, expected) in [
        ("IFC2X3", [3.0, 3.0, 3.0]),
        ("IFC4", [1.0, 2.0, 3.0]),
        ("IFC4X3_ADD2", [1.0, 2.0, 3.0]),
    ] {
        let model = model(
            schema,
            ".MILLI.",
            "1.,0.,0.",
            &format!("{PLACE}\n#103=IFCRECTANGULARPYRAMID(#102,4000.,2000.,500.);"),
            "#103",
        );
        let Ok(CsgOperand::Primitive { position, .. }) = describe(&model, PRODUCT) else {
            panic!("{schema}")
        };
        assert!(close(position.origin, expected), "{schema}: {position:?}");
    }
}

/// A clipped wall: the half space keeps its surface and side, a B-rep operand
/// is named.
#[test]
fn half_spaces_and_bodies_without_parameters_are_operands() {
    let tree = "#101=IFCCARTESIANPOINT((0.,0.,1.));
#102=IFCAXIS2PLACEMENT3D(#101,$,$);
#103=IFCBLOCK(#102,1.,1.,1.);
#104=IFCPLANE(#102);
#105=IFCHALFSPACESOLID(#104,.F.);
#106=IFCBOOLEANCLIPPINGRESULT(.DIFFERENCE.,#103,#105);
#107=IFCFACETEDBREP(#108);
#108=IFCCLOSEDSHELL(());
#109=IFCBOOLEANRESULT(.UNION.,#106,#107);";
    let CsgOperand::Boolean {
        operator,
        first,
        second,
        ..
    } = describe(&metres(tree, "#109"), PRODUCT).expect("describes")
    else {
        panic!("a boolean")
    };
    assert_eq!(operator, IfcBooleanOperator::Union);
    assert!(
        matches!(&*second, CsgOperand::Other { type_name, kind: BodyKind::Brep, .. }
        if type_name == "IFCFACETEDBREP")
    );
    let CsgOperand::Boolean {
        clipping, second, ..
    } = *first
    else {
        panic!("{first:?}")
    };
    assert!(clipping);
    assert!(matches!(
        *second,
        CsgOperand::HalfSpace {
            base_surface: EntityId(104),
            agreement: false,
            ..
        }
    ));
    assert_eq!(second.item(), EntityId(105));
}

#[test]
fn a_tree_that_cannot_be_described_refuses_the_body() {
    let block = "#101=IFCCARTESIANPOINT((0.,0.,1.));
#102=IFCAXIS2PLACEMENT3D(#101,$,$);
#103=IFCBLOCK(#102,1.,1.,1.);";
    let read = |tree: &str| {
        describe(&metres(&format!("{block}\n{tree}"), "#110"), PRODUCT).expect_err("refused")
    };
    assert!(matches!(
        read("#110=IFCBOOLEANRESULT(.UNION.,#103,#110);"),
        GeometryError::CyclicChain {
            entity: EntityId(110),
            ..
        }
    ));
    assert!(matches!(
        read("#110=IFCBOOLEANRESULT(.UNION.,#103,#199);"),
        GeometryError::MissingEntity {
            referrer: EntityId(110),
            missing: EntityId(199),
        }
    ));
    assert!(matches!(
        read("#110=IFCBOOLEANRESULT(.UNION.,#103,#111);\n#111=IFCBLOCK(#102,1.,0.,1.);"),
        GeometryError::Degenerate {
            entity: EntityId(111),
            ..
        }
    ));
    // Forty levels, each the union of the next with itself: 2^40 operands.
    let doubling: String = (110..150)
        .map(|id| {
            format!(
                "#{id}=IFCBOOLEANRESULT(.UNION.,#{next},#{next});\n",
                next = if id == 149 { 103 } else { id + 1 }
            )
        })
        .collect();
    assert!(matches!(
        read(&doubling),
        GeometryError::AggregateTooLarge { .. }
    ));
}
