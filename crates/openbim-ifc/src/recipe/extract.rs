//! Part of a model as a model of its own.

use std::collections::{BTreeMap, BTreeSet};

use ifc_model::{EntityId, Model};
use ifc_schema::Schema;

use super::{all, declared, links, RecipeError};
use crate::{apply_authoring, AuthorOp, PurgeOptions, RemoveProductOptions};

/// What becomes of the type objects and resources that only removed elements
/// used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Leftovers {
    /// They go too.
    #[default]
    Remove,
    /// They stay, for example to place new elements of the same types.
    Keep,
}

/// What [`extract`] removed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct ExtractReport {
    /// The elements removed, ascending; not their openings, shapes and other
    /// belongings, which went with them.
    pub elements: Vec<EntityId>,
    /// Type objects no element is left of.
    pub types: Vec<EntityId>,
}

/// One storey of a model as a model: see [`split_by_storey`].
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct StoreyModel {
    /// The `IfcBuildingStorey`; it has the same id in `model`.
    pub storey: EntityId,
    /// Its `Name`.
    pub name: Option<String>,
    /// The model.
    pub model: Model,
}

/// The parts of a split model.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct StoreySplit {
    /// One model for each storey, in file order.
    pub storeys: Vec<StoreyModel>,
    /// Elements on no storey, such as those placed on the site. They are in
    /// none of the models.
    pub elsewhere: Vec<EntityId>,
}

/// Every element: a product that is no spatial structure and does not belong
/// to another element as an opening or a port does.
#[must_use]
pub fn elements(model: &Model, schema: &Schema) -> BTreeSet<EntityId> {
    let mut found: BTreeSet<EntityId> = all(model, schema, "IfcProduct").into_iter().collect();
    for class in [
        "IfcSpatialElement",
        "IfcSpatialStructureElement",
        "IfcFeatureElement",
        "IfcPort",
    ] {
        for id in all(model, schema, class) {
            found.remove(&id);
        }
    }
    found
}

/// Remove every element that is not in `keep`.
///
/// The spatial structure, groups and shared definitions stay, and every entity
/// keeps its id. An opening or a port goes with its element. The parts of a
/// kept whole stay unless they are in `without`, and a whole stays while one
/// of its parts does. With [`Leftovers::Remove`], type objects that lose their
/// last element go too, and then what nothing uses any more.
///
/// # Errors
///
/// [`RecipeError::Schema`], and [`RecipeError::Authoring`] when an element
/// cannot be removed.
pub fn extract(
    model: &mut Model,
    keep: &BTreeSet<EntityId>,
    without: &BTreeSet<EntityId>,
    leftovers: Leftovers,
) -> Result<ExtractReport, RecipeError> {
    let schema = declared(model)?;
    let mut kept = keep.clone();
    let parts = links::pairs(
        model,
        schema,
        "IfcRelAggregates",
        "RelatingObject",
        "RelatedObjects",
    );
    // Down from kept wholes, then up from kept parts, each to a fixed point.
    grow(&mut kept, |kept| {
        parts
            .iter()
            .filter(|(_, whole, part)| kept.contains(whole) && !without.contains(part))
            .map(|(_, _, part)| *part)
            .collect()
    });
    grow(&mut kept, |kept| {
        parts
            .iter()
            .filter(|(_, _, part)| kept.contains(part))
            .map(|(_, whole, _)| *whole)
            .collect()
    });
    let removed: Vec<EntityId> = elements(model, schema).difference(&kept).copied().collect();
    remove(model, schema, removed, leftovers)
}

fn grow(kept: &mut BTreeSet<EntityId>, more: impl Fn(&BTreeSet<EntityId>) -> Vec<EntityId>) {
    loop {
        let before = kept.len();
        let found = more(kept);
        kept.extend(found);
        if kept.len() == before {
            return;
        }
    }
}

/// Remove `products` as one step, and the types and resources only they used.
fn remove(
    model: &mut Model,
    schema: &Schema,
    products: Vec<EntityId>,
    leftovers: Leftovers,
) -> Result<ExtractReport, RecipeError> {
    if products.is_empty() {
        return Ok(ExtractReport::default());
    }
    let typed = |model: &Model| -> BTreeMap<EntityId, usize> {
        let mut count = BTreeMap::new();
        for (_, of, _) in links::pairs(
            model,
            schema,
            "IfcRelDefinesByType",
            "RelatingType",
            "RelatedObjects",
        ) {
            *count.entry(of).or_default() += 1;
        }
        count
    };
    let types = typed(model);
    let options = RemoveProductOptions::new().rebase_placements(true);
    let gone: BTreeSet<EntityId> = products.iter().copied().collect();
    let mut left = types.clone();
    for (_, of, object) in links::pairs(
        model,
        schema,
        "IfcRelDefinesByType",
        "RelatingType",
        "RelatedObjects",
    ) {
        if gone.contains(&object) {
            if let Some(count) = left.get_mut(&of) {
                *count -= 1;
            }
        }
    }
    let unused: Vec<EntityId> = left
        .into_iter()
        .filter(|(_, count)| *count == 0 && leftovers == Leftovers::Remove)
        .map(|(id, _)| id)
        .collect();
    let mut ops = vec![AuthorOp::RemoveProducts {
        products: products.clone(),
        options,
    }];
    ops.extend(unused.iter().map(|id| AuthorOp::Remove { entity: *id }));
    if leftovers == Leftovers::Remove {
        ops.push(AuthorOp::Purge(PurgeOptions::new()));
    }
    // Removing creates nothing, so the seed names nothing.
    apply_authoring(model, schema, &ops, 0).map_err(RecipeError::Authoring)?;
    Ok(ExtractReport {
        elements: products,
        types: unused,
    })
}

/// `model` as one model for each storey: its elements, the spaces on it, and
/// the building and site above it.
///
/// An element belongs to the storey that contains it, or that contains its
/// whole, its host or its space. A storey nested in another is a storey of its
/// own. The models share ids and `GlobalId`s with `model`: each shared type,
/// site and building is the same object in all of them, so merging them again
/// by `GlobalId` gives one of each.
///
/// # Errors
///
/// As [`extract`].
pub fn split_by_storey(model: &Model) -> Result<StoreySplit, RecipeError> {
    let schema = declared(model)?;
    let storeys = all(model, schema, "IfcBuildingStorey");
    let is_storey: BTreeSet<EntityId> = storeys.iter().copied().collect();
    let parents = links::parents(model, schema);
    let storey_of = |id: EntityId| {
        let mut at = Some(id);
        // A cycle ends after as many steps as there are links.
        for _ in 0..=parents.len() {
            match at {
                Some(id) if is_storey.contains(&id) => return Some(id),
                Some(id) => at = parents.get(&id).copied(),
                None => return None,
            }
        }
        None
    };
    let elements = elements(model, schema);
    let mut of: BTreeMap<EntityId, EntityId> = BTreeMap::new();
    for id in elements
        .iter()
        .copied()
        .chain(all(model, schema, "IfcSpatialStructureElement"))
    {
        if let Some(storey) = storey_of(id) {
            of.insert(id, storey);
        }
    }
    let elsewhere: Vec<EntityId> = elements
        .iter()
        .filter(|id| !of.contains_key(*id))
        .copied()
        .collect();
    let mut split = Vec::with_capacity(storeys.len());
    for storey in storeys {
        // A storey nested in this one is another model's, its parent this one's.
        let mut above = BTreeSet::new();
        let mut at = parents.get(&storey).copied();
        while let Some(id) = at.filter(|id| above.insert(*id)) {
            at = parents.get(&id).copied();
        }
        let removed: Vec<EntityId> = of
            .iter()
            .filter(|(id, of)| **of != storey && !above.contains(id))
            .map(|(id, _)| *id)
            .chain(elsewhere.iter().copied())
            .collect();
        let mut part = model.clone();
        remove(&mut part, schema, removed, Leftovers::Remove)?;
        let name = links::value(model, schema, storey, "Name")
            .and_then(|name| name.as_text())
            .map(str::to_owned);
        split.push(StoreyModel {
            storey,
            name,
            model: part,
        });
    }
    Ok(StoreySplit {
        storeys: split,
        elsewhere,
    })
}
