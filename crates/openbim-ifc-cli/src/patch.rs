//! `patch`: the facade's recipes (#471) on a file.
//!
//! Each recipe does all of its work or refuses and nothing is written. The
//! report lists what changed; `--dry-run` reports and writes nothing.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use ifc::recipe::{
    merge, migrate, move_model, regenerate_global_ids, reset_absolute_coordinates,
    reset_context_origin, split_by_storey, GlobalIdScope, KeepOnReset, Leftovers, MigrationFinding,
    MigrationLoss, ModelMove, MoveReport, RecipeError,
};
use ifc::{AuthorOp, EntityId, GlobalIdMode, Model, PurgeOptions, SchemaVersion};

use crate::cli::{Keep, PatchArgs, PatchCommon, Recipe, Release, TextFormat};
use crate::error::{CliError, CliResult, Outcome};
use crate::filter::{self, Filter};
use crate::input::Loaded;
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
        Recipe::Extract {
            common,
            include,
            exclude,
        } => {
            let filter = Filter::of(include, exclude)?;
            apply("extract", common, out, |model| {
                let schema = input::declared_schema(model)?;
                let report = filter::reduce(Leftovers::Remove, model, schema, &filter)?;
                Ok(vec![
                    ("elements removed", report.elements),
                    ("types removed", report.types),
                ])
            })
        }
        Recipe::Merge {
            common,
            with,
            separate,
        } => apply("merge", common, out, |model| {
            joined(model, common, with, *separate)
        }),
        Recipe::AbsoluteCoordinates { common, beyond } => {
            apply("absolute-coordinates", common, out, |model| {
                let report = reset_absolute_coordinates(model, *beyond).map_err(refusal)?;
                for (product, reason) in &report.left {
                    eprintln!("openbim-ifc: note: #{} left as it is: {reason}", product.0);
                }
                Ok(vec![
                    (
                        "shapes brought near their placement",
                        report.reset.iter().map(|(id, _)| *id).collect(),
                    ),
                    (
                        "far shapes left as they are",
                        report.left.iter().map(|(id, _)| *id).collect(),
                    ),
                ])
            })
        }
        Recipe::Migrate { common, to } => apply("migrate", common, out, |model| {
            let to = match to {
                Release::Ifc2x3 => SchemaVersion::Ifc2x3,
                Release::Ifc4 => SchemaVersion::Ifc4,
                Release::Ifc4x3 => SchemaVersion::Ifc4x3,
            };
            let report = migrate(model, to).map_err(refusal)?;
            Ok(migrated(&report.findings))
        }),
        Recipe::Split {
            file,
            output,
            dry_run,
            force,
            format,
            input,
        } => {
            let loaded = input::read(file, input.input_layout)?;
            split(&loaded, output, (*dry_run, *force), *format, out)
        }
    }
}

/// The findings of a migration by kind. Each goes to standard error in words,
/// the same words once with the number of entities.
fn migrated(findings: &[MigrationFinding]) -> Changes {
    let kind = |finding: &MigrationFinding| match finding.loss {
        MigrationLoss::Dropped { .. } => 0,
        MigrationLoss::Retyped { .. } => 1,
        MigrationLoss::Assumed { .. } => 3,
        _ => 2,
    };
    let mut changes: Changes = vec![
        ("entities left out", Vec::new()),
        ("entities of another type", Vec::new()),
        ("attributes left out", Vec::new()),
        ("values assumed", Vec::new()),
    ];
    let mut words: BTreeMap<String, usize> = BTreeMap::new();
    for finding in findings {
        changes[kind(finding)].1.push(finding.entity);
        let text = finding.to_string();
        let without_id = text.split_once(' ').map_or(&*text, |(_, rest)| rest);
        *words.entry(without_id.to_owned()).or_default() += 1;
    }
    for (text, count) in words {
        eprintln!("openbim-ifc: note: {text} ({count})");
    }
    changes
}

/// Join every model of `with`, in order.
fn joined(
    model: &mut Model,
    common: &PatchCommon,
    with: &[PathBuf],
    separate: bool,
) -> CliResult<Changes> {
    let mode = if separate {
        GlobalIdMode::RegenerateColliding
    } else {
        GlobalIdMode::Merge
    };
    let mut changes: Changes = vec![
        ("entities added", Vec::new()),
        ("contexts added", Vec::new()),
        ("units added", Vec::new()),
        ("GlobalIds replaced", Vec::new()),
    ];
    for path in with {
        let source = input::read(path, common.input.input_layout)?;
        let seed = ifc::fresh_seed().map_err(|error| CliError::Unsupported(error.to_string()))?;
        let report = merge(model, &source.model, mode, seed).map_err(|error| {
            let named = format!("{}: {error}", path.display());
            match error {
                RecipeError::Schema { .. } => CliError::UnsupportedSchema(named),
                RecipeError::Unit { .. } | RecipeError::Georeferencing(_) => {
                    CliError::InvalidModel(named)
                }
                _ => CliError::Unsupported(named),
            }
        })?;
        changes[0].1.extend(report.copied.iter().map(|c| c.copy));
        changes[1].1.extend(report.contexts);
        changes[2].1.extend(report.units);
        changes[3].1.extend(report.regenerated);
    }
    Ok(changes)
}

/// Write one file for each storey: the input's name, the storey's position
/// and its name.
fn split(
    loaded: &Loaded,
    directory: &Path,
    (dry_run, force): (bool, bool),
    format: TextFormat,
    out: &mut impl Write,
) -> CliResult<Outcome> {
    let split = split_by_storey(&loaded.model).map_err(refusal)?;
    let stem = Path::new(&loaded.path).file_stem().map_or_else(
        || "model".into(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    let files: Vec<PathBuf> = split
        .storeys
        .iter()
        .enumerate()
        .map(|(index, part)| {
            let name = part.name.as_deref().map(file_name).unwrap_or_default();
            directory.join(format!("{stem}-{:02}{name}.ifc", index + 1))
        })
        .collect();
    if !dry_run {
        if let Some(file) = files.iter().find(|file| !force && file.exists()) {
            return Err(CliError::Usage(format!(
                "{} exists; pass --force to replace it",
                file.display()
            )));
        }
        std::fs::create_dir_all(directory).map_err(|error| CliError::Io {
            path: directory.display().to_string(),
            detail: error.to_string(),
        })?;
        for (part, file) in split.storeys.iter().zip(&files) {
            output::write_edited(&part.model, loaded, file, false)?;
        }
    }
    let text = match format {
        TextFormat::Human => {
            let mut text = String::new();
            for (part, file) in split.storeys.iter().zip(&files) {
                let name = part.name.as_deref().unwrap_or("(no name)");
                text += &format!("#{} {name}: {}\n", part.storey.0, file.display());
            }
            if !split.elsewhere.is_empty() {
                text += &format!(
                    "{} element(s) on no storey left out\n",
                    split.elsewhere.len()
                );
            }
            if dry_run {
                text += "dry run: nothing written\n";
            }
            text
        }
        TextFormat::Json => {
            let storeys = split.storeys.iter().zip(&files).map(|(part, file)| {
                Json::object([
                    ("storey", Json::uint(part.storey.0)),
                    ("name", Json::opt_str(part.name.as_deref())),
                    ("file", Json::str(file.display().to_string())),
                ])
            });
            Json::object([
                ("recipe", Json::str("split")),
                ("file", Json::str(&loaded.path)),
                ("written", Json::Bool(!dry_run)),
                ("storeys", Json::Array(storeys.collect())),
                ("elsewhere", entities(&split.elsewhere)),
            ])
            .pretty()
        }
    };
    out.write_all(text.as_bytes())
        .map_err(|error| CliError::stdout(&error))?;
    Ok(Outcome::Clean)
}

/// `-name` with everything but letters, digits, `.`, `_` and `-` as `_`.
fn file_name(name: &str) -> String {
    let safe = |c: char| {
        if c.is_alphanumeric() || "._-".contains(c) {
            c
        } else {
            '_'
        }
    };
    format!("-{}", name.trim().chars().map(safe).collect::<String>())
}

pub(crate) fn entities(ids: &[EntityId]) -> Json {
    Json::Array(ids.iter().map(|id| Json::uint(id.0)).collect())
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

pub(crate) fn refusal(error: RecipeError) -> CliError {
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
            let changes = changes
                .iter()
                .map(|(what, ids)| (what.replace(' ', "_").to_ascii_lowercase(), entities(ids)));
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
