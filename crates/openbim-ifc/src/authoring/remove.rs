//! Removing an entity together with its relationships.
//!
//! `Model::remove` leaves every reference to the entity dangling, and a
//! transaction refuses that. An objectified relationship (`IfcRelationship`)
//! is the one kind of referrer whose meaning survives losing an end: the
//! entity is taken out of the relationship's aggregate, and a relationship
//! left relating nothing, or whose single-valued end it was, is removed with
//! it. Any other referrer, such as a placement another placement is
//! relative to, still needs the entity, so the removal is refused and the
//! caller decides. So is one that would leave another end of a removed
//! relationship below a mandatory inverse, such as the opening of a voided
//! wall, which IFC allows only while it voids something (#671).

use std::collections::BTreeSet;

use ifc_model::{EntityId, Value};

use super::overlay::holds;
use super::plan::Planner;
use super::report::RemovalReport;
use super::{AuthoringFailure as F, RemoveProductOptions};

impl Planner<'_, '_> {
    pub(super) fn remove(&mut self, target: EntityId) -> Result<(), F> {
        if self.view.get(target).is_none() {
            return Err(F::MissingEntity(target));
        }
        for referrer in self.view.referrers(target) {
            let before = self.view.get(referrer).cloned();
            if self.detach(target, referrer)? {
                if let Some(before) = before {
                    self.require_ends(referrer, &before, target)?;
                }
            }
        }
        self.view.remove(target);
        Ok(())
    }

    /// Remove the relationship `target` with what it solely owns, by the
    /// cascade's rules, after unsetting the optional attributes other
    /// relationships name it in.
    pub(super) fn remove_relationship(&mut self, target: EntityId) -> Result<RemovalReport, F> {
        let entity = self.view.get(target).ok_or(F::MissingEntity(target))?;
        if !self.schema.is_a(&entity.type_name, "IfcRelationship") {
            return Err(F::NotA {
                type_name: entity.type_name.to_string(),
                expected: "IfcRelationship".to_owned(),
            });
        }
        let before = entity.clone();
        let unlinked = self.unlink(target)?;
        let mut report = self.cascade(&[target], BTreeSet::new(), RemoveProductOptions::new())?;
        self.require_ends(target, &before, target)?;
        report.detached.extend(unlinked);
        report.detached.sort_unstable();
        report.detached.dedup();
        Ok(report)
    }

    /// Unset every single-valued attribute in which a relationship names
    /// `target`, and return the relationships changed. The cascade would
    /// read such an attribute as an end of the relationship and remove it.
    /// List members are left to the cascade.
    fn unlink(&mut self, target: EntityId) -> Result<Vec<EntityId>, F> {
        let mut unlinked = Vec::new();
        for referrer in self.view.referrers(target) {
            let Some(mut entity) = self.view.get(referrer).cloned() else {
                continue;
            };
            if referrer == target || !self.schema.is_a(&entity.type_name, "IfcRelationship") {
                continue;
            }
            let declared = self.schema.attributes(&entity.type_name);
            let mut changed = false;
            for (slot, value) in entity.attributes.iter_mut().enumerate() {
                if *value != Value::Ref(target) {
                    continue;
                }
                if !declared.get(slot).is_some_and(|a| a.optional) {
                    return Err(F::StillReferenced {
                        id: target,
                        by: referrer,
                    });
                }
                *value = Value::Null;
                changed = true;
            }
            if changed {
                self.view.replace(referrer, entity);
                unlinked.push(referrer);
            }
        }
        Ok(unlinked)
    }

    /// Take `target` out of the relationship `referrer`: out of its
    /// aggregate, or the relationship removed when that leaves it relating
    /// nothing or `target` was a single-valued end. Whether the
    /// relationship was removed.
    pub(super) fn detach(&mut self, target: EntityId, referrer: EntityId) -> Result<bool, F> {
        let Some(mut entity) = self.view.get(referrer).cloned() else {
            return Ok(false);
        };
        if !self.schema.is_a(&entity.type_name, "IfcRelationship") {
            return Err(F::StillReferenced {
                id: target,
                by: referrer,
            });
        }
        let mut loses_an_end = false;
        for value in &mut entity.attributes {
            match value {
                Value::Ref(id) if *id == target => loses_an_end = true,
                Value::List(items) if items.contains(&Value::Ref(target)) => {
                    items.retain(|item| *item != Value::Ref(target));
                    loses_an_end |= items.is_empty() || holds(items, target);
                }
                other => loses_an_end |= holds(std::slice::from_ref(other), target),
            }
        }
        if loses_an_end {
            if let Some(by) = self
                .view
                .referrers(referrer)
                .into_iter()
                .find(|by| *by != target)
            {
                return Err(F::StillReferenced { id: referrer, by });
            }
            self.view.remove(referrer);
        } else {
            self.view.replace(referrer, entity);
        }
        Ok(loses_an_end)
    }
}
