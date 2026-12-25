//! The facade's schedule readers into owned snapshots.

use std::collections::HashMap;

use ifc::schedule::calendar::{CalendarError, RecurrenceType, WorkingDays};
use ifc::schedule::query::nests_slot as nests;
use ifc::schedule::schedule::{AuthoredDateTime, AuthoredDuration, WorkControl as Control};
use ifc::schedule::time::{Date, TimeError};
use ifc::schedule::{
    read_events, read_work_calendars, schedule_time_controls, sequences, tasks, tasks_of_schedule,
    work_plans, work_schedules, DurationType, PlanError, ScheduleReadError, SequenceType, Task,
    TimeControls,
};
use ifc::{EntityId, Model, Value};

use super::{
    CriticalPath, PlannedTask, RecurrencePattern, Schedule, ScheduledEvent, ScheduledTask,
    TaskSequence, TaskTime, TimePeriod, WorkCalendar, WorkControl, WorkTime, WorkingDay,
};
use crate::value::Tagged;
use crate::{BindingError, IfcModel};

/// The longest stretch of days one call evaluates: 100 years.
const MAX_DAYS: i64 = 36_525;

fn owned(text: Option<&str>) -> Option<String> {
    text.map(str::to_owned)
}

fn text(text: Option<&str>) -> Option<Tagged> {
    text.map(|text| Tagged::Text(text.to_owned()))
}

fn date_time(value: Option<AuthoredDateTime<'_>>) -> Option<Tagged> {
    let value = value?;
    text(value.text()).or_else(|| value.record().map(|id| Tagged::Ref(id.0)))
}

fn duration(value: Option<AuthoredDuration<'_>>) -> Option<Tagged> {
    match value? {
        AuthoredDuration::TimeMeasure(measure) => Some(Tagged::Real(measure)),
        other => text(other.text()),
    }
}

fn measure(value: Option<f64>) -> Option<Tagged> {
    value.map(Tagged::Real)
}

fn duration_type(value: Option<DurationType>) -> Option<String> {
    let token = match value? {
        DurationType::ElapsedTime => "ELAPSEDTIME",
        DurationType::WorkTime => "WORKTIME",
        DurationType::NotDefined => "NOTDEFINED",
        // A token added after this binding.
        _ => return None,
    };
    Some(token.to_owned())
}

pub(super) fn schedule(model: &IfcModel) -> Result<Schedule, BindingError> {
    let inner = &model.inner;
    let guid = |id: EntityId| model.identity(id.0).map(|identity| identity.global_id);

    let mut found: Vec<Control<'_>> = work_plans(inner).map_err(read_error)?;
    found.extend(work_schedules(inner).map_err(read_error)?);
    found.sort_by_key(Control::id);
    let mut controls = Vec::with_capacity(found.len());
    for control in found {
        let id = control.id();
        controls.push(WorkControl {
            id: id.0,
            global_id: guid(id)?,
            type_name: inner
                .get(id)
                .map_or_else(String::new, |entity| entity.type_name.to_string()),
            name: owned(control.name()),
            description: owned(control.description()),
            identification: owned(control.identification()),
            purpose: owned(control.purpose()),
            predefined_type: owned(control.predefined_type().or(control.work_control_type())),
            creation_date: date_time(control.creation_date()),
            start_time: date_time(control.start_time()),
            finish_time: date_time(control.finish_time()),
            duration: duration(control.duration()),
            total_float: duration(control.total_float()),
            tasks: tasks_of_schedule(inner, id)
                .map_err(read_error)?
                .into_iter()
                .map(|id| id.0)
                .collect(),
        });
    }

    let found = tasks(inner).map_err(read_error)?;
    let mut nesting = nesting(inner, &found);
    let timed = schedule_time_controls(inner).map_err(read_error)?;
    let mut out = Vec::with_capacity(found.len());
    for task in &found {
        let id = task.id();
        out.push(ScheduledTask {
            id: id.0,
            global_id: guid(id)?,
            name: owned(task.name()),
            description: owned(task.description()),
            identification: owned(task.identification()),
            long_description: owned(task.long_description()),
            status: owned(task.status()),
            work_method: owned(task.work_method()),
            is_milestone: task.is_milestone(),
            priority: task.priority(),
            predefined_type: owned(task.predefined_type()),
            parent: nesting.parents.get(&id).map(|id| id.0),
            children: nesting.children.remove(&id).unwrap_or_default(),
            times: times(inner, task, &timed),
        });
    }

    Ok(Schedule {
        controls,
        tasks: out,
        sequences: sequences(inner)
            .map_err(read_error)?
            .iter()
            .map(sequence)
            .collect(),
        calendars: calendars(model)?,
        events: events(model)?,
    })
}

struct Nesting {
    parents: HashMap<EntityId, EntityId>,
    children: HashMap<EntityId, Vec<u64>>,
}

/// Who nests whom among `tasks`, in one pass over the relationships. The first
/// one in file order names a task's parent.
fn nesting(model: &Model, tasks: &[Task<'_>]) -> Nesting {
    let is_task: std::collections::HashSet<EntityId> = tasks.iter().map(Task::id).collect();
    let mut nesting = Nesting {
        parents: HashMap::new(),
        children: HashMap::new(),
    };
    for (_, relation) in model.of_type("IFCRELNESTS") {
        let parent = relation.reference(nests::RELATING);
        let Some(parent) = parent.filter(|parent| is_task.contains(parent)) else {
            continue;
        };
        let Some(related) = relation.attributes.get(nests::RELATED) else {
            continue;
        };
        related.for_each_ref(&mut |child| {
            if is_task.contains(&child) && !nesting.parents.contains_key(&child) {
                nesting.parents.insert(child, parent);
                nesting.children.entry(parent).or_default().push(child.0);
            }
        });
    }
    nesting
}

fn times(model: &Model, task: &Task<'_>, controls: &TimeControls<'_>) -> Vec<TaskTime> {
    if let (Some(time), _) = task.time(model) {
        return vec![TaskTime {
            id: time.id().0,
            control: None,
            duration_type: duration_type(time.duration_type()),
            schedule_duration: text(time.schedule_duration()),
            schedule_start: text(time.schedule_start()),
            schedule_finish: text(time.schedule_finish()),
            early_start: text(time.early_start()),
            late_finish: text(time.late_finish()),
            free_float: text(time.free_float()),
            total_float: text(time.total_float()),
            is_critical: time.is_critical(),
            actual_duration: text(time.actual_duration()),
            actual_start: text(time.actual_start()),
            actual_finish: text(time.actual_finish()),
            completion: time.completion(),
        }];
    }
    let controls = controls.controls.get(&task.id());
    controls
        .into_iter()
        .flatten()
        .map(|time| TaskTime {
            id: time.id().0,
            control: time.work_control().map(|id| id.0),
            duration_type: None,
            schedule_duration: measure(time.schedule_duration()),
            schedule_start: date_time(time.schedule_start()),
            schedule_finish: date_time(time.schedule_finish()),
            early_start: date_time(time.early_start()),
            late_finish: date_time(time.late_finish()),
            free_float: measure(time.free_float()),
            total_float: measure(time.total_float()),
            is_critical: time.is_critical(),
            actual_duration: measure(time.actual_duration()),
            actual_start: date_time(time.actual_start()),
            actual_finish: date_time(time.actual_finish()),
            completion: time.completion(),
        })
        .collect()
}

fn sequence(sequence: &ifc::schedule::Sequence) -> TaskSequence {
    let typed = |type_name: &str, value| {
        Some(Tagged::Typed {
            type_name: type_name.to_owned(),
            value: Box::new(value),
        })
    };
    let lag = match (&sequence.lag, sequence.time_lag_measure) {
        (Some(lag), _) => match (&lag.duration, lag.ratio) {
            (Some(duration), _) => typed("IFCDURATION", Tagged::Text(duration.clone())),
            (None, Some(ratio)) => typed("IFCRATIOMEASURE", Tagged::Real(ratio)),
            (None, None) => None,
        },
        (None, Some(measure)) => typed("IFCTIMEMEASURE", Tagged::Real(measure)),
        (None, None) => None,
    };
    let sequence_type = sequence.sequence_type.and_then(|kind| {
        Some(match kind {
            SequenceType::StartStart => "START_START",
            SequenceType::StartFinish => "START_FINISH",
            SequenceType::FinishStart => "FINISH_START",
            SequenceType::FinishFinish => "FINISH_FINISH",
            SequenceType::UserDefined => "USERDEFINED",
            SequenceType::NotDefined => "NOTDEFINED",
            // A token added after this binding.
            _ => return None,
        })
    });
    TaskSequence {
        id: sequence.id.0,
        predecessor: sequence.predecessor.0,
        successor: sequence.successor.0,
        sequence_type: owned(sequence_type),
        lag,
        lag_type: duration_type(sequence.lag.as_ref().and_then(|lag| lag.duration_type)),
    }
}

fn calendars(model: &IfcModel) -> Result<Vec<WorkCalendar>, BindingError> {
    let inner = &model.inner;
    let times = |times: Vec<ifc::schedule::calendar::WorkTime>| -> Vec<WorkTime> {
        times
            .into_iter()
            .map(|time| WorkTime {
                id: time.id.0,
                name: time.name,
                start: time.start,
                finish: time.finish,
                recurrence: time.recurrence.map(recurrence),
            })
            .collect()
    };
    read_work_calendars(inner)
        .map_err(read_error)?
        .iter()
        .map(|calendar| {
            Ok(WorkCalendar {
                id: calendar.id().0,
                global_id: owned(calendar.global_id()),
                name: owned(calendar.name()),
                identification: owned(calendar.identification()),
                predefined_type: owned(calendar.predefined_type()),
                working_times: times(calendar.working_times(inner)),
                exception_times: times(calendar.exception_times(inner)),
            })
        })
        .collect()
}

fn recurrence(pattern: ifc::schedule::calendar::Recurrence) -> RecurrencePattern {
    use RecurrenceType as T;
    let recurrence_type = pattern.recurrence_type.and_then(|kind| {
        Some(match kind {
            T::Daily => "DAILY",
            T::Weekly => "WEEKLY",
            T::MonthlyByDayOfMonth => "MONTHLY_BY_DAY_OF_MONTH",
            T::MonthlyByPosition => "MONTHLY_BY_POSITION",
            T::ByDayCount => "BY_DAY_COUNT",
            T::ByWeekdayCount => "BY_WEEKDAY_COUNT",
            T::YearlyByDayOfMonth => "YEARLY_BY_DAY_OF_MONTH",
            T::YearlyByPosition => "YEARLY_BY_POSITION",
            // A token added after this binding.
            _ => return None,
        })
    });
    RecurrencePattern {
        id: pattern.id.0,
        recurrence_type: owned(recurrence_type),
        days: pattern.days,
        weekdays: pattern.weekdays,
        months: pattern.months,
        position: pattern.position,
        interval: pattern.interval,
        occurrences: pattern.occurrences,
        time_periods: pattern
            .time_periods
            .into_iter()
            .map(|period| TimePeriod {
                start: period.start_time,
                end: period.end_time,
            })
            .collect(),
    }
}

fn events(model: &IfcModel) -> Result<Vec<ScheduledEvent>, BindingError> {
    let found = read_events(&model.inner).map_err(read_error)?;
    Ok(found
        .iter()
        .map(|event| {
            let time = event.time(&model.inner);
            let date = |of: fn(&ifc::schedule::EventTime) -> &Option<String>| {
                time.as_ref().and_then(|time| of(time).clone())
            };
            let trigger = match event.trigger_type() {
                Some("USERDEFINED") => event.user_defined_trigger_type().or(Some("USERDEFINED")),
                other => other,
            };
            ScheduledEvent {
                id: event.id().0,
                global_id: owned(event.global_id()),
                name: owned(event.name()),
                identification: owned(event.identification()),
                predefined_type: owned(event.predefined_type()),
                trigger: owned(trigger),
                actual: date(|time| &time.actual),
                early: date(|time| &time.early),
                late: date(|time| &time.late),
                scheduled: date(|time| &time.scheduled),
            }
        })
        .collect())
}

fn date(name: &str, text: &str) -> Result<Date, BindingError> {
    text.parse()
        .map_err(|error: TimeError| BindingError::InvalidValue(format!("`{name}`: {error}")))
}

fn days_of(model: &IfcModel, id: u64) -> Result<WorkingDays, BindingError> {
    let entity = model
        .inner
        .get(EntityId(id))
        .ok_or(BindingError::MissingEntity(id))?;
    let calendars = read_work_calendars(&model.inner).map_err(read_error)?;
    let calendar = calendars
        .iter()
        .find(|calendar| calendar.id().0 == id)
        .ok_or_else(|| {
            BindingError::WrongEntityType(format!(
                "#{id} is an {}, not an IfcWorkCalendar",
                entity.type_name
            ))
        })?;
    WorkingDays::new(calendar, &model.inner).map_err(|error| calendar_error(&model.inner, &error))
}

pub(super) fn working_days(
    model: &IfcModel,
    calendar: u64,
    from: &str,
    to: &str,
) -> Result<Vec<WorkingDay>, BindingError> {
    let days = days_of(model, calendar)?;
    let (from, to) = (date("from", from)?, date("to", to)?);
    if to.days() - from.days() > MAX_DAYS {
        return Err(BindingError::OutOfRange(format!(
            "{from} to {to} is more than 100 years"
        )));
    }
    Ok((from.days()..=to.days())
        .filter_map(Date::from_days)
        .filter_map(|date| {
            let periods = days.periods(date);
            (!periods.is_empty()).then(|| WorkingDay {
                date: date.to_string(),
                seconds: periods.iter().map(|period| period.end - period.start).sum(),
                periods: periods
                    .iter()
                    .flat_map(|period| [period.start, period.end])
                    .collect(),
            })
        })
        .collect())
}

pub(super) fn offset(
    model: &IfcModel,
    calendar: u64,
    from: &str,
    days: i64,
) -> Result<String, BindingError> {
    let calendar = days_of(model, calendar)?;
    let from = date("date", from)?;
    // More working days than days there are to look at is refused before
    // looking at them.
    let found = (days.unsigned_abs() <= MAX_DAYS.unsigned_abs())
        .then(|| calendar.offset(from, days))
        .flatten();
    found.map(|date| date.to_string()).ok_or_else(|| {
        BindingError::OutOfRange(format!(
            "the calendar has no {days} working days from {from} within 100 years"
        ))
    })
}

pub(super) fn critical_path(
    model: &IfcModel,
    start: &str,
    schedule: Option<u64>,
) -> Result<CriticalPath, BindingError> {
    let start = date("start", start)?;
    if let Some(id) = schedule {
        let entity = model
            .inner
            .get(EntityId(id))
            .ok_or(BindingError::MissingEntity(id))?;
        let named = |name: &str| entity.type_name.eq_ignore_ascii_case(name);
        if !named("IFCWORKSCHEDULE") && !named("IFCWORKPLAN") {
            return Err(BindingError::WrongEntityType(format!(
                "#{id} is an {}, not an IfcWorkSchedule or IfcWorkPlan",
                entity.type_name
            )));
        }
    }
    let plan = ifc::schedule::critical_path(&model.inner, schedule.map(EntityId), start)
        .map_err(|error| plan_error(&model.inner, error))?;
    Ok(CriticalPath {
        finish: plan.finish.to_string(),
        tasks: plan
            .tasks
            .iter()
            .map(|task| PlannedTask {
                task: task.task.0,
                calendar: task.calendar.map(|id| id.0),
                duration: task.duration,
                early_start: task.early_start.to_string(),
                early_finish: task.early_finish.to_string(),
                late_start: task.late_start.to_string(),
                late_finish: task.late_finish.to_string(),
                total_float: task.total_float,
                free_float: task.free_float,
                is_critical: task.is_critical(),
            })
            .collect(),
    })
}

fn read_error(error: ScheduleReadError) -> BindingError {
    match error {
        ScheduleReadError::UnsupportedSchema { .. } | ScheduleReadError::MultipleSchemas { .. } => {
            BindingError::UnsupportedSchema(error.to_string())
        }
        ScheduleReadError::SequenceDepthExceeded { .. } => {
            BindingError::BudgetExceeded(error.to_string())
        }
        other => BindingError::InvalidModel(other.to_string()),
    }
}

fn calendar_error(model: &Model, error: &CalendarError) -> BindingError {
    // A recurrence by count is valid IFC whose meaning the standard leaves
    // open, so it is not the file that is wrong.
    if let CalendarError::Pattern { entity, .. } = error {
        let mut patterns = vec![*entity];
        if let Some(time) = model.get(*entity) {
            for value in &time.attributes {
                value.for_each_ref(&mut |id| patterns.push(id));
            }
        }
        let by_count = |value: &Value| {
            matches!(value, Value::Enum(token)
                if matches!(token.as_ref(), "BY_DAY_COUNT" | "BY_WEEKDAY_COUNT"))
        };
        if patterns
            .iter()
            .filter_map(|id| model.get(*id))
            .any(|pattern| pattern.attributes.iter().any(by_count))
        {
            return BindingError::Unsupported(error.to_string());
        }
    }
    BindingError::InvalidModel(error.to_string())
}

fn plan_error(model: &Model, error: PlanError) -> BindingError {
    match error {
        PlanError::Read(error) => read_error(error),
        PlanError::Calendar(error) => calendar_error(model, &error),
        other => BindingError::InvalidModel(other.to_string()),
    }
}
