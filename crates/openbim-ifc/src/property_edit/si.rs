//! SI input converted into the unit that applies (#487).
//!
//! `InputUnits::Si` reads the numbers of an edit as SI values. Each typed
//! real of a measure with a verified unit is converted by
//! `ifc_properties::si_conversion` from the property's stated `Unit` (else
//! the project unit); the conversions are cached per measure and unit for
//! the batch. Everything the rule does not cover passes through unchanged
//! and is judged by the edit's own checks afterwards.

use std::collections::BTreeMap;

use ifc_model::{EntityId, Model, Value};
use ifc_properties::{
    measure_unit_type, si_conversion, ExactUnitError, MeasureUnitType, SchemaVersion,
    UnitConversion, UnitConversionError,
};

use super::edit::PropertyEditFailure;
use super::plan::Form;

/// Exact integers a quantity accepts, as `value::quantity_number` limits them.
const MAX_EXACT_INTEGER: i64 = 1 << 53;

pub(super) struct SiInput<'m> {
    model: &'m Model,
    version: SchemaVersion,
    /// The measure (upper-case) and explicit unit to their conversion.
    conversions: BTreeMap<(String, Option<EntityId>), UnitConversion>,
}

impl<'m> SiInput<'m> {
    pub(super) fn new(model: &'m Model, version: SchemaVersion) -> Self {
        Self {
            model,
            version,
            conversions: BTreeMap::new(),
        }
    }

    /// `value`, as written to a member of `form` whose stated unit is
    /// `unit`, with its SI numbers converted: by the unit's factor alone when
    /// they are a temperature `difference`, which has no offset (10 K is 10
    /// degrees Celsius, not -263.15).
    pub(super) fn convert(
        &mut self,
        form: Form,
        value: &Value,
        unit: Option<EntityId>,
        difference: bool,
    ) -> Result<Value, PropertyEditFailure> {
        match (form, value) {
            (Form::Enumerated | Form::List, Value::List(items)) => items
                .iter()
                .map(|item| self.item(form, item, unit, difference))
                .collect::<Result<_, _>>()
                .map(Value::List),
            _ => self.item(form, value, unit, difference),
        }
    }

    fn item(
        &mut self,
        form: Form,
        value: &Value,
        unit: Option<EntityId>,
        difference: bool,
    ) -> Result<Value, PropertyEditFailure> {
        let Value::Typed {
            type_name,
            value: payload,
        } = value
        else {
            return Ok(value.clone());
        };
        if !matches!(payload.as_ref(), Value::Real(_) | Value::Integer(_)) {
            return Ok(value.clone());
        }
        match measure_unit_type(self.version, type_name) {
            Ok(MeasureUnitType::Named(_) | MeasureUnitType::Derived(_)) => {}
            // Not a measure with a unit; the value checks judge the rest.
            Ok(MeasureUnitType::Dimensionless)
            | Err(ExactUnitError::NotAMeasure { .. } | ExactUnitError::MeasureNotInSchema { .. }) => {
                return Ok(value.clone())
            }
            Err(error) => return Err(refused(type_name, UnitConversionError::Resolve(error))),
            // A kind of unit this code does not know: refuse, never guess.
            Ok(_) => {
                let measure_type = type_name.clone();
                let error = ExactUnitError::UnmappedMeasureType { measure_type };
                return Err(refused(type_name, UnitConversionError::Resolve(error)));
            }
        }
        let number = match payload.as_ref() {
            Value::Real(number) => *number,
            Value::Integer(number)
                if matches!(form, Form::Quantity(_)) && number.abs() <= MAX_EXACT_INTEGER =>
            {
                *number as f64
            }
            Value::Integer(number) if matches!(form, Form::Quantity(_)) => {
                return Err(PropertyEditFailure::InvalidValue(format!(
                    "{type_name}({number}) is beyond the integers a quantity holds exactly"
                )))
            }
            Value::Integer(number) => {
                return Err(PropertyEditFailure::InvalidValue(format!(
                    "{type_name}({number}) takes a real in SI input; an integer is not converted"
                )))
            }
            _ => unreachable!("a real or an integer, checked above"),
        };
        if !number.is_finite() {
            return Err(refused(
                type_name,
                UnitConversionError::NonFinite { value: number },
            ));
        }
        let key = (type_name.to_ascii_uppercase(), unit);
        let mut conversion = match self.conversions.get(&key) {
            Some(conversion) => *conversion,
            None => {
                let conversion = si_conversion(self.model, type_name, unit)
                    .map_err(|error| refused(type_name, error))?;
                self.conversions.insert(key, conversion);
                conversion
            }
        };
        if difference {
            conversion.offset = 0.0;
        }
        Ok(Value::Typed {
            type_name: type_name.clone(),
            value: Box::new(Value::Real(conversion.apply(number))),
        })
    }
}

/// The numbers of single `Set` edits, read in SI against one model: the value
/// each would write, in the unit that applies to its member (#754).
#[cfg(all(feature = "selector", feature = "authoring"))]
pub(crate) struct SiProperties<'m> {
    planner: super::plan::Planner<'m>,
    edits: usize,
}

#[cfg(all(feature = "selector", feature = "authoring"))]
impl<'m> SiProperties<'m> {
    pub(crate) fn new(model: &'m Model) -> Result<Self, super::PropertyEditError> {
        let planner = super::plan::Planner::new(model, crate::InputUnits::Si)?;
        Ok(Self { planner, edits: 0 })
    }

    /// `value` as writing it to `set.property` of `object` would store it.
    pub(crate) fn convert(
        &mut self,
        object: EntityId,
        set: &str,
        property: &str,
        value: &Value,
    ) -> Result<Value, super::PropertyEditError> {
        let edit = super::PropertyEdit::set(object, set, property, value.clone());
        self.planner.read = None;
        self.edits += 1;
        self.planner
            .apply(self.edits - 1, &edit)
            .map_err(|failure| super::PropertyEditError {
                edit: None,
                failure,
            })?;
        Ok(self.planner.read.take().unwrap_or_else(|| value.clone()))
    }
}

fn refused(measure: &str, error: UnitConversionError) -> PropertyEditFailure {
    PropertyEditFailure::UnitConversion {
        measure: measure.to_owned(),
        error,
    }
}
