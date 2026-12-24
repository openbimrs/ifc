//! Removing and restoring many entities in one pass (#601).
//!
//! File order and a type bucket are plain lists, so removing `k` entities one
//! at a time searches and shifts the tail `k` times: `O(k * N)`. Here each
//! list is walked once, from its end back to the first entry that goes, and
//! rewritten from there. A batch at the end of the file, such as one an
//! editor just created, does not touch the rest.
//!
//! The positions recorded are those before the whole batch, which is what
//! [`restore`] needs to merge the entries back in one pass.

use ahash::{AHashMap, AHashSet};

use crate::entity::Entity;
use crate::index::Footprint;
use crate::lazy::Slot;
use crate::model::Model;
use crate::value::EntityId;

/// A removed entity with the places it had before its batch was removed.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Placed {
    pub(crate) id: EntityId,
    pub(crate) entity: Entity,
    /// Position in file order.
    pub(crate) order: usize,
    /// Position in the bucket of its type.
    pub(crate) bucket: usize,
}

/// Take every entity of `ids` out of `model`, in the order given. An id that
/// names nothing, or was named before, is left out.
pub(crate) fn remove(model: &mut Model, ids: &[EntityId]) -> Vec<Placed> {
    let built = model.derived_is_built();
    let mut gone = AHashSet::with_capacity(ids.len());
    let mut buckets: AHashMap<String, usize> = AHashMap::new();
    let mut removed = Vec::with_capacity(ids.len());
    let mut footprints = Vec::new();
    for &id in ids {
        let Some(entity) = model.take_entity(id) else {
            continue;
        };
        if built {
            footprints.push((id, Footprint::of(&entity)));
        }
        gone.insert(id);
        *buckets
            .entry(entity.type_name.to_ascii_uppercase())
            .or_default() += 1;
        removed.push(Placed {
            id,
            entity,
            order: 0,
            bucket: 0,
        });
    }
    model.derived_mut().remove_many(&footprints);
    let order = extract(model.order_mut(), &gone, removed.len());
    let mut bucket = AHashMap::with_capacity(removed.len());
    for (key, count) in buckets {
        let by_type = model.by_type_mut();
        let Some(list) = by_type.get_mut(&key) else {
            continue;
        };
        bucket.extend(extract(list, &gone, count));
        if list.is_empty() {
            by_type.remove(&key);
        }
    }
    for placed in &mut removed {
        placed.order = order[&placed.id];
        placed.bucket = bucket[&placed.id];
    }
    removed
}

/// Put the entities [`remove`] took out back where they were.
pub(crate) fn restore(model: &mut Model, placed: Vec<Placed>) {
    let built = model.derived_is_built();
    let mut order = Vec::with_capacity(placed.len());
    let mut buckets: AHashMap<String, Vec<(usize, EntityId)>> = AHashMap::new();
    let mut footprints = Vec::new();
    let mut max_id = model.max_id();
    for Placed {
        id,
        entity,
        order: position,
        bucket,
    } in placed
    {
        order.push((position, id));
        buckets
            .entry(entity.type_name.to_ascii_uppercase())
            .or_default()
            .push((bucket, id));
        if built {
            footprints.push((id, Footprint::of(&entity)));
        }
        model.entities_mut().insert(id, Slot::decoded(entity));
        max_id = max_id.max(id.0);
    }
    model.derived_mut().add_many(&footprints);
    merge(model.order_mut(), order);
    for (key, entries) in buckets {
        merge(model.by_type_mut().entry(key).or_default(), entries);
    }
    model.set_max_id(max_id);
}

/// Take the `count` ids of `gone` that `list` holds out of it, with the
/// positions they had.
fn extract(
    list: &mut Vec<EntityId>,
    gone: &AHashSet<EntityId>,
    count: usize,
) -> AHashMap<EntityId, usize> {
    let mut found = AHashMap::with_capacity(count);
    let mut first = list.len();
    while found.len() < count {
        first -= 1;
        if gone.contains(&list[first]) {
            found.insert(list[first], first);
        }
    }
    let mut write = first;
    for read in first..list.len() {
        if !gone.contains(&list[read]) {
            list[write] = list[read];
            write += 1;
        }
    }
    list.truncate(write);
    found
}

/// Insert `entries` into `list` so that each ends at its position.
fn merge(list: &mut Vec<EntityId>, mut entries: Vec<(usize, EntityId)>) {
    entries.sort_unstable();
    let Some(&(first, _)) = entries.first() else {
        return;
    };
    let tail = list.split_off(first);
    list.reserve(tail.len() + entries.len());
    let mut tail = tail.into_iter();
    for (position, id) in entries {
        while list.len() < position {
            list.push(tail.next().expect("positions of a recorded removal"));
        }
        list.push(id);
    }
    list.extend(tail);
}
