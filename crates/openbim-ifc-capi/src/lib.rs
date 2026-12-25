//! Versioned C ABI for the IFC facade (ADR 0013, #38).
//!
//! Every export is prefixed `openbim_ifc_v0_1_` and follows the conventions
//! of Axiolid's C ABI (its ADR 0040), so a native host can use both the same
//! way:
//!
//! - Models are opaque non-zero `u64` handles, never Rust addresses. A stale
//!   or twice-destroyed handle is [`OpenbimIfcStatus::InvalidHandle`].
//! - The caller owns every output buffer. Each such call writes the size it
//!   needs to `out_required` first; a null buffer with capacity 0 is the size
//!   query, and a short buffer is [`OpenbimIfcStatus::BufferTooSmall`]. No
//!   Rust allocation crosses the boundary, so there is no free function.
//! - Every export runs inside `catch_unwind`; a panic becomes
//!   [`OpenbimIfcStatus::Panic`] and never unwinds into C.
//! - C integers are validated as integers, never read as Rust enums.
//!
//! Attribute values cross as a *value tape*: a flat pre-order array of
//! [`OpenbimIfcValueNode`] plus one byte buffer holding every string. See
//! [`tape`] for the encoding, which carries the same kinds as the other
//! bindings so `$`/`*`, `.U.`/`.F.` and typed wrappers stay distinct.
//!
//! Reading and writing caller-provided C buffers cannot be done without
//! `unsafe`, so this crate's unsafe surface is its whole export set. It is
//! not the only unsafe code in the workspace: the opt-in memory-mapped read
//! (`ifc_step::StepReader::read_path_mapped`, wrapped by
//! `openbim-ifc-binding-core` and `openbim-ifc-py`) is an `unsafe fn` too,
//! because another process may change a mapped file. Here, each dereference
//! sits in `buffer` or directly beside its null/length check, with a
//! `SAFETY` comment.
//!
//! The conventions above mirror Axiolid's ADR 0040 on purpose. A divergence
//! needs its reason recorded in the module docs or an ADR. ABI 0.1 symbols
//! are frozen once released: a change adds `openbim_ifc_v0_2_` exports rather
//! than altering a `v0_1_` one.

#![deny(unsafe_op_in_unsafe_fn)]

mod alignments;
mod attributes;
mod authoring;
mod buffer;
mod checks;
mod copying;
mod curves;
mod domains;
mod edits;
mod errors;
mod geometry;
mod governance;
mod graph;
mod header;
mod history;
mod ifczip;
mod inverse;
mod layers;
mod model;
mod open;
mod options;
mod patch;
mod registry;
mod relations;
mod removal;
mod resources;
mod schedule;
mod schema_info;
mod sections;
mod selector;
mod status;
mod structural;
mod styles;
mod table;
pub mod tape;
mod tools;
mod units;
mod xml;

pub use alignments::*;
pub use attributes::*;
pub use authoring::*;
pub use checks::*;
pub use copying::*;
pub use curves::*;
pub use domains::*;
pub use edits::*;
pub use errors::*;
pub use geometry::*;
pub use governance::*;
pub use graph::*;
pub use header::*;
pub use history::*;
pub use ifczip::*;
pub use inverse::*;
pub use layers::*;
pub use model::*;
pub use open::*;
pub use options::*;
pub use patch::*;
pub use relations::*;
pub use removal::*;
pub use resources::*;
pub use schedule::*;
pub use schema_info::*;
pub use sections::*;
pub use selector::*;
pub use status::{OpenbimIfcStatus, OpenbimIfcVersion};
pub use structural::*;
pub use styles::*;
pub use table::*;
pub use tape::OpenbimIfcValueNode;
pub use tools::*;
pub use units::*;
pub use xml::*;

/// Opt-in allocator (feature `rusty_alloc`, off by default). It only covers
/// this library's Rust allocations; the host's `malloc` is untouched, and
/// no Rust allocation crosses the ABI, so the host never frees one. See
/// #49 for the measurements.
#[cfg(test)]
mod authoring_tests;
#[cfg(test)]
mod capability_tests;
#[cfg(test)]
mod copying_tests;
#[cfg(test)]
mod domain_tests;
#[cfg(test)]
mod geometry_tests;
#[cfg(test)]
mod graph_tests;
#[cfg(test)]
mod history_tests;
#[cfg(test)]
mod inverse_tests;
#[cfg(test)]
mod plain_tests;
#[cfg(test)]
mod relations_tests;
#[cfg(test)]
mod removal_tests;
#[cfg(test)]
mod selector_tests;
#[cfg(test)]
mod table_tests;
#[cfg(test)]
mod tools_tests;
#[cfg(test)]
mod units_tests;

#[cfg(feature = "rusty_alloc")]
#[global_allocator]
static ALLOCATOR: rusty_alloc_api::RustyAlloc = rusty_alloc_api::RustyAlloc;
