//! Bodies cut by a plane (#818).

use openbim_ifc_binding_core::record::to_records;
use openbim_ifc_binding_core::SectionPlane;

use crate::buffer::slice;
use crate::domains::{list_export, Out};
use crate::geometry::selection;
use crate::model::OpenbimIfcModel;
use crate::status::OpenbimIfcStatus;
use crate::tape::OpenbimIfcValueNode;

/// `openbim_ifc_v0_1_model_product_sections`: cut the Body less the openings
/// that void it.
pub const OPENBIM_IFC_SECTION_NET: u32 = 1;

/// The Body of each of `ids` (`id_count` of them) or, with `ids` null and
/// `id_count` 0, of every product with a shape, cut by a plane, in id order:
/// floor plans and cross-sections. `plane` is nine numbers in world metres: a
/// point of the plane, its normal and the direction of the outlines' x axis,
/// which points right seen against the normal. A floor plan at elevation `z`
/// is `{0, 0, z, 0, 0, 1, 1, 0, 0}`. `flags`: `OPENBIM_IFC_SECTION_NET`; 0 is
/// the gross Body. The tape is a `LIST` of `ProductSection` records;
/// `out_count` gets their number.
/// `ProductSection`: id (`REF`), global id, type name, regions (`LIST` of
/// `SectionRegion`, empty when the plane misses the Body or only touches it),
/// openings subtracted (`LIST` of `REF`s), items cut although the file does
/// not declare them solids, as their faces close (`LIST` of `REF`s), refusal
/// (`GeometryRefusal` or `NULL`). `SectionRegion`: the representation item it
/// was cut from (`REF`), its outline (`LIST` of points, counter-clockwise, the
/// first not repeated), its holes (`LIST` of such lists, clockwise). A point is
/// a `LIST` of 2 `REAL`s, metres in the plane from its origin. Curved surfaces
/// are cut within a millimetre.
///
/// `NullPointer` for a null plane; `InvalidValue` for an unknown flag or a
/// plane whose x axis is along its normal; `UnsupportedSchema`;
/// `FeatureDisabled` in a library built without the `mesh` feature (the
/// default build).
///
/// # Safety
/// `plane` valid for nine reads; otherwise as for
/// `openbim_ifc_v0_1_model_product_placements`.
#[no_mangle]
pub unsafe extern "C" fn openbim_ifc_v0_1_model_product_sections(
    model: OpenbimIfcModel,
    plane: *const f64,
    ids: *const u64,
    id_count: usize,
    flags: u32,
    out_count: *mut usize,
    nodes: *mut OpenbimIfcValueNode,
    node_capacity: usize,
    out_nodes_required: *mut usize,
    strings: *mut u8,
    string_capacity: usize,
    out_strings_required: *mut usize,
) -> OpenbimIfcStatus {
    if flags & !OPENBIM_IFC_SECTION_NET != 0 {
        return OpenbimIfcStatus::InvalidValue;
    }
    // SAFETY: caller contract above.
    let plane = match unsafe { slice(plane, 9) } {
        Ok(numbers) => {
            let vector = |at: usize| [numbers[at], numbers[at + 1], numbers[at + 2]];
            SectionPlane {
                origin: vector(0),
                normal: vector(3),
                x_axis: vector(6),
            }
        }
        Err(status) => return status,
    };
    // SAFETY: caller contract above.
    let ids = match unsafe { selection(ids, id_count) } {
        Ok(ids) => ids,
        Err(status) => return status,
    };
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
        list_export(model, out_count, out, |m| {
            let net = flags & OPENBIM_IFC_SECTION_NET != 0;
            Ok(to_records(&m.product_sections(&plane, ids, net)?))
        })
    }
}
