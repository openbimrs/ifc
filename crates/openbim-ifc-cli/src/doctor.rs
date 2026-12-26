//! `doctor`: the facade's diagnoses (#734) on files.
//!
//! Each file is examined on its own and compared with the reference. A run
//! with findings exits 1. `--fix` applies one fix to the one file examined and
//! writes the result to a new file; nothing is fixed without being asked for.

use std::io::Write;
use std::path::Path;

use ifc::doctor::{Diagnosis, Fix, Survey};

use crate::cli::{DoctorArgs, OutputArgs, TextFormat};
use crate::error::{CliError, CliResult, Outcome};
use crate::input::{self, Loaded};
use crate::json::Json;
use crate::{output, patch};

/// One examined file.
struct Examined {
    loaded: Loaded,
    survey: Survey,
    found: Vec<Diagnosis>,
}

/// Run `doctor`.
pub(crate) fn run(args: &DoctorArgs, out: &mut impl Write) -> CliResult<Outcome> {
    let (reference, files) = match (&args.reference, &args.files[..]) {
        (Some(reference), files) => (Some(reference.as_path()), files),
        (None, [_]) => (None, &args.files[..]),
        (None, files) => (Some(files[0].as_path()), &files[1..]),
    };
    if args.fix.is_some() && files.len() != 1 {
        return Err(CliError::Usage(
            "--fix takes one file to fix, after the reference".to_owned(),
        ));
    }
    let measure = |path: &Path| {
        let loaded = input::read(path, args.input.input_layout)?;
        let survey = Survey::of(&loaded.model).map_err(patch::refusal)?;
        Ok::<_, CliError>((loaded, survey))
    };
    let reference = reference.map(measure).transpose()?;
    let mut examined = Vec::with_capacity(files.len());
    for file in files {
        let (loaded, survey) = measure(file)?;
        let mut found = survey.examine();
        if let Some((_, reference)) = &reference {
            // On the reference's far-off coordinates is where it belongs.
            if !reference.examine().is_empty() {
                found.retain(|own| own.problem.code() != "far-from-origin");
            }
            found.extend(survey.compare(reference));
        }
        examined.push(Examined {
            loaded,
            survey,
            found,
        });
    }
    let mut written = None;
    if let (Some(wanted), Some(path), [one]) = (&args.fix, &args.output, &mut examined[..]) {
        let fix = chosen(&one.found, wanted)?;
        let destination = output::destination(
            &OutputArgs {
                output: Some(path.clone()),
                in_place: false,
                dry_run: false,
                force: args.force,
            },
            path,
        )?;
        fix.apply(&mut one.loaded.model).map_err(patch::refusal)?;
        if let Some(path) = destination {
            output::write_edited(&one.loaded.model, &one.loaded, &path, false)?;
            written = Some((fix, path.display().to_string()));
        }
    }
    let text = match args.format {
        TextFormat::Human => human(&examined, written.as_ref()),
        TextFormat::Json => json(&examined, written.as_ref()),
    };
    out.write_all(text.as_bytes())
        .map_err(|error| CliError::stdout(&error))?;
    let clean = written.is_some() || examined.iter().all(|file| file.found.is_empty());
    Ok(if clean {
        Outcome::Clean
    } else {
        Outcome::Findings
    })
}

/// The fix `wanted` names: `PROBLEM`, or `PROBLEM:FIX`.
fn chosen(found: &[Diagnosis], wanted: &str) -> CliResult<Fix> {
    let (problem, fix) = match wanted.split_once(':') {
        Some((problem, fix)) => (problem, Some(fix)),
        None => (wanted, None),
    };
    let diagnosis = found
        .iter()
        .find(|diagnosis| diagnosis.problem.code() == problem)
        .ok_or_else(|| CliError::Usage(format!("--fix: the file has no problem {problem:?}")))?;
    let named = fix.unwrap_or_default();
    match (&diagnosis.fixes[..], fix) {
        ([], _) => Err(CliError::Unsupported(format!(
            "there is no recipe for {problem}"
        ))),
        ([only], None) => Ok(*only),
        (several, None) => {
            let names: Vec<String> = several
                .iter()
                .map(|fix| format!("{problem}:{}", fix.code()))
                .collect();
            Err(CliError::Usage(format!(
                "--fix: several fixes fit; choose {}",
                names.join(" or ")
            )))
        }
        (several, Some(name)) => several
            .iter()
            .find(|fix| fix.code() == named)
            .copied()
            .ok_or_else(|| CliError::Usage(format!("--fix: {name:?} does not fit {problem}"))),
    }
}

fn human(examined: &[Examined], written: Option<&(Fix, String)>) -> String {
    let mut text = String::new();
    for file in examined {
        let path = &file.loaded.path;
        for diagnosis in &file.found {
            let problem = &diagnosis.problem;
            text += &format!("{path}: [{}] {problem}\n", problem.code());
            for fix in &diagnosis.fixes {
                let sure = if diagnosis.certain {
                    "fix"
                } else {
                    "possible fix"
                };
                text += &format!("  {sure} {}: {fix}\n", fix.code());
            }
            if diagnosis.fixes.is_empty() {
                text += "  no recipe for this\n";
            }
        }
        if file.found.is_empty() {
            text += &format!("{path}: nothing found\n");
        }
        for unread in &file.survey.unread {
            text += &format!("{path}: not compared, cannot be read: {unread}\n");
        }
        if !file.survey.unresolved.is_empty() {
            let count = file.survey.unresolved.len();
            text += &format!("{path}: {count} placement(s) cannot be read and were left out\n");
        }
        if file.survey.extent.is_none() && !file.survey.unplaced.is_empty() {
            text += &format!(
                "{path}: position not compared, every object is placed on its storey's origin\n"
            );
        }
    }
    if let Some((fix, path)) = written {
        text += &format!("fixed ({}); written to {path}\n", fix.code());
    }
    text
}

fn json(examined: &[Examined], written: Option<&(Fix, String)>) -> String {
    let files = examined.iter().map(|file| {
        let found = file.found.iter().map(|diagnosis| {
            let fixes = diagnosis.fixes.iter().map(|fix| {
                Json::object([
                    ("fix", Json::str(fix.code())),
                    ("text", Json::str(fix.to_string())),
                ])
            });
            Json::object([
                ("problem", Json::str(diagnosis.problem.code())),
                ("text", Json::str(diagnosis.problem.to_string())),
                ("entities", patch::entities(&diagnosis.entities)),
                ("certain", Json::Bool(diagnosis.certain)),
                ("fixes", Json::Array(fixes.collect())),
            ])
        });
        let unread = file.survey.unread.iter().map(|e| Json::str(e.to_string()));
        Json::object([
            ("file", Json::str(&file.loaded.path)),
            ("diagnoses", Json::Array(found.collect())),
            ("unread", Json::Array(unread.collect())),
            ("unresolved", patch::entities(&file.survey.unresolved)),
            ("unplaced", patch::entities(&file.survey.unplaced)),
        ])
    });
    Json::object([
        ("files", Json::Array(files.collect())),
        ("fixed", Json::opt_str(written.map(|(fix, _)| fix.code()))),
        (
            "written",
            Json::opt_str(written.map(|(_, path)| path.clone())),
        ),
    ])
    .pretty()
}
