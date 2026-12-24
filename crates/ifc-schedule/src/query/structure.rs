//! What holds the tasks of a schedule together, read in one pass over the
//! relationships.

use std::collections::{HashMap, HashSet};

use ifc_model::{EntityId, Model};

use super::timeline::{ASSIGNS, NESTS};
use crate::error::ScheduleReadError;
use crate::release::ReadRelease;

/// What holds the tasks together: nesting, the schedule and the calendars.
pub(crate) struct Structure {
    parent: HashMap<EntityId, EntityId>,
    summaries: HashSet<EntityId>,
    calendars: HashMap<EntityId, EntityId>,
    /// The tasks of the schedule with everything nested in them.
    scope: Option<HashSet<EntityId>>,
}

impl Structure {
    pub(crate) fn read(
        model: &Model,
        schedule: Option<EntityId>,
    ) -> Result<Self, ScheduleReadError> {
        let release = ReadRelease::of(model)?;
        let related = |id: EntityId, kind: &str| {
            let mut found = Vec::new();
            if let Some(entity) = model.get(id) {
                if let Some(value) = release.value(kind, entity, "RelatedObjects") {
                    value.for_each_ref(&mut |id| found.push(id));
                }
            }
            found
        };
        let is_task = |id: EntityId| {
            model
                .get(id)
                .is_some_and(|entity| release.is_a(&entity.type_name, "IFCTASK"))
        };
        let mut parent = HashMap::new();
        let mut children: HashMap<EntityId, Vec<EntityId>> = HashMap::new();
        for id in release.instances_of(model, NESTS) {
            let whole = model
                .get(id)
                .and_then(|entity| release.reference(NESTS, entity, "RelatingObject"));
            let Some(whole) = whole.filter(|id| is_task(*id)) else {
                continue;
            };
            for part in related(id, NESTS).into_iter().filter(|id| is_task(*id)) {
                parent.entry(part).or_insert(whole);
                children.entry(whole).or_default().push(part);
            }
        }
        let mut calendars = HashMap::new();
        let mut roots = Vec::new();
        for id in release.instances_of(model, ASSIGNS) {
            let control = model
                .get(id)
                .and_then(|entity| release.reference(ASSIGNS, entity, "RelatingControl"));
            let Some(control) = control else { continue };
            if model
                .get(control)
                .is_some_and(|entity| release.is_a(&entity.type_name, "IFCWORKCALENDAR"))
            {
                for object in related(id, ASSIGNS) {
                    calendars.entry(object).or_insert(control);
                }
            } else if Some(control) == schedule {
                roots.extend(related(id, ASSIGNS));
            }
        }
        let scope = schedule.map(|_| {
            let mut scope = HashSet::new();
            while let Some(id) = roots.pop() {
                if scope.insert(id) {
                    roots.extend(children.get(&id).into_iter().flatten());
                }
            }
            scope
        });
        Ok(Self {
            parent,
            summaries: children.into_keys().collect(),
            calendars,
            scope,
        })
    }

    pub(crate) fn in_scope(&self, id: EntityId) -> bool {
        self.scope.as_ref().is_none_or(|scope| scope.contains(&id))
    }

    pub(crate) fn is_summary(&self, id: EntityId) -> bool {
        self.summaries.contains(&id) && self.in_scope(id)
    }

    /// Whether `id` is a task the plan has to place.
    pub(crate) fn planned(&self, id: EntityId) -> bool {
        !self.summaries.contains(&id) && self.in_scope(id)
    }

    /// The task's own calendar, that of the nearest task around it, or the
    /// schedule's.
    pub(crate) fn calendar_of(
        &self,
        task: EntityId,
        schedule: Option<EntityId>,
    ) -> Option<EntityId> {
        let mut seen = HashSet::new();
        let mut at = Some(task);
        while let Some(id) = at.filter(|id| seen.insert(*id)) {
            if let Some(calendar) = self.calendars.get(&id) {
                return Some(*calendar);
            }
            at = self.parent.get(&id).copied();
        }
        self.calendars.get(&schedule?).copied()
    }
}
