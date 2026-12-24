//! Patches between copies of a model (#708): `patchFrom` and `applyPatch`.

use js_sys::Uint8Array;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::JsValue;

use super::IfcModel;
use crate::error::js_error;
use crate::geometry::flag;

#[wasm_bindgen]
impl IfcModel {
    /// The change from `base`, an earlier version of this model or any other,
    /// to this model (#708), for `applyPatch` on another copy. The patch
    /// recognises its base by all of it, or with `touchedOnly` by the records it
    /// replaces or removes, the header and the number of entities: cheaper, and
    /// a copy that differs elsewhere goes unnoticed. `base` stays usable.
    #[wasm_bindgen(js_name = patchFrom)]
    pub fn patch_from_js(
        &self,
        base: &IfcModel,
        #[wasm_bindgen(js_name = touchedOnly, unchecked_param_type = "boolean | undefined")]
        touched_only: &JsValue,
    ) -> Result<Uint8Array, JsValue> {
        let touched_only = flag(touched_only, "touchedOnly").map_err(js_error)?;
        let bytes = self.0.patch_from(&base.0, touched_only).map_err(js_error)?;
        Ok(Uint8Array::from(bytes.as_slice()))
    }

    /// Turn this copy of the version `patch` was made from into the version it
    /// leads to: both then write the same file. One undo entry while history is
    /// on. Throws `patch-mismatch` when this model is another version, in which
    /// case the whole file is needed, and `parse` for bytes that are no patch;
    /// the model is unchanged then.
    #[wasm_bindgen(js_name = applyPatch)]
    pub fn apply_patch_js(&mut self, patch: &[u8]) -> Result<(), JsValue> {
        self.0.apply_patch(patch).map_err(js_error)
    }
}
