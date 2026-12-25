//! What is wrong with a model that is valid: beside the other models of a
//! project, or on its own (#734).
//!
//! [`Survey::of`] measures a model from its placements and stated values,
//! without any geometry. [`Survey::examine`] looks at one model,
//! [`Survey::compare`] at one beside a reference that is taken to be right.
//! Both return [`Diagnosis`] values: a [`Problem`] with what was measured, and
//! the [`Fix`]es that fit. Nothing is changed until [`Fix::apply`] is called.
//!
//! A diagnosis is made only where the measurements carry it. Two models that
//! overlap by half say nothing about their frames, and nothing is reported.

#![cfg(feature = "doctor")]

mod compare;
mod fix;
mod problem;
mod survey;

pub use fix::Fix;
pub use problem::{Diagnosis, Problem};
pub use survey::{Extent, Storey, Survey};
