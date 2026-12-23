//! Door leaves derived from the operation type when a door carries no
//! `IfcDoorPanelProperties` (#625): opt-in, marked, and refused for every
//! operation whose leaves the type alone does not fix.

#![cfg(all(feature = "step", feature = "properties", feature = "geometry-select"))]

mod door_support;

use door_support::*;
use ifc::{
    door_operation, door_operation_with, DoorOperation, DoorOperationError, DoorOperationOptions,
    LeafMotion, PanelPosition, PanelSource, RefusedOperation, Side,
};
use ifc_properties::{ExactSource, SchemaVersion};

const IFC4: SchemaVersion = SchemaVersion::Ifc4;

fn derive() -> DoorOperationOptions {
    DoorOperationOptions::default().derive_without_panels(true)
}

fn derived(door: &Door) -> DoorOperation {
    door_operation_with(&door.model(), DOOR, &derive()).expect("derived")
}

fn refused(door: &Door) -> DoorOperationError {
    door_operation_with(&door.model(), DOOR, &derive()).expect_err("refused")
}

#[test]
fn a_single_swing_door_without_panels_is_one_full_width_leaf() {
    for (operation, side) in [
        ("SINGLE_SWING_LEFT", Side::Left),
        ("SINGLE_SWING_RIGHT", Side::Right),
    ] {
        let op = derived(&Door::new(IFC4, operation, Vec::new()));
        assert_eq!(op.panel_source, PanelSource::OperationType);
        assert_eq!(op.operation_source, ExactSource::Type(DOOR_TYPE));
        let [leaf] = op.leaves.as_slice() else {
            panic!("one leaf: {op:?}")
        };
        assert_eq!(leaf.panel_set, None);
        assert_eq!(leaf.position, PanelPosition::NotDefined);
        assert_eq!(leaf.motion, LeafMotion::Swing);
        assert!((leaf.width - 0.9).abs() < 1e-12, "{}", leaf.width);
        assert_eq!(leaf.hinge_side, Some(side), "{operation}");
        assert!(leaf.swing.is_some());
    }
}

#[test]
fn a_double_door_without_panels_is_two_equal_leaves() {
    for (operation, motion) in [
        ("DOUBLE_DOOR_SINGLE_SWING", LeafMotion::Swing),
        ("DOUBLE_DOOR_DOUBLE_SWING", LeafMotion::DoubleSwing),
    ] {
        let op = derived(&Door::new(IFC4, operation, Vec::new()));
        assert_eq!(op.panel_source, PanelSource::OperationType);
        let [left, right] = op.leaves.as_slice() else {
            panic!("two leaves: {op:?}")
        };
        for (leaf, position, side) in [
            (left, PanelPosition::Left, Side::Left),
            (right, PanelPosition::Right, Side::Right),
        ] {
            assert_eq!(leaf.panel_set, None);
            assert_eq!(leaf.position, position);
            assert_eq!(leaf.motion, motion, "{operation}");
            assert!((leaf.width - 0.45).abs() < 1e-12, "{}", leaf.width);
            assert_eq!(leaf.hinge_side, Some(side));
        }
        // The RIGHT leaf's closed edge starts where the LEFT one ends.
        let start = right.frame_world.origin;
        assert!((start[0] - 0.45).abs() < 1e-12, "{start:?}");
    }
}

#[test]
fn an_occurrence_operation_type_is_named_as_the_source() {
    let mut door = Door::new(IFC4, "SINGLE_SWING_LEFT", Vec::new());
    door.type_operation = None;
    door.occurrence_operation = Some("SINGLE_SWING_LEFT");
    let op = derived(&door);
    assert_eq!(op.panel_source, PanelSource::OperationType);
    assert_eq!(op.operation_source, ExactSource::Occurrence);
}

#[test]
fn operations_the_type_does_not_fix_still_need_panels() {
    for operation in [
        "SLIDING_TO_LEFT",
        "DOUBLE_DOOR_SLIDING",
        "DOUBLE_SWING_LEFT",
        "ROLLINGUP",
        "SWING_FIXED_LEFT",
    ] {
        assert_eq!(
            refused(&Door::new(IFC4, operation, Vec::new())),
            DoorOperationError::NoPanelProperties { door: DOOR },
            "{operation}"
        );
    }
}

#[test]
fn refused_operations_stay_refused() {
    for (operation, reason) in [
        ("NOTDEFINED", RefusedOperation::NotDefined),
        ("USERDEFINED", RefusedOperation::UserDefined),
        (
            "DOUBLE_DOOR_SINGLE_SWING_OPPOSITE_LEFT",
            RefusedOperation::AmbiguousSwingDirection,
        ),
    ] {
        assert_eq!(
            refused(&Door::new(IFC4, operation, Vec::new())),
            DoorOperationError::RefusedOperation {
                operation: operation.into(),
                reason,
            }
        );
    }
}

#[test]
fn a_missing_overall_width_is_still_refused() {
    let mut door = Door::new(IFC4, "SINGLE_SWING_LEFT", Vec::new());
    door.width = None;
    assert_eq!(
        refused(&door),
        DoorOperationError::MissingOverallWidth { door: DOOR }
    );
}

#[test]
fn stated_panels_are_read_as_without_the_option() {
    let door = Door::new(
        IFC4,
        "DOUBLE_DOOR_SINGLE_SWING",
        vec![
            (40, panel(IFC4, 40, "SWINGING", "LEFT", Some("0.6"))),
            (41, panel(IFC4, 41, "SWINGING", "RIGHT", Some("0.4"))),
        ],
    );
    let model = door.model();
    let plain = door_operation(&model, DOOR).expect("stated");
    let with = door_operation_with(&model, DOOR, &derive()).expect("stated");
    assert_eq!(with, plain);
    assert_eq!(
        with.panel_source,
        PanelSource::Stated {
            source: ExactSource::Type(DOOR_TYPE)
        }
    );
    assert_eq!(with.leaves[0].panel_set, Some(EntityId(40)));
}

#[test]
fn the_default_still_refuses_a_door_without_panels() {
    let model = Door::new(IFC4, "SINGLE_SWING_LEFT", Vec::new()).model();
    assert_eq!(
        door_operation(&model, DOOR),
        Err(DoorOperationError::NoPanelProperties { door: DOOR })
    );
    assert_eq!(
        door_operation_with(&model, DOOR, &DoorOperationOptions::default()),
        Err(DoorOperationError::NoPanelProperties { door: DOOR })
    );
}
