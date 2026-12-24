//! Patches between copies of a model (#708).

use openbim_ifc_binding_core::IfcModel;

use crate::buffer::{bytes, fill};
use crate::model::{done, with_model, OpenbimIfcModel};
use crate::registry::{self, lock};
use crate::status::{boundary, OpenbimIfcStatus};

/// `openbim_ifc_v0_1_model_patch_from`: recognise the base only by the records
/// the patch replaces or removes, the header and the number of entities.
pub const OPENBIM_IFC_PATCH_TOUCHED_ONLY: u32 = 1;

/// The change from `base`, an earlier version of `model` or any other model, to
/// `model`, into a caller buffer; `out_required` gets the size. Apply it to
/// another copy of `base` with `openbim_ifc_v0_1_model_apply_patch`.
///
/// `flags` 0: the patch recognises its base by all of it.
/// `OPENBIM_IFC_PATCH_TOUCHED_ONLY`: cheaper, and a copy that differs elsewhere
/// goes unnoticed. Both models are compared on every call, so a size query costs
/// as much as the copy. An error is `model`'s last error. `InvalidHandle` for
/// either model, `InvalidValue` for an unknown flag.
///
/// # Safety
/// As for `openbim_ifc_v0_1_model_write`.
#[no_mangle]
pub unsafe extern "C" fn openbim_ifc_v0_1_model_patch_from(
    model: OpenbimIfcModel,
    base: OpenbimIfcModel,
    flags: u32,
    buffer: *mut u8,
    capacity: usize,
    out_required: *mut usize,
) -> OpenbimIfcStatus {
    boundary(|| {
        if flags & !OPENBIM_IFC_PATCH_TOUCHED_ONLY != 0 {
            return OpenbimIfcStatus::InvalidValue;
        }
        let touched_only = flags & OPENBIM_IFC_PATCH_TOUCHED_ONLY != 0;
        let write = |model: &IfcModel, base: &IfcModel| {
            let patch = model.patch_from(base, touched_only)?;
            // SAFETY: caller contract above.
            done(unsafe { fill(&patch, buffer, capacity, out_required) })
        };
        if model == base {
            return with_model(model, |m| write(m, m));
        }
        let Some(shared) = registry::get(base) else {
            return OpenbimIfcStatus::InvalidHandle;
        };
        // Two calls that name the same two models the other way round must not
        // wait for each other: the lower handle is locked first.
        if base < model {
            let base = lock(&shared);
            with_model(model, |m| write(m, &base.model))
        } else {
            with_model(model, |m| write(m, &lock(&shared).model))
        }
    })
}

/// Turn `model`, a copy of the version a patch was made from, into the version
/// it leads to: both then write the same file. `patch` is `len` bytes from
/// `openbim_ifc_v0_1_model_patch_from`. One undo entry while history is on.
///
/// `PatchMismatch` when the model is another version, in which case the whole
/// file is needed; `Parse` for bytes that are no patch. The model is unchanged
/// then.
///
/// # Safety
/// `patch` valid for `len` reads.
#[no_mangle]
pub unsafe extern "C" fn openbim_ifc_v0_1_model_apply_patch(
    model: OpenbimIfcModel,
    patch: *const u8,
    len: usize,
) -> OpenbimIfcStatus {
    boundary(|| {
        // SAFETY: caller contract above.
        let patch = match unsafe { bytes(patch, len) } {
            Ok(patch) => patch,
            Err(status) => return status,
        };
        with_model(model, |m| {
            m.apply_patch(patch)?;
            Ok(OpenbimIfcStatus::Ok)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capability_tests::parse;
    use crate::*;

    const FILE: &[u8] = b"ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n\
#1=IFCCARTESIANPOINT((0.,0.,0.));\n#2=IFCCARTESIANPOINT((1.,0.,0.));\n\
ENDSEC;\nEND-ISO-10303-21;\n";

    fn patch(model: OpenbimIfcModel, base: OpenbimIfcModel) -> Vec<u8> {
        let mut need = 0;
        let mut out = vec![0u8; 4096];
        // SAFETY: the buffer has the capacity passed.
        let status = unsafe {
            openbim_ifc_v0_1_model_patch_from(model, base, 0, out.as_mut_ptr(), 4096, &mut need)
        };
        assert_eq!(status, OpenbimIfcStatus::Ok);
        out.truncate(need);
        out
    }

    fn apply(model: OpenbimIfcModel, patch: &[u8]) -> OpenbimIfcStatus {
        // SAFETY: a live slice.
        unsafe { openbim_ifc_v0_1_model_apply_patch(model, patch.as_ptr(), patch.len()) }
    }

    #[test]
    fn a_patch_fits_its_base_once_either_way_round() {
        let (first, second, copy) = (parse(FILE), parse(FILE), parse(FILE));
        let status = openbim_ifc_v0_1_entity_remove(second, 1);
        assert_eq!(status, OpenbimIfcStatus::Ok);
        let there = patch(second, first);
        let back = patch(first, second);
        assert_eq!(apply(copy, &there), OpenbimIfcStatus::Ok);
        assert_eq!(apply(copy, &there), OpenbimIfcStatus::PatchMismatch);
        assert_eq!(apply(copy, &back), OpenbimIfcStatus::Ok);
        assert_eq!(apply(copy, b"noise"), OpenbimIfcStatus::Parse);
        // A model against itself is one lock, not two.
        assert_eq!(apply(copy, &patch(copy, copy)), OpenbimIfcStatus::Ok);
        let mut need = 0;
        // SAFETY: a size query.
        let ask = |model, base, flags, need: &mut usize| unsafe {
            openbim_ifc_v0_1_model_patch_from(model, base, flags, std::ptr::null_mut(), 0, need)
        };
        assert_eq!(ask(copy, 0, 0, &mut need), OpenbimIfcStatus::InvalidHandle);
        assert_eq!(
            ask(copy, first, 2, &mut need),
            OpenbimIfcStatus::InvalidValue
        );
        assert_eq!(
            ask(copy, first, 1, &mut need),
            OpenbimIfcStatus::BufferTooSmall
        );
        assert!(need > 0);
    }

    /// Two threads that name the same models the other way round finish.
    #[test]
    fn crossed_calls_do_not_deadlock() {
        let (a, b) = (parse(FILE), parse(FILE));
        let run = |x, y| {
            std::thread::spawn(move || {
                for _ in 0..500 {
                    patch(x, y);
                }
            })
        };
        let threads = [run(a, b), run(b, a)];
        for thread in threads {
            thread.join().expect("finishes");
        }
    }
}
