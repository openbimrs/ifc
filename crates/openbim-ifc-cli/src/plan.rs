//! `export-plan` and `import-plan`: the facade's schedule exchange (#475).
//!
//! What a plan has no place for is counted on standard error, by the name the
//! source has for it.

use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

use ifc::plan_exchange::{Plan, PlanExchangeError};
use ifc::schedule::time::DateTime;

use crate::cli::{ExportPlanArgs, ImportPlanArgs, PlanFormat};
use crate::error::{CliError, CliResult, Outcome};
use crate::{input, output};

/// Run `export-plan`.
pub(crate) fn run_export(args: &ExportPlanArgs, out: &mut impl Write) -> CliResult<Outcome> {
    let to_stdout = args.output.as_os_str() == "-";
    if !to_stdout && !args.force && args.output.exists() {
        return Err(CliError::Usage(format!(
            "{} exists; pass --force to replace it",
            args.output.display()
        )));
    }
    let model = input::read(&args.file, args.input.input_layout)?.model;
    let schedule = input::only(&model, "IfcWorkSchedule", args.schedule.as_deref())?;
    let plan = Plan::from_model(&model, schedule).map_err(|error| refusal("", error))?;
    let bytes = match args.to {
        PlanFormat::Msproject => plan.to_msproject(),
        PlanFormat::P6 => plan.to_p6(),
    };
    if to_stdout {
        out.write_all(&bytes)
            .map_err(|error| CliError::stdout(&error))?;
    } else {
        std::fs::write(&args.output, &bytes).map_err(|error| CliError::Io {
            path: args.output.display().to_string(),
            detail: error.to_string(),
        })?;
        let (tasks, path) = (plan.tasks.len(), args.output.display());
        eprintln!("openbim-ifc: {tasks} tasks -> {path}");
    }
    report(&plan);
    Ok(Outcome::Clean)
}

/// Run `import-plan`.
pub(crate) fn run_import(args: &ImportPlanArgs, out: &mut impl Write) -> CliResult<Outcome> {
    let destination = output::destination(&args.output, &args.file)?;
    let shown = args.plan.display().to_string();
    let bytes = std::fs::read(&args.plan).map_err(|error| CliError::Io {
        path: shown.clone(),
        detail: error.to_string(),
    })?;
    let plan = match Plan::from_msproject(&bytes) {
        Err(PlanExchangeError::WrongDocument { .. }) => Plan::from_p6(&bytes),
        read => read,
    }
    .map_err(|error| refusal(&shown, error))?;
    let mut loaded = input::read(&args.file, args.input.input_layout)?;
    let created = match &args.created {
        Some(created) => created.clone(),
        None => now()?,
    };
    let seed = ifc::fresh_seed().map_err(|error| CliError::Unsupported(error.to_string()))?;
    let made = plan
        .add_to_model(&mut loaded.model, &created, seed)
        .map_err(|error| refusal(&shown, error))?;
    report(&plan);
    let mut text = format!(
        "work schedule #{} with {} tasks, {} links and {} calendars\n",
        made.schedule.0,
        made.tasks.len(),
        plan.links.len(),
        made.calendars.len()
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

fn now() -> CliResult<String> {
    let clock = SystemTime::now().duration_since(UNIX_EPOCH).ok();
    clock
        .and_then(|since| i64::try_from(since.as_secs()).ok())
        .and_then(DateTime::from_time_stamp)
        .map(|now| now.to_string())
        .ok_or_else(|| CliError::Usage("the clock is off; pass --created".to_owned()))
}

fn report(plan: &Plan) {
    for (what, count) in &plan.not_carried {
        eprintln!("openbim-ifc: note: not carried over: {what} ({count})");
    }
}

fn refusal(path: &str, error: PlanExchangeError) -> CliError {
    let detail = error.to_string();
    match error {
        PlanExchangeError::Schema { .. } => CliError::UnsupportedSchema(detail),
        PlanExchangeError::NoSchedule { .. } => CliError::WrongEntityType(detail),
        PlanExchangeError::Authoring(_) => CliError::Unsupported(detail),
        _ if path.is_empty() => CliError::InvalidModel(detail),
        _ => CliError::Parse {
            path: path.to_owned(),
            detail,
        },
    }
}
