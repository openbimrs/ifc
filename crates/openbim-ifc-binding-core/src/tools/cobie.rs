//! COBie 2.4 handover sheets: `ifc::cobie`.

use std::collections::BTreeMap;

use ifc::cobie::{export, CobieOptions, CobiePhase, CobieReason};
use ifc::sheet::SheetFormat;
use ifc::Model;

use super::args::Args;
use super::{note, ToolFile, ToolOutcome, ToolReport};
use crate::table::format_error;
use crate::BindingError;

pub(super) fn run(model: &Model, args: &mut Args<'_>) -> Result<ToolOutcome, BindingError> {
    let csv = args.choice("format", &[("xlsx", false), ("csv", true)], false)?;
    let phases = [
        ("design", CobiePhase::Design),
        ("construction", CobiePhase::Construction),
    ];
    let phase = args.choice("phase", &phases, false)?;
    let mut options = CobieOptions::default();
    for class in args.texts("include")? {
        let before = options.excluded.len();
        options
            .excluded
            .retain(|own| !own.eq_ignore_ascii_case(&class));
        if options.excluded.len() == before {
            return Err(BindingError::InvalidValue(format!(
                "`include`: {class:?} is not left out; these are: {}",
                options.excluded.join(", ")
            )));
        }
    }
    options.attribute_category = args.text("attribute_category")?;
    args.done()?;
    let refused =
        |error: ifc::cobie::CobieError| BindingError::UnsupportedSchema(error.to_string());
    let cobie = export(model, &options).map_err(refused)?;
    let mut notes: Vec<_> = cobie
        .check(phase)
        .into_iter()
        .map(|found| {
            let column = found.column.map(|column| format!(".{column}"));
            let row = found.row.map(|row| format!(", row {row}"));
            let (column, row) = (column.unwrap_or_default(), row.unwrap_or_default());
            let message = format!("{}{column}{row}: {}", found.sheet, found.problem);
            note(found.problem.code(), Vec::new(), message)
        })
        .collect();
    let mut left_out: BTreeMap<CobieReason, Vec<u64>> = BTreeMap::new();
    for own in &cobie.notes {
        left_out.entry(own.reason).or_default().push(own.entity.0);
    }
    for (reason, entities) in left_out {
        notes.push(note("left-out", entities, reason.to_string()));
    }
    let files = if csv {
        let sheets = cobie.sheets.iter().map(|sheet| {
            Ok(ToolFile {
                name: format!("{}.csv", sheet.name),
                data: sheet.table.write(SheetFormat::Csv).map_err(format_error)?,
            })
        });
        sheets.collect::<Result<_, BindingError>>()?
    } else {
        vec![ToolFile {
            name: "cobie.xlsx".to_owned(),
            data: cobie.to_xlsx().map_err(format_error)?,
        }]
    };
    Ok(ToolOutcome {
        report: ToolReport {
            notes,
            ..ToolReport::default()
        },
        files,
    })
}
