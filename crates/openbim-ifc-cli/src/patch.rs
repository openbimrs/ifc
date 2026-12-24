//! `patch`: the facade's recipes (#471) on a file.
//!
//! Each recipe does all of its work or refuses and nothing is written. The
//! report lists what changed; `--dry-run` reports and writes nothing.

use std::io::Write;

use ifc::recipe::{
    move_model, regenerate_global_ids, reset_context_origin, GlobalIdScope, KeepOnReset, ModelMove,
    MoveReport, RecipeError,
};
use ifc::{AuthorOp, EntityId, Model, PurgeOptions};

use crate::cli::{Keep, PatchArgs, PatchCommon, Recipe, TextFormat};
use crate::error::{CliError, CliResult, Outcome};
use crate::json::Json;
use crate::{input, output};

/// What a recipe did: one line per kind of change, with the entities.
type Changes = Vec<(&'static str, Vec<EntityId>)>;

/// Run `patch`.
pub(crate) fn run(args: &PatchArgs, out: &mut impl Write) -> CliResult<Outcome> {
    match &args.recipe {
        Recipe::Purge {
            common,
            owner_history,
        } => apply("purge", common, out, |model| purge(model, *owner_history)),
        Recipe::GlobalIds { common, all } => apply("global-ids", common, out, |model| {
            let scope = if *all {
                GlobalIdScope::All
            } else {
                GlobalIdScope::Unusable
            };
            let seed =
                ifc::fresh_seed().map_err(|error| CliError::Unsupported(error.to_string()))?;
            let changes = regenerate_global_ids(model, scope, seed).map_err(refusal)?;
            let entities = changes.iter().map(|change| change.entity).collect();
            Ok(vec![("GlobalIds replaced", entities)])
        }),
        Recipe::Move { common, by, turn } => apply("move", common, out, |model| {
            moved(model, &ModelMove::by(*by).turned(turn.to_radians()))
        }),
        Recipe::Origin { common, at } => apply("origin", common, out, |model| {
            moved(model, &ModelMove::origin_at(*at))
        }),
        Recipe::ContextOrigin { common, keep } => apply("context-origin", common, out, |model| {
            let keep = match keep {
                Keep::Numbers => KeepOnReset::Numbers,
                Keep::Positions => KeepOnReset::Positions,
            };
            let report = reset_context_origin(model, keep).map_err(refusal)?;
            Ok(vec![
                (
                    "contexts reset",
                    report.contexts.iter().map(|(id, _)| *id).collect(),
                ),
                ("placements changed", report.placements),
                ("products placed", report.placed),
                ("true north turned", report.true_north),
                ("products with an unreadable placement", report.unresolved),
            ])
        }),
    }
}

fn purge(model: &mut Model, owner_history: bool) -> CliResult<Changes> {
    let schema = input::declared_schema(model)?;
    let options = PurgeOptions::new().include_owner_history(owner_history);
    // A purge creates nothing, so the seed names nothing.
    let outcome = ifc::apply_authoring(model, schema, &[AuthorOp::Purge(options)], 0)
        .map_err(|error| CliError::Unsupported(error.to_string()))?;
    Ok(vec![("entities removed", outcome.removed)])
}

fn moved(model: &mut Model, how: &ModelMove) -> CliResult<Changes> {
    let MoveReport {
        placements,
        placed,
        operations,
        true_north,
        unresolved,
        ..
    } = move_model(model, how).map_err(refusal)?;
    Ok(vec![
        ("placements changed", placements),
        ("products placed", placed),
        ("map conversions changed", operations),
        ("true north turned", true_north),
        ("products with an unreadable placement", unresolved),
    ])
}

fn refusal(error: RecipeError) -> CliError {
    let detail = error.to_string();
    match error {
        RecipeError::Schema { .. } => CliError::UnsupportedSchema(detail),
        RecipeError::Unsupported { .. } => CliError::Unsupported(detail),
        RecipeError::NotFinite { .. } => CliError::Usage(detail),
        _ => CliError::InvalidModel(detail),
    }
}

/// Read, change, write and report.
fn apply(
    recipe: &'static str,
    common: &PatchCommon,
    out: &mut impl Write,
    change: impl FnOnce(&mut Model) -> CliResult<Changes>,
) -> CliResult<Outcome> {
    let destination = output::destination(&common.output, &common.file)?;
    let mut loaded = input::read(&common.file, common.input.input_layout)?;
    let changes = change(&mut loaded.model)?;
    if let Some(path) = &destination {
        output::write_edited(&loaded.model, &loaded, path, common.output.in_place)?;
    }
    let written = destination.map(|path| path.display().to_string());
    let text = match common.format {
        TextFormat::Human => human(recipe, &changes, written.as_deref()),
        TextFormat::Json => {
            let of =
                |ids: &[EntityId]| Json::Array(ids.iter().map(|id| Json::uint(id.0)).collect());
            let changes = changes
                .iter()
                .map(|(what, ids)| (what.replace(' ', "_").to_ascii_lowercase(), of(ids)));
            Json::object([
                ("recipe", Json::str(recipe)),
                ("file", Json::str(&loaded.path)),
                ("written", Json::opt_str(written)),
                ("changes", Json::object(changes)),
            ])
            .pretty()
        }
    };
    out.write_all(text.as_bytes())
        .map_err(|error| CliError::stdout(&error))?;
    Ok(Outcome::Clean)
}

fn human(recipe: &str, changes: &Changes, written: Option<&str>) -> String {
    let mut text = String::new();
    for (what, ids) in changes.iter().filter(|(_, ids)| !ids.is_empty()) {
        text += &format!("{recipe}: {} {what}\n", ids.len());
    }
    if text.is_empty() {
        text = format!("{recipe}: nothing to change\n");
    }
    match written {
        Some(path) => text + &format!("written to {path}\n"),
        None => text + "dry run: nothing written\n",
    }
}
