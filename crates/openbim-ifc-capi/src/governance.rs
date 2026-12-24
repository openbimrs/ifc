//! Approvals, constraints and controls (#491).

use openbim_ifc_binding_core::record::to_records;

use crate::domains::{list_export, Out};
use crate::model::OpenbimIfcModel;
use crate::status::OpenbimIfcStatus;
use crate::tape::OpenbimIfcValueNode;

/// Every approval, in file order. A `LIST` of `Approval` records; `out_count`
/// gets their number.
///
/// `Approval`: id, identifier, name, description, time of approval, status,
/// level, qualifier, requesting approval, giving approval, objects (`LIST`),
/// resources (`LIST`), related approvals (`LIST`).
///
/// `UnsupportedSchema`, `InvalidModel`, `MissingReference`,
/// `FeatureDisabled`.
///
/// # Safety
/// `out_count` valid for one write; otherwise as for
/// `openbim_ifc_v0_1_entity_attribute`.
#[no_mangle]
pub unsafe extern "C" fn openbim_ifc_v0_1_model_approvals(
    model: OpenbimIfcModel,
    out_count: *mut usize,
    nodes: *mut OpenbimIfcValueNode,
    node_capacity: usize,
    out_nodes_required: *mut usize,
    strings: *mut u8,
    string_capacity: usize,
    out_strings_required: *mut usize,
) -> OpenbimIfcStatus {
    let out = Out {
        nodes,
        node_capacity,
        out_nodes_required,
        strings,
        string_capacity,
        out_strings_required,
    };
    // SAFETY: caller contract above.
    unsafe { list_export(model, out_count, out, |m| Ok(to_records(&m.approvals()?))) }
}

/// Every metric and objective, in id order. A `LIST` of `Constraint` records;
/// `out_count` gets their number.
///
/// `Constraint`: id, type name, name, description, grade, user defined grade,
/// source, creating actor, creation time, benchmark, value source, data value,
/// reference path, qualifier, user defined qualifier, logical aggregator,
/// benchmark values (`LIST`), objects (`LIST`), resources (`LIST`).
///
/// `UnsupportedSchema`, `InvalidModel`, `MissingReference`,
/// `FeatureDisabled`.
///
/// # Safety
/// `out_count` valid for one write; otherwise as for
/// `openbim_ifc_v0_1_entity_attribute`.
#[no_mangle]
pub unsafe extern "C" fn openbim_ifc_v0_1_model_constraints(
    model: OpenbimIfcModel,
    out_count: *mut usize,
    nodes: *mut OpenbimIfcValueNode,
    node_capacity: usize,
    out_nodes_required: *mut usize,
    strings: *mut u8,
    string_capacity: usize,
    out_strings_required: *mut usize,
) -> OpenbimIfcStatus {
    let out = Out {
        nodes,
        node_capacity,
        out_nodes_required,
        strings,
        string_capacity,
        out_strings_required,
    };
    // SAFETY: caller contract above.
    unsafe { list_export(model, out_count, out, |m| Ok(to_records(&m.constraints()?))) }
}

/// Every permit, project order, action request and performance history, in id
/// order. A `LIST` of `Control` records; `out_count` gets their number.
///
/// `Control`: id, global id, type name, name, description, object type,
/// identification, predefined type, status, long description, life cycle phase,
/// objects (`LIST`).
///
/// `UnsupportedSchema`, `InvalidModel`, `MissingReference`,
/// `FeatureDisabled`.
///
/// # Safety
/// `out_count` valid for one write; otherwise as for
/// `openbim_ifc_v0_1_entity_attribute`.
#[no_mangle]
pub unsafe extern "C" fn openbim_ifc_v0_1_model_controls(
    model: OpenbimIfcModel,
    out_count: *mut usize,
    nodes: *mut OpenbimIfcValueNode,
    node_capacity: usize,
    out_nodes_required: *mut usize,
    strings: *mut u8,
    string_capacity: usize,
    out_strings_required: *mut usize,
) -> OpenbimIfcStatus {
    let out = Out {
        nodes,
        node_capacity,
        out_nodes_required,
        strings,
        string_capacity,
        out_strings_required,
    };
    // SAFETY: caller contract above.
    unsafe { list_export(model, out_count, out, |m| Ok(to_records(&m.controls()?))) }
}
