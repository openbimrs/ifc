//! Mutation: checked edits to entities already in the model.
//!
//! ## Internal split
//!
//! - `edit.rs`: schema-agnostic edit operations (`set_attribute`, `retype`,
//!   `truncate_attributes`, `remove`) — the mutable counterpart to `insert`/`push`.
//! - `transaction.rs`: preflight and atomic commit; truncations and the header
//!   are staged beside the edits, not as `Edit` variants.
//! - `conflict.rs`: ID/reference/index conflict diagnostics.
//!
//! - `batch.rs`: removing and restoring many entities in one pass (`remove_many`).
//! - `step.rs`: crate-private primitive writes stored as their own inverse.
//! - `record.rs`: `begin_recording` / `end_recording` on `Model`.
//! - `inverse.rs`: `Inverse`, the recorded undo of a run of writes.
//! - `patch.rs`: `ModelPatch`, a change carried to another copy of the model.
//! - `history.rs`: `History`, a bounded undo and redo stack of inverses.
//! - `preview.rs`: `Model::preview`, a change that is always rolled back,
//!   revision included.
//!
//! `edit.rs`, `record.rs` and `preview.rs` add inherent `Model` methods; `transaction.rs`
//! owns the batched authoring contract. The public items are re-exported at
//! the crate root.

mod batch;
mod conflict;
mod edit;
mod history;
mod inverse;
mod patch;
mod preview;
mod record;
mod step;
mod transaction;

pub use conflict::Conflict;
pub use history::{History, HistoryError};
pub use inverse::{Inverse, InverseError, Restored};
pub use patch::{BaseCheck, Fingerprint, ModelPatch, PatchBase, PatchError, PlacedEntity};
pub(crate) use record::{Recording, Segment};
pub(crate) use step::Step;
pub use transaction::{Applied, Edit, Transaction};
