//! Authoring for `IfcOwnerHistory` and the actor records it points at.
//!
//! Every `IfcRoot` subtype carries `OwnerHistory` in slot 1. Domain crates in
//! this workspace currently write `Value::Null` there, which is schema-legal in
//! IFC4 but discards provenance: who authored a record, with which
//! application, and when. This module is the shared write side so each domain
//! crate can stop inventing its own.
//!
//! Ownership is deliberately NOT auto-attached. A caller that wants provenance
//! states it; one that does not keeps the existing null. Silently stamping an
//! invented actor onto every authored entity would be worse than an honest
//! omission, because downstream readers cannot tell a real author from a
//! placeholder.

use ifc_model::{Entity, EntityId, Transaction, Value};

use ifc_schema::Schema;

use crate::builder::check_value;
use crate::{AuthorError, AuthorResult};

/// Authored fields for `IfcPerson`.
#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub struct PersonDraft<'a> {
    /// `IfcPerson.Identification`.
    pub identification: Option<&'a str>,
    /// `IfcPerson.FamilyName`.
    pub family_name: Option<&'a str>,
    /// `IfcPerson.GivenName`.
    pub given_name: Option<&'a str>,
}

impl<'a> PersonDraft<'a> {
    /// Starts a draft with every field unset.
    #[must_use]
    pub fn new() -> Self {
        Self {
            identification: None,
            family_name: None,
            given_name: None,
        }
    }

    /// Sets [`Self::identification`]: `IfcPerson.Identification`.
    #[must_use]
    pub fn identification(mut self, value: &'a str) -> Self {
        self.identification = Some(value);
        self
    }

    /// Sets [`Self::family_name`]: `IfcPerson.FamilyName`.
    #[must_use]
    pub fn family_name(mut self, value: &'a str) -> Self {
        self.family_name = Some(value);
        self
    }

    /// Sets [`Self::given_name`]: `IfcPerson.GivenName`.
    #[must_use]
    pub fn given_name(mut self, value: &'a str) -> Self {
        self.given_name = Some(value);
        self
    }
}

/// Authored fields for `IfcOrganization`.
#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub struct OrganizationDraft<'a> {
    /// `IfcOrganization.Identification`.
    pub identification: Option<&'a str>,
    /// `IfcOrganization.Name`. Required by the schema.
    pub name: &'a str,
    /// `IfcOrganization.Description`.
    pub description: Option<&'a str>,
}

impl<'a> OrganizationDraft<'a> {
    /// Starts a draft with its required fields; the rest are unset.
    #[must_use]
    pub fn new(name: &'a str) -> Self {
        Self {
            identification: None,
            name,
            description: None,
        }
    }

    /// Sets [`Self::identification`]: `IfcOrganization.Identification`.
    #[must_use]
    pub fn identification(mut self, value: &'a str) -> Self {
        self.identification = Some(value);
        self
    }

    /// Sets [`Self::description`]: `IfcOrganization.Description`.
    #[must_use]
    pub fn description(mut self, value: &'a str) -> Self {
        self.description = Some(value);
        self
    }
}

/// Authored fields for `IfcApplication`.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct ApplicationDraft<'a> {
    /// `IfcApplication.ApplicationDeveloper`, an `IfcOrganization`.
    pub developer: EntityId,
    /// `IfcApplication.Version`.
    pub version: &'a str,
    /// `IfcApplication.ApplicationFullName`.
    pub full_name: &'a str,
    /// `IfcApplication.ApplicationIdentifier`.
    pub identifier: &'a str,
}

impl<'a> ApplicationDraft<'a> {
    /// Starts a draft with its required fields; the rest are unset.
    #[must_use]
    pub fn new(
        developer: EntityId,
        version: &'a str,
        full_name: &'a str,
        identifier: &'a str,
    ) -> Self {
        Self {
            developer,
            version,
            full_name,
            identifier,
        }
    }
}

/// Stage an `IfcPerson`.
///
/// IFC4 requires that a person carry at least one of Identification,
/// FamilyName or GivenName -- an entirely empty person identifies nobody and
/// defeats the purpose of recording ownership.
pub fn add_person(tx: &mut Transaction, draft: PersonDraft<'_>) -> AuthorResult<EntityId> {
    if draft.identification.is_none() && draft.family_name.is_none() && draft.given_name.is_none() {
        return Err(AuthorError::MissingRequired {
            entity: "IFCPERSON".to_owned(),
            attribute: "Identification|FamilyName|GivenName".to_owned(),
        });
    }
    Ok(tx.create(Entity::new(
        "IFCPERSON",
        vec![
            opt_text(draft.identification),
            opt_text(draft.family_name),
            opt_text(draft.given_name),
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
        ],
    )))
}

/// Stage an `IfcOrganization`. `Name` is required by the schema.
pub fn add_organization(
    tx: &mut Transaction,
    draft: OrganizationDraft<'_>,
) -> AuthorResult<EntityId> {
    if draft.name.trim().is_empty() {
        return Err(AuthorError::MissingRequired {
            entity: "IFCORGANIZATION".to_owned(),
            attribute: "Name".to_owned(),
        });
    }
    Ok(tx.create(Entity::new(
        "IFCORGANIZATION",
        vec![
            opt_text(draft.identification),
            Value::Text(draft.name.into()),
            opt_text(draft.description),
            Value::Null,
            Value::Null,
        ],
    )))
}

/// Stage an `IfcPersonAndOrganization`, the `IfcActorSelect` used by
/// `IfcOwnerHistory.OwningUser`.
pub fn add_person_and_organization(
    tx: &mut Transaction,
    person: EntityId,
    organization: EntityId,
) -> EntityId {
    tx.create(Entity::new(
        "IFCPERSONANDORGANIZATION",
        vec![Value::Ref(person), Value::Ref(organization), Value::Null],
    ))
}

/// Stage an `IfcApplication`, the authoring tool recorded in ownership.
pub fn add_application(
    tx: &mut Transaction,
    draft: ApplicationDraft<'_>,
) -> AuthorResult<EntityId> {
    for (attribute, value) in [
        ("Version", draft.version),
        ("ApplicationFullName", draft.full_name),
        ("ApplicationIdentifier", draft.identifier),
    ] {
        if value.trim().is_empty() {
            return Err(AuthorError::MissingRequired {
                entity: "IFCAPPLICATION".to_owned(),
                attribute: attribute.to_owned(),
            });
        }
    }
    Ok(tx.create(Entity::new(
        "IFCAPPLICATION",
        vec![
            Value::Ref(draft.developer),
            Value::Text(draft.version.into()),
            Value::Text(draft.full_name.into()),
            Value::Text(draft.identifier.into()),
        ],
    )))
}

/// Authored fields for `IfcOwnerHistory`.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct OwnerHistoryDraft<'a> {
    /// `IfcOwnerHistory.OwningUser`, an `IfcPersonAndOrganization`.
    pub owning_user: EntityId,
    /// `IfcOwnerHistory.OwningApplication`, an `IfcApplication`.
    pub owning_application: EntityId,
    /// `IfcOwnerHistory.ChangeAction`, an `IfcChangeActionEnum` constant.
    pub change_action: Option<&'a str>,
    /// `IfcOwnerHistory.CreationDate`, an IFC timestamp (seconds since the
    /// 1970 epoch).
    pub creation_date: i64,
    /// `IfcOwnerHistory.LastModifiedDate`, if the record was edited.
    pub last_modified_date: Option<i64>,
}

impl<'a> OwnerHistoryDraft<'a> {
    /// Starts a draft with its required fields; the rest are unset.
    #[must_use]
    pub fn new(owning_user: EntityId, owning_application: EntityId, creation_date: i64) -> Self {
        Self {
            owning_user,
            owning_application,
            change_action: None,
            creation_date,
            last_modified_date: None,
        }
    }

    /// Sets [`Self::change_action`]: `IfcOwnerHistory.ChangeAction`, an `IfcChangeActionEnum` constant.
    #[must_use]
    pub fn change_action(mut self, value: &'a str) -> Self {
        self.change_action = Some(value);
        self
    }

    /// Sets [`Self::last_modified_date`]: `IfcOwnerHistory.LastModifiedDate`, if the record was edited.
    #[must_use]
    pub fn last_modified_date(mut self, value: i64) -> Self {
        self.last_modified_date = Some(value);
        self
    }
}

/// Stage an `IfcOwnerHistory` for a model of the release `schema` describes.
///
/// Two invariants are enforced here rather than left to a validator. A
/// `ChangeAction` outside the release's `IfcChangeActionEnum` would serialize
/// as an unparseable enumeration token, and the releases differ: IFC2X3 has
/// `MODIFIEDADDED` and `MODIFIEDDELETED` and no `NOTDEFINED`, IFC4 and later
/// the reverse. It is refused with [`AuthorError::NotEnumerationMember`]. And a `LastModifiedDate` earlier than
/// `CreationDate` describes a record edited before it existed: it parses,
/// validates, and quietly corrupts any audit trail built on it.
pub fn add_owner_history(
    tx: &mut Transaction,
    schema: &Schema,
    draft: OwnerHistoryDraft<'_>,
) -> AuthorResult<EntityId> {
    let change_action = match draft.change_action {
        None => Value::Null,
        Some(action) => {
            let value = Value::Enum(action.to_ascii_uppercase().into());
            let declared = schema
                .attributes("IfcOwnerHistory")
                .into_iter()
                .find(|attribute| attribute.name.eq_ignore_ascii_case("ChangeAction"))
                .ok_or_else(|| AuthorError::UnknownEntity {
                    entity: "IfcOwnerHistory".to_owned(),
                })?;
            check_value(schema, "IFCOWNERHISTORY", declared, &value)?;
            value
        }
    };
    if let Some(modified) = draft.last_modified_date {
        if modified < draft.creation_date {
            return Err(AuthorError::TypeMismatch {
                entity: "IFCOWNERHISTORY".to_owned(),
                attribute: "LastModifiedDate".to_owned(),
                expected: "a timestamp at or after CreationDate".to_owned(),
                found: modified.to_string(),
            });
        }
    }
    Ok(tx.create(Entity::new(
        "IFCOWNERHISTORY",
        vec![
            Value::Ref(draft.owning_user),
            Value::Ref(draft.owning_application),
            Value::Null,
            change_action,
            draft.last_modified_date.map_or(Value::Null, Value::Integer),
            Value::Null,
            Value::Null,
            Value::Integer(draft.creation_date),
        ],
    )))
}

fn opt_text(value: Option<&str>) -> Value {
    value.map_or(Value::Null, |v| Value::Text(v.into()))
}
