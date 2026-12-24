//! The tools that take a whole model (#801), run by name:
//! `openbim_ifc_v0_1_model_run_tool` with names and arguments of
//! `openbim_ifc_binding_core::tools`.
//!
//! A tool may change the model, so it must not run again for a size query.
//! Its outcome is therefore an opaque set ([`OpenbimIfcToolOutcome`], a
//! non-zero `u64` like a model handle) that the host reads and destroys. It
//! owns its data and stays valid after the model changes or is destroyed.

use openbim_ifc_binding_core::{BindingError, Plain, ToRecord, ToolInput, ToolOutcome};

use crate::buffer::{bytes, fill, put, slice, text};
use crate::domains::Out;
use crate::model::{with_model, OpenbimIfcModel};
use crate::registry::{self, lock, Entry};
use crate::status::{boundary, OpenbimIfcStatus};
use crate::tape::{OpenbimIfcValueNode, Reader};

/// Opaque handle to what a tool did. Zero is never a valid handle.
pub type OpenbimIfcToolOutcome = u64;

/// Named arguments from a `LIST` of `LIST(TEXT name, value)`.
fn arguments(value: Plain) -> Result<Vec<(String, Plain)>, BindingError> {
    let wrong =
        || BindingError::InvalidValue("arguments are one LIST of (TEXT name, value) pairs".into());
    let Plain::List(pairs) = value else {
        return Err(wrong());
    };
    pairs
        .into_iter()
        .map(|pair| match pair {
            Plain::List(pair) => match <[Plain; 2]>::try_from(pair) {
                Ok([Plain::Text(name), value]) => Ok((name, value)),
                _ => Err(wrong()),
            },
            _ => Err(wrong()),
        })
        .collect()
}

/// Run the tool `name` (UTF-8) on the model and write the handle of its
/// outcome to `out_outcome`. Read that with
/// `openbim_ifc_v0_1_tool_outcome_report` and `_file`; destroy it with
/// `openbim_ifc_v0_1_tool_outcome_destroy`.
///
/// The tape holds the arguments: one `LIST` of `LIST(TEXT name, value)`
/// pairs of plain values, as for
/// `openbim_ifc_v0_1_entity_set_attribute_by_name_plain` (an empty `LIST`
/// for none). `data` (`data_len` bytes, may be null) is the table or schedule
/// an import reads. `other` is another model, the one `merge` joins or the
/// reference of `doctor`, or 0.
///
/// The tools and their arguments: `global-ids` (`all`), `move` (`by`,
/// `turn`), `origin` (`at`), `context-origin` (`keep`),
/// `absolute-coordinates` (`beyond`), `migrate` (`to`), `extract`
/// (`include`, `exclude`), `merge` (`separate`), `split`, `doctor` (`fix`),
/// `cost` (`item`, `quantity`, `on`), `work` (`resource`), `export-costs`
/// (`schedule`, `format`, `quantity`, `on`), `import-costs` (`name`,
/// `format`, `predefined_type`, `decimal_comma`), `export-plan`
/// (`schedule`, `format`), `import-plan` (`created`), `export-cobie`
/// (`format`, `phase`, `include`, `attribute_category`). Every one takes
/// `dry_run`. A refused call leaves the model unchanged.
///
/// `InvalidValue` for an unknown tool or argument or one of another kind;
/// `InvalidArgument` when `other` is the model itself; `FeatureDisabled`;
/// `MissingEntity`, `WrongEntityType`, `InvalidSelector`, `Parse`,
/// `UnsupportedSchema`, `InvalidModel` and `Unsupported` as the tool refuses.
///
/// # Safety
/// `name` valid for `name_len` reads, `data` for `data_len` when non-null,
/// `nodes` and `strings` as for `openbim_ifc_v0_1_model_author`,
/// `out_outcome` for one write.
#[no_mangle]
pub unsafe extern "C" fn openbim_ifc_v0_1_model_run_tool(
    model: OpenbimIfcModel,
    name: *const u8,
    name_len: usize,
    nodes: *const OpenbimIfcValueNode,
    node_count: usize,
    strings: *const u8,
    string_len: usize,
    data: *const u8,
    data_len: usize,
    other: OpenbimIfcModel,
    out_outcome: *mut OpenbimIfcToolOutcome,
) -> OpenbimIfcStatus {
    if out_outcome.is_null() {
        return OpenbimIfcStatus::NullPointer;
    }
    if other == model {
        return OpenbimIfcStatus::InvalidArgument;
    }
    boundary(|| {
        // SAFETY: caller contract above.
        let inputs = unsafe {
            (
                text(name, name_len),
                slice(nodes, node_count),
                bytes(strings, string_len),
                bytes(data, data_len),
            )
        };
        let (name, nodes, strings, data) = match inputs {
            (Ok(a), Ok(b), Ok(c), Ok(d)) => (a, b, c, d),
            (Err(status), ..)
            | (_, Err(status), ..)
            | (_, _, Err(status), _)
            | (.., Err(status)) => return status,
        };
        let data = (data_len > 0).then_some(data);
        let run = |m: &mut openbim_ifc_binding_core::IfcModel,
                   other: Option<&openbim_ifc_binding_core::IfcModel>| {
            let arguments = arguments(Reader::new(nodes, strings).plain_single()?)?;
            let outcome = m.run_tool(name, arguments, ToolInput { data, other })?;
            let handle = registry::insert_outcome(outcome);
            // SAFETY: checked non-null; caller contract above.
            Ok(unsafe { put(out_outcome, handle) }
                .err()
                .unwrap_or(OpenbimIfcStatus::Ok))
        };
        if other == 0 {
            return with_model(model, |m| run(m, None));
        }
        let (Some(own), Some(second)) = (registry::get(model), registry::get(other)) else {
            return OpenbimIfcStatus::InvalidHandle;
        };
        // Both locks in handle order, as for an append.
        let (mut own, second) = if model < other {
            let own = lock(&own);
            (own, lock(&second))
        } else {
            let second = lock(&second);
            (lock(&own), second)
        };
        let Entry { model, last_error } = &mut *own;
        match run(model, Some(&second.model)) {
            Ok(status) => {
                *last_error = None;
                status
            }
            Err(error) => {
                let status = OpenbimIfcStatus::from(&error);
                *last_error = Some(error);
                status
            }
        }
    })
}

/// Run `read` on the live outcome behind `outcome`.
fn with_outcome(
    outcome: OpenbimIfcToolOutcome,
    read: impl FnOnce(&ToolOutcome) -> OpenbimIfcStatus,
) -> OpenbimIfcStatus {
    boundary(|| match registry::outcome(outcome) {
        Some(set) => read(&set),
        None => OpenbimIfcStatus::InvalidHandle,
    })
}

/// The outcome's `ToolReport` record as a tape: tool (`TEXT`), applied
/// (`BOOL`), entity (`REF` or `NULL`), changes (`LIST` of `ToolChange`: what
/// `TEXT`, entities `LIST` of `REF`), notes (`LIST` of `ToolNote`: code
/// `TEXT`, entities `LIST` of `REF`, message `TEXT`, fixes `LIST` of `TEXT`),
/// values (`LIST` of `ToolValue`: name `TEXT`, entity `REF` or `NULL`, amount
/// `REAL` or `NULL`), files (`LIST` of `TEXT`, their names).
///
/// # Safety
/// The buffers as for `openbim_ifc_v0_1_entity_attribute`.
#[no_mangle]
pub unsafe extern "C" fn openbim_ifc_v0_1_tool_outcome_report(
    outcome: OpenbimIfcToolOutcome,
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
    with_outcome(outcome, |set| {
        let tape = set.report.to_record().to_tagged();
        // SAFETY: caller contract above.
        unsafe { out.write(&tape) }.unwrap_or_else(|error| OpenbimIfcStatus::from(&error))
    })
}

/// Copy the bytes of file `index` of the outcome, in the order of the
/// report's file names, into `buffer` after writing the size needed to
/// `out_required`. `OutOfRange` for an index past them.
///
/// # Safety
/// `buffer` valid for `capacity` writes when non-null, `out_required` for one.
#[no_mangle]
pub unsafe extern "C" fn openbim_ifc_v0_1_tool_outcome_file(
    outcome: OpenbimIfcToolOutcome,
    index: usize,
    buffer: *mut u8,
    capacity: usize,
    out_required: *mut usize,
) -> OpenbimIfcStatus {
    with_outcome(outcome, |set| match set.files.get(index) {
        // SAFETY: caller contract above.
        Some(file) => unsafe { fill(&file.data, buffer, capacity, out_required) },
        None => OpenbimIfcStatus::OutOfRange,
    })
}

/// Destroy an outcome. A stale or repeated handle is `InvalidHandle`.
#[no_mangle]
pub extern "C" fn openbim_ifc_v0_1_tool_outcome_destroy(
    outcome: OpenbimIfcToolOutcome,
) -> OpenbimIfcStatus {
    boundary(|| {
        if registry::remove_outcome(outcome) {
            OpenbimIfcStatus::Ok
        } else {
            OpenbimIfcStatus::InvalidHandle
        }
    })
}
