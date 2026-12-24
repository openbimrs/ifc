//! The snapshots as records, their fields in declaration order.

use super::*;
use crate::record::{Field, Record, ToRecord};

impl ToRecord for Schedule {
    fn to_record(&self) -> Record {
        Record::new(
            "Schedule",
            vec![
                ("controls", Field::records(&self.controls)),
                ("tasks", Field::records(&self.tasks)),
                ("sequences", Field::records(&self.sequences)),
                ("calendars", Field::records(&self.calendars)),
                ("events", Field::records(&self.events)),
            ],
        )
    }
}

impl ToRecord for WorkControl {
    fn to_record(&self) -> Record {
        Record::new(
            "WorkControl",
            vec![
                ("id", Field::Id(self.id)),
                ("global_id", Field::text(self.global_id.clone())),
                ("type_name", Field::Text(self.type_name.clone())),
                ("name", Field::text(self.name.clone())),
                ("description", Field::text(self.description.clone())),
                ("identification", Field::text(self.identification.clone())),
                ("purpose", Field::text(self.purpose.clone())),
                ("predefined_type", Field::text(self.predefined_type.clone())),
                (
                    "creation_date",
                    Field::optional(self.creation_date.clone(), Field::Value),
                ),
                (
                    "start_time",
                    Field::optional(self.start_time.clone(), Field::Value),
                ),
                (
                    "finish_time",
                    Field::optional(self.finish_time.clone(), Field::Value),
                ),
                (
                    "duration",
                    Field::optional(self.duration.clone(), Field::Value),
                ),
                (
                    "total_float",
                    Field::optional(self.total_float.clone(), Field::Value),
                ),
                ("tasks", Field::ids(self.tasks.iter().copied())),
            ],
        )
    }
}

impl ToRecord for ScheduledTask {
    fn to_record(&self) -> Record {
        Record::new(
            "ScheduledTask",
            vec![
                ("id", Field::Id(self.id)),
                ("global_id", Field::text(self.global_id.clone())),
                ("name", Field::text(self.name.clone())),
                ("description", Field::text(self.description.clone())),
                ("identification", Field::text(self.identification.clone())),
                (
                    "long_description",
                    Field::text(self.long_description.clone()),
                ),
                ("status", Field::text(self.status.clone())),
                ("work_method", Field::text(self.work_method.clone())),
                (
                    "is_milestone",
                    Field::optional(self.is_milestone, Field::Bool),
                ),
                ("priority", Field::optional(self.priority, Field::Int)),
                ("predefined_type", Field::text(self.predefined_type.clone())),
                ("parent", Field::id(self.parent)),
                ("children", Field::ids(self.children.iter().copied())),
                ("times", Field::records(&self.times)),
            ],
        )
    }
}

impl ToRecord for TaskTime {
    fn to_record(&self) -> Record {
        Record::new(
            "TaskTime",
            vec![
                ("id", Field::Id(self.id)),
                ("control", Field::id(self.control)),
                ("duration_type", Field::text(self.duration_type.clone())),
                (
                    "schedule_duration",
                    Field::optional(self.schedule_duration.clone(), Field::Value),
                ),
                (
                    "schedule_start",
                    Field::optional(self.schedule_start.clone(), Field::Value),
                ),
                (
                    "schedule_finish",
                    Field::optional(self.schedule_finish.clone(), Field::Value),
                ),
                (
                    "early_start",
                    Field::optional(self.early_start.clone(), Field::Value),
                ),
                (
                    "late_finish",
                    Field::optional(self.late_finish.clone(), Field::Value),
                ),
                (
                    "free_float",
                    Field::optional(self.free_float.clone(), Field::Value),
                ),
                (
                    "total_float",
                    Field::optional(self.total_float.clone(), Field::Value),
                ),
                (
                    "is_critical",
                    Field::optional(self.is_critical, Field::Bool),
                ),
                (
                    "actual_duration",
                    Field::optional(self.actual_duration.clone(), Field::Value),
                ),
                (
                    "actual_start",
                    Field::optional(self.actual_start.clone(), Field::Value),
                ),
                (
                    "actual_finish",
                    Field::optional(self.actual_finish.clone(), Field::Value),
                ),
                ("completion", Field::optional(self.completion, Field::Real)),
            ],
        )
    }
}

impl ToRecord for TaskSequence {
    fn to_record(&self) -> Record {
        Record::new(
            "TaskSequence",
            vec![
                ("id", Field::Id(self.id)),
                ("predecessor", Field::Id(self.predecessor)),
                ("successor", Field::Id(self.successor)),
                ("sequence_type", Field::text(self.sequence_type.clone())),
                ("lag", Field::optional(self.lag.clone(), Field::Value)),
                ("lag_type", Field::text(self.lag_type.clone())),
            ],
        )
    }
}

impl ToRecord for WorkCalendar {
    fn to_record(&self) -> Record {
        Record::new(
            "WorkCalendar",
            vec![
                ("id", Field::Id(self.id)),
                ("global_id", Field::text(self.global_id.clone())),
                ("name", Field::text(self.name.clone())),
                ("identification", Field::text(self.identification.clone())),
                ("predefined_type", Field::text(self.predefined_type.clone())),
                ("working_times", Field::records(&self.working_times)),
                ("exception_times", Field::records(&self.exception_times)),
            ],
        )
    }
}

impl ToRecord for WorkTime {
    fn to_record(&self) -> Record {
        Record::new(
            "WorkTime",
            vec![
                ("id", Field::Id(self.id)),
                ("name", Field::text(self.name.clone())),
                ("start", Field::text(self.start.clone())),
                ("finish", Field::text(self.finish.clone())),
                ("recurrence", Field::record(self.recurrence.as_ref())),
            ],
        )
    }
}

impl ToRecord for RecurrencePattern {
    fn to_record(&self) -> Record {
        Record::new(
            "RecurrencePattern",
            vec![
                ("id", Field::Id(self.id)),
                ("recurrence_type", Field::text(self.recurrence_type.clone())),
                (
                    "days",
                    Field::List(self.days.iter().copied().map(Field::Int).collect()),
                ),
                (
                    "weekdays",
                    Field::List(self.weekdays.iter().copied().map(Field::Int).collect()),
                ),
                (
                    "months",
                    Field::List(self.months.iter().copied().map(Field::Int).collect()),
                ),
                ("position", Field::optional(self.position, Field::Int)),
                ("interval", Field::optional(self.interval, Field::Int)),
                ("occurrences", Field::optional(self.occurrences, Field::Int)),
                ("time_periods", Field::records(&self.time_periods)),
            ],
        )
    }
}

impl ToRecord for TimePeriod {
    fn to_record(&self) -> Record {
        Record::new(
            "TimePeriod",
            vec![
                ("start", Field::text(self.start.clone())),
                ("end", Field::text(self.end.clone())),
            ],
        )
    }
}

impl ToRecord for ScheduledEvent {
    fn to_record(&self) -> Record {
        Record::new(
            "ScheduledEvent",
            vec![
                ("id", Field::Id(self.id)),
                ("global_id", Field::text(self.global_id.clone())),
                ("name", Field::text(self.name.clone())),
                ("identification", Field::text(self.identification.clone())),
                ("predefined_type", Field::text(self.predefined_type.clone())),
                ("trigger", Field::text(self.trigger.clone())),
                ("actual", Field::text(self.actual.clone())),
                ("early", Field::text(self.early.clone())),
                ("late", Field::text(self.late.clone())),
                ("scheduled", Field::text(self.scheduled.clone())),
            ],
        )
    }
}

impl ToRecord for WorkingDay {
    fn to_record(&self) -> Record {
        Record::new(
            "WorkingDay",
            vec![
                ("date", Field::Text(self.date.clone())),
                ("seconds", Field::Real(self.seconds)),
                (
                    "periods",
                    Field::List(self.periods.iter().copied().map(Field::Real).collect()),
                ),
            ],
        )
    }
}

impl ToRecord for CriticalPath {
    fn to_record(&self) -> Record {
        Record::new(
            "CriticalPath",
            vec![
                ("finish", Field::Text(self.finish.clone())),
                ("tasks", Field::records(&self.tasks)),
            ],
        )
    }
}

impl ToRecord for PlannedTask {
    fn to_record(&self) -> Record {
        Record::new(
            "PlannedTask",
            vec![
                ("task", Field::Id(self.task)),
                ("calendar", Field::id(self.calendar)),
                ("duration", Field::Count(self.duration as usize)),
                ("early_start", Field::Text(self.early_start.clone())),
                ("early_finish", Field::Text(self.early_finish.clone())),
                ("late_start", Field::Text(self.late_start.clone())),
                ("late_finish", Field::Text(self.late_finish.clone())),
                ("total_float", Field::Count(self.total_float as usize)),
                ("free_float", Field::Count(self.free_float as usize)),
                ("is_critical", Field::Bool(self.is_critical)),
            ],
        )
    }
}
