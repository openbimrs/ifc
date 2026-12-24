//! The three relationships the builders write, each refusing an object
//! the schema lets hold it only once.
//!
//! `IfcElement.ContainedInStructure`, `IfcObjectDefinition.Decomposes` and
//! (IFC4 on) `IfcObject.IsTypedBy` are inverse `SET [0:1]`s, and IFC2X3's
//! `IfcObject` rule `WR1` allows one `IfcRelDefinesByType`; a second
//! relationship of the kind would make the file invalid, so it is refused
//! here, not written, unless the caller asks to replace it: the object
//! then leaves the relationship it has (which goes when it is left
//! relating nothing) and joins the new one. A type that already has its
//! `IfcRelDefinesByType` takes further objects into it, not a second one.

use std::collections::HashSet;

use ifc_model::{EntityId, Value};

use super::check::{reference, upper_bound};

use super::plan::{with_owner, Planner};
use super::{AssignTypeOptions, AuthoringFailure as F};

/// The items of a relationship's list attribute: none when it is unset,
/// a refusal when it holds anything but a list.
fn list_of<'v>(relationship: &'static str, value: Option<&'v Value>) -> Result<&'v [Value], F> {
    match value {
        Some(Value::List(items)) => Ok(items),
        None | Some(Value::Null) => Ok(&[]),
        Some(_) => Err(F::InvalidRelationship {
            relationship,
            detail: "lists its related objects other than as a list",
        }),
    }
}

/// A relationship type with its two ends, by attribute name.
pub(super) struct Relation {
    type_name: &'static str,
    entity: &'static str,
    relating: &'static str,
    related: &'static str,
    /// Objects relate to a `relating` that already has a relationship by
    /// joining it, rather than by a second one.
    joins: bool,
}

const CONTAINED: Relation = Relation {
    type_name: "IFCRELCONTAINEDINSPATIALSTRUCTURE",
    entity: "IfcRelContainedInSpatialStructure",
    relating: "RelatingStructure",
    related: "RelatedElements",
    joins: false,
};

pub(super) const NESTS: Relation = Relation {
    type_name: "IFCRELNESTS",
    entity: "IfcRelNests",
    relating: "RelatingObject",
    related: "RelatedObjects",
    joins: false,
};

pub(super) const AGGREGATES: Relation = Relation {
    type_name: "IFCRELAGGREGATES",
    entity: "IfcRelAggregates",
    relating: "RelatingObject",
    related: "RelatedObjects",
    joins: false,
};

pub(super) const TYPED: Relation = Relation {
    type_name: "IFCRELDEFINESBYTYPE",
    entity: "IfcRelDefinesByType",
    relating: "RelatingType",
    related: "RelatedObjects",
    joins: true,
};

impl Planner<'_, '_> {
    pub(super) fn contain(
        &mut self,
        structure: EntityId,
        elements: &[EntityId],
        owner: Option<EntityId>,
        replace: bool,
    ) -> Result<EntityId, F> {
        self.relate(&CONTAINED, structure, elements, owner, replace)
    }

    pub(super) fn aggregate(
        &mut self,
        parent: EntityId,
        parts: &[EntityId],
        owner: Option<EntityId>,
        replace: bool,
    ) -> Result<EntityId, F> {
        self.relate(&AGGREGATES, parent, parts, owner, replace)
    }

    /// Type `objects` by `type_object`, then propagate what `options`
    /// asks (see `propagate`).
    pub(super) fn assign_type(
        &mut self,
        type_object: EntityId,
        objects: &[EntityId],
        owner: Option<EntityId>,
        options: &AssignTypeOptions,
    ) -> Result<EntityId, F> {
        // The previous type of each object, read before the relationship
        // that states it is detached.
        let mut previous = Vec::new();
        if options.replace {
            for object in objects {
                if let Some(relationship) = self.related_by(&TYPED, *object) {
                    if let Some(old) = self.relating_of(&TYPED, relationship) {
                        previous.push((*object, old));
                    }
                }
            }
        }
        let relationship = self.relate(&TYPED, type_object, objects, owner, options.replace)?;
        for (object, old) in previous {
            self.strip_type(old, object)?;
        }
        self.propagate(type_object, objects, owner, options)?;
        Ok(relationship)
    }

    pub(super) fn relate(
        &mut self,
        relation: &Relation,
        relating: EntityId,
        related: &[EntityId],
        owner: Option<EntityId>,
        replace: bool,
    ) -> Result<EntityId, F> {
        if related.is_empty() {
            return Err(F::InvalidRelationship {
                relationship: relation.type_name,
                detail: "relates nothing",
            });
        }
        if related.contains(&relating) {
            return Err(F::InvalidRelationship {
                relationship: relation.type_name,
                detail: "relates an entity to itself",
            });
        }
        for object in related {
            if let Some(existing) = self.related_by(relation, *object) {
                if !replace {
                    return Err(F::AlreadyRelated {
                        id: *object,
                        relationship: relation.type_name,
                        existing,
                    });
                }
                self.leave(existing, relation.type_name, relation.related, *object)?;
            }
        }
        // A type holds its objects in one relationship (`Types` is
        // `SET [0:1]`; WR1 in IFC2X3): later objects join it.
        if relation.joins {
            if let Some(existing) = self.relationship_of(relation, relating) {
                return self.join(relation, existing, related);
            }
        }
        let attributes = vec![
            (relation.relating.to_owned(), Value::Ref(relating)),
            (
                relation.related.to_owned(),
                Value::List(related.iter().copied().map(Value::Ref).collect()),
            ),
        ];
        self.create(relation.entity, with_owner(attributes, owner))
    }

    /// The relationship of `relation`'s type whose relating end is
    /// `relating`.
    fn relationship_of(&self, relation: &Relation, relating: EntityId) -> Option<EntityId> {
        self.view
            .referrers_of_type(relating, relation.type_name)
            .into_iter()
            .find(|id| self.relating_of(relation, *id) == Some(relating))
    }

    /// Append `related` to the list of `relationship`, keeping its order
    /// and skipping what it already lists.
    ///
    /// The first join of a relationship in a batch edits and checks the whole
    /// record. Later joins check the objects they add and append them in
    /// place, so typing N objects one at a time costs N appends, not N
    /// copies of a growing list (#587).
    pub(super) fn join(
        &mut self,
        relation: &Relation,
        relationship: EntityId,
        related: &[EntityId],
    ) -> Result<EntityId, F> {
        let entity = self
            .view
            .get(relationship)
            .ok_or(F::MissingEntity(relationship))?;
        let slot = self
            .schema
            .attributes(&entity.type_name)
            .iter()
            .position(|declared| declared.name.eq_ignore_ascii_case(relation.related));
        let held = list_of(
            relation.type_name,
            slot.and_then(|slot| entity.attributes.get(slot)),
        )?;
        if let (Some(slot), true) = (slot, self.rechecked.contains(&relationship)) {
            let count = held.len();
            let type_name = entity.type_name.clone();
            return self.append_to_list(relationship, &type_name, slot, count, related);
        }
        let mut items = held.to_vec();
        let mut listed: HashSet<EntityId> = held.iter().filter_map(Value::as_ref_id).collect();
        for object in related {
            if listed.insert(*object) {
                items.push(Value::Ref(*object));
            }
        }
        self.edit(
            relationship,
            vec![(relation.related.to_owned(), Value::List(items))],
        )
        .map(drop)?;
        self.rechecked.insert(relationship);
        Ok(relationship)
    }

    /// The later joins: `related` that the list in `slot` of a record that
    /// was checked whole does not hold yet, checked one by one.
    fn append_to_list(
        &mut self,
        relationship: EntityId,
        type_name: &str,
        slot: usize,
        count: usize,
        related: &[EntityId],
    ) -> Result<EntityId, F> {
        let mut added = Vec::new();
        for object in related {
            if !added.contains(object) && !self.view.list_contains(relationship, slot, *object) {
                added.push(*object);
            }
        }
        if added.is_empty() {
            return Ok(relationship);
        }
        let attribute = &self.schema.attributes(type_name)[slot];
        upper_bound(&attribute.aggregation, count + added.len()).map_err(|detail| {
            F::Cardinality {
                entity: type_name.to_owned(),
                attribute: attribute.name.clone(),
                detail,
            }
        })?;
        for object in &added {
            reference(self.schema, &self.view, type_name, attribute, *object)?;
        }
        self.view.append_refs(relationship, slot, &added);
        Ok(relationship)
    }

    /// The relating end of `relationship`, of `relation`'s type.
    pub(super) fn relating_of(
        &self,
        relation: &Relation,
        relationship: EntityId,
    ) -> Option<EntityId> {
        let slot = self
            .schema
            .attributes(relation.entity)
            .iter()
            .position(|attribute| attribute.name.eq_ignore_ascii_case(relation.relating))?;
        self.view
            .get(relationship)?
            .attributes
            .get(slot)?
            .as_ref_id()
    }

    /// Take `object` out of the list `attribute` of `relationship`; a
    /// relationship left relating nothing is removed.
    pub(super) fn leave(
        &mut self,
        relationship: EntityId,
        type_name: &'static str,
        attribute: &str,
        object: EntityId,
    ) -> Result<(), F> {
        let entity = self
            .view
            .get(relationship)
            .ok_or(F::MissingEntity(relationship))?;
        let slot = self
            .schema
            .attributes(&entity.type_name)
            .iter()
            .position(|declared| declared.name.eq_ignore_ascii_case(attribute));
        let rest: Vec<Value> =
            list_of(type_name, slot.and_then(|slot| entity.attributes.get(slot)))?
                .iter()
                .filter(|item| **item != Value::Ref(object))
                .cloned()
                .collect();
        if rest.is_empty() {
            self.remove(relationship)
        } else {
            self.edit(
                relationship,
                vec![(attribute.to_owned(), Value::List(rest))],
            )
            .map(drop)
        }
    }

    /// The relationship of `relation`'s type already relating `object`.
    pub(super) fn related_by(&self, relation: &Relation, object: EntityId) -> Option<EntityId> {
        let slot = self
            .schema
            .attributes(relation.entity)
            .iter()
            .position(|attribute| attribute.name.eq_ignore_ascii_case(relation.related))?;
        self.view
            .referrers_of_type(object, relation.type_name)
            .into_iter()
            .find(|id| {
                self.view
                    .get(*id)
                    .and_then(|entity| entity.attributes.get(slot))
                    .is_some_and(|value| match value {
                        Value::List(items) => items.contains(&Value::Ref(object)),
                        Value::Ref(id) => *id == object,
                        _ => false,
                    })
            })
    }

    /// The objects `relation` relates to `relating`, each with the
    /// relationship that does, ascending by object.
    pub(super) fn related_to(
        &self,
        relation: &Relation,
        relating: EntityId,
    ) -> Vec<(EntityId, EntityId)> {
        let Some(slot) = self
            .schema
            .attributes(relation.entity)
            .iter()
            .position(|attribute| attribute.name.eq_ignore_ascii_case(relation.related))
        else {
            return Vec::new();
        };
        let mut related = Vec::new();
        for relationship in self.view.referrers_of_type(relating, relation.type_name) {
            if self.relating_of(relation, relationship) != Some(relating) {
                continue;
            }
            let Some(value) = self
                .view
                .get(relationship)
                .and_then(|entity| entity.attributes.get(slot))
            else {
                continue;
            };
            match value {
                Value::List(items) => related.extend(
                    items
                        .iter()
                        .filter_map(Value::as_ref_id)
                        .map(|object| (object, relationship)),
                ),
                Value::Ref(object) => related.push((*object, relationship)),
                _ => {}
            }
        }
        related.sort_unstable();
        related.dedup_by_key(|(object, _)| *object);
        related
    }
}
