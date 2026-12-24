//! Structural analysis models (#491).

use openbim_ifc_binding_core::ToRecord;

use crate::domains::{record_export, Out};
use crate::model::OpenbimIfcModel;
use crate::status::OpenbimIfcStatus;
use crate::tape::OpenbimIfcValueNode;

/// Every structural analysis model with its groups, members, supports, actions,
/// reactions and loads, as the file states them. One `StructuralAnalysis`
/// record.
///
/// `StructuralAnalysis`: models (`LIST`), load groups (`LIST`), result groups
/// (`LIST`), members (`LIST`), connections (`LIST`), member connections
/// (`LIST`), activities (`LIST`), loads (`LIST`). `StructuralLoad`: id, type
/// name, name, components (`LIST`), values (`LIST`), locations (`LIST`).
/// `LoadLocation`: coordinates (`LIST`). `LoadComponent`: name, value.
/// `StructuralActivity`: id, global id, type name, name, is reaction, target,
/// load, coordinate system, predefined type, destabilizing load, projected or
/// true, caused by. `MemberConnection`: id, member, connection, applied
/// condition, additional conditions, supported length, coordinate system.
/// `StructuralConnection`: id, global id, type name, name, applied condition.
/// `BoundaryCondition`: id, type name, name, translational x, translational y,
/// translational z, rotational x, rotational y, rotational z, warping.
/// `StructuralMember`: id, global id, type name, name, predefined type, axis,
/// thickness. `ResultGroup`: id, global id, name, theory type, result for load
/// group, is linear, items (`LIST`). `LoadGroup`: id, global id, type name,
/// name, predefined type, action type, action source, coefficient, purpose,
/// items (`LIST`). `AnalysisModel`: id, global id, name, object type,
/// predefined type, orientation of 2d plane, loaded by (`LIST`), result groups
/// (`LIST`), shared placement, items (`LIST`).
///
/// `UnsupportedSchema`, `InvalidModel`, `MissingReference`,
/// `FeatureDisabled`.
///
/// # Safety
/// As for `openbim_ifc_v0_1_entity_attribute`.
#[no_mangle]
pub unsafe extern "C" fn openbim_ifc_v0_1_model_structural_analysis(
    model: OpenbimIfcModel,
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
    unsafe {
        record_export(model, out, |m| {
            Ok(Some(m.structural_analysis()?.to_record()))
        })
    }
}
