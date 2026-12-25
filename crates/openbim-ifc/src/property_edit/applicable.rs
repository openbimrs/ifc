//! Whether a new `Pset_` or `Qto_` set may be stated on an object (#567).
//!
//! The catalog lists for each set the entities it applies to, some narrowed to
//! a `PredefinedType`. A selector names an occurrence class (`IfcWall`) or a
//! type class (`IfcWallType`), and either stands for both: which of the two
//! may hold the set is the template's own context, checked beside this.
//!
//! Only a set the batch creates is checked. A set the object, or its type,
//! already states is the file's, and its values stay editable.

use ifc_model::{EntityId, Model, Value};

use super::edit::PropertyEditFailure;
use super::holder::Release;
use super::template::SetTemplate;

/// Refuse a set whose template does not apply to `object`.
///
/// A template the catalog lists without any entity states no applicability
/// and refuses nothing.
///
/// # Errors
///
/// [`PropertyEditFailure::Template`] naming the entities the set applies to,
/// also when they are narrowed to a `PredefinedType` the object does not
/// state.
pub(super) fn check_applicable(
    model: &Model,
    release: Release,
    object: EntityId,
    template: &SetTemplate,
) -> Result<(), PropertyEditFailure> {
    let Some(entity) = model.get(object) else {
        return Err(PropertyEditFailure::MissingEntity(object));
    };
    if template.applicability.is_empty() {
        return Ok(());
    }
    let class = class(release, &entity.type_name);
    let on_class: Vec<_> = template
        .applicability
        .iter()
        .filter(|selector| {
            let selected = self::class(release, &selector.entity);
            release.schema.is_a(class, selected)
        })
        .collect();
    if on_class.iter().any(|one| one.predefined_type.is_none()) {
        return Ok(());
    }
    let stated = predefined_type(model, release, object);
    let narrowed = |wanted: &str| {
        stated
            .as_deref()
            .is_some_and(|stated| stated.eq_ignore_ascii_case(wanted))
    };
    if on_class
        .iter()
        .filter_map(|one| one.predefined_type.as_deref())
        .any(narrowed)
    {
        return Ok(());
    }
    let applies: Vec<_> = template
        .applicability
        .iter()
        .map(|one| match &one.predefined_type {
            Some(kind) => format!("{}/{kind}", one.entity),
            None => one.entity.clone(),
        })
        .collect();
    let found = match &stated {
        Some(stated) => format!("{}/{stated}", entity.type_name),
        None => format!("{} without a PredefinedType", entity.type_name),
    };
    Err(PropertyEditFailure::Template(format!(
        "the catalog applies {} to {}, and {object} is an {found}",
        template.name,
        applies.join(", ")
    )))
}

/// The occurrence class `name` stands for: `IfcWall` for `IfcWallType`,
/// `IfcDoor` for IFC2X3's `IfcDoorStyle`, itself for every other.
fn class(release: Release, name: &str) -> &str {
    if !release.schema.is_a(name, "IfcTypeObject") {
        return name;
    }
    ["Type", "Style"]
        .iter()
        .filter_map(|suffix| {
            let stem = name.len().checked_sub(suffix.len())?;
            let (stem, end) = name.split_at_checked(stem)?;
            end.eq_ignore_ascii_case(suffix).then_some(stem)
        })
        .find(|stem| release.schema.entity(stem).is_some())
        .unwrap_or(name)
}

/// The object's `PredefinedType`, or its type object's when it states none or
/// `NOTDEFINED`. For `USERDEFINED`, the user's own word is not one the catalog
/// knows, so the constant itself is returned.
fn predefined_type(model: &Model, release: Release, object: EntityId) -> Option<String> {
    let own = |id| match release.attribute(model, id, "PredefinedType")? {
        Value::Enum(kind) if !kind.eq_ignore_ascii_case("NOTDEFINED") => Some(kind.to_string()),
        _ => None,
    };
    own(object).or_else(|| {
        let types = crate::type_of(model, release.schema, object).ok()??;
        own(types)
    })
}
