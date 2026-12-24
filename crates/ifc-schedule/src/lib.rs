//! `ifc-schedule` — construction scheduling as a **view** over the model.
//!
//! # This crate owns no data and starts no work
//!
//! It borrows a `&Model` and interprets the entities that happen to be
//! scheduling entities. It does not run jobs, touch the wall clock, or decide
//! what "now" is: a schedule in a file is authored intent, and this crate
//! reports that intent exactly as stated.
//!
//! # What is read, and what is deliberately not computed
//!
//! Read: plans, schedules, tasks, task times, sequences with lag, calendars
//! with recurrence patterns, events, and the orderings those imply.
//!
//! The views return dates and durations as the text the file states. [`time`]
//! reads that text into values and writes them back, and [`WorkingDays`]
//! evaluates a work calendar: which days are worked, for how long, how many
//! there are between two dates and which one is so many days on (#468).
//!
//! [`critical_path`](critical_path()) plans the tasks along their sequences
//! on those calendars: early and late dates, float, and what the finish
//! depends on (#488).
//!
//! # Modules
//!
//! | Module | Role |
//! | --- | --- |
//! | [`schedule`] | `IfcWorkPlan` and `IfcWorkSchedule` |
//! | [`task`] | `IfcTask`, `IfcTaskTime` and IFC2X3 `IfcScheduleTimeControl` |
//! | [`sequence`] | `IfcRelSequence`, lag, and cycle reporting |
//! | [`calendar`] | `IfcWorkCalendar` and recurrence patterns |
//! | [`time`] | Dates, times and durations as values |
//! | [`critical_path`](mod@critical_path) | Forward and backward pass over the sequences |
//! | [`event`] | `IfcEvent` and `IfcEventTime` |
//! | [`query`] | Deterministic membership and ordering queries |
//! | [`error`] | Contradictions a file can state |

pub mod authoring;
pub mod calendar;
pub mod critical_path;
pub mod error;
pub mod event;
pub mod query;
mod release;
pub mod schedule;
pub mod sequence;

pub use authoring::{
    assign_tasks_to_control, assign_tasks_to_control_with_owner_history, create_baseline,
    create_event, create_event_time, create_event_with_owner_history, create_lag_time,
    create_lag_time_in, create_procedure, create_procedure_with_owner_history,
    create_recurrence_pattern, create_recurrence_pattern_in, create_sequence,
    create_sequence_with_owner_history, create_task, create_task_time, create_task_time_recurring,
    create_task_with_owner_history, create_time_period, create_time_period_in,
    create_work_calendar, create_work_calendar_with_owner_history, create_work_control,
    create_work_control_with_owner_history, create_work_time, nest_tasks,
    nest_tasks_with_owner_history, Baseline, CalendarDate, DateTimeValue, EventDraft,
    EventTimeDraft, LocalTime, ProcedureDraft, RecurrenceDraft, ScheduleAuthoringResult, TaskDraft,
    TaskTimeDraft, TimeLag, WorkControlDraft,
};
#[allow(deprecated)]
pub use calendar::work_calendars;
pub use calendar::{
    read_work_calendars, recurrence_pattern, CalendarError, Recurrence, RecurrenceType, TimePeriod,
    WorkCalendar, WorkTime, WorkTimeRole, WorkingDays, WorkingPeriod,
};
pub use critical_path::{critical_path, CriticalPath, PlanError, PlannedTask};
pub use error::{ScheduleReadError, SequenceCycle, TaskTimeAnomaly};
#[allow(deprecated)]
pub use event::events;
pub use event::{read_events, Event, EventTime};
/// The IFC release a schedule record is written against (re-exported from
/// `ifc-schema`).
pub use ifc_schema::SchemaVersion;
pub use query::{
    end_tasks, execution_order, process_execution_order, start_tasks, subtasks_of,
    tasks_of_schedule,
};
pub use schedule::{
    work_plans, work_schedules, AuthoredDateTime, AuthoredDuration, WorkControl, WorkControlKind,
};
pub use sequence::{
    downstream_of, find_cycle, predecessors_of, sequences, successors_of, Lag, Sequence,
    SequenceType, MAX_SEQUENCE_DEPTH,
};
pub use task::{
    schedule_time_controls, tasks, DurationType, ScheduleTimeControl, Task, TaskTime, TimeControls,
};

pub mod task;
pub mod time;
