//! Shapes written in absolute coordinates.

mod rules;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ifc_geometry::authoring::local_placement;
use ifc_geometry::transform::Transform;
use ifc_geometry::{products_world_transforms, units};
use ifc_model::{Entity, EntityId, Model, ReverseIndex, Transaction, Value};
use ifc_schema::Schema;

use super::links::{ends, value};
use super::{all, declared, frames, slot, RecipeError};

/// What [`reset_absolute_coordinates`] changed.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct AbsoluteReport {
    /// Products whose shape was far from their placement, with the offset
    /// that went from the shape into a placement, metres.
    pub reset: Vec<(EntityId, [f64; 3])>,
    /// Products whose shape is far away and was left as it is.
    pub left: Vec<(EntityId, AbsoluteReason)>,
}

/// Why a shape was left as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum AbsoluteReason {
    /// Something in it has a form this recipe does not move.
    Form {
        /// The entity.
        entity: EntityId,
    },
    /// A part of it belongs to something else as well, which would move.
    Shared {
        /// The part.
        entity: EntityId,
    },
    /// The coordinates are in a profile or a mapped shape, which other
    /// coordinates are relative to.
    Inside {
        /// The profile or the map.
        entity: EntityId,
    },
}

impl fmt::Display for AbsoluteReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Form { entity } => write!(f, "#{} has a form that is not moved", entity.0),
            Self::Shared { entity } => write!(f, "#{} belongs to something else too", entity.0),
            Self::Inside { entity } => {
                write!(f, "the coordinates are inside #{}", entity.0)
            }
        }
    }
}

/// Move far-off coordinates out of the shapes and into the placements.
///
/// Some programs write every shape in the coordinates of the map, with
/// placements at 0, 0, 0. Viewers that calculate with 32 bits then show it
/// torn. This takes the shape of every product whose middle is more than
/// `beyond` metres from its placement, subtracts a round offset from it, and
/// gives the product a placement by that offset relative to the one it had.
/// Every point stays where it is. A point other things use as well is copied,
/// and the old one can be left without a user; a purge removes those.
///
/// The model as a whole is then still far from its origin:
/// [`move_model`](super::move_model) with
/// [`ModelMove::origin_at`](super::ModelMove::origin_at) changes that.
///
/// # Errors
///
/// [`RecipeError::Schema`]; [`RecipeError::NotFinite`] for a `beyond` that is
/// not a positive number; [`RecipeError::Geometry`] for a project without a
/// usable length unit; [`RecipeError::NotMoved`].
pub fn reset_absolute_coordinates(
    model: &mut Model,
    beyond: f64,
) -> Result<AbsoluteReport, RecipeError> {
    let schema = declared(model)?;
    if !beyond.is_finite() || beyond <= 0.0 {
        return Err(RecipeError::NotFinite { what: "limit" });
    }
    let units = units::resolve(model)?;
    let metre = 1.0 / units.length_to_metres;
    let reader = Shapes::new(model, schema, beyond * metre);
    let mut report = AbsoluteReport::default();
    let mut edits = Transaction::new(model);
    let mut moved: BTreeMap<EntityId, Transform> = BTreeMap::new();
    for group in reader.groups() {
        let Some(offset) = group.offset(reader.limit, metre) else {
            if let Some(entity) = reader.far_inside(&group) {
                let reason = AbsoluteReason::Inside { entity };
                report
                    .left
                    .extend(group.products.iter().map(|id| (*id, reason)));
            }
            continue;
        };
        if let Some(reason) = reader.obstacle(&group) {
            report
                .left
                .extend(group.products.iter().map(|id| (*id, reason)));
            continue;
        }
        reader.shift(&mut edits, &group, offset)?;
        for &product in &group.products {
            let placement = Transform::translation(offset);
            let axes = frames::axis_placement(&mut edits, &placement)?;
            let old = ends(model, schema, product, "ObjectPlacement");
            let new = local_placement(&mut edits, old.first().copied(), axes);
            if let Some(slot) = slot(schema, "IfcProduct", "ObjectPlacement") {
                edits.set_attribute(product, slot, Value::Ref(new));
            }
            moved.insert(product, placement.to_metres(&units));
            report
                .reset
                .push((product, offset.map(|value| value * units.length_to_metres)));
        }
    }
    if moved.is_empty() {
        return Ok(report);
    }
    // Every other product stays, those placed relative to a moved one too.
    let products = all(model, schema, "IfcProduct");
    let before: Vec<_> = products_world_transforms(model, &units, products.iter().copied())
        .into_iter()
        .map(|(id, at)| (id, at.ok()))
        .collect();
    let (_, inverse) = edits
        .commit_reversible(model)
        .map_err(RecipeError::Conflicts)?;
    let after = products_world_transforms(model, &units, products);
    let strays: Vec<EntityId> = before
        .iter()
        .zip(after)
        .filter(|((id, before), (_, after))| {
            let expected = match (before, moved.get(id)) {
                (Some(before), Some(by)) => before.compose(by),
                (Some(before), None) => *before,
                // A product without a placement was at the origin.
                (None, Some(by)) => *by,
                (None, None) => return false,
            };
            !after
                .as_ref()
                .is_ok_and(|after| frames::same(&expected, after))
        })
        .map(|((id, _), _)| *id)
        .collect();
    if strays.is_empty() {
        return Ok(report);
    }
    frames::undo(model, inverse);
    Err(RecipeError::NotMoved { products: strays })
}

/// Products whose shapes have points in common, and all that is in them.
#[derive(Debug, Default)]
struct Group {
    products: Vec<EntityId>,
    /// The representations and everything below that is in the coordinates of
    /// the product.
    parts: BTreeSet<EntityId>,
    /// Those of them that hold coordinates.
    points: BTreeSet<EntityId>,
    /// Swept solids without a position: they are at 0, 0, 0.
    unplaced: Vec<EntityId>,
    /// Profiles and maps, with coordinates of their own.
    inside: BTreeSet<EntityId>,
    /// The first part of a form that is not known.
    unknown: Option<EntityId>,
    low: [f64; 3],
    high: [f64; 3],
    flat: bool,
}

impl Group {
    /// The offset to take out, whole metres; `None` when the shape is near.
    /// `metre` is a metre in file units.
    fn offset(&self, limit: f64, metre: f64) -> Option<[f64; 3]> {
        if self.points.is_empty() {
            return None;
        }
        let middle = [0, 1, 2].map(|axis| f64::midpoint(self.low[axis], self.high[axis]));
        let mut offset = middle.map(|value| {
            if value.abs() > limit {
                (value / metre).round() * metre
            } else {
                0.0
            }
        });
        if self.flat {
            // Plane coordinates have no height to take it from.
            offset[2] = 0.0;
        }
        (offset != [0.0; 3]).then_some(offset)
    }
}

struct Shapes<'m> {
    model: &'m Model,
    schema: &'static Schema,
    referrers: &'m ReverseIndex,
    /// In file units.
    limit: f64,
}

impl<'m> Shapes<'m> {
    fn new(model: &'m Model, schema: &'static Schema, limit: f64) -> Self {
        Self {
            model,
            schema,
            referrers: model.reverse_index(),
            limit,
        }
    }

    fn is_a(&self, id: EntityId, class: &str) -> bool {
        self.model
            .get(id)
            .is_some_and(|entity| self.schema.accepts_type(class, &entity.type_name))
    }

    /// Every product with a shape, those that share parts of it together.
    fn groups(&self) -> Vec<Group> {
        let mut roots: BTreeMap<EntityId, Vec<EntityId>> = BTreeMap::new();
        for product in all(self.model, self.schema, "IfcProduct") {
            for shape in ends(self.model, self.schema, product, "Representation") {
                let own = roots.entry(product).or_default();
                own.extend(ends(self.model, self.schema, shape, "Representations"));
            }
        }
        for aspect in all(self.model, self.schema, "IfcShapeAspect") {
            let of = "PartOfProductDefinitionShape";
            for shape in ends(self.model, self.schema, aspect, of) {
                for user in self.referrers.referrers(shape) {
                    if let Some(own) = roots.get_mut(&user.from) {
                        let shapes = "ShapeRepresentations";
                        own.extend(ends(self.model, self.schema, aspect, shapes));
                    }
                }
            }
        }
        self.add_connections(&mut roots);

        let mut groups: Vec<Option<Group>> = Vec::new();
        // The group of each part that is in one.
        let mut owner: BTreeMap<EntityId, usize> = BTreeMap::new();
        for (product, roots) in roots {
            let mut group = self.walk(roots);
            group.products.push(product);
            // A point at the origin that everything uses ties nothing.
            let ties: BTreeSet<usize> = group
                .parts
                .iter()
                .filter(|id| !self.is_place(**id))
                .filter_map(|id| owner.get(id).copied())
                .collect();
            let index = groups.len();
            for tie in ties {
                if let Some(other) = groups[tie].take() {
                    join(&mut group, other);
                }
            }
            for part in &group.parts {
                if !self.is_place(*part) {
                    owner.insert(*part, index);
                }
            }
            groups.push(Some(group));
        }
        let mut groups: Vec<Group> = groups.into_iter().flatten().collect();
        for group in &mut groups {
            group.products.sort_unstable();
        }
        groups
    }

    /// The geometry of a connection is in the coordinates of its elements.
    fn add_connections(&self, roots: &mut BTreeMap<EntityId, Vec<EntityId>>) {
        for class in ["IfcRelSpaceBoundary", "IfcRelConnectsElements"] {
            for relation in all(self.model, self.schema, class) {
                let get = |id, name: &str| ends(self.model, self.schema, id, name);
                for geometry in get(relation, "ConnectionGeometry") {
                    for (sides, what) in [
                        (["RelatingSpace", "RelatingElement"], "Relating"),
                        (["RelatedBuildingElement", "RelatedElement"], "Related"),
                    ] {
                        let element = sides.iter().flat_map(|side| get(relation, side)).next();
                        let Some(own) = element.and_then(|element| roots.get_mut(&element)) else {
                            continue;
                        };
                        for kind in ["Surface", "Curve", "Point", "Volume"] {
                            let side = format!("{kind}On{what}Element");
                            own.extend(get(geometry, &side));
                        }
                    }
                }
            }
        }
    }

    /// Everything below `roots` that is in the same coordinates.
    fn walk(&self, roots: Vec<EntityId>) -> Group {
        let mut group = Group {
            low: [f64::INFINITY; 3],
            high: [f64::NEG_INFINITY; 3],
            ..Group::default()
        };
        let mut open = roots;
        while let Some(id) = open.pop() {
            if !group.parts.insert(id) {
                continue;
            }
            let Some(entity) = self.model.get(id) else {
                continue;
            };
            if let Some(points) = coordinates(entity) {
                group.points.insert(id);
                for point in points {
                    group.flat |= point.len() < 3;
                    for axis in 0..3 {
                        let value = point.get(axis).copied().unwrap_or(0.0);
                        group.low[axis] = group.low[axis].min(value);
                        group.high[axis] = group.high[axis].max(value);
                    }
                }
                continue;
            }
            let mut known = false;
            for (class, follow, inside) in rules::RULES {
                if !self.schema.accepts_type(class, &entity.type_name) {
                    continue;
                }
                known = true;
                for name in *follow {
                    let below = ends(self.model, self.schema, id, name);
                    let (class, position) = rules::OPTIONAL_POSITION;
                    if below.is_empty() && *name == position && self.is_a(id, class) {
                        group.unplaced.push(id);
                        for axis in 0..3 {
                            group.low[axis] = group.low[axis].min(0.0);
                            group.high[axis] = group.high[axis].max(0.0);
                        }
                    }
                    open.extend(below);
                }
                for name in *inside {
                    group.inside.extend(ends(self.model, self.schema, id, name));
                }
            }
            if !known {
                group.unknown.get_or_insert(id);
            }
        }
        group
    }

    /// Points and placements: a shared one is copied, not moved.
    fn is_place(&self, id: EntityId) -> bool {
        rules::PLACES.iter().any(|class| self.is_a(id, class))
    }

    /// The profile or map in a near shape that holds far coordinates.
    fn far_inside(&self, group: &Group) -> Option<EntityId> {
        group.inside.iter().copied().find(|inside| {
            let mut open = vec![*inside];
            let mut seen = BTreeSet::new();
            while let Some(id) = open.pop() {
                // A mapped shape names its context, which is no part of it.
                if !seen.insert(id) || self.is_a(id, "IfcRepresentationContext") {
                    continue;
                }
                let Some(entity) = self.model.get(id) else {
                    continue;
                };
                let far = |points: Vec<Vec<f64>>| {
                    let mut all = points.iter().flatten();
                    all.any(|value| value.abs() > self.limit)
                };
                if coordinates(entity).is_some_and(far) {
                    return true;
                }
                open.extend(entity.references());
            }
            false
        })
    }

    /// Why the shape cannot be moved by itself.
    fn obstacle(&self, group: &Group) -> Option<AbsoluteReason> {
        if let Some(entity) = group.unknown {
            return Some(AbsoluteReason::Form { entity });
        }
        for product in &group.products {
            // Others are placed by their shape or by attributes of theirs.
            if rules::ANCHORS
                .iter()
                .any(|class| self.is_a(*product, class))
            {
                return Some(AbsoluteReason::Form { entity: *product });
            }
        }
        let shared = group.parts.iter().copied().find(|id| {
            !self.is_place(*id)
                && self.referrers.referrers(*id).iter().any(|user| {
                    !group.parts.contains(&user.from)
                        && !rules::HARMLESS
                            .iter()
                            .any(|class| self.is_a(user.from, class))
                })
        });
        shared.map(|entity| AbsoluteReason::Shared { entity })
    }

    /// Subtract `offset` from every point of the group.
    fn shift(
        &self,
        edits: &mut Transaction,
        group: &Group,
        offset: [f64; 3],
    ) -> Result<(), RecipeError> {
        let by = offset.map(|value| 0.0 - value);
        // Of what this group and others use, the copy it gets.
        let mut copies: BTreeMap<EntityId, EntityId> = BTreeMap::new();
        let is_own = |id: EntityId| {
            let users = self.referrers.referrers(id);
            users.iter().all(|user| group.parts.contains(&user.from))
        };
        // A place is moved where it is when all that use it move too. A point
        // under a shared placement counts as shared.
        let own = |id: EntityId| {
            is_own(id)
                && self
                    .referrers
                    .referrers(id)
                    .iter()
                    .all(|user| !self.is_place(user.from) || is_own(user.from))
        };
        for &id in &group.points {
            let Some(entity) = self.model.get(id) else {
                continue;
            };
            if own(id) || !self.is_place(id) {
                edits.set_attribute(id, 0, shifted(&entity.attributes[0], by));
            } else {
                let mut copy = entity.clone();
                copy.attributes[0] = shifted(&entity.attributes[0], by);
                copies.insert(id, edits.create(copy));
            }
        }
        for &id in &group.parts {
            if group.points.contains(&id) || !self.is_place(id) || own(id) {
                continue;
            }
            if let Some(entity) = self.model.get(id) {
                let mut copy = entity.clone();
                for value in &mut copy.attributes {
                    *value = redirected(value, &copies);
                }
                copies.insert(id, edits.create(copy));
            }
        }
        for &id in &group.parts {
            // A shared place keeps its own references; its copy has the new.
            if group.points.contains(&id) || (self.is_place(id) && !own(id)) {
                continue;
            }
            let Some(entity) = self.model.get(id) else {
                continue;
            };
            // Only what is in these coordinates: a profile keeps its points.
            for (class, follow, _) in rules::RULES {
                if !self.schema.accepts_type(class, &entity.type_name) {
                    continue;
                }
                for name in *follow {
                    let Some(at) = slot(self.schema, &entity.type_name, name) else {
                        continue;
                    };
                    let Some(old) = value(self.model, self.schema, id, name) else {
                        continue;
                    };
                    let new = redirected(old, &copies);
                    if new != *old {
                        edits.set_attribute(id, at, new);
                    }
                }
            }
        }
        for &id in &group.unplaced {
            let point = Transform::translation(by);
            let position = frames::axis_placement(edits, &point)?;
            let at = self
                .model
                .get(id)
                .and_then(|entity| slot(self.schema, &entity.type_name, "Position"));
            if let Some(at) = at {
                edits.set_attribute(id, at, Value::Ref(position));
            }
        }
        Ok(())
    }
}

fn join(group: &mut Group, other: Group) {
    group.products.extend(other.products);
    group.parts.extend(other.parts);
    group.points.extend(other.points);
    group.unplaced.extend(other.unplaced);
    group.unplaced.sort_unstable();
    group.unplaced.dedup();
    group.inside.extend(other.inside);
    group.unknown = group.unknown.or(other.unknown);
    group.flat |= other.flat;
    for axis in 0..3 {
        group.low[axis] = group.low[axis].min(other.low[axis]);
        group.high[axis] = group.high[axis].max(other.high[axis]);
    }
}

/// The points of a point or a point list.
fn coordinates(entity: &Entity) -> Option<Vec<Vec<f64>>> {
    let numbers = |value: &Value| -> Vec<f64> {
        let items = value.as_list().unwrap_or_default().iter();
        items.filter_map(number).collect()
    };
    let first = entity.attributes.first();
    if entity.is_type("IFCCARTESIANPOINT") {
        return Some(vec![numbers(first?)]);
    }
    let list = ["IFCCARTESIANPOINTLIST3D", "IFCCARTESIANPOINTLIST2D"];
    if list.iter().any(|name| entity.is_type(name)) {
        return Some(first?.as_list()?.iter().map(numbers).collect());
    }
    None
}

fn number(value: &Value) -> Option<f64> {
    match value.unwrap_typed() {
        Value::Real(number) => Some(*number),
        Value::Integer(number) => Some(*number as f64),
        _ => None,
    }
}

/// `value`, a point or a list of points, `by` further on.
fn shifted(value: &Value, by: [f64; 3]) -> Value {
    let Value::List(items) = value else {
        return value.clone();
    };
    if items.iter().any(|item| matches!(item, Value::List(_))) {
        return Value::List(items.iter().map(|item| shifted(item, by)).collect());
    }
    let sums = items.iter().zip(by).map(|(item, by)| match number(item) {
        Some(value) if by != 0.0 => Value::Real(value + by),
        _ => item.clone(),
    });
    Value::List(sums.collect())
}

fn redirected(value: &Value, copies: &BTreeMap<EntityId, EntityId>) -> Value {
    match value {
        Value::Ref(id) => Value::Ref(copies.get(id).copied().unwrap_or(*id)),
        Value::List(items) => {
            Value::List(items.iter().map(|item| redirected(item, copies)).collect())
        }
        _ => value.clone(),
    }
}
