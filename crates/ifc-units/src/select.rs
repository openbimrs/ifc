//! Which types a select of a release accepts, and which values a type.
//!
//! Shared with `ifc-properties`; not part of the stated API.

#![allow(missing_docs)]

use std::collections::BTreeSet;

use ifc_model::Value;
use ifc_schema::{Schema, TypeKind};

pub fn select_accepts_type(schema: &Schema, select: &str, candidate: &str) -> bool {
    select_accepts(schema, select, candidate, false, &mut BTreeSet::new())
}

pub fn select_accepts_entity(schema: &Schema, select: &str, candidate: &str) -> bool {
    select_accepts(schema, select, candidate, true, &mut BTreeSet::new())
}

pub fn select_accepts(
    schema: &Schema,
    select: &str,
    candidate: &str,
    entity: bool,
    visited: &mut BTreeSet<String>,
) -> bool {
    let key = select.to_ascii_uppercase();
    if !visited.insert(key.clone()) {
        return false;
    }
    let accepted = schema.type_def(select).is_some_and(|definition| {
        let TypeKind::Select(members) = &definition.kind else {
            return false;
        };
        members.iter().any(|member| {
            member.eq_ignore_ascii_case(candidate)
                || (entity && schema.entity(member).is_some() && schema.is_a(candidate, member))
                || (schema.type_def(member).is_some()
                    && select_accepts(schema, member, candidate, entity, visited))
        })
    });
    visited.remove(&key);
    accepted
}

pub fn typed_payload_matches(
    schema: &Schema,
    type_name: &str,
    value: &Value,
    visited: &mut BTreeSet<String>,
) -> bool {
    let key = type_name.to_ascii_uppercase();
    if !visited.insert(key.clone()) {
        return false;
    }
    let matches = schema
        .type_def(type_name)
        .is_some_and(|definition| match &definition.kind {
            TypeKind::Defined(rhs) => {
                let base = rhs
                    .split(|character: char| {
                        !(character.is_ascii_alphanumeric() || character == '_')
                    })
                    .find(|part| !part.is_empty())
                    .unwrap_or("");
                if schema.type_def(base).is_some() {
                    typed_payload_matches(schema, base, value, visited)
                } else {
                    simple_payload_matches(base, value)
                }
            }
            TypeKind::Enumeration(members) => match value {
                Value::Enum(member) => members
                    .iter()
                    .any(|candidate| candidate.eq_ignore_ascii_case(member)),
                _ => false,
            },
            TypeKind::Select(_) => match value {
                Value::Typed {
                    type_name: member,
                    value: payload,
                } if select_accepts_type(schema, type_name, member) => {
                    typed_payload_matches(schema, member, payload, visited)
                }
                _ => false,
            },
            _ => false,
        });
    visited.remove(&key);
    matches
}

/// Whether `value` is a payload of the EXPRESS simple type `base`
/// (`INTEGER`, `REAL`, ...); `false` for any other name.
pub fn simple_payload_matches(base: &str, value: &Value) -> bool {
    match base.to_ascii_uppercase().as_str() {
        "INTEGER" => matches!(value, Value::Integer(_)),
        "REAL" => matches!(value, Value::Real(_)),
        "NUMBER" => matches!(value, Value::Integer(_) | Value::Real(_)),
        "STRING" => matches!(value, Value::Text(_)),
        "BINARY" => matches!(value, Value::Binary(_)),
        "BOOLEAN" => matches!(value, Value::Bool(_)),
        "LOGICAL" => matches!(value, Value::Bool(_) | Value::LogicalUnknown),
        _ => false,
    }
}
