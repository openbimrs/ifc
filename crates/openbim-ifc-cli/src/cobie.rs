//! `export-cobie`: the facade's COBie 2.4 tables (#477).
//!
//! The report goes to standard error, or as JSON to standard output: what the
//! rules of the format's checker find, grouped by column, and what the model
//! states and no sheet has. An incomplete handover is still written; `--strict`
//! makes findings fail the run.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use ifc::cobie::{export, Cobie, CobieFinding, CobieOptions, CobiePhase, CobieReason};
use ifc::sheet::SheetFormat;

use crate::cli::{ExportCobieArgs, Phase, TextFormat};
use crate::error::{CliError, CliResult, Outcome};
use crate::input;
use crate::json::Json;
use crate::table::format_error;

/// Run `export-cobie`.
pub(crate) fn run(args: &ExportCobieArgs, out: &mut impl Write) -> CliResult<Outcome> {
    let output = &args.output;
    if !args.force && output.exists() {
        return Err(CliError::Usage(format!(
            "{} exists; pass --force to replace it",
            output.display()
        )));
    }
    let mut options = CobieOptions::default();
    for class in &args.include {
        let before = options.excluded.len();
        options
            .excluded
            .retain(|own| !own.eq_ignore_ascii_case(class));
        if options.excluded.len() == before {
            return Err(CliError::Usage(format!(
                "--include {class}: only these are left out: {}",
                options.excluded.join(", ")
            )));
        }
    }
    options
        .attribute_category
        .clone_from(&args.attribute_category);
    let model = input::read(&args.file, args.input.input_layout)?.model;
    let cobie =
        export(&model, &options).map_err(|error| CliError::UnsupportedSchema(error.to_string()))?;
    write(&cobie, output)?;
    let found = cobie.check(match args.phase {
        Phase::Design => CobiePhase::Design,
        Phase::Construction => CobiePhase::Construction,
    });
    let mut left_out: BTreeMap<CobieReason, usize> = BTreeMap::new();
    for note in &cobie.notes {
        *left_out.entry(note.reason).or_default() += 1;
    }
    match args.format {
        TextFormat::Human => human(&cobie, &found, &left_out, output),
        TextFormat::Json => {
            let text = json(&cobie, &found, &left_out);
            out.write_all(text.as_bytes())
                .map_err(|error| CliError::stdout(&error))?;
        }
    }
    Ok(if args.strict && !found.is_empty() {
        Outcome::Findings
    } else {
        Outcome::Clean
    })
}

/// One workbook for a name that ends in `.xlsx`, else a directory with a CSV
/// file for each sheet.
fn write(cobie: &Cobie, output: &Path) -> CliResult<()> {
    let failed = |path: &Path, error: &std::io::Error| CliError::Io {
        path: path.display().to_string(),
        detail: error.to_string(),
    };
    let extension = output.extension().unwrap_or_default();
    if extension.eq_ignore_ascii_case("xlsx") {
        let bytes = cobie
            .to_xlsx()
            .map_err(|error| format_error(output, error))?;
        return std::fs::write(output, bytes).map_err(|error| failed(output, &error));
    }
    std::fs::create_dir_all(output).map_err(|error| failed(output, &error))?;
    for sheet in &cobie.sheets {
        let path = output.join(format!("{}.csv", sheet.name));
        let bytes = sheet
            .table
            .write(SheetFormat::Csv)
            .map_err(|error| format_error(&path, error))?;
        std::fs::write(&path, bytes).map_err(|error| failed(&path, &error))?;
    }
    Ok(())
}

fn human(
    cobie: &Cobie,
    found: &[CobieFinding],
    left_out: &BTreeMap<CobieReason, usize>,
    output: &Path,
) {
    let counts: Vec<String> = cobie
        .sheets
        .iter()
        .filter(|sheet| !sheet.table.rows.is_empty())
        .map(|sheet| format!("{} {}", sheet.name, sheet.table.rows.len()))
        .collect();
    let path = output.display();
    eprintln!("openbim-ifc: {} -> {path}", counts.join(", "));
    // A column that lacks a value lacks it on most rows: one line for it.
    let mut groups: Vec<(&CobieFinding, usize)> = Vec::new();
    for finding in found {
        let same = groups.iter_mut().find(|(first, _)| {
            (first.sheet, first.column, first.problem.code())
                == (finding.sheet, finding.column, finding.problem.code())
        });
        match same {
            Some((_, count)) => *count += 1,
            None => groups.push((finding, 1)),
        }
    }
    for (first, count) in groups {
        let (sheet, problem) = (first.sheet, &first.problem);
        let place = first
            .column
            .map_or(sheet.to_owned(), |column| format!("{sheet}.{column}"));
        match first.row {
            Some(row) if count > 1 => {
                eprintln!(
                    "openbim-ifc: {place}: {problem} (row {row} and {} more)",
                    count - 1
                );
            }
            Some(row) => eprintln!("openbim-ifc: {place}: {problem} (row {row})"),
            None => eprintln!("openbim-ifc: {place}: {problem}"),
        }
    }
    for (reason, count) in left_out {
        eprintln!("openbim-ifc: note: left out: {reason} ({count})");
    }
}

fn json(cobie: &Cobie, found: &[CobieFinding], left_out: &BTreeMap<CobieReason, usize>) -> String {
    let number = |number: usize| Json::uint(number as u64);
    let sheets = cobie.sheets.iter().map(|sheet| {
        Json::object([
            ("sheet", Json::str(sheet.name)),
            ("rows", number(sheet.table.rows.len())),
        ])
    });
    let findings = found.iter().map(|finding| {
        Json::object([
            ("sheet", Json::str(finding.sheet)),
            ("row", finding.row.map_or(Json::Null, number)),
            ("column", finding.column.map_or(Json::Null, Json::str)),
            ("problem", Json::str(finding.problem.code())),
            ("text", Json::str(finding.problem.to_string())),
        ])
    });
    let notes = left_out.iter().map(|(reason, count)| {
        Json::object([
            ("text", Json::str(reason.to_string())),
            ("count", number(*count)),
        ])
    });
    Json::object([
        ("sheets", Json::Array(sheets.collect())),
        ("findings", Json::Array(findings.collect())),
        ("left_out", Json::Array(notes.collect())),
    ])
    .pretty()
}
