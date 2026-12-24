//! New `GlobalId`s.

use std::collections::HashMap;

use ifc_model::guid::Guid;
use ifc_model::{EntityId, Model, Transaction, Value};

use super::{all, declared, slot, RecipeError};
use crate::name_based_guid;

/// Which `GlobalId`s to replace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum GlobalIdScope {
    /// Every one: the result is another model, not a version of this one.
    All,
    /// Those that identify nothing: unset, malformed, or held by an entity
    /// earlier in the file too, which keeps it.
    #[default]
    Unusable,
}

/// One replaced `GlobalId`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct GlobalIdChange {
    /// The `IfcRoot`.
    pub entity: EntityId,
    /// What it had, as written; `None` when unset or no text.
    pub before: Option<String>,
    /// What it has now.
    pub after: Guid,
}

/// Give every `IfcRoot` in `scope` a new `GlobalId`, and return the changes in
/// file order.
///
/// The new ones derive from `seed` and the entity's id, so one seed gives one
/// result: draw it with [`fresh_seed`](crate::fresh_seed) unless the result
/// must be reproducible.
///
/// # Errors
///
/// [`RecipeError::Schema`], and [`RecipeError::SeedReused`] when the model
/// already holds a `GlobalId` this seed gives.
pub fn regenerate_global_ids(
    model: &mut Model,
    scope: GlobalIdScope,
    seed: u128,
) -> Result<Vec<GlobalIdChange>, RecipeError> {
    let schema = declared(model)?;
    let Some(slot) = slot(schema, "IfcRoot", "GlobalId") else {
        return Ok(Vec::new());
    };
    let seed = seed.to_string();
    let mut holders: HashMap<Guid, EntityId> = HashMap::new();
    let mut changes = Vec::new();
    for id in all(model, schema, "IfcRoot") {
        let written = model
            .get(id)
            .and_then(|entity| entity.attributes.get(slot)?.as_text());
        let guid = written.and_then(Guid::parse);
        let usable = guid.is_some_and(|guid| *holders.entry(guid).or_insert(id) == id);
        if scope == GlobalIdScope::All || !usable {
            changes.push(GlobalIdChange {
                entity: id,
                before: written.map(str::to_owned),
                after: name_based_guid(&["ifc-recipe-global-id", &seed, &id.0.to_string()]),
            });
        }
    }
    let mut edits = Transaction::new(model);
    for change in &changes {
        if let Some(holder) = holders.get(&change.after) {
            return Err(RecipeError::SeedReused { holder: *holder });
        }
        let value = Value::Text(change.after.to_string().into());
        edits.set_attribute(change.entity, slot, value);
    }
    edits.commit(model).map_err(RecipeError::Conflicts)?;
    Ok(changes)
}
