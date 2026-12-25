//! One unit entity to its SI scale and dimensions.
//!
//! Slot positions are the `IfcNamedUnit` family's, the same in every bundled
//! release. Each record is checked for exact arity first, so indexing a slot is
//! safe.
//!
//! A conversion-based unit is `factor × UnitComponent` (IFC4
//! `IfcConversionBasedUnit`: "inch, length measure equal to 25.4 mm"), and its
//! `UnitComponent` may itself be conversion-based or derived. The walk keeps
//! the chain of units in progress, so a cycle is reported with its members,
//! and it stops at [`ifc_model::Budget::DEFAULT`]'s depth.

use std::collections::BTreeSet;
use std::sync::Arc;

use ifc_model::{Budget, Entity, EntityId, Model, Value};
use ifc_schema::{Schema, SchemaVersion, TypeKind};

use crate::damage::Damage;
use crate::refs::{ref_at, refs_at};
use crate::select::{select_accepts_entity, select_accepts_type, typed_payload_matches};
use crate::si::{
    prefix_exponent, si_decimal_exponent, si_name_dimensions, si_to_base, unit_enum_dimensions,
    Dimensions,
};
use crate::UnitError;

const NAMED_DIMENSIONS: usize = 0;
const NAMED_UNIT_TYPE: usize = 1;
const SI_PREFIX: usize = 2;
const SI_NAME: usize = 3;
const CONVERSION_FACTOR: usize = 3;
const CONVERSION_OFFSET: usize = 4;
const MEASURE_VALUE: usize = 0;
const MEASURE_UNIT: usize = 1;
const DERIVED_ELEMENTS: usize = 0;
const DERIVED_TYPE: usize = 1;
const ELEMENT_UNIT: usize = 0;
const ELEMENT_EXPONENT: usize = 1;

/// A unit converted to SI base units: `si = value * scale + offset`.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Resolved {
    /// Its `IfcUnitEnum` or `IfcDerivedUnitEnum` constant, upper case.
    pub unit_type: Arc<str>,
    /// SI dimensional exponents `[L, M, T, I, Θ, N, J]`.
    pub dimensions: Dimensions,
    /// Multiplier into the SI base unit.
    pub scale: f64,
    /// Added after scaling; nonzero only for `DEGREE_CELSIUS`.
    pub offset: f64,
    /// `scale` split as `mantissa * 10^decimal_exponent`, so that two
    /// units differing only by SI prefixes convert by an exact power of ten
    /// (#469).
    pub mantissa: f64,
    /// See `mantissa`.
    pub decimal_exponent: i32,
}

/// What a record is checked against.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Rules {
    /// A release's own table.
    Release(SchemaVersion, &'static Schema),
    /// What every bundled release says of the records a length or a plane angle
    /// unit is made of.
    Common,
}

/// The records [`Rules::Common`] reads, with their slots.
pub(crate) const COMMON_SLOTS: [(&str, usize); 6] = [
    ("IFCSIUNIT", 4),
    ("IFCCONVERSIONBASEDUNIT", 4),
    ("IFCCONVERSIONBASEDUNITWITHOFFSET", 5),
    ("IFCCONTEXTDEPENDENTUNIT", 3),
    ("IFCMEASUREWITHUNIT", 2),
    ("IFCDIMENSIONALEXPONENTS", 7),
];

impl Rules {
    fn version(self) -> SchemaVersion {
        match self {
            Self::Release(version, _) => version,
            // The dimensions of a length and an angle are every release's.
            Self::Common => SchemaVersion::Ifc4x3,
        }
    }

    /// Refuse a record whose type or number of slots is not the release's.
    pub(crate) fn require_slots(self, id: EntityId, entity: &Entity) -> Result<(), UnitError> {
        let name = entity.type_name.as_ref();
        let expected = match self {
            Self::Release(version, schema) => {
                if schema.entity(name).is_none() {
                    return Err(UnitError::NotInSchema {
                        entity: id,
                        name: entity.type_name.clone(),
                        schema: version,
                    });
                }
                schema.attribute_count(name)
            }
            Self::Common => match COMMON_SLOTS.iter().find(|(common, _)| *common == name) {
                Some((_, slots)) => *slots,
                None => return Err(unsupported(id, entity)),
            },
        };
        if entity.attributes.len() == expected {
            return Ok(());
        }
        Err(UnitError::MalformedSlots {
            entity: id,
            type_name: entity.type_name.clone(),
            expected,
            actual: entity.attributes.len(),
        })
    }

    pub(crate) fn is_unit(self, name: &str) -> bool {
        match self {
            Self::Release(_, schema) => select_accepts_entity(schema, "IFCUNIT", name),
            Self::Common => matches!(
                name,
                "IFCSIUNIT"
                    | "IFCCONVERSIONBASEDUNIT"
                    | "IFCCONVERSIONBASEDUNITWITHOFFSET"
                    | "IFCCONTEXTDEPENDENTUNIT"
            ),
        }
    }

    fn is_a(self, name: &str, ancestor: &str) -> bool {
        match self {
            Self::Release(_, schema) => schema.is_a(name, ancestor),
            Self::Common => name == ancestor,
        }
    }
}

/// Resolves the units of one model.
#[derive(Debug, Clone)]
pub struct UnitReader<'m> {
    pub(crate) model: &'m Model,
    pub(crate) rules: Rules,
    pub(crate) damage: Damage,
    chain: Vec<EntityId>,
}

impl<'m> UnitReader<'m> {
    /// A reader that checks every record against `schema`, the bundled table of
    /// `version`: IFC2X3, IFC4 or IFC4X3, whose dimension tables are verified.
    ///
    /// # Errors
    ///
    /// [`UnitError::IncompleteModel`] when a reader diagnostic may hide any
    /// record.
    pub fn new(
        model: &'m Model,
        version: SchemaVersion,
        schema: &'static Schema,
    ) -> Result<Self, UnitError> {
        Self::with_rules(model, Rules::Release(version, schema))
    }

    pub(crate) fn with_rules(model: &'m Model, rules: Rules) -> Result<Self, UnitError> {
        Ok(Self {
            model,
            rules,
            damage: Damage::of(model)?,
            chain: Vec::new(),
        })
    }

    /// Refuse a record the reader reported by id.
    ///
    /// # Errors
    ///
    /// [`UnitError::DamagedRecord`].
    pub fn check(&self, id: EntityId) -> Result<(), UnitError> {
        self.damage.check(id)
    }

    /// Pass `resolved` on unless a skipped record may have changed it: the last
    /// step of every resolution (#668).
    ///
    /// # Errors
    ///
    /// [`UnitError::IncompleteModel`].
    pub fn settle<T>(&self, resolved: T) -> Result<T, UnitError> {
        self.damage.settle(resolved)
    }

    /// `unit` in SI base units, through its conversion chain.
    ///
    /// # Errors
    ///
    /// Any [`UnitError`] about the unit and what it is defined by.
    pub fn resolve(&mut self, unit: EntityId) -> Result<Resolved, UnitError> {
        self.chain.clear();
        self.resolve_from(unit, unit)
    }

    fn resolve_from(&mut self, from: EntityId, unit: EntityId) -> Result<Resolved, UnitError> {
        if let Some(position) = self.chain.iter().position(|seen| *seen == unit) {
            let mut cycle = self.chain[position..].to_vec();
            cycle.push(unit);
            return Err(UnitError::CyclicConversion { cycle });
        }
        let max_depth = Budget::DEFAULT.max_depth;
        if self.chain.len() >= max_depth {
            return Err(UnitError::ChainTooDeep { unit, max_depth });
        }
        let entity = self
            .model
            .get(unit)
            .ok_or(UnitError::MissingReference { from, to: unit })?;
        self.damage.check(unit)?;
        self.rules.require_slots(unit, entity)?;
        if !self.rules.is_unit(&entity.type_name) {
            return Err(unsupported(unit, entity));
        }
        self.chain.push(unit);
        let result = self.dispatch(unit, entity);
        self.chain.pop();
        result
    }

    fn dispatch(&mut self, unit: EntityId, entity: &Entity) -> Result<Resolved, UnitError> {
        let rules = self.rules;
        let is_a = |ancestor| rules.is_a(&entity.type_name, ancestor);
        if is_a("IFCSIUNIT") {
            self.si(unit, entity)
        } else if is_a("IFCCONVERSIONBASEDUNITWITHOFFSET") {
            if matches!(rules, Rules::Common) && has_no_offset(entity) {
                return self.conversion(unit, entity);
            }
            Err(UnitError::UnsupportedOffset { unit })
        } else if is_a("IFCCONVERSIONBASEDUNIT") {
            self.conversion(unit, entity)
        } else if is_a("IFCDERIVEDUNIT") {
            self.derived(unit, entity)
        } else {
            Err(unsupported(unit, entity))
        }
    }

    fn si(&self, unit: EntityId, entity: &Entity) -> Result<Resolved, UnitError> {
        let unit_type = named_unit_type(self.rules, unit, entity)?;
        let exponent = match &entity.attributes[SI_PREFIX] {
            Value::Null => 0,
            Value::Enum(prefix) => {
                prefix_exponent(&prefix.to_ascii_uppercase()).ok_or_else(|| {
                    UnitError::UnknownPrefix {
                        unit,
                        prefix: prefix.clone(),
                    }
                })?
            }
            _ => return Err(malformed(unit, "Prefix")),
        };
        let Value::Enum(name) = &entity.attributes[SI_NAME] else {
            return Err(malformed(unit, "Name"));
        };
        let dimensions = si_name_dimensions(self.rules.version(), name).ok_or_else(|| {
            UnitError::UnknownUnitName {
                unit,
                name: name.clone(),
            }
        })?;
        require_dimensions(self.rules, unit, &unit_type, dimensions)?;
        let (scale, offset) = si_to_base(exponent, name);
        Ok(Resolved {
            unit_type,
            dimensions,
            scale,
            offset,
            mantissa: 1.0,
            decimal_exponent: si_decimal_exponent(exponent, name),
        })
    }

    fn conversion(&mut self, unit: EntityId, entity: &Entity) -> Result<Resolved, UnitError> {
        let unit_type = named_unit_type(self.rules, unit, entity)?;
        let declared = self.declared_dimensions(unit, &unit_type, entity)?;
        require_dimensions(self.rules, unit, &unit_type, declared)?;
        let measure = ref_at(
            unit,
            entity.attributes.get(CONVERSION_FACTOR),
            "ConversionFactor",
        )?;
        let measure_entity = self.record(unit, measure)?;
        if !self
            .rules
            .is_a(&measure_entity.type_name, "IFCMEASUREWITHUNIT")
        {
            return Err(malformed(unit, "ConversionFactor"));
        }
        let factor = self.factor(measure, &measure_entity.attributes[MEASURE_VALUE])?;
        let component = ref_at(
            measure,
            measure_entity.attributes.get(MEASURE_UNIT),
            "UnitComponent",
        )?;
        let inner = self.resolve_from(measure, component)?;
        if inner.offset != 0.0 {
            return Err(UnitError::UnsupportedOffset { unit: component });
        }
        if inner.dimensions != declared {
            return Err(UnitError::DimensionMismatch {
                unit,
                expected: declared,
                found: inner.dimensions,
            });
        }
        Ok(Resolved {
            unit_type,
            dimensions: declared,
            scale: factor * inner.scale,
            offset: 0.0,
            mantissa: factor * inner.mantissa,
            decimal_exponent: inner.decimal_exponent,
        })
    }

    fn derived(&mut self, unit: EntityId, entity: &Entity) -> Result<Resolved, UnitError> {
        let unit_type = enum_constant(
            self.rules,
            unit,
            &entity.attributes[DERIVED_TYPE],
            "IFCDERIVEDUNITENUM",
            "UnitType",
        )?;
        let mut dimensions = [0; 7];
        let mut scale = 1.0;
        let mut mantissa = 1.0;
        let mut decimal_exponent = 0;
        let elements = refs_at(unit, entity.attributes.get(DERIVED_ELEMENTS), "Elements")?;
        if elements.is_empty() {
            return Err(UnitError::MalformedReference {
                entity: unit,
                attribute: "Elements",
            });
        }
        for element in elements {
            let element_entity = self.record(unit, element)?;
            if !element_entity.is_type("IFCDERIVEDUNITELEMENT") {
                return Err(malformed(unit, "Elements"));
            }
            let Value::Integer(exponent) = element_entity.attributes[ELEMENT_EXPONENT] else {
                return Err(malformed(element, "Exponent"));
            };
            let exponent = i32::try_from(exponent).map_err(|_| malformed(element, "Exponent"))?;
            let named = ref_at(element, element_entity.attributes.get(ELEMENT_UNIT), "Unit")?;
            let inner = self.resolve_from(element, named)?;
            if inner.offset != 0.0 {
                return Err(UnitError::UnsupportedOffset { unit: named });
            }
            for (total, part) in dimensions.iter_mut().zip(inner.dimensions) {
                *total += exponent * part;
            }
            scale *= inner.scale.powi(exponent);
            mantissa *= inner.mantissa.powi(exponent);
            decimal_exponent += inner.decimal_exponent * exponent;
        }
        Ok(Resolved {
            unit_type,
            dimensions,
            scale,
            offset: 0.0,
            mantissa,
            decimal_exponent,
        })
    }

    /// A referenced record that exists and has the release's exact arity.
    fn record(&self, from: EntityId, id: EntityId) -> Result<&'m Entity, UnitError> {
        let entity = self
            .model
            .get(id)
            .ok_or(UnitError::MissingReference { from, to: id })?;
        self.damage.check(id)?;
        self.rules.require_slots(id, entity)?;
        Ok(entity)
    }

    /// `IfcNamedUnit.Dimensions` as an explicit `IfcDimensionalExponents`.
    ///
    /// Without a release an unset one is taken from the unit type: nothing
    /// contradicts the factor.
    fn declared_dimensions(
        &self,
        unit: EntityId,
        unit_type: &str,
        entity: &Entity,
    ) -> Result<Dimensions, UnitError> {
        if matches!(self.rules, Rules::Common)
            && matches!(entity.attributes[NAMED_DIMENSIONS], Value::Null)
        {
            if let Some(dimensions) = unit_enum_dimensions(self.rules.version(), unit_type) {
                return Ok(dimensions);
            }
        }
        let id = ref_at(unit, entity.attributes.get(NAMED_DIMENSIONS), "Dimensions")?;
        let exponents = self.record(unit, id)?;
        if !exponents.is_type("IFCDIMENSIONALEXPONENTS") {
            return Err(malformed(unit, "Dimensions"));
        }
        let mut dimensions = [0; 7];
        for (slot, value) in dimensions.iter_mut().zip(&exponents.attributes) {
            let Value::Integer(exponent) = value else {
                return Err(malformed(id, "Dimensions"));
            };
            *slot = i32::try_from(*exponent).map_err(|_| malformed(id, "Dimensions"))?;
        }
        Ok(dimensions)
    }

    /// `IfcMeasureWithUnit.ValueComponent` as a positive finite factor.
    fn factor(&self, measure: EntityId, value: &Value) -> Result<f64, UnitError> {
        if let Rules::Release(_, schema) = self.rules {
            let Value::Typed { type_name, value } = value else {
                return Err(malformed(measure, "ValueComponent"));
            };
            if !select_accepts_type(schema, "IFCVALUE", type_name)
                || !typed_payload_matches(schema, type_name, value, &mut BTreeSet::new())
            {
                return Err(malformed(measure, "ValueComponent"));
            }
        }
        match value.unwrap_typed().as_f64() {
            Some(factor) if factor.is_finite() && factor > 0.0 => Ok(factor),
            _ => Err(malformed(measure, "ValueComponent")),
        }
    }
}

/// The unit type a project unit declares: an `IfcUnitEnum` for a named unit,
/// an `IfcDerivedUnitEnum` for a derived one, none for a monetary unit.
pub(crate) fn declared_unit_type(
    rules: Rules,
    unit: EntityId,
    entity: &Entity,
) -> Result<Option<Arc<str>>, UnitError> {
    if rules.is_a(&entity.type_name, "IFCNAMEDUNIT") {
        named_unit_type(rules, unit, entity).map(Some)
    } else if rules.is_a(&entity.type_name, "IFCDERIVEDUNIT") {
        enum_constant(
            rules,
            unit,
            &entity.attributes[DERIVED_TYPE],
            "IFCDERIVEDUNITENUM",
            "UnitType",
        )
        .map(Some)
    } else {
        Ok(None)
    }
}

fn named_unit_type(rules: Rules, unit: EntityId, entity: &Entity) -> Result<Arc<str>, UnitError> {
    enum_constant(
        rules,
        unit,
        &entity.attributes[NAMED_UNIT_TYPE],
        "IFCUNITENUM",
        "UnitType",
    )
}

/// An enumeration constant the release declares for `enumeration`.
fn enum_constant(
    rules: Rules,
    entity: EntityId,
    value: &Value,
    enumeration: &str,
    attribute: &'static str,
) -> Result<Arc<str>, UnitError> {
    let Value::Enum(constant) = value else {
        return Err(malformed(entity, attribute));
    };
    let Rules::Release(_, schema) = rules else {
        return Ok(constant.to_ascii_uppercase().into());
    };
    let declared = match schema
        .type_def(enumeration)
        .map(|definition| &definition.kind)
    {
        Some(TypeKind::Enumeration(members)) => members
            .iter()
            .any(|member| member.eq_ignore_ascii_case(constant)),
        _ => false,
    };
    if declared {
        Ok(constant.to_ascii_uppercase().into())
    } else {
        Err(malformed(entity, attribute))
    }
}

/// `IfcCorrectDimensions`: a named unit's dimensions must match its type.
fn require_dimensions(
    rules: Rules,
    unit: EntityId,
    unit_type: &Arc<str>,
    found: Dimensions,
) -> Result<(), UnitError> {
    let expected = unit_enum_dimensions(rules.version(), unit_type).ok_or_else(|| {
        UnitError::UnknownUnitName {
            unit,
            name: unit_type.clone(),
        }
    })?;
    if expected == found {
        Ok(())
    } else {
        Err(UnitError::DimensionMismatch {
            unit,
            expected,
            found,
        })
    }
}

/// Whether an `IfcConversionBasedUnitWithOffset` has none to apply.
fn has_no_offset(entity: &Entity) -> bool {
    match entity.attributes.get(CONVERSION_OFFSET) {
        None | Some(Value::Null) => true,
        Some(offset) => offset.unwrap_typed().as_f64() == Some(0.0),
    }
}

fn malformed(entity: EntityId, attribute: &'static str) -> UnitError {
    UnitError::MalformedUnit { entity, attribute }
}

fn unsupported(unit: EntityId, entity: &Entity) -> UnitError {
    UnitError::UnsupportedUnit {
        unit,
        type_name: entity.type_name.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [`Rules::Common`] holds for every bundled release.
    #[test]
    fn the_common_records_have_the_same_slots_in_every_release() {
        let releases = [
            SchemaVersion::Ifc2x3,
            SchemaVersion::Ifc4,
            SchemaVersion::Ifc4x1,
            SchemaVersion::Ifc4x2,
            SchemaVersion::Ifc4x3,
        ];
        let mut read = 0;
        for version in releases {
            let Ok(schema) = ifc_schema::for_version(version) else {
                continue;
            };
            for (name, slots) in COMMON_SLOTS {
                if name == "IFCCONVERSIONBASEDUNITWITHOFFSET" && version == SchemaVersion::Ifc2x3 {
                    assert!(schema.entity(name).is_none(), "new in IFC4");
                    continue;
                }
                assert_eq!(schema.attribute_count(name), slots, "{version:?} {name}");
                let unit = select_accepts_entity(schema, "IFCUNIT", name);
                assert_eq!(Rules::Common.is_unit(name), unit, "{version:?} {name}");
                if unit {
                    let names = schema.attribute_names(name);
                    assert!(names[0].eq_ignore_ascii_case("Dimensions"));
                    assert!(names[1].eq_ignore_ascii_case("UnitType"));
                }
            }
            let names = schema.attribute_names("IFCPROJECT");
            assert_eq!(names.len(), 9, "{version:?}");
            assert!(names[8].eq_ignore_ascii_case("UnitsInContext"));
            assert!(schema.attribute_names("IFCUNITASSIGNMENT")[0].eq_ignore_ascii_case("Units"));
            read += 1;
        }
        assert!(read > 0);
    }
}
