//! When an appended entity is one the target holds already (#479): equal
//! by value (a unit, context, owner history, material or style the
//! options reuse), or the holder of the values a `UNIQUE` clause makes an
//! identity of.
//!
//! An append asks this for every resource it reaches, so the candidates of
//! a type are not compared one by one: [`Candidates`] buckets them by a hash
//! of what equality needs, and only a bucket's members are compared in full
//! (#599).

use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};

use ifc_model::{Entity, EntityId, Value};
use ifc_schema::Schema;

use super::append::Source;
use super::kinds::unique_keys;
use super::plan::Planner;
use super::{release, AppendOptions};

/// The owner history chain, reused with `owner_history`.
const OWNER_CHAIN: &[&str] = &[
    "IfcOwnerHistory",
    "IfcPerson",
    "IfcOrganization",
    "IfcPersonAndOrganization",
    "IfcApplication",
    "IfcActorRole",
    "IfcAddress",
];

const UNITS: &[&str] = &[
    "IfcNamedUnit",
    "IfcDerivedUnit",
    "IfcDerivedUnitElement",
    "IfcMonetaryUnit",
    "IfcDimensionalExponents",
    "IfcMeasureWithUnit",
];

const MATERIALS: &[&str] = &[
    "IfcMaterialDefinition",
    "IfcMaterial",
    "IfcMaterialLayer",
    "IfcMaterialLayerSet",
    "IfcMaterialList",
    "IfcMaterialProfile",
    "IfcMaterialProfileSet",
    "IfcMaterialConstituent",
    "IfcMaterialConstituentSet",
];

const STYLES: &[&str] = &[
    "IfcPresentationStyle",
    "IfcPresentationStyleAssignment",
    "IfcColourSpecification",
];

/// The names of a `UNIQUE` clause with the class that declares it.
type Clause = (String, Vec<String>);

/// The target's entities an append may reuse, by the hash of their values;
/// each bucket in the order a scan would meet them, so the entity picked is
/// the one a scan picks. Built per type and clause on the first question.
///
/// Valid while the target does not change, which holds for the closure of an
/// append: it is complete before the first entity is copied.
#[derive(Default)]
pub(super) struct Candidates {
    by_value: HashMap<String, HashMap<u64, Vec<EntityId>>>,
    by_key: HashMap<Clause, HashMap<u64, Vec<EntityId>>>,
}

/// Hash `value` so that values [`Planner::equal_values`] calls equal hash
/// alike. References hash alike whatever they name: the entities behind them
/// are compared in full.
fn hash_value(value: &Value, state: &mut DefaultHasher) {
    // An integer equals a real of its value; 0.0 equals -0.0.
    let number = |number: f64, state: &mut DefaultHasher| {
        let number = if number == 0.0 { 0.0 } else { number };
        (0_u8, number.to_bits()).hash(state);
    };
    match value {
        #[allow(clippy::cast_precision_loss)]
        Value::Integer(integer) => number(*integer as f64, state),
        Value::Real(real) => number(*real, state),
        Value::Ref(_) => 1_u8.hash(state),
        Value::List(items) => {
            (2_u8, items.len()).hash(state);
            for item in items {
                hash_value(item, state);
            }
        }
        Value::Typed { type_name, value } => {
            (3_u8, type_name.to_ascii_uppercase()).hash(state);
            hash_value(value, state);
        }
        Value::Enum(constant) => (4_u8, constant.to_ascii_uppercase()).hash(state),
        Value::Text(text) => (5_u8, text).hash(state),
        Value::Binary(binary) => (6_u8, binary).hash(state),
        Value::Bool(value) => (7_u8, value).hash(state),
        Value::Null => 8_u8.hash(state),
        Value::Derived => 9_u8.hash(state),
        Value::LogicalUnknown => 10_u8.hash(state),
    }
}

fn hash_values<'v>(values: impl IntoIterator<Item = &'v Value>) -> u64 {
    let mut state = DefaultHasher::new();
    for value in values {
        hash_value(value, &mut state);
    }
    state.finish()
}

/// The set values of the attributes `names` of `entity`; `None` when one is
/// unset, which a `UNIQUE` clause does not compare.
fn key_of(schema: &Schema, entity: &Entity, names: &[String]) -> Option<Vec<Value>> {
    let layout = schema.attributes(&entity.type_name);
    names
        .iter()
        .map(|name| {
            let slot = layout
                .iter()
                .position(|a| a.name.eq_ignore_ascii_case(name))?;
            entity
                .attributes
                .get(slot)
                .filter(|value| !matches!(value, Value::Null | Value::Derived))
                .cloned()
        })
        .collect()
}

impl Planner<'_, '_> {
    /// Whether `type_name` is a resource the options reuse.
    pub(super) fn reusable(
        &self,
        source: &Source<'_>,
        options: &AppendOptions,
        type_name: &str,
    ) -> bool {
        let any = |classes: &[&str]| classes.iter().any(|c| source.schema.is_a(type_name, c));
        let reuse = options.reuse;
        (reuse.units && any(UNITS))
            || (reuse.contexts && source.schema.is_a(type_name, "IfcRepresentationContext"))
            || (reuse.owner_history && any(OWNER_CHAIN))
            || (reuse.materials && any(MATERIALS))
            || (reuse.styles && any(STYLES))
    }

    /// A target entity equal to source entity `id`, when the two releases
    /// lay its type out alike.
    pub(super) fn find_equal(
        &self,
        source: &Source<'_>,
        reused: &BTreeMap<EntityId, EntityId>,
        candidates: &mut Candidates,
        id: EntityId,
    ) -> Option<EntityId> {
        let entity = source.get(id)?;
        if !release::same_layout(source.schema, self.schema, &entity.type_name) {
            return None;
        }
        let upper = entity.type_name.to_ascii_uppercase();
        let wanted = hash_values(&entity.attributes);
        let buckets = candidates
            .by_value
            .entry(upper)
            .or_insert_with_key(|upper| {
                let mut buckets: HashMap<u64, Vec<EntityId>> = HashMap::new();
                for candidate in self.view.ids_of_type(upper) {
                    if let Some(found) = self.view.get(candidate) {
                        let hash = hash_values(&found.attributes);
                        buckets.entry(hash).or_default().push(candidate);
                    }
                }
                buckets
            });
        buckets.get(&wanted)?.iter().copied().find(|candidate| {
            let mut memo = BTreeMap::new();
            self.equal(source, reused, &mut memo, id, *candidate)
        })
    }

    /// The target entity holding the values of a `UNIQUE` clause source
    /// entity `id` holds (an `IfcApplication`'s identifier, an
    /// `IfcPropertyEnumeration`'s name).
    pub(super) fn find_by_key(
        &self,
        source: &Source<'_>,
        reused: &BTreeMap<EntityId, EntityId>,
        candidates: &mut Candidates,
        id: EntityId,
    ) -> Option<EntityId> {
        let entity = source.get(id)?;
        for clause in unique_keys(source.schema, &entity.type_name) {
            let names = clause.1.clone();
            let Some(wanted) = key_of(source.schema, entity, &names) else {
                continue;
            };
            let buckets = candidates
                .by_key
                .entry(clause)
                .or_insert_with_key(|clause| self.key_buckets(clause));
            let holder = buckets
                .get(&hash_values(&wanted))
                .into_iter()
                .flatten()
                .copied()
                .find(|candidate| {
                    let held = self
                        .view
                        .get(*candidate)
                        .and_then(|found| key_of(self.schema, found, &names));
                    let mut memo = BTreeMap::new();
                    held.is_some_and(|held| {
                        wanted
                            .iter()
                            .zip(&held)
                            .all(|(a, b)| self.equal_values(source, reused, &mut memo, a, b))
                    })
                });
            if holder.is_some() {
                return holder;
            }
        }
        None
    }

    /// The target's entities that hold a value for every attribute of the
    /// `UNIQUE` clause, by the hash of those values.
    fn key_buckets(&self, (declaring, names): &Clause) -> HashMap<u64, Vec<EntityId>> {
        let mut buckets: HashMap<u64, Vec<EntityId>> = HashMap::new();
        for (type_name, _) in self.view.base().type_histogram() {
            if !self.schema.is_a(type_name, declaring) {
                continue;
            }
            for candidate in self.view.ids_of_type(type_name) {
                let held = self
                    .view
                    .get(candidate)
                    .and_then(|found| key_of(self.schema, found, names));
                if let Some(held) = held {
                    buckets
                        .entry(hash_values(&held))
                        .or_default()
                        .push(candidate);
                }
            }
        }
        buckets
    }

    /// Whether source entity `s` and target entity `t` are equal by value.
    pub(super) fn equal(
        &self,
        source: &Source<'_>,
        reused: &BTreeMap<EntityId, EntityId>,
        memo: &mut BTreeMap<(EntityId, EntityId), bool>,
        s: EntityId,
        t: EntityId,
    ) -> bool {
        if reused.get(&s) == Some(&t) {
            return true;
        }
        if let Some(known) = memo.get(&(s, t)) {
            return *known;
        }
        // Assumed equal while compared, so a cycle closes.
        memo.insert((s, t), true);
        let equal = match (source.get(s), self.view.get(t)) {
            (Some(a), Some(b)) => {
                a.type_name.eq_ignore_ascii_case(&b.type_name)
                    && a.attributes.len() == b.attributes.len()
                    && a.attributes
                        .iter()
                        .zip(&b.attributes)
                        .all(|(x, y)| self.equal_values(source, reused, memo, x, y))
            }
            _ => false,
        };
        memo.insert((s, t), equal);
        equal
    }

    pub(super) fn equal_values(
        &self,
        source: &Source<'_>,
        reused: &BTreeMap<EntityId, EntityId>,
        memo: &mut BTreeMap<(EntityId, EntityId), bool>,
        a: &Value,
        b: &Value,
    ) -> bool {
        match (a, b) {
            (Value::Ref(x), Value::Ref(y)) => self.equal(source, reused, memo, *x, *y),
            (Value::List(xs), Value::List(ys)) => {
                xs.len() == ys.len()
                    && xs
                        .iter()
                        .zip(ys)
                        .all(|(x, y)| self.equal_values(source, reused, memo, x, y))
            }
            (
                Value::Typed {
                    type_name: n,
                    value: x,
                },
                Value::Typed {
                    type_name: m,
                    value: y,
                },
            ) => n.eq_ignore_ascii_case(m) && self.equal_values(source, reused, memo, x, y),
            (Value::Enum(x), Value::Enum(y)) => x.eq_ignore_ascii_case(y),
            #[allow(clippy::cast_precision_loss)]
            (Value::Real(x), Value::Integer(y)) | (Value::Integer(y), Value::Real(x)) => {
                *x == *y as f64
            }
            _ => a == b,
        }
    }
}
