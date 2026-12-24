//! A plan into a model and out of it.

use std::collections::{BTreeMap, HashMap};

use ifc_model::{Entity, EntityId, Model, Value};
use ifc_schema::{for_version, Schema, SchemaVersion};

use super::{
    duration, seconds, LinkKind, Plan, PlanCalendar, PlanException, PlanExchangeError, PlanLink,
    PlanTask, Shift,
};
use crate::{apply_authoring, authoring_handle, AuthorOp, NamedValues};

const KINDS: [(LinkKind, &str); 4] = [
    (LinkKind::FinishStart, "FINISH_START"),
    (LinkKind::StartStart, "START_START"),
    (LinkKind::FinishFinish, "FINISH_FINISH"),
    (LinkKind::StartFinish, "START_FINISH"),
];

/// What [`Plan::add_to_model`] made.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct AddedPlan {
    /// The `IfcWorkSchedule`.
    pub schedule: EntityId,
    /// The `IfcTask` of each of the plan's tasks.
    pub tasks: Vec<EntityId>,
    /// The `IfcWorkCalendar` of each of its calendars.
    pub calendars: Vec<EntityId>,
}

fn release(model: &Model) -> Result<&'static Schema, PlanExchangeError> {
    let token = model.header().schema_token().unwrap_or_default();
    SchemaVersion::from_header_token(token)
        .filter(|version| matches!(version, SchemaVersion::Ifc4 | SchemaVersion::Ifc4x3))
        .and_then(|version| for_version(version).ok())
        .ok_or_else(|| PlanExchangeError::Schema {
            token: token.to_owned(),
        })
}

/// What `IfcWorkTime` calls its first and last day.
fn work_time_days(schema: &Schema) -> [&'static str; 2] {
    if schema.attribute_names("IfcWorkTime").contains(&"StartDate") {
        ["StartDate", "FinishDate"]
    } else {
        ["Start", "Finish"]
    }
}

fn text(value: &str) -> Value {
    Value::Text(value.into())
}

fn token(value: &str) -> Value {
    Value::Enum(value.into())
}

fn refs(ids: impl IntoIterator<Item = EntityId>) -> Value {
    Value::List(ids.into_iter().map(Value::Ref).collect())
}

struct Ops {
    ops: Vec<AuthorOp>,
    days: [&'static str; 2],
}

impl Ops {
    fn create(&mut self, type_name: &str, attributes: Vec<(&str, Option<Value>)>) -> EntityId {
        let attributes: NamedValues = attributes
            .into_iter()
            .filter_map(|(name, value)| Some((name.to_owned(), value?)))
            .collect();
        self.ops.push(AuthorOp::Create {
            type_name: type_name.to_owned(),
            attributes,
        });
        authoring_handle(self.ops.len() - 1)
    }

    /// `IfcWorkTime`: `days` with `shifts`, on the weekdays given or daily.
    fn work_time(
        &mut self,
        name: Option<&str>,
        shifts: &[Shift],
        weekdays: &[usize],
        days: Option<(&str, &str)>,
    ) -> EntityId {
        let periods: Vec<EntityId> = shifts
            .iter()
            .map(|shift| {
                self.create(
                    "IfcTimePeriod",
                    vec![
                        ("StartTime", Some(text(&shift.from))),
                        ("EndTime", Some(text(&shift.to))),
                    ],
                )
            })
            .collect();
        let pattern = (!periods.is_empty()).then(|| {
            #[allow(clippy::cast_possible_wrap)]
            let on: Vec<Value> = weekdays
                .iter()
                .map(|day| Value::Integer(*day as i64 + 1))
                .collect();
            let kind = if on.is_empty() { "DAILY" } else { "WEEKLY" };
            self.create(
                "IfcRecurrencePattern",
                vec![
                    ("RecurrenceType", Some(token(kind))),
                    (
                        "WeekdayComponent",
                        (!on.is_empty()).then_some(Value::List(on)),
                    ),
                    ("TimePeriods", Some(refs(periods))),
                ],
            )
        });
        let [first, last] = self.days;
        self.create(
            "IfcWorkTime",
            vec![
                ("Name", name.map(text)),
                ("RecurrencePattern", pattern.map(Value::Ref)),
                (first, days.map(|(from, _)| text(from))),
                (last, days.map(|(_, to)| text(to))),
            ],
        )
    }

    fn calendar(&mut self, calendar: &PlanCalendar) -> EntityId {
        // Weekdays of the same hours share one record.
        let mut groups: BTreeMap<Vec<(&str, &str)>, Vec<usize>> = BTreeMap::new();
        for (day, shifts) in calendar.week.iter().enumerate() {
            if !shifts.is_empty() {
                let hours = shifts.iter().map(|s| (&*s.from, &*s.to)).collect();
                groups.entry(hours).or_default().push(day);
            }
        }
        let mut working: Vec<EntityId> = groups
            .values()
            .map(|days| self.work_time(None, &calendar.week[days[0]], days, None))
            .collect();
        let mut free = Vec::new();
        for exception in &calendar.exceptions {
            let days = Some((&*exception.from, &*exception.to));
            let name = exception.name.as_deref();
            // Other hours replace the weekday's: the day is taken out and put
            // back as working time of its own.
            free.push(self.work_time(name, &[], &[], days));
            if !exception.shifts.is_empty() {
                working.push(self.work_time(name, &exception.shifts, &[], days));
            }
        }
        let list = |ids: Vec<EntityId>| (!ids.is_empty()).then(|| refs(ids));
        self.create(
            "IfcWorkCalendar",
            vec![
                ("Name", Some(text(&calendar.name))),
                ("WorkingTimes", list(working)),
                ("ExceptionTimes", list(free)),
            ],
        )
    }

    fn task(&mut self, task: &PlanTask) -> EntityId {
        let ratio = task.completion.filter(|done| *done > 0.0);
        let time = self.create(
            "IfcTaskTime",
            vec![
                ("DurationType", task.duration.map(|_| token("WORKTIME"))),
                (
                    "ScheduleDuration",
                    task.duration.map(|seconds| text(&duration(seconds))),
                ),
                ("ScheduleStart", task.start.as_deref().map(text)),
                ("ScheduleFinish", task.finish.as_deref().map(text)),
                (
                    "TotalFloat",
                    task.total_float.map(|seconds| text(&duration(seconds))),
                ),
                ("IsCritical", task.critical.map(Value::Bool)),
                ("ActualStart", task.actual_start.as_deref().map(text)),
                ("ActualFinish", task.actual_finish.as_deref().map(text)),
                ("Completion", ratio.map(Value::Real)),
            ],
        );
        self.create(
            "IfcTask",
            vec![
                ("Name", Some(text(&task.name))),
                ("Identification", task.code.as_deref().map(text)),
                ("LongDescription", task.notes.as_deref().map(text)),
                ("IsMilestone", Some(Value::Bool(task.milestone))),
                ("Priority", task.priority.map(Value::Integer)),
                ("TaskTime", Some(Value::Ref(time))),
            ],
        )
    }

    fn controls(&mut self, control: EntityId, objects: Vec<EntityId>) {
        if !objects.is_empty() {
            self.create(
                "IfcRelAssignsToControl",
                vec![
                    ("RelatingControl", Some(Value::Ref(control))),
                    ("RelatedObjects", Some(refs(objects))),
                ],
            );
        }
    }
}

impl Plan {
    /// Add the plan to `model` as an `IfcWorkSchedule`, as one checked
    /// transaction. `created` is the schedule's `CreationDate`,
    /// `2026-12-24T12:00:00`; the new `GlobalId`s derive from `seed`
    /// ([`fresh_seed`](crate::fresh_seed)).
    ///
    /// # Errors
    ///
    /// [`PlanExchangeError::Schema`] for a release other than IFC4 and IFC4X3,
    /// [`PlanExchangeError::Value`] for a plan without any date to start at,
    /// and [`PlanExchangeError::Authoring`]. The model is then unchanged.
    pub fn add_to_model(
        &self,
        model: &mut Model,
        created: &str,
        seed: u128,
    ) -> Result<AddedPlan, PlanExchangeError> {
        let schema = release(model)?;
        let first = self
            .tasks
            .iter()
            .filter_map(|task| task.start.as_ref())
            .min();
        let start = self
            .start
            .as_ref()
            .or(first)
            .ok_or_else(|| PlanExchangeError::Value {
                element: "the plan's start".to_owned(),
                value: String::new(),
            })?;
        let mut ops = Ops {
            ops: Vec::new(),
            days: work_time_days(schema),
        };
        let schedule = ops.create(
            "IfcWorkSchedule",
            vec![
                ("Name", Some(text(&self.name))),
                ("CreationDate", Some(text(created))),
                ("StartTime", Some(text(start))),
                ("FinishTime", self.finish.as_deref().map(text)),
                ("PredefinedType", Some(token("PLANNED"))),
            ],
        );
        let calendars: Vec<EntityId> = self
            .calendars
            .iter()
            .map(|calendar| ops.calendar(calendar))
            .collect();
        let tasks: Vec<EntityId> = self.tasks.iter().map(|task| ops.task(task)).collect();
        let below = |parent: Option<usize>| -> Vec<EntityId> {
            self.tasks
                .iter()
                .zip(&tasks)
                .filter(|(task, _)| task.parent == parent)
                .map(|(_, id)| *id)
                .collect()
        };
        ops.controls(schedule, below(None));
        for (index, id) in tasks.iter().enumerate() {
            let parts = below(Some(index));
            if !parts.is_empty() {
                ops.create(
                    "IfcRelNests",
                    vec![
                        ("RelatingObject", Some(Value::Ref(*id))),
                        ("RelatedObjects", Some(refs(parts))),
                    ],
                );
            }
        }
        for (index, calendar) in calendars.iter().enumerate() {
            let mut follow: Vec<EntityId> = Vec::new();
            follow.extend((self.calendar == Some(index)).then_some(schedule));
            let own = self.tasks.iter().zip(&tasks);
            follow.extend(
                own.filter(|(t, _)| t.calendar == Some(index))
                    .map(|(_, id)| *id),
            );
            ops.controls(*calendar, follow);
        }
        for link in &self.links {
            let find = |index: usize| {
                tasks.get(index).map(|id| Value::Ref(*id)).ok_or_else(|| {
                    PlanExchangeError::Reference {
                        element: "link".to_owned(),
                        value: index.to_string(),
                    }
                })
            };
            let (before, after) = (find(link.before)?, find(link.after)?);
            let lag = (link.lag != 0.0).then(|| {
                let value = Value::Typed {
                    type_name: "IFCDURATION".into(),
                    value: Box::new(text(&duration(link.lag))),
                };
                let kind = Some(token("WORKTIME"));
                Value::Ref(ops.create(
                    "IfcLagTime",
                    vec![("LagValue", Some(value)), ("DurationType", kind)],
                ))
            });
            let kind = KINDS.iter().find(|(kind, _)| *kind == link.kind);
            ops.create(
                "IfcRelSequence",
                vec![
                    ("RelatingProcess", Some(before)),
                    ("RelatedProcess", Some(after)),
                    ("TimeLag", lag),
                    ("SequenceType", kind.map(|(_, name)| token(name))),
                ],
            );
        }
        let outcome =
            apply_authoring(model, schema, &ops.ops, seed).map_err(PlanExchangeError::Authoring)?;
        let handles: HashMap<EntityId, EntityId> = outcome
            .ids
            .iter()
            .enumerate()
            .filter_map(|(op, id)| Some((authoring_handle(op), (*id)?)))
            .collect();
        let made = |ids: Vec<EntityId>| {
            ids.iter()
                .filter_map(|id| handles.get(id).copied())
                .collect()
        };
        let schedule: Vec<EntityId> = made(vec![schedule]);
        Ok(AddedPlan {
            schedule: schedule[0],
            tasks: made(tasks),
            calendars: made(calendars),
        })
    }

    /// Read `schedule`, an `IfcWorkSchedule`, as a plan. What it states and a
    /// plan has no place for is counted in [`Plan::not_carried`].
    ///
    /// # Errors
    ///
    /// [`PlanExchangeError::Schema`], [`PlanExchangeError::NoSchedule`],
    /// [`PlanExchangeError::Value`] for a duration that cannot be read, and
    /// [`PlanExchangeError::Reference`] for tasks nested in a circle.
    pub fn from_model(model: &Model, schedule: EntityId) -> Result<Self, PlanExchangeError> {
        let read = Read {
            model,
            schema: release(model)?,
        };
        let entity = model
            .get(schedule)
            .filter(|entity| entity.is_type("IFCWORKSCHEDULE"))
            .ok_or(PlanExchangeError::NoSchedule { entity: schedule })?;
        let mut plan = Self {
            name: read.text(entity, "Name").unwrap_or_default(),
            start: read.text(entity, "StartTime"),
            finish: read.text(entity, "FinishTime"),
            ..Self::default()
        };
        let nested = read.pairs("IfcRelNests", "RelatingObject", "RelatedObjects");
        let controlled = read.pairs(
            "IfcRelAssignsToControl",
            "RelatingControl",
            "RelatedObjects",
        );
        let mut places: HashMap<EntityId, usize> = HashMap::new();
        let top: Vec<EntityId> = controlled.get(&schedule).cloned().unwrap_or_default();
        let below: std::collections::HashSet<EntityId> =
            nested.values().flatten().copied().collect();
        // Some writers assign nested tasks to the schedule too.
        let mut stack: Vec<(EntityId, Option<usize>)> = top
            .iter()
            .rev()
            .filter(|id| !below.contains(id))
            .map(|id| (*id, None))
            .collect();
        while let Some((id, parent)) = stack.pop() {
            let Some(task) = model.get(id).filter(|task| task.is_type("IFCTASK")) else {
                continue;
            };
            let place = plan.tasks.len();
            if places.insert(id, place).is_some() {
                return Err(PlanExchangeError::Reference {
                    element: format!("IfcTask #{}", id.0),
                    value: "itself, or two tasks have it".to_owned(),
                });
            }
            plan.tasks
                .push(read.task(task, parent, &mut plan.not_carried)?);
            let parts = nested.get(&id).cloned().unwrap_or_default();
            stack.extend(parts.into_iter().rev().map(|part| (part, Some(place))));
        }
        for calendar in model.ids_of_type("IFCWORKCALENDAR") {
            let follow = controlled.get(calendar).cloned().unwrap_or_default();
            let ours: Vec<usize> = follow
                .iter()
                .filter_map(|id| places.get(id).copied())
                .collect();
            let whole = follow.contains(&schedule);
            if !whole && ours.is_empty() {
                continue;
            }
            let index = plan.calendars.len();
            if whole {
                plan.calendar = Some(index);
            }
            for task in ours {
                plan.tasks[task].calendar = Some(index);
            }
            let calendar = read.calendar(*calendar, &mut plan.not_carried);
            plan.calendars.push(calendar);
        }
        plan.links = read.links(&places, &mut plan.not_carried)?;
        Ok(plan)
    }
}

struct Read<'m> {
    model: &'m Model,
    schema: &'static Schema,
}

type Lost = BTreeMap<String, usize>;

fn lose(lost: &mut Lost, what: &str) {
    *lost.entry(what.to_owned()).or_default() += 1;
}

impl<'m> Read<'m> {
    fn value(&self, entity: &'m Entity, name: &str) -> Option<&'m Value> {
        let slot = self
            .schema
            .attribute_names(&entity.type_name)
            .iter()
            .position(|attribute| *attribute == name)?;
        entity
            .attributes
            .get(slot)
            .filter(|value| !matches!(value, Value::Null))
    }

    fn text(&self, entity: &'m Entity, name: &str) -> Option<String> {
        self.value(entity, name)?.as_text().map(str::to_owned)
    }

    fn refs(&self, entity: &'m Entity, name: &str) -> Vec<EntityId> {
        let mut found = Vec::new();
        if let Some(value) = self.value(entity, name) {
            value.for_each_ref(&mut |id| found.push(id));
        }
        found
    }

    fn token(&self, entity: &'m Entity, name: &str) -> Option<&'m str> {
        match self.value(entity, name)? {
            Value::Enum(token) => Some(token),
            _ => None,
        }
    }

    fn seconds(&self, entity: &'m Entity, name: &str) -> Result<Option<f64>, PlanExchangeError> {
        self.value(entity, name)
            .and_then(|value| value.unwrap_typed().as_text())
            .map(|text| seconds(name, text))
            .transpose()
    }

    /// The `many` of every `one`, over the relationships of `class`.
    fn pairs(&self, class: &str, one: &str, many: &str) -> HashMap<EntityId, Vec<EntityId>> {
        let mut found: HashMap<EntityId, Vec<EntityId>> = HashMap::new();
        for (_, relation) in self.model.of_type(&class.to_ascii_uppercase()) {
            for one in self.refs(relation, one) {
                found
                    .entry(one)
                    .or_default()
                    .extend(self.refs(relation, many));
            }
        }
        found
    }

    fn task(
        &self,
        task: &'m Entity,
        parent: Option<usize>,
        lost: &mut Lost,
    ) -> Result<PlanTask, PlanExchangeError> {
        let mut read = PlanTask {
            name: self.text(task, "Name").unwrap_or_default(),
            code: self.text(task, "Identification"),
            notes: self.text(task, "LongDescription"),
            parent,
            milestone: self.value(task, "IsMilestone") == Some(&Value::Bool(true)),
            ..PlanTask::default()
        };
        if let Some(Value::Integer(priority)) = self.value(task, "Priority") {
            read.priority = Some(*priority);
        }
        for name in ["Description", "ObjectType", "Status", "WorkMethod"] {
            if self.value(task, name).is_some() {
                lose(lost, &format!("IfcTask.{name}"));
            }
        }
        let time = self.refs(task, "TaskTime");
        let Some(time) = time.first().and_then(|id| self.model.get(*id)) else {
            return Ok(read);
        };
        read.start = self.text(time, "ScheduleStart");
        read.finish = self.text(time, "ScheduleFinish");
        read.duration = self.seconds(time, "ScheduleDuration")?;
        read.actual_start = self.text(time, "ActualStart");
        read.actual_finish = self.text(time, "ActualFinish");
        read.total_float = self.seconds(time, "TotalFloat")?;
        read.completion = self.value(time, "Completion").and_then(Value::as_f64);
        if let Some(Value::Bool(critical)) = self.value(time, "IsCritical") {
            read.critical = Some(*critical);
        }
        if self.token(time, "DurationType") == Some("ELAPSEDTIME") {
            lose(lost, "IfcTaskTime.DurationType ELAPSEDTIME");
        }
        for name in [
            "EarlyStart",
            "EarlyFinish",
            "LateStart",
            "LateFinish",
            "FreeFloat",
            "StatusTime",
            "ActualDuration",
            "RemainingTime",
        ] {
            if self.value(time, name).is_some() {
                lose(lost, &format!("IfcTaskTime.{name}"));
            }
        }
        Ok(read)
    }

    fn links(
        &self,
        places: &HashMap<EntityId, usize>,
        lost: &mut Lost,
    ) -> Result<Vec<PlanLink>, PlanExchangeError> {
        let mut found = Vec::new();
        for (_, relation) in self.model.of_type("IFCRELSEQUENCE") {
            let place = |name| places.get(self.refs(relation, name).first()?).copied();
            let (Some(before), Some(after)) = (place("RelatingProcess"), place("RelatedProcess"))
            else {
                continue;
            };
            let token = self.token(relation, "SequenceType");
            let kind = KINDS.iter().find(|(_, name)| Some(*name) == token);
            if kind.is_none() && token.is_some() {
                lose(lost, "IfcRelSequence.SequenceType");
            }
            let mut lag = 0.0;
            if let Some(time) = self
                .refs(relation, "TimeLag")
                .first()
                .and_then(|id| self.model.get(*id))
            {
                match self.value(time, "LagValue").map(Value::unwrap_typed) {
                    Some(Value::Text(text)) => lag = seconds("IfcLagTime.LagValue", text)?,
                    // Half done, or so; that has no length of its own.
                    _ => lose(lost, "IfcLagTime.LagValue as a ratio"),
                }
            }
            found.push(PlanLink {
                before,
                after,
                kind: kind.map_or(LinkKind::FinishStart, |(kind, _)| *kind),
                lag,
            });
        }
        Ok(found)
    }

    fn calendar(&self, id: EntityId, lost: &mut Lost) -> PlanCalendar {
        let mut read = PlanCalendar::default();
        let Some(calendar) = self.model.get(id) else {
            return read;
        };
        read.name = self.text(calendar, "Name").unwrap_or_default();
        for id in self.refs(calendar, "ExceptionTimes") {
            let Some(time) = self.model.get(id) else {
                continue;
            };
            match self.days(time) {
                Some((from, to)) => read.exceptions.push(PlanException {
                    name: self.text(time, "Name"),
                    from,
                    to,
                    shifts: Vec::new(),
                }),
                None => lose(lost, "IfcWorkCalendar.ExceptionTimes that repeat"),
            }
        }
        for id in self.refs(calendar, "WorkingTimes") {
            let Some(time) = self.model.get(id) else {
                continue;
            };
            let pattern = self.refs(time, "RecurrencePattern");
            let pattern = pattern.first().and_then(|id| self.model.get(*id));
            let shifts = pattern
                .map(|pattern| self.shifts(pattern))
                .unwrap_or_default();
            let kind = pattern.and_then(|pattern| self.token(pattern, "RecurrenceType"));
            match (kind, self.days(time)) {
                (Some("WEEKLY"), None) => {
                    let on = pattern.and_then(|p| self.value(p, "WeekdayComponent"));
                    let Some(Value::List(on)) = on else {
                        lose(lost, "IfcWorkCalendar.WorkingTimes");
                        continue;
                    };
                    for day in on {
                        let day = match day {
                            Value::Integer(day @ 1..=7) => usize::try_from(day - 1).ok(),
                            _ => None,
                        };
                        if let Some(day) = day {
                            read.week[day].extend(shifts.iter().cloned());
                        }
                    }
                }
                (Some("DAILY"), None) => {
                    for day in &mut read.week {
                        day.extend(shifts.iter().cloned());
                    }
                }
                (Some("DAILY"), Some((from, to))) => {
                    let taken_out = read
                        .exceptions
                        .iter_mut()
                        .find(|day| day.from == from && day.to == to);
                    match taken_out {
                        Some(day) => day.shifts = shifts,
                        None => read.exceptions.push(PlanException {
                            name: self.text(time, "Name"),
                            from,
                            to,
                            shifts,
                        }),
                    }
                }
                _ => lose(lost, "IfcWorkCalendar.WorkingTimes"),
            }
        }
        for day in &mut read.week {
            day.sort_by(|a, b| a.from.cmp(&b.from));
        }
        read
    }

    /// The first and last day a work time is limited to.
    fn days(&self, time: &'m Entity) -> Option<(String, String)> {
        let [first, last] = work_time_days(self.schema);
        let from = self.text(time, first)?;
        let to = self.text(time, last).unwrap_or_else(|| from.clone());
        Some((from, to))
    }

    fn shifts(&self, pattern: &'m Entity) -> Vec<Shift> {
        self.refs(pattern, "TimePeriods")
            .into_iter()
            .filter_map(|id| {
                let period = self.model.get(id)?;
                Some(Shift {
                    from: self.text(period, "StartTime")?,
                    to: self.text(period, "EndTime")?,
                })
            })
            .collect()
    }
}
