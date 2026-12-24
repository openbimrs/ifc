//! Nesting, its order, and adding members to an assignment (#486).
//!
//! A parent may keep several `IfcRelNests`: an element its ports, an alignment
//! its layouts in one and its referents in another. So a nesting is joined only
//! when the caller names it, never picked.
//!
//! Units, layers and groups grow the same way: the members are appended to the
//! one list the record has, each checked against the attribute's declared type
//! and the rule of the record's class.

use std::collections::BTreeSet;

use ifc_model::{EntityId, Value};
use ifc_schema::SchemaVersion;

use super::kinds::Kinds;
use super::plan::Planner;
use super::relate::{AGGREGATES, NESTS};
use super::{AuthoringFailure as F, NamedValues};

/// The classes [`Planner::add_members`] adds to, with their list and, for a
/// relationship, its other end.
const LISTS: [(&str, &str); 3] = [
    ("IfcUnitAssignment", "Units"),
    ("IfcPresentationLayerAssignment", "AssignedItems"),
    ("IfcRelAssigns", "RelatedObjects"),
];

/// `IfcObjectTypeEnum` and the class each literal stands for, as
/// `IfcCorrectObjectAssignment` reads it.
const OBJECT_TYPES: [(&str, &str); 7] = [
    ("PRODUCT", "IfcProduct"),
    ("PROCESS", "IfcProcess"),
    ("CONTROL", "IfcControl"),
    ("RESOURCE", "IfcResource"),
    ("ACTOR", "IfcActor"),
    ("GROUP", "IfcGroup"),
    ("PROJECT", "IfcProject"),
];

impl Planner<'_, '_> {
    /// `AuthorOp::Nest`.
    pub(super) fn nest(
        &mut self,
        parent: EntityId,
        parts: &[EntityId],
        into: Option<EntityId>,
        owner: Option<EntityId>,
        replace: bool,
    ) -> Result<EntityId, F> {
        let invalid = |detail| F::InvalidRelationship {
            relationship: "IFCRELNESTS",
            detail,
        };
        let mut above = BTreeSet::new();
        let mut at = Some(parent);
        while let Some(id) = at.filter(|id| above.insert(*id)) {
            at = self
                .related_by(&NESTS, id)
                .and_then(|nesting| self.relating_of(&NESTS, nesting));
        }
        if parts.iter().any(|part| above.contains(part)) {
            return Err(invalid("nests an entity under itself"));
        }
        // One inverse, `Decomposes`, holds both kinds there.
        if self.schema.version() == Some(SchemaVersion::Ifc2x3) {
            for part in parts {
                if let Some(existing) = self.related_by(&AGGREGATES, *part) {
                    return Err(F::AlreadyRelated {
                        id: *part,
                        relationship: "IFCRELAGGREGATES",
                        existing,
                    });
                }
            }
        }
        let Some(into) = into else {
            return self.relate(&NESTS, parent, parts, owner, replace);
        };
        let record = self.view.get(into).ok_or(F::MissingEntity(into))?;
        if !self.schema.is_a(&record.type_name, "IfcRelNests") {
            return Err(F::NotA {
                type_name: record.type_name.to_string(),
                expected: "IfcRelNests".to_owned(),
            });
        }
        if self.relating_of(&NESTS, into) != Some(parent) {
            return Err(invalid("nests under another parent"));
        }
        let joining: Vec<EntityId> = parts
            .iter()
            .copied()
            .filter(|part| self.related_by(&NESTS, *part) != Some(into))
            .collect();
        for part in &joining {
            if let Some(existing) = self.related_by(&NESTS, *part) {
                if !replace {
                    return Err(F::AlreadyRelated {
                        id: *part,
                        relationship: "IFCRELNESTS",
                        existing,
                    });
                }
                self.leave(existing, "IFCRELNESTS", "RelatedObjects", *part)?;
            }
        }
        if joining.is_empty() {
            return Ok(into);
        }
        self.join(&NESTS, into, &joining)
    }

    /// `AuthorOp::ReorderNesting`.
    pub(super) fn reorder_nesting(
        &mut self,
        relationship: EntityId,
        parts: &[EntityId],
    ) -> Result<EntityId, F> {
        let record = self
            .view
            .get(relationship)
            .ok_or(F::MissingEntity(relationship))?;
        if !self.schema.is_a(&record.type_name, "IfcRelNests") {
            return Err(F::NotA {
                type_name: record.type_name.to_string(),
                expected: "IfcRelNests".to_owned(),
            });
        }
        let mut held = Kinds::new(self.schema).references(record, "RelatedObjects");
        let mut wanted = parts.to_vec();
        held.sort_unstable();
        wanted.sort_unstable();
        if held != wanted {
            return Err(F::InvalidRelationship {
                relationship: "IFCRELNESTS",
                detail: "reorders to other parts than it nests",
            });
        }
        let list = Value::List(parts.iter().copied().map(Value::Ref).collect());
        self.edit(relationship, vec![("RelatedObjects".to_owned(), list)])
    }

    /// `AuthorOp::AddMembers`.
    pub(super) fn add_members(
        &mut self,
        to: EntityId,
        members: &[EntityId],
    ) -> Result<EntityId, F> {
        let record = self.view.get(to).ok_or(F::MissingEntity(to))?;
        let type_name = record.type_name.to_string();
        let found = LISTS
            .iter()
            .find(|(class, _)| self.schema.is_a(&type_name, class));
        let Some((class, attribute)) = found else {
            return Err(F::NotA {
                type_name,
                expected: "IfcUnitAssignment, IfcPresentationLayerAssignment or IfcRelAssigns"
                    .to_owned(),
            });
        };
        let held = Kinds::new(self.schema).references(record, attribute);
        let mut all = held.clone();
        for member in members {
            if self.view.get(*member).is_none() {
                return Err(F::MissingReference {
                    entity: type_name,
                    attribute: (*attribute).to_owned(),
                    target: *member,
                });
            }
            if !all.contains(member) {
                all.push(*member);
            }
        }
        if all.len() == held.len() {
            return Ok(to);
        }
        match *class {
            "IfcUnitAssignment" => self.correct_units(&all)?,
            "IfcRelAssigns" => self.correct_objects(to, &all[held.len()..])?,
            _ => {}
        }
        let list = Value::List(all.into_iter().map(Value::Ref).collect());
        let attributes: NamedValues = vec![((*attribute).to_owned(), list)];
        self.edit(to, attributes)
    }

    /// `IfcCorrectUnitAssignment`: one named unit and one derived unit of each
    /// type but `USERDEFINED`, and one monetary unit.
    fn correct_units(&self, units: &[EntityId]) -> Result<(), F> {
        let kinds = Kinds::new(self.schema);
        let mut seen = BTreeSet::new();
        for unit in units {
            let Some(entity) = self.view.get(*unit) else {
                continue;
            };
            let is = |class| self.schema.is_a(&entity.type_name, class);
            let unit_type = || {
                let slot = kinds.slot(&entity.type_name, "UnitType")?;
                match entity.attributes.get(slot)? {
                    Value::Enum(kind) => Some(kind.to_ascii_uppercase()),
                    _ => None,
                }
            };
            let key = if is("IfcMonetaryUnit") {
                Some(("IfcMonetaryUnit", String::new()))
            } else if is("IfcNamedUnit") {
                unit_type().map(|kind| ("IfcNamedUnit", kind))
            } else {
                unit_type().map(|kind| ("IfcDerivedUnit", kind))
            };
            if let Some(key) = key.filter(|(_, kind)| kind != "USERDEFINED") {
                if !seen.insert(key) {
                    return Err(F::InvalidRelationship {
                        relationship: "IFCUNITASSIGNMENT",
                        detail: "assigns two units of one type (IfcCorrectUnitAssignment)",
                    });
                }
            }
        }
        Ok(())
    }

    /// `NoSelfReference` and `IfcCorrectObjectAssignment` for `added`.
    fn correct_objects(&self, to: EntityId, added: &[EntityId]) -> Result<(), F> {
        let Some(record) = self.view.get(to) else {
            return Ok(());
        };
        let invalid = |detail| F::InvalidRelationship {
            relationship: "IFCRELASSIGNS",
            detail,
        };
        let slot = Kinds::new(self.schema).slot(&record.type_name, "RelatedObjectsType");
        let mut kind = None;
        for (index, value) in record.attributes.iter().enumerate() {
            match value {
                Value::Ref(end) if added.contains(end) => {
                    return Err(invalid("assigns an entity to itself"))
                }
                Value::Enum(literal) if Some(index) == slot => {
                    kind = OBJECT_TYPES
                        .iter()
                        .find(|(name, _)| literal.eq_ignore_ascii_case(name));
                }
                _ => {}
            }
        }
        let Some((_, class)) = kind else {
            return Ok(());
        };
        let fits = |id: &EntityId| {
            self.view
                .get(*id)
                .is_some_and(|entity| self.schema.is_a(&entity.type_name, class))
        };
        if added.iter().all(fits) {
            Ok(())
        } else {
            Err(invalid("holds only objects of its RelatedObjectsType"))
        }
    }

    /// `AuthorOp::SurveyPoint`.
    pub(super) fn survey_point(
        &mut self,
        context: EntityId,
        location: [f64; 3],
        relative_to: Option<EntityId>,
        mut attributes: NamedValues,
        owner: Option<EntityId>,
    ) -> Result<EntityId, F> {
        let placement = self.placement(relative_to, location, None)?;
        let origin = self.create(
            "IfcCartesianPoint",
            vec![(
                "Coordinates".to_owned(),
                Value::List(vec![Value::Real(0.0); 3]),
            )],
        )?;
        let shape = self.shape_representation(
            context,
            &[origin],
            Some("Annotation".to_owned()),
            Some("Point".to_owned()),
        )?;
        let product_shape = self.create(
            "IfcProductDefinitionShape",
            vec![(
                "Representations".to_owned(),
                Value::List(vec![Value::Ref(shape)]),
            )],
        )?;
        attributes.push(("Representation".to_owned(), Value::Ref(product_shape)));
        let declared = self.schema.attribute_names("IfcAnnotation");
        if declared.contains(&"PredefinedType") {
            let kind = Value::Enum("SURVEY".into());
            attributes.push(("PredefinedType".to_owned(), kind));
        }
        self.product("IfcAnnotation", attributes, Some(placement), owner)
    }
}
