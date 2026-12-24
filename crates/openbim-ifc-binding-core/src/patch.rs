//! Carrying a change to another copy of a model (#708, #491).
//!
//! [`IfcModel::patch_from`] gives the difference between two versions as bytes,
//! and [`IfcModel::apply_patch`] turns a copy of the first version into the
//! second: both then write the same file. The text form is
//! `ifc_step::write_patch`'s, versioned and the same in every host.
//!
//! A patch states what it was made from. A copy that differs is refused with
//! `patch-mismatch`, unchanged: the receiver then needs the whole file. Bytes
//! that are no patch, or one that contradicts itself, are `parse`.

use ifc::{BaseCheck, ModelPatch, PatchError};

use crate::{BindingError, IfcModel};

impl IfcModel {
    /// The change from `base`, an earlier version of this model or any other,
    /// to this model.
    ///
    /// The patch recognises its base by all of it. With `touched_only` it
    /// states only the records it replaces or removes, the header and the
    /// number of entities: cheaper to make and to apply, and a copy that
    /// differs elsewhere goes unnoticed.
    ///
    /// Refused with `write` for a number STEP cannot hold.
    pub fn patch_from(&self, base: &Self, touched_only: bool) -> Result<Vec<u8>, BindingError> {
        let check = if touched_only {
            BaseCheck::Touched
        } else {
            BaseCheck::Whole
        };
        let patch = ModelPatch::between(&base.inner, &self.inner, check);
        ifc::write_patch(&patch).map_err(|error| BindingError::Write(format!("patch: {error}")))
    }

    /// Apply the patch in `bytes`; one undo entry while history is on.
    ///
    /// Refused with `patch-mismatch` when this model is not the version the
    /// patch was made from, and `parse` when the bytes are no patch or
    /// contradict themselves; the model is unchanged then.
    pub fn apply_patch(&mut self, bytes: &[u8]) -> Result<(), BindingError> {
        let patch = ifc::read_patch(bytes)
            .map_err(|error| BindingError::Parse(format!("patch: {error}")))?;
        self.tracked(|this| this.inner.apply_patch(&patch))
            .map_err(|error| match error {
                PatchError::Malformed(_) => BindingError::Parse(format!("patch: {error}")),
                _ => BindingError::PatchMismatch(error.to_string()),
            })
    }
}
