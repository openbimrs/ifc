//! What one unit of an IFC file means in SI (#590).
//!
//! `ifc-geometry` and `ifc-properties` may not depend on each other, and both
//! need the project's units. They share this reader, so that one file cannot
//! have a scale in one and none in the other by accident.
//!
//! # Two strictnesses, one conversion
//!
//! - [`UnitReader::new`] reads against the release the caller bound: every
//!   record has the release's exact slots, every constant is one it declares.
//!   [`UnitReader::project_unit`] refuses an assignment with any unit it cannot
//!   classify.
//! - [`length_and_angle`] needs no release. The records a length or a plane
//!   angle unit is made of have the same slots in every bundled release (pinned
//!   by a test over all of them), and models without a header have geometry too. It
//!   refuses what makes one of the two factors doubtful: a wrong number of
//!   slots, a contradiction of `Dimensions`, a record the reader reported. Any
//!   other unit of the assignment may be broken.
//!
//! # Refusals
//!
//! Every refusal is a [`UnitError`]; no factor is ever assumed. A unit with an
//! offset has no factor and is refused (#110).

mod damage;
mod error;
mod project;
mod refs;
mod resolve;
#[doc(hidden)]
pub mod select;
pub mod si;

pub use error::UnitError;
pub use project::{length_and_angle, LengthAndAngle};
pub use resolve::{Resolved, UnitReader};
