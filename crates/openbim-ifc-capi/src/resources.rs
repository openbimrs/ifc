//! Construction resources and inventories (#491).

use openbim_ifc_binding_core::record::to_records;

use crate::domains::{list_export, Out};
use crate::model::OpenbimIfcModel;
use crate::status::OpenbimIfcStatus;
use crate::tape::OpenbimIfcValueNode;

/// Every construction resource, in file order. A `LIST` of
/// `ConstructionResource` records; `out_count` gets their number.
///
/// `ConstructionResource`: id, global id, type name, name, identification, long
/// description, predefined type, parent, children (`LIST`), usage, base costs
/// (`LIST`), base quantity, objects (`LIST`), resource group, resource
/// consumption, skill set, suppliers (`LIST`), usage ratio, sub contractor, job
/// description. `ResourceTime`: id, schedule work, schedule usage, schedule
/// start, schedule finish, leveling delay, is over allocated, actual work,
/// actual usage, remaining work, remaining usage, completion.
///
/// `UnsupportedSchema`, `InvalidModel`, `MissingReference`,
/// `FeatureDisabled`.
///
/// # Safety
/// `out_count` valid for one write; otherwise as for
/// `openbim_ifc_v0_1_entity_attribute`.
#[no_mangle]
pub unsafe extern "C" fn openbim_ifc_v0_1_model_resources(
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
    unsafe { list_export(model, out_count, out, |m| Ok(to_records(&m.resources()?))) }
}

/// Every inventory, in file order. A `LIST` of `Inventory` records; `out_count`
/// gets their number.
///
/// `Inventory`: id, global id, name, description, predefined type,
/// jurisdiction, responsible persons (`LIST`), last update date, current value,
/// original value, items (`LIST`).
///
/// `UnsupportedSchema`, `InvalidModel`, `MissingReference`,
/// `FeatureDisabled`.
///
/// # Safety
/// `out_count` valid for one write; otherwise as for
/// `openbim_ifc_v0_1_entity_attribute`.
#[no_mangle]
pub unsafe extern "C" fn openbim_ifc_v0_1_model_inventories(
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
    unsafe { list_export(model, out_count, out, |m| Ok(to_records(&m.inventories()?))) }
}
