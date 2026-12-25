//! References in a unit record's slots.

use std::collections::BTreeSet;

use ifc_model::{EntityId, Value};

use crate::UnitError;

pub(crate) fn ref_at(
    entity: EntityId,
    value: Option<&Value>,
    attribute: &'static str,
) -> Result<EntityId, UnitError> {
    value
        .and_then(Value::as_ref_id)
        .ok_or(UnitError::MalformedReference { entity, attribute })
}

/// The members of a set of references, each named once.
pub(crate) fn refs_at(
    entity: EntityId,
    value: Option<&Value>,
    attribute: &'static str,
) -> Result<Vec<EntityId>, UnitError> {
    let Some(Value::List(values)) = value else {
        return Err(UnitError::MalformedReference { entity, attribute });
    };
    let mut seen = BTreeSet::new();
    values
        .iter()
        .map(|value| {
            let member = ref_at(entity, Some(value), attribute)?;
            if seen.insert(member) {
                Ok(member)
            } else {
                Err(UnitError::DuplicateMember {
                    entity,
                    attribute,
                    member,
                })
            }
        })
        .collect()
}
