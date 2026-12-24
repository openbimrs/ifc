//! The quantity of a cost item.

use ifc_model::{EntityId, Model, Value};
use ifc_properties::{exact_unit, ExactResolution, ExactSetKind, ExactValue, PropertyIndex};

use super::CostingError;

/// What a cost item or a resource counts.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ItemQuantity {
    /// The measure, such as `IFCAREAMEASURE`; `IFCCOUNTMEASURE` for pieces.
    pub measure: String,
    /// The total in the unit the quantities state, or in the project's when
    /// they state different ones. A unit cost without a basis is per this unit.
    pub value: f64,
    /// The total in SI units.
    pub si: f64,
    /// SI dimensions, as in [`Worth::per`](super::Worth::per).
    pub dimensions: [i32; 7],
    /// The `IfcPhysicalQuantity` entities summed, or the objects counted.
    pub quantities: Vec<EntityId>,
    /// Assigned objects that state no such quantity. They count as nothing, so
    /// the total is too small when there are any.
    pub without: Vec<EntityId>,
}

/// Collects quantities of one measure.
pub(super) struct Sum<'m> {
    model: &'m Model,
    owner: EntityId,
    total: Option<ItemQuantity>,
    /// The one unit of all quantities so far, in SI; `None` once they differ.
    scale: Option<f64>,
}

impl<'m> Sum<'m> {
    pub(super) fn new(model: &'m Model, owner: EntityId) -> Self {
        Self {
            model,
            owner,
            total: None,
            scale: None,
        }
    }

    fn add(
        &mut self,
        quantity: EntityId,
        measure: &str,
        value: f64,
        unit: Option<EntityId>,
    ) -> Result<(), CostingError> {
        let resolved =
            exact_unit(self.model, measure, unit).map_err(|error| CostingError::Unit {
                entity: quantity,
                error,
            })?;
        self.scale = match &self.total {
            None => Some(resolved.scale),
            Some(_) => self.scale.filter(|scale| *scale == resolved.scale),
        };
        let total = self.total.get_or_insert_with(|| ItemQuantity {
            measure: measure.to_owned(),
            value: 0.0,
            si: 0.0,
            dimensions: resolved.dimensions,
            quantities: Vec::new(),
            without: Vec::new(),
        });
        if total.measure != measure {
            return Err(CostingError::MixedQuantities {
                entity: self.owner,
                measures: [total.measure.clone(), measure.to_owned()],
            });
        }
        total.si += value * resolved.scale + resolved.offset;
        total.quantities.push(quantity);
        Ok(())
    }

    /// Add the item's own `IfcPhysicalQuantity` `id`.
    pub(super) fn add_own(&mut self, id: EntityId) -> Result<(), CostingError> {
        let undefined = |reason| CostingError::Undefined { entity: id, reason };
        let entity = self.model.get(id).ok_or(CostingError::WrongEntity {
            entity: id,
            expected: "IfcPhysicalQuantity",
        })?;
        let measure = match &*entity.type_name {
            "IFCQUANTITYLENGTH" => "IFCLENGTHMEASURE",
            "IFCQUANTITYAREA" => "IFCAREAMEASURE",
            "IFCQUANTITYVOLUME" => "IFCVOLUMEMEASURE",
            "IFCQUANTITYWEIGHT" => "IFCMASSMEASURE",
            "IFCQUANTITYTIME" => "IFCTIMEMEASURE",
            "IFCQUANTITYCOUNT" => "IFCCOUNTMEASURE",
            "IFCQUANTITYNUMBER" => "IFCNUMERICMEASURE",
            _ => return Err(undefined("a complex quantity has no single value")),
        };
        let value = entity
            .attributes
            .get(3)
            .and_then(|value| value.unwrap_typed().as_f64())
            .ok_or_else(|| undefined("the quantity states no value"))?;
        let unit = entity.attributes.get(2).and_then(Value::as_ref_id);
        self.add(id, measure, value, unit)
    }

    /// Count `object` as one piece.
    pub(super) fn add_piece(&mut self, object: EntityId) -> Result<(), CostingError> {
        self.add(object, "IFCCOUNTMEASURE", 1.0, None)
    }

    /// Add quantity `name` of `object`; whether it states one.
    pub(super) fn add_of(
        &mut self,
        index: &PropertyIndex<'_>,
        object: EntityId,
        name: &str,
    ) -> Result<bool, CostingError> {
        let found = index
            .exact_property_of_kind(object, ExactSetKind::QuantitySet, None, name)
            .map_err(|error| CostingError::Property {
                entity: object,
                error,
            })?;
        let ExactResolution::Present(found) = found else {
            return Ok(false);
        };
        #[allow(clippy::cast_precision_loss)]
        let value = match found.value {
            ExactValue::Real(value) => value,
            ExactValue::Integer(value) => value as f64,
            _ => return Ok(false),
        };
        let measure = found.value_type.as_deref().unwrap_or("IFCNUMERICMEASURE");
        self.add(found.property_id, measure, value, found.unit_id)?;
        Ok(true)
    }

    /// The total, with the objects that added nothing.
    pub(super) fn finish(
        self,
        without: Vec<EntityId>,
    ) -> Result<Option<ItemQuantity>, CostingError> {
        let Some(mut total) = self.total else {
            return Ok(None);
        };
        let scale = match self.scale {
            Some(scale) => scale,
            None => {
                exact_unit(self.model, &total.measure, None)
                    .map_err(|error| CostingError::Unit {
                        entity: self.owner,
                        error,
                    })?
                    .scale
            }
        };
        total.value = total.si / scale;
        total.without = without;
        Ok(Some(total))
    }
}
