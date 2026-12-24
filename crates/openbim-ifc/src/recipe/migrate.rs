//! A model in another release (#466).
//!
//! # How an entity moves
//!
//! 1. Its type: the same name; else the name the target has for it; else the
//!    nearest supertype the target can instantiate; else, for an element or its
//!    type, a proxy. An entity without any of these is dropped.
//! 2. Its attributes: by name, then by the names the same attribute has had. A
//!    value is given the form the target declares: a calendar record or ISO
//!    text for a date, a typed value for a select, a list for a single value.
//! 3. What the target requires and the source lacks: a type token
//!    `NOTDEFINED`, a composition of `ELEMENT`, an owner history, an
//!    identifier. Never a number: an entity
//!    that needs one is dropped.
//! 4. References to dropped entities go, and an entity that cannot do without
//!    one goes too.
//!
//! Some constructs are rebuilt: the typed property sets of IFC2X3 as property
//! sets, tessellations and indexed polylines as faceted shapes and polylines,
//! linear placements by their cached position, style assignments as the styles
//! in them.
//!
//! Every step that loses, renames or assumes something is a
//! [`MigrationFinding`]. Ids and `GlobalId`s stay.

mod forms;
mod names;
mod shapes;
mod strict;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::rc::Rc;

use ifc_model::{Entity, EntityId, Model, Value};
use ifc_schema::{for_version, Attribute, Bound, Schema, SchemaVersion, TypeKind};

use super::{declared, RecipeError};
use crate::authoring::admitted_record;

/// What [`migrate`] did.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct MigrationReport {
    /// The release the model was in.
    pub from: SchemaVersion,
    /// The release it is in.
    pub to: SchemaVersion,
    /// What did not move as it was, by entity.
    pub findings: Vec<MigrationFinding>,
}

/// One entity that did not move as it was.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct MigrationFinding {
    /// The entity; it has the same id in both releases.
    pub entity: EntityId,
    /// Its type in the source.
    pub type_name: String,
    /// What happened.
    pub loss: MigrationLoss,
}

/// What happened to an entity.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum MigrationLoss {
    /// It is of another type now.
    Retyped {
        /// The type.
        to: String,
    },
    /// It is not in the result.
    Dropped {
        /// Why.
        reason: String,
    },
    /// The target has no such attribute, and its value is gone.
    AttributeLost {
        /// The attribute in the source.
        attribute: String,
    },
    /// The target has the attribute and cannot hold the value.
    ValueLost {
        /// The attribute in the source.
        attribute: String,
        /// Why.
        reason: String,
    },
    /// The target requires a value the source does not state.
    Assumed {
        /// The attribute in the target.
        attribute: String,
        /// What it was given.
        value: String,
    },
}

impl fmt::Display for MigrationFinding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{} {}: ", self.entity.0, self.type_name)?;
        match &self.loss {
            MigrationLoss::Retyped { to } => write!(f, "is an {to} now"),
            MigrationLoss::Dropped { reason } => write!(f, "left out, {reason}"),
            MigrationLoss::AttributeLost { attribute } => {
                write!(f, "{attribute} is left out, the target has none")
            }
            MigrationLoss::ValueLost { attribute, reason } => {
                write!(f, "{attribute} is left out, {reason}")
            }
            MigrationLoss::Assumed { attribute, value } => {
                write!(f, "{attribute} is required, and given as {value}")
            }
        }
    }
}

/// Write `model` in release `to`: IFC2X3, IFC4 or IFC4X3. A model that is in
/// it already is left alone.
///
/// The [module](super) lists what a migration cannot carry in its findings; it
/// never refuses for it. Read them before relying on the result.
///
/// # Errors
///
/// [`RecipeError::Schema`] for a model or a target of another release, or one
/// this build lacks.
pub fn migrate(model: &mut Model, to: SchemaVersion) -> Result<MigrationReport, RecipeError> {
    let from = declared(model)?;
    let supported = |version| {
        use SchemaVersion::{Ifc2x3, Ifc4, Ifc4x3};
        matches!(version, Ifc2x3 | Ifc4 | Ifc4x3)
    };
    let refuse = |token: &str| RecipeError::Schema {
        token: token.to_owned(),
    };
    let version = from
        .version()
        .filter(|version| supported(*version))
        .ok_or_else(|| refuse(from.name()))?;
    let into = Some(to)
        .filter(|version| supported(*version))
        .and_then(|version| for_version(version).ok())
        .ok_or_else(|| refuse(&format!("{to:?}")))?;
    let mut report = MigrationReport {
        from: version,
        to,
        findings: Vec::new(),
    };
    if version == to {
        return Ok(report);
    }
    let mut migration = Migration {
        source: model,
        from,
        into,
        to,
        out: BTreeMap::new(),
        next: model.next_id().0,
        owner: None,
        findings: &mut report.findings,
        targets: BTreeMap::new(),
        alike: BTreeMap::new(),
        layouts: HashMap::new(),
        slots: HashMap::new(),
        sources: HashMap::new(),
        admitted: RefCell::new(HashMap::new()),
    };
    for (id, entity) in model.iter() {
        migration.entity(id, entity);
    }
    if to == SchemaVersion::Ifc2x3 {
        migration.drop_loose_ports();
    }
    migration.settle();
    let out = migration.out;
    let mut migrated = Model::new();
    *migrated.header_mut() = model.header().clone();
    let token = match to {
        SchemaVersion::Ifc2x3 => "IFC2X3",
        SchemaVersion::Ifc4 => "IFC4",
        _ => "IFC4X3_ADD2",
    };
    migrated.header_mut().schema = vec![token.to_owned()];
    let order: Vec<EntityId> = model.iter().map(|(id, _)| id).collect();
    let made: Vec<EntityId> = out
        .keys()
        .filter(|id| model.get(**id).is_none())
        .copied()
        .collect();
    let mut out = out;
    for id in order.into_iter().chain(made) {
        if let Some(entity) = out.remove(&id) {
            migrated.insert(id, entity);
        }
    }
    if to == SchemaVersion::Ifc2x3 {
        strict::once(&mut migrated, into)?;
    }
    *model = migrated;
    // What became of the parts of an entity that is not there is no news.
    let dropped: BTreeSet<EntityId> = report
        .findings
        .iter()
        .filter(|finding| matches!(finding.loss, MigrationLoss::Dropped { .. }))
        .map(|finding| finding.entity)
        .collect();
    report.findings.retain(|finding| {
        matches!(finding.loss, MigrationLoss::Dropped { .. }) || !dropped.contains(&finding.entity)
    });
    report.findings.sort_by_key(|finding| finding.entity);
    Ok(report)
}

struct Migration<'a> {
    source: &'a Model,
    from: &'static Schema,
    into: &'static Schema,
    to: SchemaVersion,
    out: BTreeMap<EntityId, Entity>,
    next: u64,
    /// The owner history made for entities without one.
    owner: Option<EntityId>,
    findings: &'a mut Vec<MigrationFinding>,
    /// The target's type for each source type.
    targets: BTreeMap<String, Option<String>>,
    /// How each target type is laid out.
    layouts: HashMap<String, Rc<Layout>>,
    /// Where each attribute of a source type goes in a target type.
    slots: HashMap<(String, String), Places>,
    /// Whether the target admits a type where another is declared, by both
    /// names: a walk through a select of 200 types, for every value of one.
    admitted: RefCell<HashMap<(String, String), bool>>,
    /// The attributes of each source type.
    sources: HashMap<String, Rc<[&'static Attribute]>>,
    /// Whether both releases declare a type with the same attributes of the
    /// same types.
    alike: BTreeMap<String, bool>,
}

/// Where an attribute goes.
#[derive(Clone, Copy)]
struct Place {
    slot: usize,
    /// Whether every value goes as it is: both releases declare the same
    /// attribute, and no constant or select member can differ.
    direct: bool,
}

/// Where each attribute of a type goes, `None` for nowhere.
type Places = Rc<[Option<Place>]>;

/// The attributes of a type of the target, and which are derived.
struct Layout {
    slots: Vec<&'static Attribute>,
    derived: Vec<bool>,
}

impl Migration<'_> {
    fn layout(&mut self, type_name: &str) -> Rc<Layout> {
        if let Some(known) = self.layouts.get(type_name) {
            return Rc::clone(known);
        }
        let slots = self.into.attributes(type_name);
        let derived = slots
            .iter()
            .map(|slot| is_derived(self.into, type_name, &slot.name))
            .collect();
        let layout = Rc::new(Layout { slots, derived });
        self.layouts
            .insert(type_name.to_owned(), Rc::clone(&layout));
        layout
    }

    /// Where the attributes of source type `name` go in `target`.
    fn places(&mut self, name: &str, target: &str, layout: &Layout) -> Places {
        let key = (name.to_owned(), target.to_owned());
        if let Some(known) = self.slots.get(&key) {
            return Rc::clone(known);
        }
        let had = self.source_layout(name);
        let found: Places = had
            .iter()
            .map(|attribute| {
                let slot = self.slot(name, &attribute.name, &layout.slots)?;
                let direct = self.is_direct(attribute, layout.slots[slot]);
                Some(Place { slot, direct })
            })
            .collect();
        self.slots.insert(key, Rc::clone(&found));
        found
    }

    fn is_direct(&self, had: &Attribute, has: &Attribute) -> bool {
        let declared = &has.type_name;
        let base = self.into.resolve_defined(declared);
        let plain = match self.into.type_def(declared) {
            Some(found) => matches!(found.kind, TypeKind::Defined(_)),
            None => declared != "IfcPresentationStyleAssignment",
        };
        had == has && plain && base != "INTEGER" && base == self.from.resolve_defined(declared)
    }

    fn admits(&self, declared: &str, candidate: &str) -> bool {
        let key = (declared.to_owned(), candidate.to_owned());
        if let Some(known) = self.admitted.borrow().get(&key) {
            return *known;
        }
        let admits = self.into.accepts_type(declared, candidate);
        self.admitted.borrow_mut().insert(key, admits);
        admits
    }

    fn source_layout(&mut self, name: &str) -> Rc<[&'static Attribute]> {
        if let Some(known) = self.sources.get(name) {
            return Rc::clone(known);
        }
        let found: Rc<[&'static Attribute]> = self.from.attributes(name).into();
        self.sources.insert(name.to_owned(), Rc::clone(&found));
        found
    }

    fn find(&mut self, id: EntityId, loss: MigrationLoss) {
        let type_name = self
            .source
            .get(id)
            .map_or_else(String::new, |entity| entity.type_name.to_string());
        self.findings.push(MigrationFinding {
            entity: id,
            type_name,
            loss,
        });
    }

    fn create(&mut self, type_name: &str, attributes: Vec<Value>) -> EntityId {
        let id = EntityId(self.next);
        self.next += 1;
        let entity = Entity::new(type_name.to_ascii_uppercase(), attributes);
        self.out.insert(id, entity);
        id
    }

    /// The type of the target an entity of `name` becomes.
    fn target(&mut self, name: &str) -> Option<String> {
        if let Some(known) = self.targets.get(name) {
            return known.clone();
        }
        let concrete = |name: &str| {
            self.into
                .entity(name)
                .filter(|entity| !entity.abstract_)
                .map(|entity| entity.name.clone())
        };
        let found = concrete(name)
            .or_else(|| names::type_name(name, self.to).and_then(concrete))
            .or_else(|| self.from.supertypes(name).into_iter().find_map(concrete))
            .or_else(|| {
                // Something built, whatever it is; and what is in no building
                // at all stays an object with a place and a shape.
                let is = |class| self.from.is_a(name, class);
                let in_place = is("IfcProduct")
                    && !is("IfcSpatialElement")
                    && !is("IfcStructuralItem")
                    && !is("IfcStructuralActivity");
                if is("IfcElement") || in_place {
                    concrete("IfcBuildingElementProxy")
                } else if is("IfcElementType") {
                    concrete("IfcBuildingElementProxyType")
                } else {
                    None
                }
            });
        self.targets.insert(name.to_owned(), found.clone());
        found
    }

    fn entity(&mut self, id: EntityId, entity: &Entity) {
        let name = &*entity.type_name;
        let gone = self.into.entity(name).is_none_or(|entity| entity.abstract_);
        if gone && (self.rebuilt_shape(id, entity) || self.rebuilt_properties(id, entity)) {
            return;
        }
        if gone && name == "IFCPRESENTATIONSTYLEASSIGNMENT" {
            // Its styles take its place wherever it is named.
            return;
        }
        if gone && matches!(name, "IFCCALENDARDATE" | "IFCDATEANDTIME" | "IFCLOCALTIME") {
            // Written as text where it is named.
            return;
        }
        if self.to == SchemaVersion::Ifc2x3 && name == "IFCRELNESTS" && self.nested_ports(entity) {
            return;
        }
        // IFC4X3 counts in integers and has another quantity for the rest.
        let fraction = matches!(entity.attributes.get(3), Some(Value::Real(n)) if n.fract() != 0.0);
        let target = if self.to == SchemaVersion::Ifc4x3 && name == "IFCQUANTITYCOUNT" && fraction {
            Some("IfcQuantityNumber".to_owned())
        } else {
            self.target(name)
        };
        let Some(target) = target else {
            let reason = "the target has nothing like it".to_owned();
            self.find(id, MigrationLoss::Dropped { reason });
            return;
        };
        let layout = self.layout(&target);
        let places = self.places(name, &target, &layout);
        let slots = &layout.slots;
        let mut values = vec![Value::Null; slots.len()];
        let mut constant = None;
        let had = self.source_layout(name);
        for ((attribute, place), value) in had.iter().zip(places.iter()).zip(&entity.attributes) {
            if matches!(value, Value::Null | Value::Derived) {
                continue;
            }
            let Some(Place { slot, direct }) = *place else {
                if matches!(value, Value::Enum(token) if &**token == "NOTDEFINED") {
                    continue;
                }
                let attribute = attribute.name.clone();
                self.find(id, MigrationLoss::AttributeLost { attribute });
                continue;
            };
            if direct {
                values[slot] = value.clone();
                continue;
            }
            if let Value::Enum(token) = value {
                if self.unknown_constant(&slots[slot].type_name, token) {
                    constant = Some(token.to_string());
                }
            }
            match self.value(value, attribute, slots[slot]) {
                Ok(value) => values[slot] = value,
                Err(reason) => {
                    let attribute = attribute.name.clone();
                    self.find(id, MigrationLoss::ValueLost { attribute, reason });
                }
            }
        }
        let retyped = !target.eq_ignore_ascii_case(name);
        if retyped {
            let to = target.clone();
            self.find(id, MigrationLoss::Retyped { to });
        }
        // What the type or its token said goes where a file says it in words.
        let said = constant.or_else(|| retyped.then(|| spelled(self.from, name)));
        let words = ["ObjectType", "ElementType"];
        if let Some((slot, said)) = slots
            .iter()
            .position(|slot| words.contains(&slot.name.as_str()))
            .zip(said)
        {
            if values[slot] == Value::Null {
                values[slot] = Value::Text(said.as_str().into());
            }
        }
        for (slot, attribute) in slots.iter().enumerate() {
            if layout.derived[slot] {
                values[slot] = Value::Derived;
            } else if values[slot] == Value::Null && !attribute.optional {
                if let Some(value) = self.assumed(id, &target, attribute) {
                    values[slot] = value;
                }
            }
        }
        let entity = Entity::new(target.to_ascii_uppercase(), values);
        self.out.insert(id, entity);
    }

    /// The target's slot for `attribute` of source type `name`.
    fn slot(&self, name: &str, attribute: &str, slots: &[&Attribute]) -> Option<usize> {
        let at = |name: &str| {
            slots
                .iter()
                .position(|slot| slot.name.eq_ignore_ascii_case(name))
        };
        at(attribute).or_else(|| {
            names::attribute_names(attribute, |class| self.from.is_a(name, class)).find_map(at)
        })
    }

    /// Whether the target's enumeration `declared` lacks `token`.
    fn unknown_constant(&self, declared: &str, token: &str) -> bool {
        forms::constants(self.into, declared)
            .is_some_and(|known| !known.iter().any(|known| known.eq_ignore_ascii_case(token)))
    }

    /// A value the target requires, where one can be given without inventing a
    /// fact.
    fn assumed(&mut self, id: EntityId, target: &str, attribute: &Attribute) -> Option<Value> {
        let declared = attribute.type_name.as_str();
        let known = |token: &str| {
            forms::constants(self.into, declared)
                .is_some_and(|known| known.iter().any(|known| known == token))
        };
        let value = if attribute.aggregate {
            return None;
        } else if attribute.name == "Position" && declared.starts_with("IfcAxis2Placement") {
            // Unset means the origin with its own axes, in every release where
            // it may be unset; so nothing is assumed.
            return Some(Value::Ref(self.origin(declared == "IfcAxis2Placement2D")));
        } else if known("NOTDEFINED") {
            Value::Enum("NOTDEFINED".into())
        } else if declared == "IfcElementCompositionEnum" {
            Value::Enum("ELEMENT".into())
        } else if declared == "IfcOwnerHistory" {
            let owner = self.owner_history();
            // Said once, for the entity it is made of.
            return Some(Value::Ref(owner));
        } else if matches!(declared, "IfcIdentifier" | "IfcLabel") {
            Value::Text(format!("#{}", id.0).as_str().into())
        } else if declared == "IfcBoolean" || declared == "BOOLEAN" {
            Value::Bool(false)
        } else if declared == "IfcLogical" || declared == "LOGICAL" {
            Value::LogicalUnknown
        } else if attribute.name == "Axis" && target.starts_with("IfcStructuralCurve") {
            let up = Value::List([0.0, 0.0, 1.0].map(Value::Real).to_vec());
            Value::Ref(self.create("IfcDirection", vec![up]))
        } else {
            return None;
        };
        let text = match &value {
            Value::Enum(token) => format!(".{token}."),
            Value::Text(text) => format!("{text:?}"),
            Value::Bool(_) => ".F.".to_owned(),
            Value::LogicalUnknown => ".U.".to_owned(),
            _ => "a vertical direction".to_owned(),
        };
        let attribute = attribute.name.clone();
        self.find(
            id,
            MigrationLoss::Assumed {
                attribute,
                value: text,
            },
        );
        Some(value)
    }

    /// A placement at the origin.
    fn origin(&mut self, flat: bool) -> EntityId {
        let zeros = vec![Value::Real(0.0); if flat { 2 } else { 3 }];
        let point = self.create("IfcCartesianPoint", vec![Value::List(zeros)]);
        if flat {
            self.create("IfcAxis2Placement2D", vec![Value::Ref(point), Value::Null])
        } else {
            let axes = vec![Value::Ref(point), Value::Null, Value::Null];
            self.create("IfcAxis2Placement3D", axes)
        }
    }

    /// IFC2X3 has no port without an element.
    fn drop_loose_ports(&mut self) {
        let mut held = BTreeSet::new();
        let mut ports = Vec::new();
        for (id, entity) in &self.out {
            if entity.is_type("IFCRELCONNECTSPORTTOELEMENT") {
                held.extend(entity.attributes.get(4).and_then(Value::as_ref_id));
            } else if self.into.is_a(&entity.type_name, "IfcPort") {
                ports.push(*id);
            }
        }
        for id in ports.into_iter().filter(|id| !held.contains(id)) {
            self.out.remove(&id);
            let reason = "it is a port of no element".to_owned();
            self.find(id, MigrationLoss::Dropped { reason });
        }
    }

    fn owner_history(&mut self) -> EntityId {
        if let Some(owner) = self.owner {
            return owner;
        }
        let word = |text: &str| Value::Text(text.into());
        let null = || Value::Null;
        let person = vec![
            null(),
            word("unknown"),
            null(),
            null(),
            null(),
            null(),
            null(),
            null(),
        ];
        let person = self.create("IfcPerson", person);
        let organization = vec![null(), word("unknown"), null(), null(), null()];
        let organization = self.create("IfcOrganization", organization);
        let both = vec![Value::Ref(person), Value::Ref(organization), null()];
        let both = self.create("IfcPersonAndOrganization", both);
        let application = vec![
            Value::Ref(organization),
            word(env!("CARGO_PKG_VERSION")),
            word("openbim-ifc migrate"),
            word("openbim-ifc"),
        ];
        let application = self.create("IfcApplication", application);
        let history = vec![
            Value::Ref(both),
            Value::Ref(application),
            null(),
            Value::Enum("NOCHANGE".into()),
            null(),
            null(),
            null(),
            Value::Integer(0),
        ];
        let owner = self.create("IfcOwnerHistory", history);
        self.owner = Some(owner);
        owner
    }

    fn is_alike(&mut self, name: &str) -> bool {
        if let Some(known) = self.alike.get(name) {
            return *known;
        }
        let (from, into) = (self.from, self.into);
        // Constants and select members are looked at value by value already.
        let alike = from.attributes(name) == into.attributes(name)
            && into.attributes(name).iter().all(|attribute| {
                let declared = &attribute.type_name;
                from.resolve_defined(declared) == into.resolve_defined(declared)
            });
        self.alike.insert(name.to_owned(), alike);
        alike
    }

    /// Take out references to what is not there or not admitted, and the
    /// entities that cannot do without, until nothing changes.
    fn settle(&mut self) {
        let mut open: BTreeSet<EntityId> = self.out.keys().copied().collect();
        let mut checked = BTreeSet::new();
        while !open.is_empty() {
            let mut dropped = Vec::new();
            for id in &open {
                let Some(entity) = self.out.get(id).cloned() else {
                    continue;
                };
                match self.settled(*id, entity, checked.insert(*id)) {
                    Ok(Some(entity)) => {
                        self.out.insert(*id, entity);
                    }
                    Ok(None) => {}
                    Err(reason) => dropped.push((*id, reason)),
                }
            }
            for (id, reason) in dropped {
                self.out.remove(&id);
                if self.source.get(id).is_some() {
                    self.find(id, MigrationLoss::Dropped { reason });
                }
            }
            // Whoever refers to something that is gone now.
            open = self
                .out
                .iter()
                .filter(|(_, entity)| {
                    entity
                        .references()
                        .iter()
                        .any(|id| !self.out.contains_key(id))
                })
                .map(|(id, _)| *id)
                .collect();
        }
    }

    /// `entity` with only references that hold; `None` when it is right as it
    /// is, and the reason when it cannot stay.
    fn settled(
        &mut self,
        id: EntityId,
        mut entity: Entity,
        first: bool,
    ) -> Result<Option<Entity>, String> {
        let layout = self.layout(&entity.type_name);
        let mut changed = false;
        for (value, attribute) in entity.attributes.iter_mut().zip(&layout.slots) {
            if matches!(
                value,
                Value::Null | Value::Derived | Value::Real(_) | Value::Text(_)
            ) {
                continue;
            }
            let before = value.clone();
            let keep = |to: EntityId| {
                self.out
                    .get(&to)
                    .is_some_and(|to| self.admits(&attribute.type_name, &to.type_name))
            };
            let kept = prune(value, &keep);
            let short = match (&*value, attribute.aggregation.first()) {
                (Value::List(items), Some(level)) => match level.lower {
                    Bound::Integer(lower) => (items.len() as u64) < lower,
                    _ => false,
                },
                _ => false,
            };
            if !kept || (short && *value != before) {
                *value = Value::Null;
            }
            if *value == before {
                continue;
            }
            changed = true;
            if *value == Value::Null && !attribute.optional {
                return Err(format!("its {} is not there any more", attribute.name));
            }
            let loss = MigrationLoss::ValueLost {
                attribute: attribute.name.clone(),
                reason: "what it names is not there any more".to_owned(),
            };
            if self.source.get(id).is_some() {
                self.findings.push(MigrationFinding {
                    entity: id,
                    type_name: self
                        .source
                        .get(id)
                        .map_or_else(String::new, |source| source.type_name.to_string()),
                    loss,
                });
            }
        }
        if first || changed {
            // The source may be wrong already; that is not for a migration to
            // judge, as long as it is no worse.
            let source = self.source.get(id);
            let same = source.is_some_and(|source| *source == entity);
            let was_wrong = |from| source.is_some_and(|it| admitted_record(from, it).is_err());
            if !(same && self.is_alike(&entity.type_name)) && !was_wrong(self.from) {
                admitted_record(self.into, &entity)?;
            }
        }
        Ok(changed.then_some(entity))
    }
}

/// Remove the references `keep` refuses; whether anything is left.
fn prune(value: &mut Value, keep: &impl Fn(EntityId) -> bool) -> bool {
    match value {
        Value::Ref(id) => keep(*id),
        Value::List(items) => {
            let had = !items.is_empty();
            items.retain_mut(|item| prune(item, keep));
            !had || !items.is_empty()
        }
        Value::Typed { value, .. } => prune(value, keep),
        _ => true,
    }
}

/// `IFCWALL` as the release spells it.
fn spelled(schema: &Schema, name: &str) -> String {
    schema
        .entity(name)
        .map_or_else(|| name.to_owned(), |entity| entity.name.clone())
}

fn is_derived(schema: &Schema, type_name: &str, attribute: &str) -> bool {
    std::iter::once(type_name)
        .chain(schema.supertypes(type_name))
        .filter_map(|name| schema.entity(name))
        .any(|entity| entity.is_derived(attribute))
}

fn is_select(schema: &Schema, name: &str) -> bool {
    schema
        .type_def(name)
        .is_some_and(|found| matches!(found.kind, TypeKind::Select(_)))
}
