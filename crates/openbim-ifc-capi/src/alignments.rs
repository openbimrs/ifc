//! Alignments of roads and railways (#491).

use openbim_ifc_binding_core::record::to_records;

use crate::domains::{list_export, Out};
use crate::model::OpenbimIfcModel;
use crate::status::OpenbimIfcStatus;
use crate::tape::OpenbimIfcValueNode;

/// Every alignment, in file order, with its layouts and stationing. A `LIST` of
/// `Alignment` records; `out_count` gets their number.
///
/// `Alignment`: id, global id, name, parent, children (`LIST`), horizontal
/// layout, horizontal (`LIST`), vertical (`LIST`), cant (`LIST`), rail head
/// distance, stations (`LIST`), positioned (`LIST`). `AlignmentStation`: referent,
/// distance, station, incoming station, is increasing. `CantSegment`: id,
/// predefined type, start distance, length, start cant left, end cant left,
/// start cant right, end cant right. `VerticalSegment`: id, predefined type,
/// start distance, length, start height, start gradient, end gradient, radius
/// of curvature. `HorizontalSegment`: id, predefined type, start point
/// (`LIST`), start direction, start radius, end radius, length, gravity center
/// line height.
///
/// `UnsupportedSchema`, `InvalidModel`, `MissingReference`,
/// `FeatureDisabled`.
///
/// # Safety
/// `out_count` valid for one write; otherwise as for
/// `openbim_ifc_v0_1_entity_attribute`.
#[no_mangle]
pub unsafe extern "C" fn openbim_ifc_v0_1_model_alignments(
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
    unsafe { list_export(model, out_count, out, |m| Ok(to_records(&m.alignments()?))) }
}
