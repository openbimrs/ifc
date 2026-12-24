//! A cost schedule into a table.

use std::collections::BTreeSet;

use ifc_cost::item::CostItem;
use ifc_cost::relation::{children_of, controlled_by, parent_of};
use ifc_cost::value::CostValue;
use ifc_model::{EntityId, Model};

use super::units::TableUnit;
use super::{CostSheetError, CostSheetNote};
use crate::costing::{cost_of, CostingOptions, ItemCost};
use crate::sheet::Sheet;

struct Row {
    level: usize,
    item: EntityId,
    cost: ItemCost,
}

/// `schedule` worked out, one row for each item, in the order of the tree. The
/// [module](super) describes the columns; there is one for each category, and
/// `Value` for costs without one.
///
/// Numbers are written with a decimal point and as many digits as they have.
/// Costs are per unit where the item has a quantity. A cost that is the sum of
/// the nested ones is left empty: `Total` has it.
///
/// # Errors
///
/// [`CostSheetError::NoSchedule`], and [`CostSheetError::Costing`] for an item
/// that cannot be worked out.
pub fn export(
    model: &Model,
    schedule: EntityId,
    options: &CostingOptions,
) -> Result<(Sheet, Vec<CostSheetNote>), CostSheetError> {
    let is_schedule = model
        .get(schedule)
        .is_some_and(|entity| entity.is_type("IFCCOSTSCHEDULE"));
    if !is_schedule {
        return Err(CostSheetError::NoSchedule { entity: schedule });
    }
    let mut rows = Vec::new();
    let assigned: Vec<EntityId> = controlled_by(model, schedule)
        .into_iter()
        .filter(|id| {
            model
                .get(*id)
                .is_some_and(|entity| entity.is_type("IFCCOSTITEM"))
        })
        .collect();
    let all: BTreeSet<EntityId> = assigned.iter().copied().collect();
    for item in assigned {
        // Some writers assign every item, nested ones too.
        if parent_of(model, item).is_none_or(|parent| !all.contains(&parent)) {
            collect(model, item, 1, options, &mut rows)?;
        }
    }
    let mut categories: Vec<Option<String>> = Vec::new();
    for row in &rows {
        for part in &row.cost.parts {
            let sum = is_sum(model, part.value);
            if !sum && !categories.contains(&part.category) {
                categories.push(part.category.clone());
            }
        }
    }
    let mut header: Vec<String> = [
        "Index",
        "Identification",
        "Name",
        "Description",
        "Unit",
        "Quantity",
        "Query",
        "Property",
    ]
    .map(str::to_owned)
    .to_vec();
    header.extend(categories.iter().map(|category| match category {
        Some(category) => format!("{category} Cost"),
        None => "Value".to_owned(),
    }));
    header.push("Total".to_owned());
    let mut notes = Vec::new();
    let cells = rows
        .iter()
        .map(|row| line(model, row, &categories, &mut notes))
        .collect();
    Ok((Sheet::new(header, cells), notes))
}

fn collect(
    model: &Model,
    item: EntityId,
    level: usize,
    options: &CostingOptions,
    rows: &mut Vec<Row>,
) -> Result<(), CostSheetError> {
    // `cost_of` refuses items nested in a circle before this can go round.
    let cost = cost_of(model, item, options).map_err(CostSheetError::Costing)?;
    rows.push(Row { level, item, cost });
    for child in children_of(model, item) {
        if level < 64 {
            collect(model, child, level + 1, options, rows)?;
        }
    }
    Ok(())
}

/// Whether the value states nothing itself and stands for the nested costs.
fn is_sum(model: &Model, value: EntityId) -> bool {
    model.get(value).is_some_and(|entity| {
        let value = CostValue::new(value, entity);
        value.applied_value().is_none() && !value.is_composed()
    })
}

fn line(
    model: &Model,
    row: &Row,
    categories: &[Option<String>],
    notes: &mut Vec<CostSheetNote>,
) -> Vec<String> {
    let entity = model.get(row.item);
    let item = entity.map(|entity| CostItem::new(row.item, entity));
    let read = |of: fn(&CostItem<'_>) -> Option<String>| item.as_ref().and_then(of);
    let basis = row.cost.parts.iter().find_map(|part| {
        let value = CostValue::new(part.value, model.get(part.value)?);
        TableUnit::symbol(model, value.unit_basis(model)?.unit?)
    });
    let quantity = row.cost.quantity.as_ref();
    let project = quantity.and_then(|q| TableUnit::project_symbol(model, &q.measure));
    // Count in the unit the costs are per, or in the project's.
    let unit = basis.clone().or(project).unwrap_or_default();
    let scale = scale_of(model, row).unwrap_or(1.0);
    let (query, property) = assigned(model, row);
    let owned = item.as_ref().map(CostItem::quantity_refs);
    if owned.is_some_and(|own| own.len() > 1) && query.is_empty() {
        notes.push(CostSheetNote::QuantitiesSummed { item: row.item });
    }
    let mut cells = vec![
        row.level.to_string(),
        read(|item| item.identification().map(str::to_owned)).unwrap_or_default(),
        read(|item| item.name().map(str::to_owned)).unwrap_or_default(),
        read(|item| item.description().map(str::to_owned)).unwrap_or_default(),
        unit,
        quantity.map_or_else(String::new, |q| number(q.si / scale)),
        query,
        property,
    ];
    for category in categories {
        let mut sum: Option<f64> = None;
        for part in &row.cost.parts {
            if part.category == *category && !is_sum(model, part.value) {
                let value = CostValue::new(
                    part.value,
                    match model.get(part.value) {
                        Some(entity) => entity,
                        None => continue,
                    },
                );
                // A rate is per SI unit; the table's is per its unit.
                let per_unit = value.unit_basis(model).is_some();
                *sum.get_or_insert(0.0) += part.stated * if per_unit { scale } else { 1.0 };
                let plain = !value.is_composed()
                    && value.applicable_date().is_none()
                    && value.fixed_until_date().is_none()
                    && value.condition().is_none()
                    && value.name().is_none();
                if !plain {
                    notes.push(CostSheetNote::ValueSimplified { value: part.value });
                }
            }
        }
        cells.push(sum.map_or_else(String::new, number));
    }
    cells.push(row.cost.total.map_or_else(String::new, number));
    cells
}

/// How many SI units the row's unit is.
fn scale_of(model: &Model, row: &Row) -> Option<f64> {
    let of_basis = row.cost.parts.iter().find_map(|part| {
        let value = CostValue::new(part.value, model.get(part.value)?);
        let unit = value.unit_basis(model)?.unit?;
        Some(ifc_properties::resolve_unit(model, unit).map_or(1.0, |unit| unit.scale()))
    });
    of_basis.or_else(|| {
        let measure = &row.cost.quantity.as_ref()?.measure;
        Some(ifc_properties::exact_unit(model, measure, None).ok()?.scale)
    })
}

/// The elements a row's quantities come from as a selector, and the quantity.
fn assigned(model: &Model, row: &Row) -> (String, String) {
    let elements = controlled_by(model, row.item);
    let Some(quantity) = row.cost.quantity.as_ref().filter(|_| !elements.is_empty()) else {
        return Default::default();
    };
    let ids: Vec<&str> = elements
        .iter()
        .filter_map(|id| model.get(*id)?.text(0))
        .collect();
    let name = quantity
        .quantities
        .first()
        .and_then(|id| model.get(*id)?.text(0))
        .unwrap_or_default();
    (ids.join(", "), name.to_owned())
}

/// The shortest text that reads back as the number, without the last digits a
/// computation leaves.
fn number(value: f64) -> String {
    let rounded = (value * 1e9).round() / 1e9;
    let value = if (rounded - value).abs() <= value.abs() * 1e-14 {
        rounded
    } else {
        value
    };
    format!("{}", value + 0.0)
}
