//! A baseline: the copy of a work schedule later changes are held against
//! (#488).
//!
//! [`create_baseline`] copies the `IfcWorkSchedule` with
//! `PredefinedType = BASELINE`, "a control that is a baseline from which
//! changes that are made later can be recognized", and what a plan of it
//! needs:
//!
//! - every `IfcTask` assigned to the schedule or nested in one that is, with
//!   its `IfcTaskTime`;
//! - the `IfcRelSequence`s between them, with their `IfcLagTime`;
//! - their nesting, their assignment to the schedule, and the declaration of
//!   the copied objects in the project.
//!
//! Work calendars, property sets, products and resources are not copied. The
//! copies are assigned to the same calendars, so a later change of a calendar
//! changes the baseline's working days too, though not the dates it states.
//!
//! The file does not say which task a copy was made from: IFC has no
//! relationship for it (`IfcRelDefinesByObject` relates parts of a type to
//! parts of its occurrences). [`Baseline::tasks`] does.

use std::collections::{HashMap, HashSet};

use ifc_model::guid::Guid;
use ifc_model::{Entity, EntityId, Model, Transaction, Value};

use super::ScheduleAuthoringResult;
use crate::error::{ScheduleAuthoringError, ScheduleReadError};
use crate::query::structure::Structure;
use crate::release::ReadRelease;
use crate::time::DateTime;

const SCHEDULE: &str = "IFCWORKSCHEDULE";

/// What [`create_baseline`] staged.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Baseline {
    /// The new `IfcWorkSchedule`.
    pub schedule: EntityId,
    /// Each task of the schedule with its copy, in file order.
    pub tasks: Vec<(EntityId, EntityId)>,
    /// Sequences left out because they start or end at something else than a
    /// task of the schedule, in file order.
    pub open_sequences: Vec<EntityId>,
}

/// Stage a baseline of the `IfcWorkSchedule` `schedule`, as made at `created`
/// and called `name`, or like the original without one.
///
/// `new_guid` gives the `GlobalId` of each new object and relationship; the
/// same series gives the same baseline.
///
/// # Errors
///
/// - `MissingReference` or `WrongReferenceType` when `schedule` is no
///   `IfcWorkSchedule` of `model`;
/// - `InvalidValue` when `new_guid` gives one twice, or one `model` has;
/// - `EntityNotInSchema` for `IfcTaskTime` in IFC2X3, which states a task's
///   times on its assignment to the schedule instead;
/// - the header refusals of
///   [`create_task_with_owner_history`](super::create_task_with_owner_history).
///
/// Nothing is staged on an error.
pub fn create_baseline(
    tx: &mut Transaction,
    model: &Model,
    schedule: EntityId,
    name: Option<&str>,
    created: DateTime,
    mut new_guid: impl FnMut() -> Guid,
) -> ScheduleAuthoringResult<Baseline> {
    crate::release::bind(model)?.require_entity("IFCTASKTIME")?;
    let release = ReadRelease::of(model).map_err(header)?;
    let original = work_schedule(model, release, schedule)?;
    let structure = Structure::read(model, Some(schedule)).map_err(header)?;
    let tasks: Vec<EntityId> = release
        .instances_of(model, "IFCTASK")
        .into_iter()
        .filter(|id| structure.in_scope(*id))
        .collect();
    let copied: HashSet<EntityId> = tasks.iter().copied().chain([schedule]).collect();
    let (relations, open_sequences) = relations(model, release, schedule, &copied);

    // Every refusal before the first edit.
    let mut guids = Vec::with_capacity(copied.len() + relations.len());
    let mut seen: HashSet<Guid> = model
        .iter()
        .filter(|(_, entity)| release.is_a(&entity.type_name, "IFCROOT"))
        .filter_map(|(_, entity)| Guid::parse(entity.text(0)?))
        .collect();
    for _ in 0..copied.len() + relations.len() {
        let guid = new_guid();
        if !seen.insert(guid) {
            return Err(ScheduleAuthoringError::InvalidValue {
                entity: "IFCROOT",
                attribute: "GlobalId",
                expected: "a new GlobalId for each copy",
            });
        }
        guids.push(guid);
    }
    let mut guids = guids.into_iter();
    let mut identify = |entity: &mut Entity| {
        let guid = guids
            .next()
            .map_or(Value::Null, |guid| Value::Text(guid.as_str().into()));
        release.set(entity, "GlobalId", guid);
    };

    let mut baseline = original.clone();
    identify(&mut baseline);
    if let Some(name) = name {
        release.set(&mut baseline, "Name", Value::Text(name.into()));
    }
    release.set(
        &mut baseline,
        "CreationDate",
        Value::Text(created.to_string().into()),
    );
    release.set(
        &mut baseline,
        "PredefinedType",
        Value::Enum("BASELINE".into()),
    );
    let mut copies = HashMap::from([(schedule, tx.create(baseline))]);
    let mut pairs = Vec::with_capacity(tasks.len());
    for id in tasks {
        let Some(task) = model.get(id) else { continue };
        let mut task = task.clone();
        identify(&mut task);
        if let Some(time) = release.reference("IFCTASK", &task, "TaskTime") {
            let time = copy_value(tx, model, time);
            release.set(&mut task, "TaskTime", Value::Ref(time));
        }
        let copy = tx.create(task);
        copies.insert(id, copy);
        pairs.push((id, copy));
    }
    for mut relation in relations {
        identify(&mut relation);
        if let Some(lag) = release.reference(&relation.type_name, &relation, "TimeLag") {
            let lag = copy_value(tx, model, lag);
            release.set(&mut relation, "TimeLag", Value::Ref(lag));
        }
        for value in &mut relation.attributes {
            map_refs(value, &mut |id| copies.get(&id).copied().unwrap_or(id));
        }
        tx.create(relation);
    }
    Ok(Baseline {
        schedule: copies[&schedule],
        tasks: pairs,
        open_sequences,
    })
}

fn work_schedule(
    model: &Model,
    release: ReadRelease,
    schedule: EntityId,
) -> ScheduleAuthoringResult<&Entity> {
    let entity = model
        .get(schedule)
        .ok_or(ScheduleAuthoringError::MissingReference {
            entity: "IFCRELASSIGNSTOCONTROL",
            attribute: "RelatingControl",
            target: schedule,
        })?;
    if release.is_a(&entity.type_name, SCHEDULE) {
        return Ok(entity);
    }
    Err(ScheduleAuthoringError::WrongReferenceType {
        entity: "IFCRELASSIGNSTOCONTROL",
        attribute: "RelatingControl",
        target: schedule,
        actual: entity.type_name.to_string(),
        expected: SCHEDULE,
    })
}

/// The relationships the copies need, related to the copied objects only but
/// still naming the originals; and the sequences that leave them.
fn relations(
    model: &Model,
    release: ReadRelease,
    schedule: EntityId,
    copied: &HashSet<EntityId>,
) -> (Vec<Entity>, Vec<EntityId>) {
    let mut found = Vec::new();
    // Whether a copied object is related to `relating`, or to its copy.
    let kept = |kind: &str, relating: EntityId| match kind {
        "IFCRELNESTS" => copied.contains(&relating),
        "IFCRELASSIGNSTOCONTROL" => {
            relating == schedule
                || model
                    .get(relating)
                    .is_some_and(|entity| release.is_a(&entity.type_name, "IFCWORKCALENDAR"))
        }
        _ => true,
    };
    for (kind, relating, attribute) in [
        ("IFCRELNESTS", "RelatingObject", "RelatedObjects"),
        (
            "IFCRELASSIGNSTOCONTROL",
            "RelatingControl",
            "RelatedObjects",
        ),
        ("IFCRELDECLARES", "RelatingContext", "RelatedDefinitions"),
    ] {
        for id in release.instances_of(model, kind) {
            let Some(entity) = model.get(id) else {
                continue;
            };
            let relating = release.reference(kind, entity, relating);
            if !relating.is_some_and(|relating| kept(kind, relating)) {
                continue;
            }
            let mut related = Vec::new();
            if let Some(value) = release.value(kind, entity, attribute) {
                value.for_each_ref(&mut |id| {
                    if copied.contains(&id) {
                        related.push(Value::Ref(id));
                    }
                });
            }
            if related.is_empty() {
                continue;
            }
            let mut relation = entity.clone();
            release.set(&mut relation, attribute, Value::List(related));
            found.push(relation);
        }
    }
    let mut open = Vec::new();
    for id in release.instances_of(model, "IFCRELSEQUENCE") {
        let Some(entity) = model.get(id) else {
            continue;
        };
        let ends = ["RelatingProcess", "RelatedProcess"].map(|end| {
            release
                .reference("IFCRELSEQUENCE", entity, end)
                .is_some_and(|id| copied.contains(&id))
        });
        match ends {
            [true, true] => found.push(entity.clone()),
            [false, false] => {}
            _ => open.push(id),
        }
    }
    (found, open)
}

/// Copy a time record with every record it refers to: a task time's
/// recurrence pattern and that one's periods. None of them has an identity of
/// its own, so a baseline that shared one would change with the original.
/// A reference the model does not have stays as it is.
fn copy_value(tx: &mut Transaction, model: &Model, id: EntityId) -> EntityId {
    fn copy(
        tx: &mut Transaction,
        model: &Model,
        id: EntityId,
        above: &mut Vec<EntityId>,
    ) -> EntityId {
        let Some(entity) = model.get(id).filter(|_| !above.contains(&id)) else {
            return id;
        };
        above.push(id);
        let mut entity = entity.clone();
        for value in &mut entity.attributes {
            map_refs(value, &mut |id| copy(tx, model, id, above));
        }
        above.pop();
        tx.create(entity)
    }
    copy(tx, model, id, &mut Vec::new())
}

fn map_refs(value: &mut Value, map: &mut dyn FnMut(EntityId) -> EntityId) {
    match value {
        Value::Ref(id) => *id = map(*id),
        Value::List(values) => values.iter_mut().for_each(|value| map_refs(value, map)),
        Value::Typed { value, .. } => map_refs(value, map),
        _ => {}
    }
}

/// `bind` has accepted the header, so this only translates the type.
fn header(error: ScheduleReadError) -> ScheduleAuthoringError {
    match error {
        ScheduleReadError::MultipleSchemas { schemas } => {
            ScheduleAuthoringError::MultipleSchemas { schemas }
        }
        ScheduleReadError::UnsupportedSchema { schema } => {
            ScheduleAuthoringError::UnsupportedSchema { schema }
        }
        other => ScheduleAuthoringError::UnsupportedSchema {
            schema: other.to_string(),
        },
    }
}
