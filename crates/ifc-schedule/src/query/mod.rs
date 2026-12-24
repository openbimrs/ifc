//! Bounded, deterministic schedule queries.
//!
//! ## Internal split
//!
//! - `timeline.rs`: membership, start/end tasks, and execution ordering.
//! - `structure.rs`: nesting, scope and calendars, read in one pass.

pub(crate) mod structure;
mod timeline;

pub use timeline::{
    assigns as assigns_slot, end_tasks, execution_order, nests as nests_slot,
    process_execution_order, start_tasks, subtasks_of, tasks_of_schedule,
};
