//! Schema-agnostic edit operations: update an existing entity's attributes
//! or remove it, without corrupting the derived by-type index.
//!
//! # Why not a raw `&mut Entity`
//!
//! `Model.get_mut` cannot exist as a bare accessor: an entity's `type_name`
//! is also a key into `Model::by_type`, so mutating the type field through a
//! `&mut Entity` would silently desynchronize the index (`ids_of_type` keeps
//! reporting the old type, or both). Every write therefore goes through this
//! module, which knows how to keep the index correct.
//!
//! # What is NOT checked here
//!
//! These operations are schema-agnostic: they trust the caller with slot
//! indices and don't know an entity's declared attribute count. Reference
//! integrity, arity, and declared-type checks are `ifc-author`'s job on
//! construction (`EntityBuilder`) and
//! `ifc-validate`'s job on audit. This is the primitive both build on.

use crate::entity::Entity;
use crate::index::Footprint;
use crate::model::Model;
use crate::mutation::{batch, Step};
use crate::value::{EntityId, Value};

impl Model {
    /// Set one positional attribute on an existing entity.
    ///
    /// Returns the value previously at that slot, or `None` if `id` does not
    /// name an entity in this model. Growing past the entity's current
    /// attribute count pads with [`Value::Null`], matching how STEP itself
    /// treats a missing trailing optional attribute.
    ///
    /// Does not touch `type_name`, so the by-type index stays correct without
    /// needing to run the same reindex logic [`Model::insert`] does. Renaming
    /// an entity's type is a structural change, not an attribute edit: use
    /// [`Model::retype`].
    ///
    /// ```
    /// use ifc_model::{Entity, EntityId, Model, Value};
    ///
    /// let mut model = Model::new();
    /// let id = model.push(Entity::new("IFCCARTESIANPOINT", vec![Value::List(vec![
    ///     Value::Real(0.0), Value::Real(0.0),
    /// ])]));
    ///
    /// let previous = model.set_attribute(id, 0, Value::List(vec![
    ///     Value::Real(10.0), Value::Real(20.0),
    /// ]));
    /// assert!(previous.is_some());
    /// let coords = model.get(id).unwrap().attribute(0).unwrap().as_list().unwrap();
    /// assert_eq!(coords[0].as_f64(), Some(10.0));
    /// ```
    ///
    /// # Panics
    ///
    /// If `index` is `usize::MAX`, before anything is written.
    pub fn set_attribute(&mut self, id: EntityId, index: usize, value: Value) -> Option<Value> {
        // Before any write: a panic must leave the entity as it was.
        let width = slot_width(index);
        let recording = self.is_recording();
        let built = self.derived_is_built();
        let entity = self.entity_mut(id)?;
        let before = built.then(|| Footprint::of_slots(entity, &[index]));
        let len = entity.attributes.len();
        if index >= len {
            entity.attributes.resize(width, Value::Null);
        }
        let previous = std::mem::replace(&mut entity.attributes[index], value);
        let after = built.then(|| Footprint::of_slots(entity, &[index]));
        self.note_write(id, before, after);
        if recording {
            let value = (index < len).then(|| previous.clone());
            self.record(Step::Slot {
                id,
                slot: index,
                value,
                len,
            });
        }
        self.bump_revision();
        Some(previous)
    }

    /// Apply several attribute edits to one entity as a single unit.
    ///
    /// `edits` are applied in order; a later edit to the same slot wins. This
    /// exists because a caller updating several attributes wants to do it in
    /// one lookup rather than repeating [`Model::set_attribute`]'s entity
    /// lookup per field — the practical difference for callers is that this
    /// is one indexmap probe instead of N, not a transactional guarantee
    /// (there is nothing to roll back: slot writes cannot themselves fail).
    ///
    /// Returns the previous values in `edits` order, or `None` if `id` does
    /// not name an entity. An empty `edits` changes nothing, revision
    /// included.
    ///
    /// # Panics
    ///
    /// If any index is `usize::MAX`, before anything is written.
    pub fn set_attributes(
        &mut self,
        id: EntityId,
        edits: impl IntoIterator<Item = (usize, Value)>,
    ) -> Option<Vec<Value>> {
        let recording = self.is_recording();
        let built = self.derived_is_built();
        let edits: Vec<(usize, Value)> = edits.into_iter().collect();
        // Before any write: a panic must leave the entity as it was.
        for (index, _) in &edits {
            slot_width(*index);
        }
        let slots: Vec<usize> = if built {
            edits.iter().map(|(index, _)| *index).collect()
        } else {
            Vec::new()
        };
        let entity = self.entity_mut(id)?;
        let before = built.then(|| Footprint::of_slots(entity, &slots));
        let mut previous = Vec::new();
        let mut steps = Vec::new();
        for (index, value) in edits {
            let len = entity.attributes.len();
            if index >= len {
                entity.attributes.resize(index + 1, Value::Null);
            }
            let old = std::mem::replace(&mut entity.attributes[index], value);
            if recording {
                steps.push(Step::Slot {
                    id,
                    slot: index,
                    value: (index < len).then(|| old.clone()),
                    len,
                });
            }
            previous.push(old);
        }
        if previous.is_empty() {
            // Nothing written: no change to count or to undo.
            return Some(previous);
        }
        let after = built.then(|| Footprint::of_slots(entity, &slots));
        self.note_write(id, before, after);
        for step in steps {
            self.record(step);
        }
        self.bump_revision();
        Some(previous)
    }

    /// Shorten an entity's record to its first `len` attributes.
    ///
    /// Returns the dropped tail in slot order, or `None` if `id` does not
    /// name an entity. A record of `len` attributes or fewer is left alone:
    /// `Some(vec![])`, no revision bump, nothing recorded.
    ///
    /// Recorded like every write, so [`Inverse`](crate::Inverse), history and
    /// [`Model::preview`] restore the dropped tail exactly. Like
    /// [`Model::set_attribute`] it does not check the declared attribute
    /// count: that is the caller's concern.
    ///
    /// ```
    /// use ifc_model::{Entity, Model, Value};
    ///
    /// let mut model = Model::new();
    /// let id = model.push(Entity::new("IFCWALL", vec![
    ///     Value::Null, Value::Integer(1), Value::Integer(2),
    /// ]));
    /// let tail = model.truncate_attributes(id, 1).unwrap();
    /// assert_eq!(tail.len(), 2);
    /// assert_eq!(model.get(id).unwrap().attributes.len(), 1);
    /// ```
    pub fn truncate_attributes(&mut self, id: EntityId, len: usize) -> Option<Vec<Value>> {
        let recording = self.is_recording();
        let built = self.derived_is_built();
        let entity = self.entity_mut(id)?;
        let old_len = entity.attributes.len();
        if len >= old_len {
            return Some(Vec::new());
        }
        let dropped: Vec<usize> = (len..old_len).collect();
        let before = built.then(|| Footprint::of_slots(entity, &dropped));
        let tail = entity.attributes.split_off(len);
        let after = built.then(|| Footprint::of_slots(entity, &[]));
        self.note_write(id, before, after);
        if recording {
            // Descending, so `end_recording`'s reversal restores ascending.
            for (offset, value) in tail.iter().enumerate().rev() {
                let slot = len + offset;
                self.record(Step::Slot {
                    id,
                    slot,
                    value: Some(value.clone()),
                    len: slot + 1,
                });
            }
        }
        self.bump_revision();
        Some(tail)
    }

    /// Change an entity's type in place, keeping its id and attributes.
    ///
    /// Reindexes `by_type` so `ids_of_type` reflects the new type immediately
    /// -- the operation [`Model::insert`] already performs when an id is
    /// reused with a different type, exposed here without requiring the
    /// caller to reconstruct the whole entity.
    ///
    /// Returns the previous type name, or `None` if `id` does not name an
    /// entity.
    pub fn retype(
        &mut self,
        id: EntityId,
        type_name: impl Into<std::sync::Arc<str>>,
    ) -> Option<std::sync::Arc<str>> {
        let recording = self.is_recording();
        let entity = self.entity_mut(id)?;
        let previous = entity.type_name.clone();
        let new_name = type_name.into();
        #[cfg(feature = "authored-dump")]
        crate::authored_dump::record(&new_name, "retype");
        if previous.eq_ignore_ascii_case(&new_name) {
            entity.type_name = new_name;
            if recording {
                self.record(Step::Retype {
                    id,
                    type_name: previous.clone(),
                    bucket: 0,
                });
            }
            self.bump_revision();
            return Some(previous);
        }
        entity.type_name = new_name.clone();

        let old_key = previous.to_ascii_uppercase();
        let new_key = new_name.to_ascii_uppercase();
        if recording {
            let bucket = self.bucket_position(&old_key, id);
            self.record(Step::Retype {
                id,
                type_name: previous.clone(),
                bucket,
            });
        }
        self.unindex(&old_key, id);
        self.by_type_mut().entry(new_key).or_default().push(id);
        self.bump_revision();

        Some(previous)
    }

    /// Remove an entity entirely.
    ///
    /// Returns the removed entity, or `None` if `id` was not present. Leaves
    /// every reference to `id` from other entities dangling -- detect those
    /// with [`Model::dangling_references`] after a batch of removals, the
    /// same way a codec would detect them in a hand-edited file.
    pub fn remove(&mut self, id: EntityId) -> Option<Entity> {
        let recording = self.is_recording();
        let built = self.derived_is_built();
        let entity = self.take_entity(id)?;
        self.note_write(id, built.then(|| Footprint::of(&entity)), None);
        let key = entity.type_name.to_ascii_uppercase();
        // From the end, like the undo of a batch: ids are unique, so the
        // position is the same and the common one is near the end.
        let position = self
            .order_mut()
            .iter()
            .rposition(|existing| *existing == id);
        if recording {
            // `take_entity` already left storage, so the bucket and file
            // positions are read from the indices, which still list `id`.
            let bucket = self.bucket_position(&key, id);
            let order = position.expect("an entity in storage is in file order");
            self.record(Step::Insert {
                id,
                entity: entity.clone(),
                order,
                bucket,
            });
        }
        self.unindex(&key, id);
        if let Some(position) = position {
            self.order_mut().remove(position);
        }
        self.bump_revision();
        Some(entity)
    }

    /// Remove many entities in one pass over the file order.
    ///
    /// The result is that of [`Model::remove`] for each id in turn, but the
    /// cost is that of the entities and the part of the file from the first
    /// of them on, once, not once per entity. Returns the removed entities in
    /// the order given; an id that names nothing, or is given twice, is left
    /// out the second time. References to them dangle as after
    /// [`Model::remove`].
    pub fn remove_many(&mut self, ids: &[EntityId]) -> Vec<(EntityId, Entity)> {
        if let [id] = ids {
            // One entity: `remove` needs no set.
            return self.remove(*id).map(|e| (*id, e)).into_iter().collect();
        }
        let placed = batch::remove(self, ids);
        if placed.is_empty() {
            return Vec::new();
        }
        if self.is_recording() {
            self.record(Step::InsertMany {
                placed: placed.clone(),
            });
        }
        self.bump_revision();
        placed.into_iter().map(|p| (p.id, p.entity)).collect()
    }
}

/// The attribute count that holds slot `index`; panics, rather than wrap,
/// for an index no entity can hold.
fn slot_width(index: usize) -> usize {
    index
        .checked_add(1)
        .expect("an attribute index must be below usize::MAX")
}
