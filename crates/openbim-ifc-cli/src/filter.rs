//! `--include` and `--exclude`: which products a command works on.

use std::collections::BTreeSet;

use ifc::recipe::Leftovers;
use ifc::selector::{Selector, SelectorIndex};
use ifc::{EntityId, Model, Schema};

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

    /// The selectors of `patch extract`.
    pub(crate) fn of(include: &[String], exclude: &[String]) -> CliResult<Self> {
        Self::new(&FilterArgs {
            include: include.to_vec(),
            exclude: exclude.to_vec(),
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
/// transaction, and return what went.
///
/// The spatial structure stays, and with [`Leftovers::Keep`] unused types and
/// shared definitions do too. An opening goes
/// or stays with its host and a port with its element. A whole stays while one
/// of its parts does, and the parts of a kept whole stay with it unless they
/// are excluded themselves.
pub(crate) fn reduce(
    leftovers: Leftovers,

    model: &mut Model,
    schema: &Schema,
    filter: &Filter,
) -> CliResult<ifc::recipe::ExtractReport> {
    let kept = filter.apply(model, schema, || ifc::recipe::elements(model, schema))?;
    let excluded = if filter.exclude.is_empty() {
        BTreeSet::new()
    } else {
        let all = Filter {
            include: filter.exclude.clone(),
            exclude: Vec::new(),
        };
        all.apply(model, schema, BTreeSet::new)?
    };
    ifc::recipe::extract(model, &kept, &excluded, leftovers)
        .map_err(|error| CliError::Unsupported(format!("the filter cannot be applied: {error}")))
}
