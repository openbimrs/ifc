//! Changes to a whole model: `ifc::recipe`.

use std::collections::BTreeSet;

use ifc::recipe::{
    elements, extract, merge, migrate, move_model, regenerate_global_ids,
    reset_absolute_coordinates, reset_context_origin, split_by_storey, GlobalIdScope, KeepOnReset,
    Leftovers, MigrationFinding, MigrationLoss, ModelMove, RecipeError,
};
use ifc::selector::{Selector, SelectorIndex};
use ifc::{Codec, EntityId, GlobalIdMode, Model, SchemaVersion, StepCodec};

use super::args::Args;
use super::{note, ToolChange, ToolFile, ToolNote, ToolOutcome, ToolReport};
use crate::selector::{parse_error, selector_error};
use crate::BindingError;

pub(super) fn refusal(error: RecipeError) -> BindingError {
    let detail = error.to_string();
    match error {
        RecipeError::Schema { token } => BindingError::UnsupportedSchema(token),
        RecipeError::NotFinite { .. } => BindingError::InvalidValue(detail),
        RecipeError::Unsupported { .. } => BindingError::Unsupported(detail),
        _ => BindingError::InvalidModel(detail),
    }
}

/// The changes that changed something.
fn changed(changes: impl IntoIterator<Item = (&'static str, Vec<EntityId>)>) -> ToolOutcome {
    let changes = changes.into_iter().filter(|(_, ids)| !ids.is_empty());
    let changes: Vec<ToolChange> = changes
        .map(|(what, ids)| ToolChange {
            what: what.to_owned(),
            entities: ids.iter().map(|id| id.0).collect(),
        })
        .collect();
    ToolOutcome {
        report: ToolReport {
            applied: !changes.is_empty(),
            changes,
            ..ToolReport::default()
        },
        files: Vec::new(),
    }
}

pub(super) fn run(
    model: &mut Model,
    name: &str,
    args: &mut Args<'_>,
) -> Result<ToolOutcome, BindingError> {
    match name {
        "global-ids" => {
            let scope = if args.flag("all")? {
                GlobalIdScope::All
            } else {
                GlobalIdScope::Unusable
            };
            args.done()?;
            let seed = crate::relations::fresh_seed()?;
            let changes = regenerate_global_ids(model, scope, seed).map_err(refusal)?;
            let ids = changes.iter().map(|change| change.entity).collect();
            Ok(changed([("GlobalIds replaced", ids)]))
        }
        "move" => {
            let by = args.point("by")?.unwrap_or_default();
            let turn = args.number("turn")?.unwrap_or_default();
            args.done()?;
            moved(model, &ModelMove::by(by).turned(turn.to_radians()))
        }
        "origin" => {
            let at = Args::required(args.point("at")?, "at")?;
            args.done()?;
            moved(model, &ModelMove::origin_at(at))
        }
        "context-origin" => {
            let choices = [
                ("numbers", KeepOnReset::Numbers),
                ("positions", KeepOnReset::Positions),
            ];
            let keep = args.choice("keep", &choices, true)?;
            args.done()?;
            let report = reset_context_origin(model, keep).map_err(refusal)?;
            let contexts = report.contexts.iter().map(|(id, _)| *id).collect();
            let mut outcome = changed([
                ("contexts reset", contexts),
                ("placements changed", report.placements),
                ("products placed", report.placed),
                ("true north turned", report.true_north),
            ]);
            outcome.report.notes = unresolved(&report.unresolved);
            Ok(outcome)
        }
        "absolute-coordinates" => {
            let beyond = args.number("beyond")?.unwrap_or(10_000.0);
            args.done()?;
            let report = reset_absolute_coordinates(model, beyond).map_err(refusal)?;
            let ids = report.reset.iter().map(|(id, _)| *id).collect();
            let mut outcome = changed([("shapes brought near their placement", ids)]);
            let left = report.left.iter();
            outcome.report.notes = left
                .map(|(id, reason)| note("left-as-it-is", vec![id.0], reason.to_string()))
                .collect();
            Ok(outcome)
        }
        "migrate" => {
            let choices = [
                ("ifc2x3", SchemaVersion::Ifc2x3),
                ("ifc4", SchemaVersion::Ifc4),
                ("ifc4x3", SchemaVersion::Ifc4x3),
            ];
            let to = args.choice("to", &choices, true)?;
            args.done()?;
            let report = migrate(model, to).map_err(refusal)?;
            Ok(ToolOutcome {
                report: ToolReport {
                    applied: report.from != report.to,
                    notes: report.findings.iter().map(finding).collect(),
                    ..ToolReport::default()
                },
                files: Vec::new(),
            })
        }
        "extract" => {
            let include = args.texts("include")?;
            let exclude = args.texts("exclude")?;
            args.done()?;
            if include.is_empty() && exclude.is_empty() {
                return Err(BindingError::InvalidValue(
                    "give `include` or `exclude`: without them nothing would change".into(),
                ));
            }
            let schema = declared(model)?;
            let index = SelectorIndex::new(model, schema);
            let chosen = |queries: &[String]| {
                let mut found = BTreeSet::new();
                for query in queries {
                    let selector = Selector::parse(query).map_err(parse_error)?;
                    found.extend(index.select(&selector).map_err(selector_error)?);
                }
                Ok::<_, BindingError>(found)
            };
            let without = chosen(&exclude)?;
            let keep = if include.is_empty() {
                elements(model, schema)
            } else {
                chosen(&include)?
            };
            drop(index);
            let keep = keep.difference(&without).copied().collect();
            let report = extract(model, &keep, &without, Leftovers::Remove).map_err(refusal)?;
            Ok(changed([
                ("elements removed", report.elements),
                ("types removed", report.types),
            ]))
        }
        "merge" => {
            let mode = if args.flag("separate")? {
                GlobalIdMode::RegenerateColliding
            } else {
                GlobalIdMode::Merge
            };
            args.done()?;
            let other = args.other().ok_or_else(|| {
                BindingError::InvalidValue("this tool joins another model; none is given".into())
            })?;
            let seed = crate::relations::fresh_seed()?;
            let report = merge(model, other, mode, seed).map_err(refusal)?;
            let copied = report.copied.iter().map(|copied| copied.copy).collect();
            Ok(changed([
                ("entities added", copied),
                ("contexts added", report.contexts),
                ("units added", report.units),
                ("GlobalIds replaced", report.regenerated),
            ]))
        }
        _ => {
            args.done()?;
            split(model)
        }
    }
}

fn declared(model: &Model) -> Result<&'static ifc::Schema, BindingError> {
    let token = model.header().schema_token().unwrap_or_default();
    SchemaVersion::from_header_token(token)
        .and_then(|version| ifc::schema::for_version(version).ok())
        .ok_or_else(|| BindingError::UnsupportedSchema(token.to_owned()))
}

fn moved(model: &mut Model, how: &ModelMove) -> Result<ToolOutcome, BindingError> {
    let report = move_model(model, how).map_err(refusal)?;
    let mut outcome = changed([
        ("placements changed", report.placements),
        ("products placed", report.placed),
        ("map conversions changed", report.operations),
        ("true north turned", report.true_north),
    ]);
    outcome.report.notes = unresolved(&report.unresolved);
    Ok(outcome)
}

fn unresolved(products: &[EntityId]) -> Vec<ToolNote> {
    let ids: Vec<u64> = products.iter().map(|id| id.0).collect();
    let message = "their placement cannot be read, so whether they moved is not known";
    let found = (!ids.is_empty()).then(|| note("unreadable-placement", ids, message));
    found.into_iter().collect()
}

fn finding(finding: &MigrationFinding) -> ToolNote {
    let code = match finding.loss {
        MigrationLoss::Retyped { .. } => "retyped",
        MigrationLoss::Dropped { .. } => "dropped",
        MigrationLoss::AttributeLost { .. } => "attribute-lost",
        MigrationLoss::ValueLost { .. } => "value-lost",
        MigrationLoss::Assumed { .. } => "assumed",
        _ => "other",
    };
    note(code, vec![finding.entity.0], finding.to_string())
}

fn split(model: &Model) -> Result<ToolOutcome, BindingError> {
    let split = split_by_storey(model).map_err(refusal)?;
    let mut files = Vec::with_capacity(split.storeys.len());
    for (index, part) in split.storeys.iter().enumerate() {
        let mut name = format!("{:02}", index + 1);
        // What every file system takes.
        let own = part.name.as_deref().unwrap_or_default().chars();
        let own: String = own
            .map(|c| if c.is_alphanumeric() { c } else { '-' })
            .collect();
        let own = own.trim_matches('-');
        if !own.is_empty() {
            name = format!("{name}-{own}");
        }
        let data = StepCodec
            .write_bytes(&part.model)
            .map_err(|error| BindingError::Write(error.to_string()))?;
        files.push(ToolFile {
            name: format!("{name}.ifc"),
            data,
        });
    }
    let elsewhere: Vec<u64> = split.elsewhere.iter().map(|id| id.0).collect();
    let mut report = ToolReport::default();
    if !elsewhere.is_empty() {
        let message = "they are on no storey and in no file";
        report.notes.push(note("on-no-storey", elsewhere, message));
    }
    Ok(ToolOutcome { report, files })
}
