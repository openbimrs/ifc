//! What a cost item comes to.

use std::collections::BTreeMap;

use ifc_cost::item::CostItem;
use ifc_cost::relation::{children_of, controlled_by};
use ifc_cost::value::CostValue;
use ifc_model::{EntityId, Model};
use ifc_properties::PropertyIndex;

use super::amount::evaluate;
use super::quantity::Sum;
use super::{require_release, CostingError, ItemQuantity};

/// How deep cost items may nest.
const MAX_DEPTH: usize = 64;

/// How to compute.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct CostingOptions {
    /// The quantity to sum over the objects an item is assigned to, such as
    /// `NetSideArea`, for an item without quantities of its own. Without it
    /// such an item has no quantity.
    pub quantity: Option<String>,
    /// The day to compute for, `2026-12-24`. Needed when values have dates.
    pub on: Option<String>,
}

impl CostingOptions {
    /// Items' own quantities, no date.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// With [`Self::quantity`] set.
    #[must_use]
    pub fn quantity(mut self, name: impl Into<String>) -> Self {
        self.quantity = Some(name.into());
        self
    }

    /// With [`Self::on`] set.
    #[must_use]
    pub fn on(mut self, day: impl Into<String>) -> Self {
        self.on = Some(day.into());
        self
    }
}

/// One of an item's cost values.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct CostPart {
    /// The `IfcCostValue`.
    pub value: EntityId,
    /// Its `Category`.
    pub category: Option<String>,
    /// What it states: a unit cost with a quantity, else a total. A rate is
    /// per SI unit.
    pub stated: f64,
    /// What it adds to the item; `None` for a rate of an item without a
    /// quantity.
    pub amount: Option<f64>,
}

/// A cost item worked out.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ItemCost {
    /// The `IfcCostItem`.
    pub item: EntityId,
    /// The quantity its values are multiplied by.
    pub quantity: Option<ItemQuantity>,
    /// The values that apply, in file order.
    pub parts: Vec<CostPart>,
    /// The sum of the parts; `None` when the item has none, or one of them is
    /// a rate without a quantity.
    pub total: Option<f64>,
}

/// Work out cost item `item`.
///
/// The total is what the item itself comes to, not the sum of the items nested
/// in it, unless one of its values stands for that (see the
/// [module](super)).
///
/// # Errors
///
/// Every [`CostingError`]: nothing is left out silently.
pub fn cost_of(
    model: &Model,
    item: EntityId,
    options: &CostingOptions,
) -> Result<ItemCost, CostingError> {
    require_release(model)?;
    let mut costing = Costing {
        model,
        options,
        index: PropertyIndex::build(model),
        done: BTreeMap::new(),
    };
    costing.item(item, 0)
}

struct Costing<'m, 'o> {
    model: &'m Model,
    options: &'o CostingOptions,
    index: PropertyIndex<'m>,
    done: BTreeMap<EntityId, ItemCost>,
}

impl Costing<'_, '_> {
    fn item(&mut self, id: EntityId, depth: usize) -> Result<ItemCost, CostingError> {
        if let Some(done) = self.done.get(&id) {
            return Ok(done.clone());
        }
        if depth > MAX_DEPTH {
            return Err(CostingError::TooDeep { entity: id });
        }
        let entity = self
            .model
            .get(id)
            .filter(|entity| entity.is_type("IFCCOSTITEM"))
            .ok_or(CostingError::WrongEntity {
                entity: id,
                expected: "IfcCostItem",
            })?;
        let item = CostItem::new(id, entity);
        let quantity = self.quantity(&item)?;
        let mut parts = Vec::new();
        for value in item.value_refs() {
            parts.extend(self.part(id, value, quantity.as_ref(), depth)?);
        }
        let total = parts
            .iter()
            .map(|part| part.amount)
            .sum::<Option<f64>>()
            .filter(|_| !parts.is_empty());
        let cost = ItemCost {
            item: id,
            quantity,
            parts,
            total,
        };
        self.done.insert(id, cost.clone());
        Ok(cost)
    }

    fn quantity(&self, item: &CostItem<'_>) -> Result<Option<ItemQuantity>, CostingError> {
        let mut sum = Sum::new(self.model, item.id());
        let own = item.quantity_refs();
        for id in &own {
            sum.add_own(*id)?;
        }
        let mut without = Vec::new();
        if let (true, Some(name)) = (own.is_empty(), &self.options.quantity) {
            for object in controlled_by(self.model, item.id()) {
                if !sum.add_of(&self.index, object, name)? {
                    without.push(object);
                }
            }
        }
        sum.finish(without)
    }

    fn part(
        &mut self,
        item: EntityId,
        value: EntityId,
        quantity: Option<&ItemQuantity>,
        depth: usize,
    ) -> Result<Option<CostPart>, CostingError> {
        let entity = self.model.get(value).ok_or(CostingError::WrongEntity {
            entity: value,
            expected: "IfcCostValue",
        })?;
        let read = CostValue::new(value, entity);
        let category = read.category().map(str::to_owned);
        let undefined = |reason| CostingError::Undefined {
            entity: value,
            reason,
        };
        let empty = read.applied_value().is_none() && !read.is_composed();
        let (stated, per) = if empty && !children_of(self.model, item).is_empty() {
            (self.nested(item, category.as_deref(), depth)?, None)
        } else {
            let on = self.options.on.as_deref();
            let Some(worth) = evaluate(self.model, value, on, 0)? else {
                return Ok(None);
            };
            if !worth.is_money {
                return Err(undefined("a cost value of an item is an amount of money"));
            }
            (worth.amount, worth.per)
        };
        let amount = match (quantity, per) {
            (Some(quantity), Some(per)) if per == quantity.dimensions => Some(stated * quantity.si),
            (Some(_), Some(_)) => {
                return Err(undefined(
                    "the rate is per something else than the quantity",
                ))
            }
            // Per one of the unit the project counts in.
            (Some(quantity), None) => Some(stated * quantity.value),
            (None, Some(_)) => None,
            (None, None) => Some(stated),
        };
        Ok(Some(CostPart {
            value,
            category,
            stated,
            amount,
        }))
    }

    /// The nested costs of `category`; `*` is every category.
    fn nested(
        &mut self,
        item: EntityId,
        category: Option<&str>,
        depth: usize,
    ) -> Result<f64, CostingError> {
        let mut sum = 0.0;
        for child in children_of(self.model, item) {
            for part in self.item(child, depth + 1)?.parts {
                if category == Some("*") || part.category.as_deref() == category {
                    sum += part.amount.ok_or(CostingError::Undefined {
                        entity: part.value,
                        reason: "a rate without a quantity has no amount to add",
                    })?;
                }
            }
        }
        Ok(sum)
    }
}
