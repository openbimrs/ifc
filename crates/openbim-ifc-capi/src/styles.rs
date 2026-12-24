//! Presentation styles and layers (#491).

use openbim_ifc_binding_core::ToRecord;

use crate::domains::{record_export, Out};
use crate::model::OpenbimIfcModel;
use crate::status::OpenbimIfcStatus;
use crate::tape::OpenbimIfcValueNode;

/// Every presentation layer, styled item and surface, curve, fill and text
/// style, as the file states them. One `Styles` record.
///
/// `Styles`: layers (`LIST`), styled items (`LIST`), surface styles (`LIST`),
/// curve styles (`LIST`), fill styles (`LIST`), text styles (`LIST`).
/// `TextStyle`: id, name, font, font family (`LIST`), font style, font variant,
/// font weight, font size. `FillStyle`: id, name, colour, fills (`LIST`), model
/// or draughting. `CurveStyle`: id, name, colour, width, font, model or
/// draughting. `SurfaceStyle`: id, name, side, colour, transparency, rendering,
/// textures (`LIST`), elements (`LIST`). `SurfaceRendering`: id, reflectance
/// method, diffuse, transmission, diffuse transmission, reflection, specular,
/// specular highlight. `ColourOrFactor`: colour, factor. `StyleColour`: id,
/// name, rgb (`LIST`). `StyledItem`: id, name, item, styles (`LIST`).
/// `PresentationLayer`: id, name, description, identifier, items (`LIST`), is
/// on, is frozen, is blocked, styles (`LIST`).
///
/// `UnsupportedSchema`, `InvalidModel`, `MissingReference`,
/// `FeatureDisabled`.
///
/// # Safety
/// As for `openbim_ifc_v0_1_entity_attribute`.
#[no_mangle]
pub unsafe extern "C" fn openbim_ifc_v0_1_model_styles(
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
    unsafe { record_export(model, out, |m| Ok(Some(m.styles()?.to_record()))) }
}
