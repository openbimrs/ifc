//! `export-costs` and `import-costs`: the facade's cost tables (#476).
//!
//! What a table or a model could not carry goes to standard error, one line
//! each; the rest is done.

use std::io::Write;

use ifc::cost_sheet::{export, import, CostSheetError, CostSheetNote, CostSheetOptions};
use ifc::costing::{CostingError, CostingOptions};
use ifc::sheet::{Sheet, SheetFormat};

use crate::cli::{ExportCostsArgs, ImportCostsArgs};
use crate::error::{CliError, CliResult, Outcome};
use crate::table::{format_error, format_for};
use crate::{input, output};

/// Run `export-costs`.
pub(crate) fn run_export(args: &ExportCostsArgs, out: &mut impl Write) -> CliResult<Outcome> {
    let to_stdout = args.output.as_os_str() == "-";
    if !to_stdout && !args.force && args.output.exists() {
        return Err(CliError::Usage(format!(
            "{} exists; pass --force to replace it",
            args.output.display()
        )));
    }
    let model = input::read(&args.file, args.input.input_layout)?.model;
    let schedule = match (&args.schedule, model.ids_of_type("IFCCOSTSCHEDULE")) {
        (Some(named), _) => input::find_entity(&model, input::declared_schema(&model)?, named)?,
        (None, [only]) => *only,
        (None, []) => {
            return Err(CliError::MissingEntity(
                "the model has no IfcCostSchedule".to_owned(),
            ))
        }
        (None, several) => {
            let ids: Vec<String> = several.iter().map(|id| format!("#{}", id.0)).collect();
            return Err(CliError::Usage(format!(
                "the model has several cost schedules; name one with --schedule: {}",
                ids.join(", ")
            )));
        }
    };
    let mut options = CostingOptions::new();
    options.quantity.clone_from(&args.quantity);
    options.on.clone_from(&args.on);
    let (table, notes) = export(&model, schedule, &options).map_err(refusal)?;
    let format = format_for(args.to, &args.output).unwrap_or(SheetFormat::Csv);
    let bytes = table
        .write(format)
        .map_err(|error| format_error(&args.output, error))?;
    if to_stdout {
        out.write_all(&bytes)
            .map_err(|error| CliError::stdout(&error))?;
    } else {
        std::fs::write(&args.output, &bytes).map_err(|error| CliError::Io {
            path: args.output.display().to_string(),
            detail: error.to_string(),
        })?;
        let (rows, path) = (table.rows.len(), args.output.display());
        eprintln!("openbim-ifc: {rows} cost items -> {path}");
    }
    report(&notes);
    Ok(Outcome::Clean)
}

/// Run `import-costs`.
pub(crate) fn run_import(args: &ImportCostsArgs, out: &mut impl Write) -> CliResult<Outcome> {
    let destination = output::destination(&args.output, &args.file)?;
    let format = format_for(args.from, &args.table).ok_or_else(|| {
        CliError::Usage(format!(
            "cannot tell the format of {}; name it with --from",
            args.table.display()
        ))
    })?;
    let bytes = std::fs::read(&args.table).map_err(|error| CliError::Io {
        path: args.table.display().to_string(),
        detail: error.to_string(),
    })?;
    let table = Sheet::read(&bytes, format).map_err(|error| format_error(&args.table, error))?;
    let mut loaded = input::read(&args.file, args.input.input_layout)?;
    let name = args.name.clone().unwrap_or_else(|| {
        let stem = args.table.file_stem().unwrap_or_default();
        stem.to_string_lossy().into_owned()
    });
    let seed = ifc::fresh_seed().map_err(|error| CliError::Unsupported(error.to_string()))?;
    let mut options = CostSheetOptions::new(name, seed).decimal_comma(args.decimal_comma);
    options.predefined_type.clone_from(&args.predefined_type);
    let made = import(&mut loaded.model, &table, &options).map_err(refusal)?;
    report(&made.notes);
    let mut text = format!(
        "cost schedule #{} with {} items\n",
        made.schedule.0,
        made.items.len()
    );
    match destination {
        Some(path) => {
            output::write_edited(&loaded.model, &loaded, &path, args.output.in_place)?;
            text += &format!("written to {}\n", path.display());
        }
        None => text += "dry run: nothing written\n",
    }
    out.write_all(text.as_bytes())
        .map_err(|error| CliError::stdout(&error))?;
    Ok(Outcome::Clean)
}

fn report(notes: &[CostSheetNote]) {
    for note in notes {
        eprintln!("openbim-ifc: note: {note}");
    }
}

fn refusal(error: CostSheetError) -> CliError {
    let detail = error.to_string();
    match error {
        CostSheetError::MissingColumn { .. }
        | CostSheetError::DuplicateColumn { .. }
        | CostSheetError::Cell { .. } => CliError::Usage(detail),
        CostSheetError::Query { .. } => CliError::InvalidSelector(detail),
        CostSheetError::NoSchedule { .. } => CliError::WrongEntityType(detail),
        CostSheetError::Costing(CostingError::Model(_)) => CliError::UnsupportedSchema(detail),
        CostSheetError::Costing(CostingError::NeedsDate { .. }) => {
            CliError::Usage(format!("{detail} (--on)"))
        }
        CostSheetError::Costing(_) => CliError::InvalidModel(detail),
        _ => CliError::Unsupported(detail),
    }
}
