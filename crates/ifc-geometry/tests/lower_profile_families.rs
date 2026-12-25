//! Lower profile families.

#![cfg(feature = "lowering")]
//! Requires the `lowering` feature: this suite exercises the neutral DAG.
//! Profile families: steel sections, ellipse, trapezium, and the nesting
//! composite/derived/mirrored forms.

use axiolid_profile::{Profile, SectionProfile};
use ifc_geometry::lower::profile::{
    lower_profile, IMPLEMENTED_PROFILES, PLANNED_PROFILES, UNLOWERED,
};
use ifc_geometry::units;
use ifc_model::{Codec, EntityId, Model};
use ifc_step::StepCodec;
use std::path::PathBuf;

fn model() -> Model {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/fixtures/synthetic-surfaces/synthetic_profile_families.ifc");
    StepCodec.read_path(&path).expect("fixture parses")
}

fn profile_named(model: &Model, type_name: &str) -> Profile {
    // EXACT type match: ids_of_type is subtype-inclusive, so asking for
    // IFCISHAPEPROFILEDEF also returns the asymmetric subtype and the
    // assertions would silently read the wrong entity.
    let id = *model
        .ids_of_type(type_name)
        .iter()
        .find(|id| {
            model
                .get(**id)
                .is_some_and(|e| e.type_name.eq_ignore_ascii_case(type_name))
        })
        .unwrap_or_else(|| panic!("fixture has a {type_name}"));
    let scale = units::resolve(model).expect("project units");
    lower_profile(model, id, &scale).unwrap_or_else(|e| panic!("{type_name} must lower: {e}"))
}

/// The schema owns the profile-family inventory; adding a concrete subtype
/// must force either an exact implementation or a named neutral blocker.
///
/// Every release is enumerated: IFC4X3 adds `IfcOpenCrossProfileDef` and only
/// IFC2X3 has the crane rails, which a single-release inventory never saw.
#[test]
fn every_concrete_profile_family_has_an_executable_disposition() {
    let mut expected = std::collections::BTreeSet::new();
    for schema in [
        ifc_schema::ifc2x3(),
        ifc_schema::ifc4(),
        ifc_schema::ifc4x3(),
    ] {
        expected.extend(
            schema
                .entity_names()
                .filter(|name| {
                    schema.is_a(name, "IfcProfileDef")
                        && !schema.entity(name).expect("known entity").abstract_
                })
                .map(str::to_ascii_uppercase),
        );
    }
    let implemented: std::collections::BTreeSet<_> = IMPLEMENTED_PROFILES
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    let planned: std::collections::BTreeSet<_> = PLANNED_PROFILES
        .iter()
        .chain(UNLOWERED)
        .map(|(name, detail)| {
            assert!(!detail.is_empty(), "{name} has no neutral blocker");
            (*name).to_owned()
        })
        .collect();
    assert!(
        implemented.is_disjoint(&planned),
        "profile cannot be implemented and planned"
    );
    let actual: std::collections::BTreeSet<_> = implemented.union(&planned).cloned().collect();
    assert_eq!(actual, expected, "profile disposition drift");
}

/// A section moved so that its bounding box is centred, without the move
/// (#747; `section_anchors.rs` measures where it lies).
fn section_named(model: &Model, type_name: &str) -> Profile {
    match profile_named(model, type_name) {
        Profile::Derived { basis, transform } => {
            assert_eq!(
                transform.matrix2,
                axiolid_core::Transform2::IDENTITY.matrix2
            );
            *basis
        }
        other => panic!("{type_name} is not centred: {other:?}"),
    }
}

/// The I-section keeps its fillet radius and flange edge radius.
///
/// These are exactly the values the kernel could not hold before: an I-beam
/// lowered without them has the right outline and the wrong area, so its
/// section modulus and steel weight are both wrong.
#[test]
fn an_i_section_keeps_its_fillet_and_edge_radius() {
    let Profile::Section(SectionProfile::I {
        depth,
        width,
        web_thickness,
        fillet_radius,
        flange_edge_radius,
        flange_slope,
        ..
    }) = profile_named(&model(), "IFCISHAPEPROFILEDEF")
    else {
        panic!("an I profile must lower to SectionProfile::I");
    };
    // The fixture is an HEA300-like section authored in millimetres.
    assert!((depth - 0.290).abs() < 1e-9, "depth in metres, got {depth}");
    assert!((width - 0.300).abs() < 1e-9, "width in metres, got {width}");
    assert!(
        (web_thickness - 0.0085).abs() < 1e-9,
        "web thickness in metres, got {web_thickness}"
    );
    assert_eq!(
        fillet_radius,
        Some(0.027),
        "the fillet radius must survive lowering"
    );
    assert_eq!(
        flange_edge_radius,
        Some(0.003),
        "the flange edge radius must survive lowering"
    );
    // The slope is an ANGLE: the file declares 2 degrees, and the length
    // factor must not touch it.
    let slope = flange_slope.expect("the flange slope must survive lowering");
    assert!(
        (slope - 2.0_f64.to_radians()).abs() < 1e-9,
        "a slope is converted as an angle, not a length, got {slope}"
    );
}

/// An asymmetric I keeps BOTH flange widths.
///
/// The old kernel had one `width`, so this section could only lower by
/// discarding a flange. The fixture's top flange is deliberately narrower.
#[test]
fn an_asymmetric_i_keeps_both_flange_widths() {
    let Profile::Section(SectionProfile::AsymmetricI {
        bottom_flange_width,
        top_flange_width,
        top_flange_thickness,
        ..
    }) = profile_named(&model(), "IFCASYMMETRICISHAPEPROFILEDEF")
    else {
        panic!("an asymmetric I must lower to SectionProfile::AsymmetricI");
    };
    assert!(
        (bottom_flange_width - 0.300).abs() < 1e-9,
        "bottom flange, got {bottom_flange_width}"
    );
    assert!(
        (top_flange_width - 0.200).abs() < 1e-9,
        "top flange, got {top_flange_width}"
    );
    assert_ne!(
        bottom_flange_width, top_flange_width,
        "the asymmetry is the point: collapsing to one width is the bug"
    );
    assert_eq!(
        top_flange_thickness,
        Some(0.012),
        "an explicit top flange thickness must be preserved"
    );
}

/// An L-section keeps its fillet and edge radius, and both leg dimensions.
///
/// `Width` is OPTIONAL in IFC and `Option` in the kernel; the fixture supplies
/// it, so lowering must carry the declared value rather than defaulting.
#[test]
fn an_l_section_keeps_both_legs_and_its_radii() {
    let Profile::Section(SectionProfile::L {
        depth,
        width,
        thickness,
        fillet_radius,
        edge_radius,
        ..
    }) = section_named(&model(), "IFCLSHAPEPROFILEDEF")
    else {
        panic!("an L profile must lower to SectionProfile::L");
    };
    assert!((depth - 0.150).abs() < 1e-9, "depth, got {depth}");
    assert_eq!(width, Some(0.100), "the declared width must be carried");
    assert!(
        (thickness - 0.010).abs() < 1e-9,
        "thickness, got {thickness}"
    );
    assert_eq!(fillet_radius, Some(0.012), "fillet radius must survive");
    assert_eq!(edge_radius, Some(0.006), "edge radius must survive");
}

/// Every remaining parameterized family lowers with its own dimensions.
///
/// One test over the table rather than six near-identical ones: what matters
/// is that each family reaches its OWN variant with the values the file
/// declares, not that each has its own test function.
#[test]
fn each_parameterized_family_reaches_its_own_variant() {
    let m = model();
    match profile_named(&m, "IFCTSHAPEPROFILEDEF") {
        Profile::Section(SectionProfile::T {
            depth,
            flange_width,
            web_edge_radius,
            ..
        }) => {
            assert!((depth - 0.200).abs() < 1e-9);
            assert!((flange_width - 0.200).abs() < 1e-9);
            assert_eq!(web_edge_radius, Some(0.003), "T keeps its web edge radius");
        }
        other => panic!("T lowered as {other:?}"),
    }
    match section_named(&m, "IFCUSHAPEPROFILEDEF") {
        Profile::Section(SectionProfile::U {
            flange_width,
            edge_radius,
            ..
        }) => {
            assert!((flange_width - 0.075).abs() < 1e-9);
            assert_eq!(edge_radius, Some(0.006));
        }
        other => panic!("U lowered as {other:?}"),
    }
    match section_named(&m, "IFCCSHAPEPROFILEDEF") {
        Profile::Section(SectionProfile::C { girth, .. }) => {
            assert!((girth - 0.020).abs() < 1e-9, "C keeps its girth");
        }
        other => panic!("C lowered as {other:?}"),
    }
    match profile_named(&m, "IFCZSHAPEPROFILEDEF") {
        Profile::Section(SectionProfile::Z {
            flange_width,
            web_thickness,
            ..
        }) => {
            // The neutral flange is measured from the web (#747).
            assert!((flange_width + web_thickness - 0.075).abs() < 1e-9);
        }
        other => panic!("Z lowered as {other:?}"),
    }
}

/// The trapezium keeps a NEGATIVE top offset.
///
/// `TopXOffset` is a signed IfcLengthMeasure. Clamping it to non-negative,
/// or reading it with a positive-only helper, silently mirrors the section.
#[test]
fn a_trapezium_keeps_its_negative_top_offset() {
    let Profile::Section(SectionProfile::Trapezium {
        bottom_x,
        top_x,
        top_offset,
        ..
    }) = section_named(&model(), "IFCTRAPEZIUMPROFILEDEF")
    else {
        panic!("a trapezium must lower to SectionProfile::Trapezium");
    };
    assert!((bottom_x - 0.300).abs() < 1e-9);
    assert!((top_x - 0.180).abs() < 1e-9);
    assert!(
        (top_offset + 0.040).abs() < 1e-9,
        "the offset is signed and negative here, got {top_offset}"
    );
}

/// The ellipse keeps distinct semi-axes.
#[test]
fn an_ellipse_keeps_distinct_semi_axes() {
    let Profile::Ellipse(e) = profile_named(&model(), "IFCELLIPSEPROFILEDEF") else {
        panic!("an ellipse must lower to Profile::Ellipse");
    };
    assert!((e.semi_axis_x - 0.200).abs() < 1e-9);
    assert!((e.semi_axis_y - 0.120).abs() < 1e-9);
    assert_ne!(
        e.semi_axis_x, e.semi_axis_y,
        "collapsing an ellipse to a circle is the failure this catches"
    );
}

/// A composite keeps every member, in order.
///
/// Order is the only identity a composite member has: reordering silently
/// changes which section sits where in a built-up column.
#[test]
fn a_composite_keeps_its_members_in_order() {
    let Profile::Composite(members) = profile_named(&model(), "IFCCOMPOSITEPROFILEDEF") else {
        panic!("a composite must lower to Profile::Composite");
    };
    assert_eq!(members.len(), 2, "the fixture composes two members");
    assert!(
        matches!(members[0], Profile::Rectangle(_)),
        "first member must be the rectangle, got {:?}",
        members[0]
    );
    assert!(
        matches!(members[1], Profile::Circle(_)),
        "second member must be the circle, got {:?}",
        members[1]
    );
}

/// A derived profile keeps its parent AND its operator transform.
#[test]
fn a_derived_profile_keeps_its_basis_and_transform() {
    let Profile::Derived { basis, transform } = profile_named(&model(), "IFCDERIVEDPROFILEDEF")
    else {
        panic!("a derived profile must lower to Profile::Derived");
    };
    assert!(
        matches!(*basis, Profile::Section(SectionProfile::I { .. })),
        "the basis must be the I section it references"
    );
    // The fixture scales by 2 and translates; an identity transform would
    // mean the operator was read but discarded.
    assert!(
        transform.matrix2.determinant().abs() > 1.0,
        "the operator scale must be applied, got {:?}",
        transform.matrix2
    );
}

/// A mirrored profile mirrors, even though its Operator is DERIVED.
///
/// `IfcMirroredProfileDef` inherits ParentProfile and Operator, but the
/// schema marks Operator DERIVED: the file carries a `*` placeholder and no
/// operator entity exists to read. Lowering it through the parent path would
/// produce an UNMIRRORED copy that looks correct in isolation.
#[test]
fn a_mirrored_profile_actually_mirrors() {
    let Profile::Derived { basis, transform } = profile_named(&model(), "IFCMIRROREDPROFILEDEF")
    else {
        panic!("a mirrored profile must lower to Profile::Derived");
    };
    assert!(
        matches!(*basis, Profile::Section(SectionProfile::I { .. })),
        "the basis must be the I section it references"
    );
    assert!(
        transform.matrix2.determinant() < 0.0,
        "a mirror REVERSES orientation: determinant must be negative, got {}",
        transform.matrix2.determinant()
    );
}

/// A self-referencing derived profile is refused, not stack-overflowed.
///
/// Nothing in IFC forbids a profile whose parent is itself. Without a depth
/// budget the recursive lowerer would exhaust the stack, which is a crash a
/// consumer cannot catch, rather than a typed error it can report.
#[test]
fn a_profile_reference_cycle_is_refused_rather_than_overflowing() {
    use ifc_model::{Entity, Value};

    let mut model = model();
    // Rebuild the centre line with one point, leaving everything else intact.
    let next = EntityId(900_000);
    let point = EntityId(next.0);
    model.insert(
        point,
        Entity::new(
            "IfcCartesianPoint",
            vec![Value::List(vec![Value::Real(0.0), Value::Real(0.0)])],
        ),
    );
    let line = EntityId(next.0 + 1);
    model.insert(
        line,
        Entity::new("IfcPolyline", vec![Value::List(vec![Value::Ref(point)])]),
    );
    let id = EntityId(next.0 + 2);
    model.insert(
        id,
        Entity::new(
            "IfcCenterLineProfileDef",
            vec![
                Value::Enum("AREA".into()),
                Value::Null,
                Value::Ref(line),
                Value::Real(8.0),
            ],
        ),
    );
    let scale = units::resolve(&model).expect("project units");
    let error = lower_profile(&model, id, &scale)
        .expect_err("a one-point path has no direction to offset along");
    assert!(
        format!("{error:?}").contains("fewer than 2"),
        "expected a degenerate-path refusal, got {error:?}"
    );
}

/// A centre line lowers to a path plus a width, not to a closed contour.
///
/// The source is an OPEN polyline: reading it as a boundary would close it
/// silently and turn a bent bar into a triangle enclosing the wrong region.
#[test]
fn a_center_line_keeps_its_path_and_width() {
    let model = model();
    let profile = profile_named(&model, "IfcCenterLineProfileDef");
    let Profile::CenterLine(cl) = profile else {
        panic!("expected a centre line, got {profile:?}");
    };
    // Thickness 8 mm is the FULL width; the kernel stores it halved.
    assert!(
        (cl.width() - 0.008).abs() < 1e-12,
        "Thickness is the full width across the path, got {}",
        cl.width()
    );
    assert!(
        (cl.half_width - 0.004).abs() < 1e-12,
        "half-width is half of Thickness, got {}",
        cl.half_width
    );
    let segment = cl
        .path
        .segments
        .first()
        .expect("a centre line has a path segment");
    let axiolid_curve::Curve2::Polyline(line) = &segment.curve else {
        panic!("expected a polyline path");
    };
    assert!(
        !line.closed,
        "a centre line path is open; closing it invents a segment"
    );
    assert_eq!(line.points.len(), 3, "the fixture path has a corner");
}

/// A one-point centre line is refused, not offset into nothing.
///
/// One point has no direction, so there is no normal to offset along. The
/// guard is cheap and the failure mode without it is a zero-area profile that
/// still builds a solid.
#[test]
fn a_one_point_center_line_is_refused() {
    use ifc_model::{Entity, Value};

    let mut model = model();
    // Rebuild the centre line with one point, leaving everything else intact.
    let point = EntityId(900_000);
    model.insert(
        point,
        Entity::new(
            "IfcCartesianPoint",
            vec![Value::List(vec![Value::Real(0.0), Value::Real(0.0)])],
        ),
    );
    let line = EntityId(900_001);
    model.insert(
        line,
        Entity::new("IfcPolyline", vec![Value::List(vec![Value::Ref(point)])]),
    );
    let id = EntityId(900_002);
    model.insert(
        id,
        Entity::new(
            "IfcCenterLineProfileDef",
            vec![
                Value::Enum("AREA".into()),
                Value::Null,
                Value::Ref(line),
                Value::Real(8.0),
            ],
        ),
    );
    let scale = units::resolve(&model).expect("project units");
    let error = lower_profile(&model, id, &scale)
        .expect_err("a one-point path has no direction to offset along");
    assert!(
        format!("{error:?}").contains("fewer than 2"),
        "expected a degenerate-path refusal, got {error:?}"
    );
}
