//! What an append does more when it joins whole models, and which resources
//! can stand for each other then.

use std::collections::{BTreeMap, BTreeSet};

use ifc_model::{Entity, EntityId};

use super::append::{Closure, Source};
use super::equivalence::Candidates;
use super::kinds::{Kind, Kinds};
use super::overlay::Overlay;
use super::plan::Planner;

impl Planner<'_, '_> {
    /// For the objects both models hold: what the source's refers to and the
    /// target's too, equal by value, is one as well. A copy placed on a shared
    /// storey is then relative to that storey's placement, and one of a shared
    /// type draws that type's representation map.
    pub(super) fn share_parts(
        &self,
        source: &Source<'_>,
        same: &BTreeMap<EntityId, EntityId>,
        closure: &mut Closure,
    ) {
        let mut memo = BTreeMap::new();
        for (theirs, ours) in same {
            let (Some(a), Some(b)) = (source.get(*theirs), self.view.get(*ours)) else {
                continue;
            };
            for (a, b) in a.attributes.iter().zip(&b.attributes) {
                let (mut from, mut into) = (Vec::new(), Vec::new());
                a.for_each_ref(&mut |id| from.push(id));
                b.for_each_ref(&mut |id| into.push(id));
                for (s, t) in from.into_iter().zip(into) {
                    if !closure.reused.contains_key(&s) && self.equal(source, same, &mut memo, s, t)
                    {
                        closure.reused.insert(s, t);
                    }
                }
            }
        }
    }

    /// The source's materials that no material of the target can stand for:
    /// none has the same values, or the source states a property or a style of
    /// it that the target does not.
    pub(super) fn distinct_materials(&mut self, source: &Source<'_>) -> BTreeSet<EntityId> {
        let mut candidates = Candidates::default();
        let mut distinct = BTreeSet::new();
        for id in source.view.ids_of_type("IFCMATERIAL") {
            let Some(own) = self.find_equal(source, &BTreeMap::new(), &mut candidates, id) else {
                distinct.insert(id);
                continue;
            };
            let same = BTreeMap::from([(id, own)]);
            let stated = |view: &Overlay<'_>, kinds: &Kinds<'_>, id| -> Vec<EntityId> {
                let mut found = view.referrers(id);
                found.retain(|by| {
                    view.get(*by).is_some_and(|by| {
                        kinds.annotates(&by.type_name)
                            && kinds.of(&by.type_name) != Kind::Relationship
                    })
                });
                found
            };
            let ours = stated(&self.view, &Kinds::new(self.schema), own);
            let all_there = stated(&source.view, &source.kinds, id)
                .iter()
                .all(|theirs| {
                    ours.iter()
                        .any(|ours| self.equal(source, &same, &mut BTreeMap::new(), *theirs, *ours))
                });
            if !all_there {
                distinct.insert(id);
            }
        }
        distinct
    }

    /// The target's presentation layer that source layer `id` is, when models
    /// are merged: everything but its items is equal.
    pub(super) fn same_layer(&self, source: &Source<'_>, id: EntityId) -> Option<EntityId> {
        let layer = source.get(id)?;
        let items = source.kinds.slot(&layer.type_name, "AssignedItems");
        self.view
            .ids_of_type(&layer.type_name.to_ascii_uppercase())
            .into_iter()
            .find(|own| {
                let Some(own) = self.view.get(*own) else {
                    return false;
                };
                let mut memo = BTreeMap::new();
                layer.attributes.len() == own.attributes.len()
                    && layer
                        .attributes
                        .iter()
                        .zip(&own.attributes)
                        .enumerate()
                        .all(|(slot, (a, b))| {
                            Some(slot) == items
                                || self.equal_values(source, &BTreeMap::new(), &mut memo, a, b)
                        })
            })
    }
}

/// The material layer, profile or constituent set `id` is a part of.
pub(super) fn set_of(source: &Source<'_>, id: EntityId) -> Option<EntityId> {
    let part = source.get(id)?;
    let whole = [
        ("IfcMaterialLayer", "IfcMaterialLayerSet"),
        ("IfcMaterialProfile", "IfcMaterialProfileSet"),
        ("IfcMaterialConstituent", "IfcMaterialConstituentSet"),
    ]
    .into_iter()
    .find(|(class, _)| source.schema.is_a(&part.type_name, class))?
    .1;
    source
        .view
        .referrers(id)
        .into_iter()
        .find(|by| source.is_a(*by, whole))
}

/// The part of `own` at the place where `whole`, its equal, holds `part`.
pub(super) fn twin_part(whole: &Entity, own: &Entity, part: EntityId) -> Option<EntityId> {
    let place = whole.references().iter().position(|id| *id == part)?;
    own.references().get(place).copied()
}

/// Whether `id` is or references one of `any`, at any depth.
pub(super) fn needs_any(source: &Source<'_>, id: EntityId, any: &BTreeSet<EntityId>) -> bool {
    if any.is_empty() {
        return false;
    }
    let (mut seen, mut stack) = (BTreeSet::new(), vec![id]);
    while let Some(id) = stack.pop() {
        if any.contains(&id) {
            return true;
        }
        if seen.insert(id) {
            stack.extend(source.get(id).map(Entity::references).unwrap_or_default());
        }
    }
    false
}
