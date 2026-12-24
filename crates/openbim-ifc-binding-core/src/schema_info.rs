//! What the declared release says about a type, and the entities one needs
//! (#491).
//!
//! [`IfcModel::entity_info`] and [`IfcModel::type_info`] answer for a type
//! name, whether or not the model has an instance of it:
//! [`IfcModel::attribute_names`] answers for an instance.

use std::collections::BTreeSet;

use ifc::schema::TypeKind;
use ifc::EntityId;

use crate::attribute::AttributeInfo;
use crate::inverse::InverseAttributeInfo;
use crate::{BindingError, IfcModel};

/// An entity type, as the declared release defines it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityInfo {
    /// The declared name, in the schema's spelling.
    pub name: String,
    /// Whether it is `ABSTRACT`: no file has an instance of exactly this type.
    pub is_abstract: bool,
    /// Its supertypes, nearest first.
    pub supertypes: Vec<String>,
    /// Its direct subtypes.
    pub subtypes: Vec<String>,
    /// Its explicit attributes in slot order, inherited first.
    pub attributes: Vec<AttributeInfo>,
    /// Its `INVERSE` attributes, inherited first.
    pub inverse_attributes: Vec<InverseAttributeInfo>,
}

/// A type that is not an entity, as the declared release defines it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeInfo {
    /// The declared name, in the schema's spelling.
    pub name: String,
    /// `ENUMERATION`, `SELECT` or `DEFINED`.
    pub kind: String,
    /// The values of an enumeration, or the types a select names.
    pub items: Vec<String>,
    /// What a defined type is, such as `REAL` or `IfcLengthMeasure`.
    pub definition: Option<String>,
}

impl IfcModel {
    /// Entity type `type_name` (any case) in the declared release: its
    /// supertypes, subtypes and attributes.
    ///
    /// Refused with `invalid-value` for a name the release does not define as
    /// an entity, and `unsupported-schema` for a release this build lacks.
    pub fn entity_info(&self, type_name: &str) -> Result<EntityInfo, BindingError> {
        let schema = self.declared_schema()?;
        let entity = schema.entity(type_name).ok_or_else(|| {
            BindingError::InvalidValue(format!("{} has no entity {type_name:?}", schema.name()))
        })?;
        let owned = |names: Vec<&str>| names.into_iter().map(str::to_owned).collect();
        Ok(EntityInfo {
            name: entity.name.clone(),
            is_abstract: entity.abstract_,
            supertypes: owned(schema.supertypes(&entity.name)),
            subtypes: owned(schema.direct_subtypes(&entity.name)),
            attributes: AttributeInfo::of(schema, &entity.name)?,
            inverse_attributes: InverseAttributeInfo::of(schema, &entity.name)?,
        })
    }

    /// Type `type_name` (any case) in the declared release: the values of an
    /// enumeration, the members of a select, or what a defined type is.
    ///
    /// Refused as [`Self::entity_info`] is; an entity is not such a type.
    pub fn type_info(&self, type_name: &str) -> Result<TypeInfo, BindingError> {
        let schema = self.declared_schema()?;
        let found = schema.type_def(type_name).ok_or_else(|| {
            BindingError::InvalidValue(format!(
                "{} has no enumeration, select or defined type {type_name:?}",
                schema.name()
            ))
        })?;
        let (kind, items, definition) = match &found.kind {
            TypeKind::Enumeration(values) => ("ENUMERATION", values.clone(), None),
            TypeKind::Select(members) => ("SELECT", members.clone(), None),
            TypeKind::Defined(definition) => ("DEFINED", Vec::new(), Some(definition.clone())),
            #[allow(unreachable_patterns)]
            _ => {
                return Err(BindingError::Unsupported(format!(
                    "the kind of {type_name}"
                )))
            }
        };
        Ok(TypeInfo {
            name: found.name.clone(),
            kind: kind.to_owned(),
            items,
            definition,
        })
    }

    /// Every entity that entity `id` references, directly or through others,
    /// nearest first and each once; `id` itself is left out. `max_depth` 1
    /// stops at the direct ones. Needs no schema.
    ///
    /// Refused with `missing-reference` when one of them is not in the file.
    pub fn referenced_entities(
        &self,
        id: u64,
        max_depth: Option<usize>,
    ) -> Result<Vec<u64>, BindingError> {
        let mut level = self.entity(id)?.references();
        let mut seen = BTreeSet::from([EntityId(id)]);
        let mut out = Vec::new();
        let mut depth = 0;
        while !level.is_empty() && max_depth.is_none_or(|max| depth < max) {
            depth += 1;
            let mut next = Vec::new();
            for found in level {
                if !seen.insert(found) {
                    continue;
                }
                let entity = self
                    .inner
                    .get(found)
                    .ok_or_else(|| BindingError::MissingReference(format!("{found}")))?;
                out.push(found.0);
                next.extend(entity.references());
            }
            level = next;
        }
        Ok(out)
    }
}

mod records;
