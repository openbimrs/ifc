//! An owner history, through `ifc-author`'s writers.
//!
//! `ifc-author` builds `IfcPerson`, `IfcOrganization`,
//! `IfcPersonAndOrganization`, `IfcApplication` and `IfcOwnerHistory` and
//! enforces their own rules (a person names someone, a known change action,
//! no modification before creation). It stages them on a transaction of its
//! own; this module adopts them into the batch under the batch's ids and
//! checks each against the declared release, which is where IFC2X3's
//! required `ChangeAction` is enforced.

use std::collections::{BTreeMap, HashMap};

use ifc_author::{
    add_application, add_organization, add_owner_history, add_person, add_person_and_organization,
    ApplicationDraft, OrganizationDraft, OwnerHistoryDraft, PersonDraft,
};
use ifc_model::{Edit, Entity, EntityId, Transaction, Value};
use ifc_schema::Schema;

use super::check::{recheck, relations};
use super::plan::Planner;
use super::{AuthoringFailure as F, OwnerHistoryOp};

/// Whose changes the batch's are (#485).
#[derive(Debug)]
pub(super) struct OwnerPolicy {
    who: OwnerHistoryOp,
    /// The batch's `ADDED` history, once something needed it or its user.
    added: Option<EntityId>,
}

impl OwnerPolicy {
    pub(super) fn new(who: &OwnerHistoryOp) -> Self {
        // IFC4 `CorrectChangeAction`: a change has its date.
        let who = OwnerHistoryOp {
            change_action: Some("ADDED".to_owned()),
            last_modified_date: Some(who.creation_date),
            ..who.clone()
        };
        Self { who, added: None }
    }
}

impl Planner<'_, '_> {
    /// The history of everything the batch creates.
    pub(super) fn added_history(&mut self) -> Result<EntityId, F> {
        let policy = self.owner.as_ref().expect("asked with a policy only");
        if let Some(added) = policy.added {
            return Ok(added);
        }
        let who = policy.who.clone();
        let added = self.owner_history(&who)?;
        if let Some(policy) = &mut self.owner {
            policy.added = Some(added);
        }
        Ok(added)
    }

    /// Mark every root the batch changed as modified, last, when all of them
    /// are known.
    pub(super) fn settle_owner(&mut self) -> Result<(), F> {
        let Some(policy) = &self.owner else {
            return Ok(());
        };
        let now = policy.who.creation_date;
        let unused = policy.added.is_none();
        const HISTORY: &str = "OwnerHistory";
        // The roots by the history they had, those without one together.
        let mut changed: BTreeMap<Option<EntityId>, Vec<EntityId>> = BTreeMap::new();
        for id in self.view.changed() {
            let (Some(entity), Some(before)) = (self.view.get(id), self.view.base().get(id)) else {
                continue;
            };
            if !self.schema.is_a(&entity.type_name, "IfcRoot") {
                continue;
            }
            let history = reference(self.schema, entity, HISTORY);
            // One an operation has just stated is the caller's.
            if history == reference(self.schema, before, HISTORY) {
                changed.entry(history).or_default().push(id);
            }
        }
        if changed.is_empty() {
            return Ok(());
        }
        let added = self.added_history()?;
        let maker = self.view.get(added).cloned().expect("just created");
        let by = |name: &str| reference(self.schema, &maker, name).map_or(Value::Null, Value::Ref);
        let modified = vec![
            ("LastModifiedDate".to_owned(), Value::Integer(now)),
            ("LastModifyingUser".to_owned(), by("OwningUser")),
            (
                "LastModifyingApplication".to_owned(),
                by("OwningApplication"),
            ),
            ("ChangeAction".to_owned(), Value::Enum("MODIFIED".into())),
        ];
        for (history, roots) in changed {
            let own = history.filter(|history| {
                self.view
                    .referrers(*history)
                    .iter()
                    .all(|user| roots.binary_search(user).is_ok())
            });
            if let Some(own) = own {
                self.edit(own, modified.clone())?;
                continue;
            }
            // Others keep the old one, or there is none.
            let copy = self
                .view
                .get(history.unwrap_or(added))
                .cloned()
                .ok_or(F::MissingEntity(history.unwrap_or(added)))?;
            let id = self.view.allocate();
            self.view.create(id, copy);
            self.edit(id, modified.clone())?;
            for root in roots {
                self.edit(root, vec![(HISTORY.to_owned(), Value::Ref(id))])?;
            }
        }
        if unused && self.view.referrers(added).is_empty() {
            self.view.remove(added);
        }
        Ok(())
    }

    pub(super) fn owner_history(&mut self, op: &OwnerHistoryOp) -> Result<EntityId, F> {
        let mut tx = Transaction::new(self.view.base());
        let mut person = PersonDraft::new();
        if let Some(value) = &op.person_identification {
            person = person.identification(value);
        }
        if let Some(value) = &op.family_name {
            person = person.family_name(value);
        }
        if let Some(value) = &op.given_name {
            person = person.given_name(value);
        }
        let person = add_person(&mut tx, person).map_err(F::Author)?;
        let organization = add_organization(&mut tx, OrganizationDraft::new(&op.organization))
            .map_err(F::Author)?;
        let user = add_person_and_organization(&mut tx, person, organization);
        let application = add_application(
            &mut tx,
            ApplicationDraft::new(
                organization,
                &op.application_version,
                &op.application_name,
                &op.application_identifier,
            ),
        )
        .map_err(F::Author)?;
        let mut draft = OwnerHistoryDraft::new(user, application, op.creation_date);
        if let Some(action) = &op.change_action {
            draft = draft.change_action(action);
        }
        if let Some(modified) = op.last_modified_date {
            draft = draft.last_modified_date(modified);
        }
        let history = add_owner_history(&mut tx, self.schema, draft).map_err(F::Author)?;
        self.adopt(&tx, history)
    }

    /// Move the entities `tx` stages into the batch under fresh ids,
    /// checking each; returns the new id of `primary`.
    fn adopt(&mut self, tx: &Transaction, primary: EntityId) -> Result<EntityId, F> {
        let staged: Vec<(EntityId, &Entity)> = tx
            .edits()
            .iter()
            .filter_map(|edit| match edit {
                Edit::Create { id, entity } => Some((*id, entity)),
                _ => None,
            })
            .collect();
        let ids: HashMap<EntityId, EntityId> = staged
            .iter()
            .map(|(temporary, _)| (*temporary, self.view.allocate()))
            .collect();
        for (temporary, entity) in staged {
            let mut entity = entity.clone();
            for value in &mut entity.attributes {
                if let Value::Ref(id) = value {
                    if let Some(adopted) = ids.get(id) {
                        *id = *adopted;
                    }
                }
            }
            recheck(self.schema, &entity)?;
            relations(self.schema, &self.view, &entity, None)?;
            self.view.create(ids[&temporary], entity);
        }
        Ok(ids[&primary])
    }
}

/// The entity `entity.name` references.
fn reference(schema: &Schema, entity: &Entity, name: &str) -> Option<EntityId> {
    let slot = schema
        .attribute_names(&entity.type_name)
        .iter()
        .position(|declared| declared.eq_ignore_ascii_case(name))?;
    entity.attributes.get(slot)?.as_ref_id()
}
