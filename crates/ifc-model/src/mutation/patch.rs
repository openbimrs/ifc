//! The difference between two versions of a model, applied to the first (#708).
//!
//! An [`Inverse`](crate::Inverse) undoes a change on the model it was recorded
//! on. A [`ModelPatch`] carries the change to another copy of the model, in
//! another process: the instances removed, changed and added, and the header
//! when it differs. A codec gives it a text form (`ifc_step::write_patch`).
//!
//! # The same file, not only the same content
//!
//! Applying a patch to the first version gives a model a codec writes to the
//! same bytes as the second: every added instance names the one it follows, so
//! file order is kept, and an instance that changed its place is taken out and
//! put back. Type lists come out in file order, as a read of that file has
//! them.
//!
//! # Does it fit?
//!
//! A patch states a [`Fingerprint`] of every record it replaces or removes and
//! of the header, and how many instances its base has. With [`BaseCheck::Whole`]
//! it states one of the whole base too, so a base that differs anywhere is
//! refused; that costs a pass over the model on both sides. With
//! [`BaseCheck::Touched`] a base that differs only in records the patch does not
//! touch goes unnoticed, for a sender and receiver that track versions
//! themselves.
//!
//! A refused patch leaves the model as it was. A fingerprint finds mistakes; it
//! is no signature.

use std::fmt;
use std::str::FromStr;

use ahash::{AHashMap, AHashSet};

use crate::entity::Entity;
use crate::header::Header;
use crate::model::Model;
use crate::mutation::batch::Placed;
use crate::mutation::step::Step;
use crate::mutation::{Inverse, InverseError};
use crate::value::{EntityId, Value};

/// 128-bit FNV-1a of a record, a header or a model: the same on every platform
/// and in every version of this crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Fingerprint(pub u128);

impl Fingerprint {
    /// Of one instance, its id aside.
    #[must_use]
    pub fn of_entity(entity: &Entity) -> Self {
        let mut hash = Fnv::new();
        hash.entity(entity);
        Self(hash.0)
    }

    /// Of a header.
    #[must_use]
    pub fn of_header(header: &Header) -> Self {
        let mut hash = Fnv::new();
        hash.header(header);
        Self(hash.0)
    }

    /// Of a model: its header and its instances with their ids, in file order.
    #[must_use]
    pub fn of_model(model: &Model) -> Self {
        let mut hash = Fnv::new();
        hash.header(model.header());
        for (id, entity) in model.iter() {
            hash.number(id.0);
            hash.entity(entity);
        }
        Self(hash.0)
    }
}

impl fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:032x}", self.0)
    }
}

impl FromStr for Fingerprint {
    type Err = std::num::ParseIntError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        u128::from_str_radix(text, 16).map(Self)
    }
}

struct Fnv(u128);

impl Fnv {
    const fn new() -> Self {
        Self(0x6c62_272e_07bb_0142_62b8_2175_6295_c58d)
    }

    fn bytes(&mut self, bytes: &[u8]) {
        const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;
        for byte in bytes {
            self.0 = (self.0 ^ u128::from(*byte)).wrapping_mul(PRIME);
        }
    }

    fn number(&mut self, value: u64) {
        self.bytes(&value.to_le_bytes());
    }

    /// A tag, then the text with its length, so that no two sequences of
    /// values read alike.
    fn text(&mut self, tag: u8, text: &str) {
        self.bytes(&[tag]);
        self.number(text.len() as u64);
        self.bytes(text.as_bytes());
    }

    fn entity(&mut self, entity: &Entity) {
        self.text(b'E', &entity.type_name);
        self.number(entity.attributes.len() as u64);
        for value in &entity.attributes {
            self.value(value);
        }
    }

    fn value(&mut self, value: &Value) {
        match value {
            Value::Null => self.bytes(b"$"),
            Value::Derived => self.bytes(b"*"),
            Value::Bool(false) => self.bytes(b"F"),
            Value::Bool(true) => self.bytes(b"T"),
            Value::LogicalUnknown => self.bytes(b"U"),
            Value::Integer(number) => {
                self.bytes(b"i");
                self.bytes(&number.to_le_bytes());
            }
            Value::Real(number) => {
                self.bytes(b"r");
                self.number(number.to_bits());
            }
            Value::Text(text) => self.text(b's', text),
            Value::Binary(digits) => self.text(b'b', digits),
            Value::Enum(item) => self.text(b'e', item),
            Value::Ref(id) => {
                self.bytes(b"#");
                self.number(id.0);
            }
            Value::List(items) => {
                self.bytes(b"(");
                self.number(items.len() as u64);
                items.iter().for_each(|item| self.value(item));
            }
            Value::Typed { type_name, value } => {
                self.text(b't', type_name);
                self.value(value);
            }
        }
    }

    fn header(&mut self, header: &Header) {
        let Header {
            description,
            implementation_level,
            name,
            time_stamp,
            author,
            organization,
            preprocessor_version,
            originating_system,
            authorization,
            schema,
        } = header;
        for list in [description, author, organization, schema] {
            self.number(list.len() as u64);
            list.iter().for_each(|text| self.text(b's', text));
        }
        for text in [
            implementation_level,
            name,
            time_stamp,
            preprocessor_version,
            originating_system,
            authorization,
        ] {
            self.text(b's', text);
        }
    }
}

/// How much of its base a patch states, to be recognised by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum BaseCheck {
    /// The whole model, in a pass over it.
    #[default]
    Whole,
    /// Only the records the patch replaces or removes, the header and the
    /// number of instances.
    Touched,
}

/// What a patch says about the model it applies to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchBase {
    /// How many instances it has.
    pub entities: usize,
    /// Its header.
    pub header: Fingerprint,
    /// All of it; `None` with [`BaseCheck::Touched`].
    pub model: Option<Fingerprint>,
}

/// An instance put into a place: a new one, or one that moved.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedEntity {
    /// Its id.
    pub id: EntityId,
    /// The record it has in the base, when it is there already.
    pub was: Option<Fingerprint>,
    /// The instance it follows in the file; `None` for the first.
    pub after: Option<EntityId>,
    /// Its record.
    pub entity: Entity,
}

/// The change from one version of a model to another. See the module docs.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ModelPatch {
    /// The model it applies to.
    pub base: PatchBase,
    /// The new header, when it differs.
    pub header: Option<Header>,
    /// Instances that go, with their record in the base.
    pub removed: Vec<(EntityId, Fingerprint)>,
    /// Instances that change in place: their record in the base, and the new
    /// one, of the same type.
    pub changed: Vec<(EntityId, Fingerprint, Entity)>,
    /// New and moved instances, in file order.
    pub placed: Vec<PlacedEntity>,
    /// The highest id taken or reserved, so that both copies hand out the same
    /// next one. A model that is further on already stays there: ids are not
    /// given back.
    pub id_floor: EntityId,
}

/// Why a patch was not applied. The model is as it was.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum PatchError {
    /// The model has another number of instances than the patch's base.
    #[error("the patch's base has {expected} instances, the model {found}")]
    EntityCount {
        /// In the base.
        expected: usize,
        /// In the model.
        found: usize,
    },
    /// The model's header is not the base's.
    #[error("the model's header is not the one the patch's base has")]
    Header,
    /// The model differs from the base in some record or in file order.
    #[error("the model is not the patch's base")]
    Model,
    /// The model does not hold an instance the base has.
    #[error("{0} is not in the model")]
    Missing(EntityId),
    /// The model already holds an instance the patch adds.
    #[error("{0} is in the model already")]
    Occupied(EntityId),
    /// An instance is not the record the base has.
    #[error("{0} is not the record the patch's base has")]
    Record(EntityId),
    /// The patch contradicts itself: it names an instance twice, puts one after
    /// another that will not be there, or retypes one in place.
    #[error("the patch contradicts itself at {0}")]
    Malformed(EntityId),
}

/// The base as a patch is made from it.
struct Before<'a> {
    base: PatchBase,
    order: Vec<EntityId>,
    record: &'a dyn Fn(EntityId) -> Option<&'a Entity>,
}

fn base_of(model: &Model, check: BaseCheck) -> PatchBase {
    PatchBase {
        entities: model.len(),
        header: Fingerprint::of_header(model.header()),
        model: (check == BaseCheck::Whole).then(|| Fingerprint::of_model(model)),
    }
}

impl ModelPatch {
    /// The change from `before` to `after`, any two models. Compares every
    /// record.
    #[must_use]
    pub fn between(before: &Model, after: &Model, check: BaseCheck) -> Self {
        let touched: Vec<EntityId> = before
            .ids()
            .chain(after.ids().filter(|id| !before.contains(*id)))
            .collect();
        let view = Before {
            base: base_of(before, check),
            order: before.ids().collect(),
            record: &|id| before.get(id),
        };
        Self::build(&view, after, &touched)
    }

    /// The change `inverse` recorded on `model`, which is as the change left
    /// it: from the version before the change to the model now.
    ///
    /// Compares only the records the change touched. With
    /// [`BaseCheck::Touched`] the cost is that of the change and of walking the
    /// ids, not of the records. The model is looked at as it was before through
    /// [`Model::preview`]; neither it nor its revision changes.
    ///
    /// # Errors
    ///
    /// [`InverseError::StaleRevision`] when the model moved on since.
    pub fn recorded(
        model: &mut Model,
        inverse: &Inverse,
        check: BaseCheck,
    ) -> Result<Self, InverseError> {
        if model.revision() != inverse.revision() {
            return Err(InverseError::StaleRevision {
                expected: inverse.revision(),
                found: model.revision(),
            });
        }
        let summary = inverse.summary(model);
        let mut touched = summary.created;
        touched.extend(summary.removed);
        touched.extend(summary.modified);
        let undo = inverse.clone();
        let (base, order, records) = model.preview(|before| {
            undo.apply(before)?;
            let records: AHashMap<EntityId, Entity> = touched
                .iter()
                .filter_map(|id| Some((*id, before.get(*id)?.clone())))
                .collect();
            let order: Vec<EntityId> = before.ids().collect();
            Ok((base_of(before, check), order, records))
        })?;
        let view = Before {
            base,
            order,
            record: &|id| records.get(&id),
        };
        Ok(Self::build(&view, model, &touched))
    }

    /// Compare the records of `touched`; every other one is in both, unchanged.
    fn build(before: &Before<'_>, after: &Model, touched: &[EntityId]) -> Self {
        let mut removed = Vec::new();
        let mut changed = Vec::new();
        // Not where the base has it, or not at all, or of another type, whose
        // list it then has to find its place in.
        let mut placing: AHashSet<EntityId> = moved(&before.order, after);
        for &id in touched {
            match ((before.record)(id), after.get(id)) {
                (Some(old), None) => removed.push((id, Fingerprint::of_entity(old))),
                (None, Some(_)) => {
                    placing.insert(id);
                }
                (Some(old), Some(new)) if old != new && !placing.contains(&id) => {
                    if old.type_name.eq_ignore_ascii_case(&new.type_name) {
                        changed.push((id, Fingerprint::of_entity(old), new.clone()));
                    } else {
                        placing.insert(id);
                    }
                }
                _ => {}
            }
        }
        removed.sort_unstable_by_key(|(id, _)| *id);
        changed.sort_unstable_by_key(|(id, _, _)| *id);
        let base: AHashSet<EntityId> = before.order.iter().copied().collect();
        let mut placed = Vec::with_capacity(placing.len());
        let mut previous = None;
        for id in after.ids() {
            if placing.contains(&id) {
                if let Some(entity) = after.get(id) {
                    // A moved instance the change did not touch is as it was.
                    let old = (before.record)(id).unwrap_or(entity);
                    placed.push(PlacedEntity {
                        id,
                        was: base.contains(&id).then(|| Fingerprint::of_entity(old)),
                        after: previous,
                        entity: entity.clone(),
                    });
                }
            }
            previous = Some(id);
        }
        let header = after.header();
        Self {
            header: (Fingerprint::of_header(header) != before.base.header).then(|| header.clone()),
            base: before.base.clone(),
            removed,
            changed,
            placed,
            id_floor: EntityId(after.max_id()),
        }
    }

    /// A patch for `base` that changes nothing yet; a codec fills it in.
    #[must_use]
    pub const fn empty(base: PatchBase, id_floor: EntityId) -> Self {
        Self {
            base,
            header: None,
            removed: Vec::new(),
            changed: Vec::new(),
            placed: Vec::new(),
            id_floor,
        }
    }

    /// Whether it changes nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.header.is_none()
            && self.removed.is_empty()
            && self.changed.is_empty()
            && self.placed.is_empty()
    }

    /// Refuse a model the patch does not fit, and a patch that contradicts
    /// itself.
    fn check(&self, model: &Model) -> Result<(), PatchError> {
        if model.len() != self.base.entities {
            return Err(PatchError::EntityCount {
                expected: self.base.entities,
                found: model.len(),
            });
        }
        if Fingerprint::of_header(model.header()) != self.base.header {
            return Err(PatchError::Header);
        }
        let was = |id: EntityId, expected: Fingerprint| {
            let entity = model.get(id).ok_or(PatchError::Missing(id))?;
            if Fingerprint::of_entity(entity) == expected {
                Ok(entity)
            } else {
                Err(PatchError::Record(id))
            }
        };
        let mut named = AHashSet::new();
        for (id, expected) in &self.removed {
            was(*id, *expected)?;
            if !named.insert(*id) {
                return Err(PatchError::Malformed(*id));
            }
        }
        for (id, expected, new) in &self.changed {
            let old = was(*id, *expected)?;
            if !named.insert(*id) || !old.type_name.eq_ignore_ascii_case(&new.type_name) {
                return Err(PatchError::Malformed(*id));
            }
        }
        for placed in &self.placed {
            match placed.was {
                Some(expected) => {
                    was(placed.id, expected)?;
                }
                None if model.contains(placed.id) => return Err(PatchError::Occupied(placed.id)),
                None => {}
            }
            if !named.insert(placed.id) || placed.id.0 > self.id_floor.0 {
                return Err(PatchError::Malformed(placed.id));
            }
        }
        if self.id_floor.0 == u64::MAX {
            return Err(PatchError::Malformed(self.id_floor));
        }
        match self.base.model {
            Some(expected) if Fingerprint::of_model(model) != expected => Err(PatchError::Model),
            _ => Ok(()),
        }
    }

    /// The ids in the order the patched model has them, and the place of each
    /// placed instance in it and in the list of its type.
    fn places(&self, model: &Model) -> Result<Vec<(usize, usize)>, PatchError> {
        let gone: AHashSet<EntityId> = self
            .removed
            .iter()
            .map(|(id, _)| *id)
            .chain(self.placed.iter().map(|placed| placed.id))
            .collect();
        // `placed` is in file order, so each follows a survivor or the one
        // before it in the list.
        let mut follows: AHashMap<Option<EntityId>, usize> = AHashMap::new();
        for (index, placed) in self.placed.iter().enumerate() {
            if follows.insert(placed.after, index).is_some() {
                return Err(PatchError::Malformed(placed.id));
            }
        }
        // Of the types that gain an instance: how many the file has so far.
        let mut counts: AHashMap<String, usize> = AHashMap::new();
        let mut kind: AHashMap<EntityId, String> = AHashMap::new();
        for placed in &self.placed {
            let key = placed.entity.type_name.to_ascii_uppercase();
            if !counts.contains_key(&key) {
                for id in model.ids_of_type(&key) {
                    kind.insert(*id, key.clone());
                }
                counts.insert(key, 0);
            }
        }
        let mut places = vec![(usize::MAX, 0); self.placed.len()];
        let mut position = 0usize;
        let mut chain = |mut at: Option<EntityId>,
                         position: &mut usize,
                         counts: &mut AHashMap<String, usize>| {
            while let Some(&index) = follows.get(&at) {
                if places[index].0 != usize::MAX {
                    break;
                }
                let placed = &self.placed[index];
                let count = counts
                    .entry(placed.entity.type_name.to_ascii_uppercase())
                    .or_default();
                places[index] = (*position, *count);
                *count += 1;
                *position += 1;
                at = Some(placed.id);
            }
        };
        chain(None, &mut position, &mut counts);
        for id in model.ids().filter(|id| !gone.contains(id)) {
            if let Some(count) = kind.get(&id).and_then(|key| counts.get_mut(key)) {
                *count += 1;
            }
            position += 1;
            chain(Some(id), &mut position, &mut counts);
        }
        // One that follows an instance that will not be there, or itself.
        match places.iter().position(|(order, _)| *order == usize::MAX) {
            Some(index) => Err(PatchError::Malformed(self.placed[index].id)),
            None => Ok(places),
        }
    }
}

/// The ids both have that a model has to take out and put back to go from
/// `before`'s order to `after`'s: all but a longest run that keeps its order.
fn moved(before: &[EntityId], after: &Model) -> AHashSet<EntityId> {
    let at: AHashMap<EntityId, usize> = after
        .ids()
        .enumerate()
        .map(|(position, id)| (id, position))
        .collect();
    let kept: Vec<(EntityId, usize)> = before
        .iter()
        .filter_map(|id| Some((*id, *at.get(id)?)))
        .collect();
    if kept.windows(2).all(|pair| pair[0].1 < pair[1].1) {
        return AHashSet::new();
    }
    // Longest increasing subsequence: `tails[k]` ends the best run of k + 1.
    let mut tails: Vec<usize> = Vec::new();
    let mut previous: Vec<Option<usize>> = vec![None; kept.len()];
    for index in 0..kept.len() {
        let slot = tails.partition_point(|tail| kept[*tail].1 < kept[index].1);
        previous[index] = slot.checked_sub(1).map(|slot| tails[slot]);
        if slot == tails.len() {
            tails.push(index);
        } else {
            tails[slot] = index;
        }
    }
    let mut out: AHashSet<EntityId> = kept.iter().map(|(id, _)| *id).collect();
    let mut at = tails.last().copied();
    while let Some(index) = at {
        out.remove(&kept[index].0);
        at = previous[index];
    }
    out
}

impl Model {
    /// Apply `patch`, made from this version of the model to another (#708).
    ///
    /// The model then is that other version: a codec writes it to the same
    /// bytes. It is one change, so a recording holds one that undoes all of it.
    ///
    /// # Errors
    ///
    /// [`PatchError`] when the patch does not fit; the model is as it was.
    pub fn apply_patch(&mut self, patch: &ModelPatch) -> Result<(), PatchError> {
        patch.check(self)?;
        let places = patch.places(self)?;
        if patch.is_empty() && patch.id_floor.0 <= self.max_id() {
            return Ok(());
        }
        if let Some(header) = &patch.header {
            self.header_mut().clone_from(header);
        }
        let out: Vec<EntityId> = patch
            .removed
            .iter()
            .map(|(id, _)| *id)
            .chain(
                patch
                    .placed
                    .iter()
                    .filter(|placed| placed.was.is_some())
                    .map(|placed| placed.id),
            )
            .collect();
        self.remove_many(&out);
        for (id, _, entity) in &patch.changed {
            self.insert(*id, entity.clone());
        }
        if !patch.placed.is_empty() {
            let placed = patch
                .placed
                .iter()
                .zip(places)
                .map(|(placed, (order, bucket))| Placed {
                    id: placed.id,
                    entity: placed.entity.clone(),
                    order,
                    bucket,
                })
                .collect();
            let undo = Step::InsertMany { placed }.apply(self);
            if self.is_recording() {
                self.record(undo);
            }
            self.bump_revision();
        }
        self.reserve_ids_through(patch.id_floor);
        Ok(())
    }
}
