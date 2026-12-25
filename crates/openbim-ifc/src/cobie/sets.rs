//! Properties and quantities: those that have a column, and the rest.

use std::cell::RefCell;
use std::collections::BTreeSet;

use ifc_model::{EntityId, Model};
use ifc_properties::{
    property_sets_by_object, quantity_sets_by_object, AttachedQuantitySets, AttachedSets,
    MeasureValue, Property, PropertyValue, Quantity, Scalar,
};

use super::reader::Reader;

/// The sets each object states itself: an element does not repeat those of its
/// type, which has a row of its own.
pub(super) struct Sets {
    properties: AttachedSets,
    quantities: AttachedQuantitySets,
    /// `(object, property)` that went to a column.
    used: RefCell<BTreeSet<(EntityId, EntityId)>>,
}

/// A property or a quantity without a column.
pub(super) struct Rest {
    /// The set.
    pub(super) set: EntityId,
    pub(super) set_name: Option<String>,
    pub(super) name: String,
    pub(super) description: Option<String>,
    /// `None` for a form a cell cannot hold.
    pub(super) value: Option<String>,
    pub(super) unit: Option<String>,
    pub(super) allowed: Option<String>,
}

impl Sets {
    pub(super) fn new(model: &Model) -> Self {
        Self {
            properties: property_sets_by_object(model).0,
            quantities: quantity_sets_by_object(model).0,
            used: RefCell::default(),
        }
    }

    /// The first of `names` an object states a value for, sets named `COBie_`
    /// first.
    fn find<T>(
        &self,
        object: EntityId,
        names: &[&str],
        read: impl Fn(&Property) -> Option<T>,
    ) -> Option<T> {
        let sets = self.properties.get(&object)?;
        let is_own = |name: Option<&str>| name.is_some_and(|name| name.starts_with("COBie_"));
        for name in names {
            for own in [true, false] {
                let sets = sets
                    .iter()
                    .filter(|(_, set)| is_own(set.name.as_deref()) == own);
                for property in sets.filter_map(|(_, set)| set.property(name)) {
                    if let Some(value) = read(property) {
                        self.used.borrow_mut().insert((object, property.id));
                        return Some(value);
                    }
                }
            }
        }
        None
    }

    pub(super) fn text(&self, object: EntityId, names: &[&str]) -> Option<String> {
        self.find(object, names, |property| shown(&property.value))
    }

    /// A number in the project's units, of a quantity or a property.
    pub(super) fn number(
        &self,
        reader: &Reader<'_>,
        object: EntityId,
        names: &[&str],
    ) -> Option<String> {
        for name in names {
            for (_, set) in self.quantities.get(&object).into_iter().flatten() {
                if let Some(Quantity::Simple {
                    id, value, unit, ..
                }) = set.quantity(name)
                {
                    if reader.is_project_unit(*unit) {
                        self.used.borrow_mut().insert((object, *id));
                        return Some(value.to_string());
                    }
                }
            }
        }
        self.find(object, names, |property| match &property.value {
            PropertyValue::Single {
                value: Some(value),
                unit,
            } if reader.is_project_unit(*unit) => {
                let text = scalar(&value.scalar)?;
                text.parse::<f64>().is_ok().then_some(text)
            }
            _ => None,
        })
    }

    /// A number and the unit it counts: `P2Y` is two years.
    pub(super) fn duration(
        &self,
        reader: &Reader<'_>,
        object: EntityId,
        names: &[&str],
    ) -> Option<(String, Option<String>)> {
        self.find(object, names, |property| {
            let (value, unit) = match &property.value {
                PropertyValue::Single { value, unit } => (value.as_ref()?, *unit),
                PropertyValue::Bounded {
                    set_point, unit, ..
                } => (set_point.as_ref()?, *unit),
                _ => return None,
            };
            let text = scalar(&value.scalar)?;
            if text.parse::<f64>().is_ok() {
                return Some((text, reader.unit_of(unit, value.measure())));
            }
            let (count, unit) = iso_duration(&text)?;
            Some((count, Some(unit.to_owned())))
        })
    }

    /// `MethodOfMeasurement` of the first quantity set that states one.
    pub(super) fn method(&self, object: EntityId) -> Option<String> {
        let mut sets = self.quantities.get(&object)?.iter();
        let method = sets.find_map(|(_, set)| set.method.as_deref())?.trim();
        (!method.is_empty()).then(|| method.to_owned())
    }

    /// What `object` states that went to no column.
    pub(super) fn rest(&self, reader: &Reader<'_>, object: EntityId) -> Vec<Rest> {
        let mut found = Vec::new();
        let used = self.used.borrow();
        for (_, set) in self.properties.get(&object).into_iter().flatten() {
            let from = (set.id, set.name.as_deref());
            for property in &set.properties {
                if !used.contains(&(object, property.id)) {
                    rest_of(reader, from, "", property, &mut found);
                }
            }
        }
        for (_, set) in self.quantities.get(&object).into_iter().flatten() {
            for quantity in &set.quantities {
                let Quantity::Simple {
                    id,
                    name: Some(name),
                    description,
                    kind,
                    value,
                    unit,
                    ..
                } = quantity
                else {
                    continue;
                };
                if !used.contains(&(object, *id)) {
                    found.push(Rest {
                        set: set.id,
                        set_name: set.name.as_deref().map(str::to_owned),
                        name: name.to_string(),
                        description: description.as_deref().map(str::to_owned),
                        value: Some(value.to_string()),
                        unit: reader.unit_of(*unit, Some(kind.measure_type())),
                        allowed: None,
                    });
                }
            }
        }
        found
    }
}

fn rest_of(
    reader: &Reader<'_>,
    set: (EntityId, Option<&str>),
    prefix: &str,
    property: &Property,
    found: &mut Vec<Rest>,
) {
    let Some(name) = property.name.as_deref() else {
        return;
    };
    let name = format!("{prefix}{name}");
    let mut allowed = None;
    let (first, unit): (Option<&MeasureValue>, _) = match &property.value {
        PropertyValue::Complex { properties, .. } => {
            for inner in properties {
                rest_of(reader, set, &format!("{name}."), inner, found);
            }
            return;
        }
        PropertyValue::Single { value: None, .. } => return,
        PropertyValue::Single { value, unit } => (value.as_ref(), *unit),
        PropertyValue::Enumerated {
            values,
            enumeration,
        } => {
            allowed = enumeration
                .and_then(|id| reader.value(id, "EnumerationValues"))
                .and_then(MeasureValue::read_list)
                .and_then(|values| joined(&values));
            (values.first(), None)
        }
        PropertyValue::List { values, unit } => (values.first(), *unit),
        PropertyValue::Bounded {
            upper, lower, unit, ..
        } => (upper.as_ref().or(lower.as_ref()), *unit),
        _ => (None, None),
    };
    let value = shown(&property.value);
    if value.is_none() && first.is_some() {
        // Empty text says nothing.
        return;
    }
    found.push(Rest {
        set: set.0,
        set_name: set.1.map(str::to_owned),
        name,
        description: property.description.as_deref().map(str::to_owned),
        value,
        unit: first.and_then(|first| reader.unit_of(unit, first.measure())),
        allowed,
    });
}

/// A value as one cell; `None` when it is empty or has no such form.
fn shown(value: &PropertyValue) -> Option<String> {
    match value {
        PropertyValue::Single { value, .. } => scalar(&value.as_ref()?.scalar),
        PropertyValue::Enumerated { values, .. } | PropertyValue::List { values, .. } => {
            joined(values)
        }
        PropertyValue::Bounded {
            upper,
            lower,
            set_point,
            ..
        } => {
            let text = |value: &Option<MeasureValue>| scalar(&value.as_ref()?.scalar);
            match (text(lower), text(upper), text(set_point)) {
                (_, _, Some(point)) => Some(point),
                (Some(lower), Some(upper), _) => Some(format!("{lower} to {upper}")),
                (Some(lower), None, _) => Some(format!(">= {lower}")),
                (None, Some(upper), _) => Some(format!("<= {upper}")),
                (None, None, None) => None,
            }
        }
        _ => None,
    }
}

fn joined(values: &[MeasureValue]) -> Option<String> {
    let texts: Vec<String> = values.iter().filter_map(|v| scalar(&v.scalar)).collect();
    (!texts.is_empty()).then(|| texts.join(","))
}

fn scalar(value: &Scalar) -> Option<String> {
    let text = match value {
        Scalar::Bool(true) => "Yes".to_owned(),
        Scalar::Bool(false) => "No".to_owned(),
        Scalar::LogicalUnknown => "Unknown".to_owned(),
        Scalar::Integer(number) => number.to_string(),
        Scalar::Real(number) => number.to_string(),
        Scalar::Text(text) | Scalar::Enum(text) | Scalar::Binary(text) => text.trim().to_owned(),
    };
    (!text.is_empty() && !text.eq_ignore_ascii_case("n/a")).then_some(text)
}

/// `P2Y` as `("2", "year")`; `None` for more than one part, which no single
/// number says.
pub(super) fn iso_duration(text: &str) -> Option<(String, &'static str)> {
    let text = text.trim().strip_prefix('P')?;
    let (text, time) = match text.strip_prefix('T') {
        Some(text) => (text, true),
        None => (text, false),
    };
    let unit = text.chars().last()?;
    let number = &text[..text.len() - unit.len_utf8()];
    let unit = match (unit, time) {
        ('Y', false) => "year",
        ('M', false) => "month",
        ('W', false) => "week",
        ('D', false) => "day",
        ('H', true) => "hour",
        ('M', true) => "minute",
        ('S', true) => "second",
        _ => return None,
    };
    number.parse::<f64>().ok()?;
    Some((number.to_owned(), unit))
}

#[cfg(test)]
mod tests {
    use super::iso_duration;

    #[test]
    fn a_duration_of_one_part_is_a_number_and_a_unit() {
        assert_eq!(iso_duration("P2Y"), Some(("2".to_owned(), "year")));
        assert_eq!(iso_duration("PT90M"), Some(("90".to_owned(), "minute")));
        for other in ["P1Y6M", "2 years", "P", "PY", "P2H", ""] {
            assert_eq!(iso_duration(other), None, "{other}");
        }
    }
}
