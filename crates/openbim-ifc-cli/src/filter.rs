//! `--include` and `--exclude`: which products a command works on.

use std::collections::BTreeSet;

use ifc::selector::{Selector, SelectorIndex};
use ifc::{AuthorOp, EntityId, Model, RemoveProductOptions, Schema};

use crate::cli::FilterArgs;
use crate::error::{CliError, CliResult};
use crate::select::selector_error;

/// The selectors, parsed before anything is read.
pub(crate) struct Filter {
    include: Vec<(String, Selector)>,
    exclude: Vec<(String, Selector)>,
}

impl Filter {
    /// Parse the options.
    pub(crate) fn new(args: &FilterArgs) -> CliResult<Self> {
        let parse = |queries: &[String]| {
            queries
                .iter()
                .map(|query| match Selector::parse(query) {
                    Ok(selector) => Ok((query.clone(), selector)),
                    Err(error) => Err(CliError::InvalidSelector(format!("{query:?}: {error}"))),
                })
                .collect::<CliResult<Vec<_>>>()
        };
        Ok(Self {
            include: parse(&args.include)?,
            exclude: parse(&args.exclude)?,
        })
    }

    /// Whether neither option is given.
    pub(crate) fn is_empty(&self) -> bool {
        self.include.is_empty() && self.exclude.is_empty()
    }

    /// What some `--include` selects, or `all` without one, less what some
    /// `--exclude` selects.
    pub(crate) fn apply(
        &self,
        model: &Model,
        schema: &Schema,
        all: impl FnOnce() -> BTreeSet<EntityId>,
    ) -> CliResult<BTreeSet<EntityId>> {
        if self.is_empty() {
            return Ok(all());
        }
        let index = SelectorIndex::new(model, schema);
        let union = |selectors: &[(String, Selector)]| {
            let mut found = BTreeSet::new();
            for (query, selector) in selectors {
                found.extend(
                    index
                        .select(selector)
                        .map_err(|error| selector_error(query, error))?,
                );
            }
            Ok::<_, CliError>(found)
        };
        let mut chosen = if self.include.is_empty() {
            all()
        } else {
            union(&self.include)?
        };
        for id in union(&self.exclude)? {
            chosen.remove(&id);
        }
        Ok(chosen)
    }
}

/// Remove every element the filter does not keep from `model`, as one checked
/// transaction, and return how many.
///
/// The spatial structure, types and shared definitions stay. An opening goes
/// or stays with its host and a port with its element. A whole stays while one
/// of its parts does, and the parts of a kept whole stay with it unless they
/// are excluded themselves.
pub(crate) fn reduce(model: &mut Model, schema: &Schema, filter: &Filter) -> CliResult<usize> {
    let of = |model: &Model, class: &str| -> BTreeSet<EntityId> {
        model
            .iter()
            .filter(|(_, entity)| schema.is_a(&entity.type_name, class))
            .map(|(id, _)| id)
            .collect()
    };
    let mut elements = of(model, "IfcProduct");
    for structure in [
        "IfcSpatialElement",
        "IfcSpatialStructureElement",
        "IfcFeatureElement",
        "IfcPort",
    ] {
        for id in of(model, structure) {
            elements.remove(&id);
        }
    }
    let mut kept = filter.apply(model, schema, || elements.clone())?;
    let parts = parts(model, schema);
    let excluded = if filter.exclude.is_empty() {
        BTreeSet::new()
    } else {
        let all = Filter {
            include: filter.exclude.clone(),
            exclude: Vec::new(),
        };
        all.apply(model, schema, BTreeSet::new)?
    };
    // Down from kept wholes, then up from kept parts, each to a fixed point.
    loop {
        let before = kept.len();
        for (whole, part) in &parts {
            if kept.contains(whole) && !excluded.contains(part) {
                kept.insert(*part);
            }
        }
        if kept.len() == before {
            break;
        }
    }
    loop {
        let before = kept.len();
        for (whole, part) in &parts {
            if kept.contains(part) {
                kept.insert(*whole);
            }
        }
        if kept.len() == before {
            break;
        }
    }
    let products: Vec<EntityId> = elements.difference(&kept).copied().collect();
    if products.is_empty() {
        return Ok(0);
    }
    let removed = products.len();
    let options = RemoveProductOptions::new().rebase_placements(true);
    let ops = [AuthorOp::RemoveProducts { products, options }];
    // Removal creates nothing, so the seed names nothing.
    ifc::apply_authoring(model, schema, &ops, 0)
        .map_err(|error| CliError::Unsupported(format!("the filter cannot be applied: {error}")))?;
    Ok(removed)
}

/// `(whole, part)` of every aggregation.
fn parts(model: &Model, schema: &Schema) -> Vec<(EntityId, EntityId)> {
    let names = schema.attribute_names("IfcRelAggregates");
    let slot = |name: &str| names.iter().position(|n| n.eq_ignore_ascii_case(name));
    let (Some(whole), Some(related)) = (slot("RelatingObject"), slot("RelatedObjects")) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for (_, relation) in model.of_type("IFCRELAGGREGATES") {
        let Some(whole) = relation.reference(whole) else {
            continue;
        };
        if let Some(value) = relation.attribute(related) {
            value.for_each_ref(&mut |part| found.push((whole, part)));
        }
    }
    found
}
