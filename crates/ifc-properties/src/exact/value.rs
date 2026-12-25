//! `IfcValue`/`IfcUnit` select acceptance and exact value resolution.

use std::collections::BTreeSet;
use std::sync::Arc;

use ifc_model::{Entity, EntityId, Model, Value};

pub(super) use ifc_units::select::{
    select_accepts_entity, select_accepts_type, simple_payload_matches, typed_payload_matches,
};

use super::release::Release;
use super::{ExactLogical, ExactPropertyError, ExactTypedValue, ExactValue};

#[derive(Debug)]
pub(super) struct ResolvedValue {
    pub(super) value: ExactValue,
    pub(super) value_type: Option<Arc<str>>,
    pub(super) unit_id: Option<EntityId>,
}

pub(super) fn exact_property_value(
    model: &Model,
    release: Release,
    property: EntityId,
    entity: &Entity,
) -> Result<ResolvedValue, ExactPropertyError> {
    let unit_id = unit_at(model, release, property, &entity.attributes[3])?;
    match &entity.attributes[2] {
        Value::Null => Ok(ResolvedValue {
            value: ExactValue::Null,
            value_type: None,
            unit_id,
        }),
        value => typed_value(release, property, value).map(|typed| ResolvedValue {
            value: typed.value,
            value_type: Some(typed.value_type),
            unit_id,
        }),
    }
}

/// An optional `IfcUnit` slot of `property`: `$`, or a reference to an
/// entity the release's `IfcUnit` select accepts, with its exact arity.
///
/// # Errors
///
/// A dangling reference, an entity foreign to the release, a non-unit, or a
/// slot that is neither `$` nor a reference.
pub(super) fn unit_at(
    model: &Model,
    release: Release,
    property: EntityId,
    slot: &Value,
) -> Result<Option<EntityId>, ExactPropertyError> {
    match slot {
        Value::Null => Ok(None),
        Value::Ref(unit_id) => {
            let unit = model
                .get(*unit_id)
                .ok_or(ExactPropertyError::MissingReference {
                    from: property,
                    to: *unit_id,
                })?;
            if release.schema.entity(unit.type_name.as_ref()).is_none() {
                return Err(release.not_in_schema(*unit_id, unit.type_name.clone()));
            }
            if !select_accepts_entity(release.schema, "IFCUNIT", unit.type_name.as_ref()) {
                return Err(ExactPropertyError::UnsupportedUnit { property });
            }
            release.require_exact_slots(*unit_id, unit)?;
            Ok(Some(*unit_id))
        }
        _ => Err(ExactPropertyError::UnsupportedUnit { property }),
    }
}

/// One present `IfcValue` of `property`: a typed value whose type the
/// release's `IfcValue` select accepts and whose payload matches that
/// type's base.
///
/// # Errors
///
/// A type the release does not declare ([`ExactPropertyError::NotInSchema`]),
/// any other untyped, unaccepted or mismatched value
/// ([`ExactPropertyError::UnsupportedValue`]), or a non-finite real.
pub(super) fn typed_value(
    release: Release,
    property: EntityId,
    value: &Value,
) -> Result<ExactTypedValue, ExactPropertyError> {
    select_member(release, property, "IFCVALUE", value)
}

/// One present typed member of `select` of `property`, checked as
/// [`typed_value`] checks an `IfcValue`.
///
/// # Errors
///
/// As for [`typed_value`].
pub(super) fn select_member(
    release: Release,
    property: EntityId,
    select: &str,
    value: &Value,
) -> Result<ExactTypedValue, ExactPropertyError> {
    match value {
        // A name the release declares neither as a type nor as an entity is
        // foreign to it. A known name that `IfcValue` does not accept (an
        // entity such as `IfcOwnerHistory`) stays `UnsupportedValue` below.
        Value::Typed { type_name, .. }
            if release.schema.type_def(type_name).is_none()
                && release.schema.entity(type_name).is_none() =>
        {
            Err(release.not_in_schema(property, type_name.clone()))
        }
        Value::Typed {
            type_name,
            value: payload,
        } if select_accepts_type(release.schema, select, type_name.as_ref())
            && typed_payload_matches(
                release.schema,
                type_name.as_ref(),
                payload.as_ref(),
                &mut BTreeSet::new(),
            ) =>
        {
            exact_value(property, Some(value)).map(|exact| ExactTypedValue {
                value_type: type_name.clone(),
                value: exact,
            })
        }
        _ => Err(ExactPropertyError::UnsupportedValue { property }),
    }
}

pub(super) fn exact_value(
    property: EntityId,
    value: Option<&Value>,
) -> Result<ExactValue, ExactPropertyError> {
    let Some(value) = value else {
        return Err(ExactPropertyError::MissingValueSlot { property });
    };
    match value {
        Value::Typed { type_name, value } if type_name.eq_ignore_ascii_case("IFCLOGICAL") => {
            match value.as_ref() {
                Value::Bool(false) => Ok(ExactValue::Logical(ExactLogical::False)),
                Value::LogicalUnknown => Ok(ExactValue::Logical(ExactLogical::Unknown)),
                Value::Bool(true) => Ok(ExactValue::Logical(ExactLogical::True)),
                _ => Err(ExactPropertyError::UnsupportedValue { property }),
            }
        }
        Value::Typed { value, .. } => exact_value(property, Some(value.as_ref())),
        Value::Null => Ok(ExactValue::Null),
        Value::Bool(v) => Ok(ExactValue::Bool(*v)),
        Value::LogicalUnknown => Ok(ExactValue::Logical(ExactLogical::Unknown)),
        Value::Binary(v) => Ok(ExactValue::Binary(v.clone())),
        Value::Integer(v) => Ok(ExactValue::Integer(*v)),
        Value::Real(v) if v.is_finite() => Ok(ExactValue::Real(*v)),
        Value::Real(_) => Err(ExactPropertyError::NonFiniteReal { property }),
        Value::Text(v) => Ok(ExactValue::Text(v.clone())),
        _ => Err(ExactPropertyError::UnsupportedValue { property }),
    }
}
