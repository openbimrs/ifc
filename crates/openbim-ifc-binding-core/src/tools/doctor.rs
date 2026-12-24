//! What is wrong with a valid model: `ifc::doctor`.

use ifc::doctor::Survey;
use ifc::recipe::RecipeError;
use ifc::Model;

use super::args::Args;
use super::{ToolChange, ToolNote, ToolOutcome, ToolReport};
use crate::BindingError;

fn refusal(error: RecipeError) -> BindingError {
    match error {
        RecipeError::Schema { token } => BindingError::UnsupportedSchema(token),
        other => BindingError::InvalidModel(other.to_string()),
    }
}

pub(super) fn run(model: &mut Model, args: &mut Args<'_>) -> Result<ToolOutcome, BindingError> {
    let wanted = args.text("fix")?;
    args.done()?;
    let survey = Survey::of(model).map_err(refusal)?;
    let mut found = survey.examine();
    if let Some(reference) = args.other() {
        let reference = Survey::of(reference).map_err(refusal)?;
        // On the reference's far-off coordinates is where it belongs.
        if !reference.examine().is_empty() {
            found.retain(|own| own.problem.code() != "far-from-origin");
        }
        found.extend(survey.compare(&reference));
    }
    let mut report = ToolReport::default();
    for diagnosis in &found {
        let code = diagnosis.problem.code();
        let fixes = diagnosis.fixes.iter();
        report.notes.push(ToolNote {
            code: code.to_owned(),
            entities: diagnosis.entities.iter().map(|id| id.0).collect(),
            message: diagnosis.problem.to_string(),
            fixes: fixes.map(|fix| format!("{code}:{}", fix.code())).collect(),
        });
    }
    if let Some(wanted) = wanted {
        let all = found.iter().flat_map(|diagnosis| {
            let code = diagnosis.problem.code();
            let fixes = diagnosis.fixes.iter();
            fixes.map(move |fix| (format!("{code}:{}", fix.code()), fix))
        });
        let mut own = all.filter(|(name, _)| *name == wanted);
        let Some((name, fix)) = own.next() else {
            return Err(BindingError::InvalidValue(format!(
                "no fix {wanted:?}; `fixes` of each note names those there are"
            )));
        };
        fix.apply(model).map_err(refusal)?;
        report.applied = true;
        report.changes.push(ToolChange {
            what: format!("fixed: {name}"),
            entities: Vec::new(),
        });
    }
    Ok(ToolOutcome {
        report,
        files: Vec::new(),
    })
}
