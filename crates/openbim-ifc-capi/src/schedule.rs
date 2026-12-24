//! Schedules, working days and the critical path (#491).

use openbim_ifc_binding_core::record::to_records;
use openbim_ifc_binding_core::ToRecord;

use crate::buffer::{fill_c_string, text};
use crate::domains::{list_export, record_export, Out};
use crate::model::{done, with_model, OpenbimIfcModel};
use crate::status::{boundary, OpenbimIfcStatus};
use crate::tape::OpenbimIfcValueNode;

/// Every work plan and schedule, task, sequence, calendar and event as one
/// `Schedule` record: controls, tasks, sequences, calendars and events, each a
/// `LIST`. Dates and durations are as authored: ISO 8601 `TEXT` in IFC4 and
/// IFC4X3; in IFC2X3 a `REF` to a date record, and a `REAL` in the project's
/// time unit; `NULL` when unset.
///
/// `WorkControl`: id, global id, type name, name, description, identification,
/// purpose, predefined type, creation date, start time, finish time, duration,
/// total float, tasks (`LIST` of `REF`). `ScheduledTask`: id, global id, name,
/// description, identification, long description, status, work method, is
/// milestone, priority, predefined type, parent, children (`LIST` of `REF`),
/// times (`LIST` of `TaskTime`). `TaskTime`: id, control (IFC2X3's schedule),
/// duration type, schedule duration, start and finish, early start, late
/// finish, free float, total float, is critical, actual duration, start and
/// finish, completion. `TaskSequence`: id, predecessor, successor, sequence
/// type, lag (typed), lag type. `WorkCalendar`: id, global id, name,
/// identification, predefined type, working times, exception times (`LIST`s of
/// `WorkTime`). `WorkTime`: id, name, start, finish, recurrence
/// (`RecurrencePattern` or `NULL`). `RecurrencePattern`: id, recurrence type,
/// days, weekdays, months (`LIST`s of `INTEGER`), position, interval,
/// occurrences, time periods (`LIST` of `[start, end]`). `ScheduledEvent`: id,
/// global id, name, identification, predefined type, trigger, actual, early,
/// late, scheduled.
///
/// `UnsupportedSchema`, `FeatureDisabled`.
///
/// # Safety
/// As for `openbim_ifc_v0_1_entity_attribute`.
#[no_mangle]
pub unsafe extern "C" fn openbim_ifc_v0_1_model_schedule(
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
    unsafe { record_export(model, out, |m| Ok(Some(m.schedule()?.to_record()))) }
}

/// The days from `from` to `to` (`YYYY-MM-DD` in UTF-8, both included) that the
/// `IfcWorkCalendar` `calendar` works: a `LIST` of `WorkingDay` records, date,
/// seconds worked, and periods (`LIST` of `REAL`s: start and end in seconds
/// since midnight, one stretch after the other); `out_count` gets their number.
///
/// `MissingEntity`; `WrongEntityType` for no calendar; `InvalidValue` for text
/// that is no date; `OutOfRange` for more than 100 years; `Unsupported` for a
/// recurrence by count, which the standard does not define; `InvalidModel` for
/// a calendar that contradicts itself or states no working times;
/// `FeatureDisabled`.
///
/// # Safety
/// `from` and `to` valid for their lengths; `out_count` valid for one write;
/// otherwise as for `openbim_ifc_v0_1_entity_attribute`.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn openbim_ifc_v0_1_model_working_days(
    model: OpenbimIfcModel,
    calendar: u64,
    from: *const u8,
    from_len: usize,
    to: *const u8,
    to_len: usize,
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
    let (from, to) = match unsafe { (text(from, from_len), text(to, to_len)) } {
        (Ok(from), Ok(to)) => (from, to),
        (Err(status), _) | (_, Err(status)) => return status,
    };
    // SAFETY: caller contract above.
    unsafe {
        list_export(model, out_count, out, |m| {
            Ok(to_records(&m.working_days(calendar, from, to)?))
        })
    }
}

/// The `days`-th working day after `date`, before it when negative, `date`
/// itself for 0, as a NUL-terminated `YYYY-MM-DD`.
///
/// Refused as `openbim_ifc_v0_1_model_working_days` is, and with `OutOfRange`
/// when 100 years go by without another working day.
///
/// # Safety
/// `date` valid for `date_len` reads; otherwise as for
/// `openbim_ifc_v0_1_model_write`.
#[no_mangle]
pub unsafe extern "C" fn openbim_ifc_v0_1_model_offset_working_days(
    model: OpenbimIfcModel,
    calendar: u64,
    date: *const u8,
    date_len: usize,
    days: i64,
    buffer: *mut u8,
    capacity: usize,
    out_required: *mut usize,
) -> OpenbimIfcStatus {
    boundary(|| {
        // SAFETY: caller contract above.
        let date = match unsafe { text(date, date_len) } {
            Ok(date) => date,
            Err(status) => return status,
        };
        with_model(model, |m| {
            let found = m.offset_working_days(calendar, date, days)?;
            // SAFETY: caller contract above.
            done(unsafe { fill_c_string(&found, buffer, capacity, out_required) })
        })
    })
}

/// Early and late dates, float and the critical path of the tasks of
/// `schedule`, or of every task for 0, when work can begin on `start`
/// (`YYYY-MM-DD` in UTF-8): one `CriticalPath` record, finish and tasks (`LIST`
/// of `PlannedTask`: task, calendar or `NULL`, duration in days, early start,
/// early finish, late start, late finish, total float, free float, is
/// critical), a predecessor before its successors.
///
/// Everything is planned in whole days, from the tasks' durations, their
/// calendars and the sequences; dates the file states are not constraints. A
/// calendar assigned to a schedule counts only when that schedule is named:
/// without it, a task that has none of its own works every day.
/// `InvalidValue` for a start that is no date; `InvalidModel` for a task or
/// sequence that cannot be planned: a loop, no duration, or one that is not
/// whole days; `MissingEntity`, `WrongEntityType`, `FeatureDisabled`.
///
/// # Safety
/// `start` valid for `start_len` reads; otherwise as for
/// `openbim_ifc_v0_1_entity_attribute`.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn openbim_ifc_v0_1_model_critical_path(
    model: OpenbimIfcModel,
    start: *const u8,
    start_len: usize,
    schedule: u64,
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
    let start = match unsafe { text(start, start_len) } {
        Ok(start) => start,
        Err(status) => return status,
    };
    let schedule = (schedule != 0).then_some(schedule);
    // SAFETY: caller contract above.
    unsafe {
        record_export(model, out, |m| {
            Ok(Some(m.critical_path(start, schedule)?.to_record()))
        })
    }
}
