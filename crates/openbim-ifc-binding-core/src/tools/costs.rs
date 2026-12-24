//! Costs: `ifc::costing` and `ifc::cost_sheet`.

use ifc::costing::{CostingError, CostingOptions};
use ifc::Model;

use super::args::Args;
use super::{ToolOutcome, ToolReport, ToolValue};
use crate::BindingError;

fn options(args: &mut Args<'_>) -> Result<CostingOptions, BindingError> {
    let mut options = CostingOptions::new();
    options.quantity = args.text("quantity")?;
    options.on = args.text("on")?;
    Ok(options)
}

fn costing_error(error: &CostingError) -> BindingError {
    let detail = error.to_string();
    match error {
        CostingError::Model(_) => BindingError::UnsupportedSchema(detail),
        CostingError::WrongEntity { .. } => BindingError::WrongEntityType(detail),
        CostingError::NeedsDate { .. } => {
            BindingError::InvalidValue(format!("{detail}; give the day as `on`"))
        }
        _ => BindingError::InvalidModel(detail),
    }
}

/// `cost` and `work`.
#[cfg(feature = "costing")]
pub(super) fn work_out(
    model: &Model,
    name: &str,
    args: &mut Args<'_>,
) -> Result<ToolOutcome, BindingError> {
    use ifc::costing::{cost_of, work_of};

    let value = |name: &str, amount| ToolValue {
        name: name.to_owned(),
        entity: None,
        amount,
    };
    let present = |id: ifc::EntityId| match model.get(id) {
        Some(_) => Ok(id),
        None => Err(BindingError::MissingEntity(id.0)),
    };
    let values = if name == "cost" {
        let item = present(Args::required(args.id("item")?, "item")?)?;
        let options = options(args)?;
        args.done()?;
        let cost = cost_of(model, item, &options).map_err(|error| costing_error(&error))?;
        let quantity = cost.quantity.as_ref().map(|quantity| quantity.value);
        let mut values = vec![value("quantity", quantity)];
        values.extend(cost.parts.iter().map(|part| ToolValue {
            name: part.category.clone().unwrap_or_else(|| "value".to_owned()),
            entity: Some(part.value.0),
            amount: part.amount,
        }));
        values.push(value("total", cost.total));
        values
    } else {
        let resource = present(Args::required(args.id("resource")?, "resource")?)?;
        args.done()?;
        let work = work_of(model, resource).map_err(|error| costing_error(&error))?;
        vec![
            value("quantity", Some(work.quantity.value)),
            value("work", Some(work.work)),
            value("usage", Some(work.usage)),
            value("duration", Some(work.duration)),
            value("stated-work", work.stated_work),
        ]
    };
    Ok(ToolOutcome {
        report: ToolReport {
            values,
            ..ToolReport::default()
        },
        files: Vec::new(),
    })
}

/// `export-costs` and `import-costs`.
#[cfg(feature = "cost-sheet")]
pub(super) fn exchange(
    model: &mut Model,
    name: &str,
    args: &mut Args<'_>,
) -> Result<ToolOutcome, BindingError> {
    use ifc::cost_sheet::{export, import, CostSheetError, CostSheetNote, CostSheetOptions};
    use ifc::sheet::{Sheet, SheetFormat};

    use super::{note, ToolFile};
    use crate::table::format_error;

    let refusal = |error: CostSheetError| {
        let detail = error.to_string();
        match error {
            CostSheetError::Costing(error) => costing_error(&error),
            CostSheetError::NoSchedule { .. } => BindingError::WrongEntityType(detail),
            CostSheetError::Authoring(_) => BindingError::Unsupported(detail),
            _ => BindingError::Parse(format!("the table: {detail}")),
        }
    };
    let noted = |notes: &[CostSheetNote]| {
        let notes = notes.iter().map(|own| {
            let (code, entities) = match own {
                CostSheetNote::UnknownColumn { .. } => ("unknown-column", Vec::new()),
                CostSheetNote::TotalDiffers { .. } => ("total-differs", Vec::new()),
                CostSheetNote::WithoutQuantity { elements, .. } => {
                    ("without-quantity", elements.iter().map(|id| id.0).collect())
                }
                CostSheetNote::ValueSimplified { value } => ("value-simplified", vec![value.0]),
                CostSheetNote::QuantitiesSummed { item } => ("quantities-summed", vec![item.0]),
                _ => ("other", Vec::new()),
            };
            note(code, entities, own.to_string())
        });
        notes.collect()
    };
    let formats = [
        ("csv", SheetFormat::Csv),
        ("tsv", SheetFormat::Tsv),
        ("xlsx", SheetFormat::Xlsx),
    ];
    let format = args.choice("format", &formats, false)?;
    if name == "export-costs" {
        let schedule = args.id("schedule")?;
        let options = options(args)?;
        args.done()?;
        let schedule = super::only(model, "IfcCostSchedule", schedule)?;
        let (table, notes) = export(model, schedule, &options).map_err(refusal)?;
        let data = table.write(format).map_err(format_error)?;
        let own = formats.iter().find(|(_, own)| *own == format);
        let extension = own.map_or("csv", |(name, _)| *name);
        return Ok(ToolOutcome {
            report: ToolReport {
                notes: noted(&notes),
                ..ToolReport::default()
            },
            files: vec![ToolFile {
                name: format!("costs.{extension}"),
                data,
            }],
        });
    }
    let title = args.text("name")?.unwrap_or_else(|| "Costs".to_owned());
    let kind = args.text("predefined_type")?;
    let comma = args.flag("decimal_comma")?;
    args.done()?;
    let table = Sheet::read(args.data()?, format).map_err(format_error)?;
    let seed = crate::relations::fresh_seed()?;
    let mut options = CostSheetOptions::new(title, seed).decimal_comma(comma);
    options.predefined_type = kind;
    let made = import(model, &table, &options).map_err(refusal)?;
    Ok(ToolOutcome {
        report: ToolReport {
            applied: true,
            entity: Some(made.schedule.0),
            changes: vec![super::ToolChange {
                what: "cost items added".to_owned(),
                entities: made.items.iter().map(|(_, id)| id.0).collect(),
            }],
            notes: noted(&made.notes),
            ..ToolReport::default()
        },
        files: Vec::new(),
    })
}
