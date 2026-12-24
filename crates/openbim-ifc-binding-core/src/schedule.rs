//! Work plans and schedules, tasks, sequences, calendars and events (feature
//! `schedule`, #491), and what a calendar and the sequences say about dates.
//!
//! [`IfcModel::schedule`] is one snapshot of what the file states. Dates and
//! durations are as authored: ISO 8601 text in IFC4 and IFC4X3; in IFC2X3 a
//! reference to a date record, and a number in the project's time unit. IFC2X3
//! times a task in its schedule (`IfcScheduleTimeControl`), the later releases
//! in the task (`IfcTaskTime`); [`TaskTime`] carries both.
//!
//! [`IfcModel::working_days`] and [`IfcModel::offset_working_days`] evaluate an
//! `IfcWorkCalendar`, and [`IfcModel::critical_path`] plans the tasks. Their
//! dates are `YYYY-MM-DD`. A release other than IFC2X3, IFC4 or IFC4X3 is
//! refused with `unsupported-schema`.

use crate::value::Tagged;
use crate::{BindingError, IfcModel};

/// What the file states about its schedules.
#[derive(Debug, Clone, PartialEq)]
pub struct Schedule {
    /// `IfcWorkPlan`s and `IfcWorkSchedule`s, in id order.
    pub controls: Vec<WorkControl>,
    /// `IfcTask`s, in file order.
    pub tasks: Vec<ScheduledTask>,
    /// `IfcRelSequence`s, in file order.
    pub sequences: Vec<TaskSequence>,
    /// `IfcWorkCalendar`s, in file order; none in IFC2X3.
    pub calendars: Vec<WorkCalendar>,
    /// `IfcEvent`s, in file order; none in IFC2X3.
    pub events: Vec<ScheduledEvent>,
}

/// An `IfcWorkPlan` or `IfcWorkSchedule`.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkControl {
    /// Its entity id.
    pub id: u64,
    /// `GlobalId`.
    pub global_id: Option<String>,
    /// Its entity type, upper-case.
    pub type_name: String,
    /// `Name`.
    pub name: Option<String>,
    /// `Description`.
    pub description: Option<String>,
    /// `Identification` (IFC2X3 `Identifier`).
    pub identification: Option<String>,
    /// `Purpose`.
    pub purpose: Option<String>,
    /// `PredefinedType`, or IFC2X3's `WorkControlType`.
    pub predefined_type: Option<String>,
    /// `CreationDate`.
    pub creation_date: Option<Tagged>,
    /// `StartTime`.
    pub start_time: Option<Tagged>,
    /// `FinishTime`.
    pub finish_time: Option<Tagged>,
    /// `Duration`.
    pub duration: Option<Tagged>,
    /// `TotalFloat`.
    pub total_float: Option<Tagged>,
    /// Tasks assigned to it (`IfcRelAssignsToControl`), in file order; those
    /// nested in them are not repeated here.
    pub tasks: Vec<u64>,
}

/// An `IfcTask`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScheduledTask {
    /// Its entity id.
    pub id: u64,
    /// `GlobalId`.
    pub global_id: Option<String>,
    /// `Name`.
    pub name: Option<String>,
    /// `Description`.
    pub description: Option<String>,
    /// `Identification` (IFC2X3 `TaskId`).
    pub identification: Option<String>,
    /// `LongDescription`.
    pub long_description: Option<String>,
    /// `Status`.
    pub status: Option<String>,
    /// `WorkMethod`.
    pub work_method: Option<String>,
    /// `IsMilestone`.
    pub is_milestone: Option<bool>,
    /// `Priority`.
    pub priority: Option<i64>,
    /// `PredefinedType`.
    pub predefined_type: Option<String>,
    /// The task it is nested in (`IfcRelNests`).
    pub parent: Option<u64>,
    /// Tasks nested in it, in authored order.
    pub children: Vec<u64>,
    /// Its times: at most one in IFC4 and IFC4X3; in IFC2X3 one per schedule
    /// that times it.
    pub times: Vec<TaskTime>,
}

/// An `IfcTaskTime`, or IFC2X3's `IfcScheduleTimeControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskTime {
    /// Its entity id.
    pub id: u64,
    /// The schedule it belongs to; IFC2X3 only.
    pub control: Option<u64>,
    /// `DurationType`: `WORKTIME` or `ELAPSEDTIME`.
    pub duration_type: Option<String>,
    /// `ScheduleDuration`.
    pub schedule_duration: Option<Tagged>,
    /// `ScheduleStart`.
    pub schedule_start: Option<Tagged>,
    /// `ScheduleFinish`.
    pub schedule_finish: Option<Tagged>,
    /// `EarlyStart`.
    pub early_start: Option<Tagged>,
    /// `LateFinish`.
    pub late_finish: Option<Tagged>,
    /// `FreeFloat`.
    pub free_float: Option<Tagged>,
    /// `TotalFloat`.
    pub total_float: Option<Tagged>,
    /// `IsCritical`.
    pub is_critical: Option<bool>,
    /// `ActualDuration`.
    pub actual_duration: Option<Tagged>,
    /// `ActualStart`.
    pub actual_start: Option<Tagged>,
    /// `ActualFinish`.
    pub actual_finish: Option<Tagged>,
    /// `Completion`.
    pub completion: Option<f64>,
}

/// An `IfcRelSequence`.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskSequence {
    /// Its entity id.
    pub id: u64,
    /// `RelatingProcess`.
    pub predecessor: u64,
    /// `RelatedProcess`.
    pub successor: u64,
    /// `SequenceType`, such as `FINISH_START`.
    pub sequence_type: Option<String>,
    /// The lag as authored and typed: an `IFCDURATION`, an `IFCRATIOMEASURE` of
    /// the predecessor's duration, or IFC2X3's `IFCTIMEMEASURE` in the project's
    /// time unit.
    pub lag: Option<Tagged>,
    /// The lag's `DurationType`.
    pub lag_type: Option<String>,
}

/// An `IfcWorkCalendar`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkCalendar {
    /// Its entity id.
    pub id: u64,
    /// `GlobalId`.
    pub global_id: Option<String>,
    /// `Name`.
    pub name: Option<String>,
    /// `Identification`.
    pub identification: Option<String>,
    /// `PredefinedType`.
    pub predefined_type: Option<String>,
    /// `WorkingTimes`.
    pub working_times: Vec<WorkTime>,
    /// `ExceptionTimes`.
    pub exception_times: Vec<WorkTime>,
}

/// An `IfcWorkTime`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkTime {
    /// Its entity id.
    pub id: u64,
    /// `Name`.
    pub name: Option<String>,
    /// `Start` (IFC4X3 `StartDate`).
    pub start: Option<String>,
    /// `Finish` (IFC4X3 `FinishDate`).
    pub finish: Option<String>,
    /// `RecurrencePattern`.
    pub recurrence: Option<RecurrencePattern>,
}

/// An `IfcRecurrencePattern`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecurrencePattern {
    /// Its entity id.
    pub id: u64,
    /// `RecurrenceType`, such as `WEEKLY`.
    pub recurrence_type: Option<String>,
    /// `DayComponent`: days of the month.
    pub days: Vec<i64>,
    /// `WeekdayComponent`: 1 Monday to 7 Sunday.
    pub weekdays: Vec<i64>,
    /// `MonthComponent`: 1 to 12.
    pub months: Vec<i64>,
    /// `Position`.
    pub position: Option<i64>,
    /// `Interval`.
    pub interval: Option<i64>,
    /// `Occurrences`.
    pub occurrences: Option<i64>,
    /// `TimePeriods`, each its start and end as authored.
    pub time_periods: Vec<TimePeriod>,
}

/// An `IfcTimePeriod`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimePeriod {
    /// `StartTime`.
    pub start: Option<String>,
    /// `EndTime`.
    pub end: Option<String>,
}

/// An `IfcEvent`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledEvent {
    /// Its entity id.
    pub id: u64,
    /// `GlobalId`.
    pub global_id: Option<String>,
    /// `Name`.
    pub name: Option<String>,
    /// `Identification`.
    pub identification: Option<String>,
    /// `PredefinedType`.
    pub predefined_type: Option<String>,
    /// `EventTriggerType`, or the user's own when it is `USERDEFINED`.
    pub trigger: Option<String>,
    /// `EventOccurenceTime.ActualDate`.
    pub actual: Option<String>,
    /// `EarlyDate`.
    pub early: Option<String>,
    /// `LateDate`.
    pub late: Option<String>,
    /// `ScheduleDate`.
    pub scheduled: Option<String>,
}

/// A day something is worked on, by a calendar.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkingDay {
    /// `YYYY-MM-DD`.
    pub date: String,
    /// The seconds worked.
    pub seconds: f64,
    /// The stretches worked, ascending: start and end in seconds since
    /// midnight, one after the other.
    pub periods: Vec<f64>,
}

/// The plan of a schedule, in whole days.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CriticalPath {
    /// The last day worked.
    pub finish: String,
    /// The tasks without subtasks, a predecessor before its successors.
    pub tasks: Vec<PlannedTask>,
}

/// When one task can and must be done; the dates are days worked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedTask {
    /// The `IfcTask`.
    pub task: u64,
    /// The calendar it was planned on.
    pub calendar: Option<u64>,
    /// The days it takes.
    pub duration: u32,
    /// The first day it can start.
    pub early_start: String,
    /// Its last day when it does.
    pub early_finish: String,
    /// The last day it can start without moving the finish.
    pub late_start: String,
    /// Its last day when it does.
    pub late_finish: String,
    /// The days it can slip without moving the finish.
    pub total_float: u32,
    /// The same without moving a successor.
    pub free_float: u32,
    /// Whether it has no total float.
    pub is_critical: bool,
}

impl IfcModel {
    /// Every work plan and schedule, task, sequence, calendar and event.
    ///
    /// Refused with `unsupported-schema` and, without the `schedule` feature,
    /// `feature-disabled`.
    pub fn schedule(&self) -> Result<Schedule, BindingError> {
        #[cfg(feature = "schedule")]
        {
            read::schedule(self)
        }
        #[cfg(not(feature = "schedule"))]
        {
            Err(BindingError::FeatureDisabled("schedule"))
        }
    }

    /// The days from `from` to `to`, both included, that the `IfcWorkCalendar`
    /// `calendar` works, with their hours.
    ///
    /// Refused with `missing-entity` for no such entity, `wrong-entity-type`
    /// for one that is no calendar, `invalid-value` for text that is no
    /// `YYYY-MM-DD`, `out-of-range` for more than 100 years, `unsupported` for
    /// a recurrence the standard does not define (`BY_DAY_COUNT`,
    /// `BY_WEEKDAY_COUNT`), and `invalid-model` for a calendar that
    /// contradicts itself or states no working times.
    pub fn working_days(
        &self,
        calendar: u64,
        from: &str,
        to: &str,
    ) -> Result<Vec<WorkingDay>, BindingError> {
        #[cfg(feature = "schedule")]
        {
            read::working_days(self, calendar, from, to)
        }
        #[cfg(not(feature = "schedule"))]
        {
            let _ = (calendar, from, to);
            Err(BindingError::FeatureDisabled("schedule"))
        }
    }

    /// The `days`th working day after `date`, before it when negative, `date`
    /// itself for 0.
    ///
    /// Refused as [`Self::working_days`] is, and with `out-of-range` when 100
    /// years go by without another working day.
    pub fn offset_working_days(
        &self,
        calendar: u64,
        date: &str,
        days: i64,
    ) -> Result<String, BindingError> {
        #[cfg(feature = "schedule")]
        {
            read::offset(self, calendar, date, days)
        }
        #[cfg(not(feature = "schedule"))]
        {
            let _ = (calendar, date, days);
            Err(BindingError::FeatureDisabled("schedule"))
        }
    }

    /// Early and late dates, float and the critical path of the tasks of
    /// `schedule`, or of every task, when work can begin on `start`.
    ///
    /// Everything is planned in whole days, from the tasks' durations, their
    /// calendars and the sequences; dates the file states are not constraints. A
    /// calendar assigned to a schedule counts only when that schedule is named:
    /// without it, a task that has none of its own works every day.
    ///
    /// Refused with `invalid-value` for a `start` that is no `YYYY-MM-DD`, and
    /// `invalid-model`, naming the task or sequence, for one that cannot be
    /// planned: a loop, no duration, or one that is not whole days.
    pub fn critical_path(
        &self,
        start: &str,
        schedule: Option<u64>,
    ) -> Result<CriticalPath, BindingError> {
        #[cfg(feature = "schedule")]
        {
            read::critical_path(self, start, schedule)
        }
        #[cfg(not(feature = "schedule"))]
        {
            let _ = (start, schedule);
            Err(BindingError::FeatureDisabled("schedule"))
        }
    }
}

#[cfg(feature = "schedule")]
mod read;
mod records;
