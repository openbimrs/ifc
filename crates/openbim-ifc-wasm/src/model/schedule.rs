//! Schedules, working days and the critical path (#491).

use js_sys::Array;
use openbim_ifc_binding_core::record::to_records;
use openbim_ifc_binding_core::ToRecord;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::JsValue;

use super::IfcModel;
use crate::error::js_error;
use crate::records;

#[wasm_bindgen(typescript_custom_section)]
const IFC_SCHEDULE_TYPES: &'static str = r#"
/** What the file states about its schedules. */
export interface Schedule {
  /** `IfcWorkPlan`s and `IfcWorkSchedule`s, in id order. */
  controls: WorkControl[];
  /** `IfcTask`s, in file order. */
  tasks: ScheduledTask[];
  /** `IfcRelSequence`s, in file order. */
  sequences: TaskSequence[];
  /** `IfcWorkCalendar`s, in file order; none in IFC2X3. */
  calendars: WorkCalendar[];
  /** `IfcEvent`s, in file order; none in IFC2X3. */
  events: ScheduledEvent[];
}

/** An `IfcWorkPlan` or `IfcWorkSchedule`. */
export interface WorkControl {
  /** Its entity id. */
  id: bigint;
  /** `GlobalId`. */
  globalId: string | undefined;
  /** Its entity type, upper-case. */
  typeName: string;
  /** `Name`. */
  name: string | undefined;
  /** `Description`. */
  description: string | undefined;
  /** `Identification` (IFC2X3 `Identifier`). */
  identification: string | undefined;
  /** `Purpose`. */
  purpose: string | undefined;
  /** `PredefinedType`, or IFC2X3's `WorkControlType`. */
  predefinedType: string | undefined;
  /** `CreationDate`. */
  creationDate: IfcValue | undefined;
  /** `StartTime`. */
  startTime: IfcValue | undefined;
  /** `FinishTime`. */
  finishTime: IfcValue | undefined;
  /** `Duration`. */
  duration: IfcValue | undefined;
  /** `TotalFloat`. */
  totalFloat: IfcValue | undefined;
  /** Tasks assigned to it (`IfcRelAssignsToControl`), in file order; those nested in them are not repeated here. */
  tasks: bigint[];
}

/** An `IfcTask`. */
export interface ScheduledTask {
  /** Its entity id. */
  id: bigint;
  /** `GlobalId`. */
  globalId: string | undefined;
  /** `Name`. */
  name: string | undefined;
  /** `Description`. */
  description: string | undefined;
  /** `Identification` (IFC2X3 `TaskId`). */
  identification: string | undefined;
  /** `LongDescription`. */
  longDescription: string | undefined;
  /** `Status`. */
  status: string | undefined;
  /** `WorkMethod`. */
  workMethod: string | undefined;
  /** `IsMilestone`. */
  isMilestone: boolean | undefined;
  /** `Priority`. */
  priority: bigint | undefined;
  /** `PredefinedType`. */
  predefinedType: string | undefined;
  /** The task it is nested in (`IfcRelNests`). */
  parent: bigint | undefined;
  /** Tasks nested in it, in authored order. */
  children: bigint[];
  /** Its times: at most one in IFC4 and IFC4X3; in IFC2X3 one per schedule that times it. */
  times: TaskTime[];
}

/** An `IfcTaskTime`, or IFC2X3's `IfcScheduleTimeControl`. */
export interface TaskTime {
  /** Its entity id. */
  id: bigint;
  /** The schedule it belongs to; IFC2X3 only. */
  control: bigint | undefined;
  /** `DurationType`: `WORKTIME` or `ELAPSEDTIME`. */
  durationType: string | undefined;
  /** `ScheduleDuration`. */
  scheduleDuration: IfcValue | undefined;
  /** `ScheduleStart`. */
  scheduleStart: IfcValue | undefined;
  /** `ScheduleFinish`. */
  scheduleFinish: IfcValue | undefined;
  /** `EarlyStart`. */
  earlyStart: IfcValue | undefined;
  /** `LateFinish`. */
  lateFinish: IfcValue | undefined;
  /** `FreeFloat`. */
  freeFloat: IfcValue | undefined;
  /** `TotalFloat`. */
  totalFloat: IfcValue | undefined;
  /** `IsCritical`. */
  isCritical: boolean | undefined;
  /** `ActualDuration`. */
  actualDuration: IfcValue | undefined;
  /** `ActualStart`. */
  actualStart: IfcValue | undefined;
  /** `ActualFinish`. */
  actualFinish: IfcValue | undefined;
  /** `Completion`. */
  completion: number | undefined;
}

/** An `IfcRelSequence`. */
export interface TaskSequence {
  /** Its entity id. */
  id: bigint;
  /** `RelatingProcess`. */
  predecessor: bigint;
  /** `RelatedProcess`. */
  successor: bigint;
  /** `SequenceType`, such as `FINISH_START`. */
  sequenceType: string | undefined;
  /** The lag as authored and typed: an `IFCDURATION`, an `IFCRATIOMEASURE` of the predecessor's duration, or IFC2X3's `IFCTIMEMEASURE` in the project's time unit. */
  lag: IfcValue | undefined;
  /** The lag's `DurationType`. */
  lagType: string | undefined;
}

/** An `IfcWorkCalendar`. */
export interface WorkCalendar {
  /** Its entity id. */
  id: bigint;
  /** `GlobalId`. */
  globalId: string | undefined;
  /** `Name`. */
  name: string | undefined;
  /** `Identification`. */
  identification: string | undefined;
  /** `PredefinedType`. */
  predefinedType: string | undefined;
  /** `WorkingTimes`. */
  workingTimes: WorkTime[];
  /** `ExceptionTimes`. */
  exceptionTimes: WorkTime[];
}

/** An `IfcWorkTime`. */
export interface WorkTime {
  /** Its entity id. */
  id: bigint;
  /** `Name`. */
  name: string | undefined;
  /** `Start` (IFC4X3 `StartDate`). */
  start: string | undefined;
  /** `Finish` (IFC4X3 `FinishDate`). */
  finish: string | undefined;
  /** `RecurrencePattern`. */
  recurrence: RecurrencePattern | undefined;
}

/** An `IfcRecurrencePattern`. */
export interface RecurrencePattern {
  /** Its entity id. */
  id: bigint;
  /** `RecurrenceType`, such as `WEEKLY`. */
  recurrenceType: string | undefined;
  /** `DayComponent`: days of the month. */
  days: bigint[];
  /** `WeekdayComponent`: 1 Monday to 7 Sunday. */
  weekdays: bigint[];
  /** `MonthComponent`: 1 to 12. */
  months: bigint[];
  /** `Position`. */
  position: bigint | undefined;
  /** `Interval`. */
  interval: bigint | undefined;
  /** `Occurrences`. */
  occurrences: bigint | undefined;
  /** `TimePeriods`, each its start and end as authored. */
  timePeriods: TimePeriod[];
}

/** An `IfcTimePeriod`. */
export interface TimePeriod {
  /** `StartTime`. */
  start: string | undefined;
  /** `EndTime`. */
  end: string | undefined;
}

/** An `IfcEvent`. */
export interface ScheduledEvent {
  /** Its entity id. */
  id: bigint;
  /** `GlobalId`. */
  globalId: string | undefined;
  /** `Name`. */
  name: string | undefined;
  /** `Identification`. */
  identification: string | undefined;
  /** `PredefinedType`. */
  predefinedType: string | undefined;
  /** `EventTriggerType`, or the user's own when it is `USERDEFINED`. */
  trigger: string | undefined;
  /** `EventOccurenceTime.ActualDate`. */
  actual: string | undefined;
  /** `EarlyDate`. */
  early: string | undefined;
  /** `LateDate`. */
  late: string | undefined;
  /** `ScheduleDate`. */
  scheduled: string | undefined;
}

/** A day something is worked on, by a calendar. */
export interface WorkingDay {
  /** `YYYY-MM-DD`. */
  date: string;
  /** The seconds worked. */
  seconds: number;
  /** The stretches worked, ascending: start and end in seconds since midnight, one after the other. */
  periods: number[];
}

/** The plan of a schedule, in whole days. */
export interface CriticalPath {
  /** The last day worked. */
  finish: string;
  /** The tasks without subtasks, a predecessor before its successors. */
  tasks: PlannedTask[];
}

/** When one task can and must be done; the dates are days worked. */
export interface PlannedTask {
  /** The `IfcTask`. */
  task: bigint;
  /** The calendar it was planned on. */
  calendar: bigint | undefined;
  /** The days it takes. */
  duration: number;
  /** The first day it can start. */
  earlyStart: string;
  /** Its last day when it does. */
  earlyFinish: string;
  /** The last day it can start without moving the finish. */
  lateStart: string;
  /** Its last day when it does. */
  lateFinish: string;
  /** The days it can slip without moving the finish. */
  totalFloat: number;
  /** The same without moving a successor. */
  freeFloat: number;
  /** Whether it has no total float. */
  isCritical: boolean;
}
"#;

#[wasm_bindgen]
impl IfcModel {
    /// Every work plan and schedule, task, sequence, calendar and event. Dates
    /// and durations are as authored: ISO 8601 text in IFC4 and IFC4X3; in
    /// IFC2X3 a reference to a date record, and a real in the project's time
    /// unit.
    #[wasm_bindgen(js_name = schedule, unchecked_return_type = "Schedule")]
    pub fn schedule_js(&self) -> Result<JsValue, JsValue> {
        let schedule = self.0.schedule().map_err(js_error)?;
        Ok(records::record_to_js(&schedule.to_record()))
    }

    /// The days from `from` to `to` (`YYYY-MM-DD`, both included) that the
    /// `IfcWorkCalendar` `calendar` works, with their hours. Refused with
    /// `unsupported` for a recurrence by count, which the standard does not
    /// define, and `invalid-model` for a calendar that contradicts itself or
    /// states no working times.
    #[wasm_bindgen(js_name = workingDays, unchecked_return_type = "WorkingDay[]")]
    pub fn working_days_js(&self, calendar: u64, from: &str, to: &str) -> Result<Array, JsValue> {
        let days = self.0.working_days(calendar, from, to).map_err(js_error)?;
        Ok(records::records_to_js(&to_records(&days)))
    }

    /// The `days`-th working day after `date`, before it when negative.
    /// Refused with `out-of-range` when 100 years go by without another one.
    #[wasm_bindgen(js_name = offsetWorkingDays)]
    pub fn offset_working_days_js(
        &self,
        calendar: u64,
        date: &str,
        days: i32,
    ) -> Result<String, JsValue> {
        self.0
            .offset_working_days(calendar, date, days.into())
            .map_err(js_error)
    }

    /// Early and late dates, float and the critical path of the tasks of
    /// `schedule`, or of every task, when work can begin on `start`. Everything
    /// is planned in whole days, from the tasks' durations, their calendars and
    /// the sequences; dates the file states are not constraints. A calendar
    /// assigned to a schedule counts only when that schedule is named: without
    /// it, a task that has none of its own works every day. Refused with
    /// `invalid-model`, naming the task or sequence, for one that cannot be
    /// planned: a loop, no duration, or one that is not whole days.
    #[wasm_bindgen(js_name = criticalPath, unchecked_return_type = "CriticalPath")]
    pub fn critical_path_js(
        &self,
        start: &str,
        #[wasm_bindgen(unchecked_param_type = "bigint | undefined")] schedule: Option<u64>,
    ) -> Result<JsValue, JsValue> {
        let plan = self.0.critical_path(start, schedule).map_err(js_error)?;
        Ok(records::record_to_js(&plan.to_record()))
    }
}
