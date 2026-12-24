//! What the declared release says about a type (#491).

use openbim_ifc_binding_core::ToRecord;

use crate::buffer::{fill, text};
use crate::domains::Out;
use crate::model::{done, with_model, OpenbimIfcModel};
use crate::status::{boundary, OpenbimIfcStatus};
use crate::tape::OpenbimIfcValueNode;

/// Entity type `type_name` (any case) in the declared release: its supertypes,
/// subtypes and attributes. One `EntityInfo` record.
///
/// `EntityInfo`: name, is abstract, supertypes (`LIST`), subtypes (`LIST`),
/// attributes (`LIST`), inverse attributes (`LIST`).
///
/// `InvalidValue` for a name the release does not define so;
/// `UnsupportedSchema`.
///
/// # Safety
/// As for `openbim_ifc_v0_1_entity_attribute_by_name`.
#[no_mangle]
pub unsafe extern "C" fn openbim_ifc_v0_1_model_entity_info(
    model: OpenbimIfcModel,
    type_name: *const u8,
    type_len: usize,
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
    boundary(|| {
        // SAFETY: caller contract above.
        let name = match unsafe { text(type_name, type_len) } {
            Ok(name) => name,
            Err(status) => return status,
        };
        with_model(model, |m| {
            let found = m.entity_info(name)?.to_record().to_tagged();
            // SAFETY: caller contract above.
            unsafe { out.write(&found) }
        })
    })
}

/// Type `type_name` (any case) in the declared release: the values of an
/// enumeration, the members of a select, or what a defined type is. One
/// `TypeInfo` record.
///
/// `TypeInfo`: name, kind, items (`LIST`), definition.
///
/// `InvalidValue` for a name the release does not define so;
/// `UnsupportedSchema`.
///
/// # Safety
/// As for `openbim_ifc_v0_1_entity_attribute_by_name`.
#[no_mangle]
pub unsafe extern "C" fn openbim_ifc_v0_1_model_type_info(
    model: OpenbimIfcModel,
    type_name: *const u8,
    type_len: usize,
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
    boundary(|| {
        // SAFETY: caller contract above.
        let name = match unsafe { text(type_name, type_len) } {
            Ok(name) => name,
            Err(status) => return status,
        };
        with_model(model, |m| {
            let found = m.type_info(name)?.to_record().to_tagged();
            // SAFETY: caller contract above.
            unsafe { out.write(&found) }
        })
    })
}

/// Every entity that entity `id` references, directly or through others,
/// nearest first and each once, without `id` itself. `max_depth` 1 stops at the
/// direct ones; `SIZE_MAX` follows every reference. Needs no schema.
///
/// `MissingEntity`; `MissingReference` when one of them is not in the file.
///
/// # Safety
/// As for `openbim_ifc_v0_1_model_ids`.
#[no_mangle]
pub unsafe extern "C" fn openbim_ifc_v0_1_entity_referenced_entities(
    model: OpenbimIfcModel,
    id: u64,
    max_depth: usize,
    buffer: *mut u64,
    capacity: usize,
    out_required: *mut usize,
) -> OpenbimIfcStatus {
    boundary(|| {
        with_model(model, |m| {
            let found = m.referenced_entities(id, Some(max_depth))?;
            // SAFETY: caller contract above.
            done(unsafe { fill(&found, buffer, capacity, out_required) })
        })
    })
}
