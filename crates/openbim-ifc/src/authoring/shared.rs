//! Who uses an entity that many use, kept over a batch (#743).
//!
//! A storey's placement or a common direction is used by every wall. Each
//! product a batch removes asks who still needs it, and listing them anew
//! costs all walls per removed wall. So the users of such an entity are read
//! once and then brought up to date with the records the batch rewrote since.

use std::collections::{BTreeSet, HashMap};

use ifc_model::EntityId;

use super::cascade::Cascade;
use super::kinds::{loses_an_end, Kind, Kinds};
use super::plan::Planner;
use super::report::KeptEntity;

/// An entity with fewer referrers is asked about directly.
const MANY: usize = 64;

/// The users of one entity as the batch leaves it at `seen`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Users {
    /// How many of the overlay's rewrites this knows of.
    seen: usize,
    /// Those that are no relationship and need it.
    records: BTreeSet<EntityId>,
    /// The relationships naming it. Whether one needs it depends on what else
    /// is going, so that is asked each time.
    relationships: BTreeSet<EntityId>,
}

/// The entities many use, by id.
#[derive(Debug, Default)]
pub(super) struct Shared(HashMap<EntityId, Users>);

impl Planner<'_, '_> {
    fn classify(&self, kinds: &Kinds<'_>, users: &mut Users, by: EntityId, id: EntityId) {
        let Some(record) = self.view.get(by) else {
            return;
        };
        if kinds.of(&record.type_name) == Kind::Relationship {
            users.relationships.insert(by);
        } else if self.needs(kinds, record, id) {
            users.records.insert(by);
        }
    }

    /// `ask` about the users of `id` as the batch leaves them; `None` when it
    /// has few referrers.
    fn with_users<T>(
        &self,
        kinds: &Kinds<'_>,
        id: EntityId,
        ask: impl FnOnce(&Users) -> T,
    ) -> Option<T> {
        let mut shared = self.shared.borrow_mut();
        let rewritten = self.view.rewritten();
        if let Some(users) = shared.0.get_mut(&id) {
            for by in &rewritten[users.seen..] {
                users.records.remove(by);
                users.relationships.remove(by);
                if self.view.rewritten_refers(*by, id) {
                    self.classify(kinds, users, *by, id);
                }
            }
            users.seen = rewritten.len();
            return Some(ask(users));
        }
        if self.view.referrers_at_most(id) < MANY {
            return None;
        }
        let mut users = Users {
            seen: rewritten.len(),
            ..Users::default()
        };
        for by in self.view.referrers(id) {
            self.classify(kinds, &mut users, by, id);
        }
        Some(ask(shared.0.entry(id).or_insert(users)))
    }

    /// Whether anything that stays needs `id`, an entity many use; `None` when
    /// it has few referrers.
    pub(super) fn many_need(
        &self,
        kinds: &Kinds<'_>,
        cascade: &mut Cascade,
        id: EntityId,
    ) -> Option<bool> {
        let (ends, removed) = cascade.ends_and_removed();
        self.with_users(kinds, id, |users| {
            users.records.iter().any(|by| !removed.contains(by))
                || users
                    .relationships
                    .iter()
                    .filter(|by| !removed.contains(by))
                    .any(|by| {
                        self.view
                            .get(*by)
                            .is_some_and(|record| ends.lost(*by, record, removed, Some(id)))
                    })
        })
    }

    /// The first [`KeptEntity::MAX_USERS`] entities that need `id`, by id, and
    /// the number of all. Asked once the removal is staged.
    pub(super) fn first_users(&self, kinds: &Kinds<'_>, id: EntityId) -> (Vec<EntityId>, usize) {
        let nothing = BTreeSet::new();
        let found = self.with_users(kinds, id, |users| {
            let relationships: Vec<EntityId> = users
                .relationships
                .iter()
                .copied()
                .filter(|by| {
                    self.view
                        .get(*by)
                        .is_some_and(|record| loses_an_end(record, &|other| other == id))
                })
                .collect();
            let count = users.records.len() + relationships.len();
            let mut first: Vec<EntityId> = users
                .records
                .iter()
                .copied()
                .take(KeptEntity::MAX_USERS)
                .chain(relationships)
                .collect();
            first.sort_unstable();
            first.truncate(KeptEntity::MAX_USERS);
            (first, count)
        });
        let full = || {
            let mut users = self.users(kinds, &nothing, id);
            let count = users.len();
            users.truncate(KeptEntity::MAX_USERS);
            (users, count)
        };
        let found = found.unwrap_or_else(full);
        debug_assert_eq!(found, full(), "the kept users of {id} differ from a scan");
        found
    }
}
