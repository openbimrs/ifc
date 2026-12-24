//! Construction schedules from and to Microsoft Project and Primavera P6
//! (#475).
//!
//! A [`Plan`] stands between the XML and the model: tasks in a tree, links
//! between them, and working calendars.
//!
//! | | Read | Write |
//! | --- | --- | --- |
//! | Microsoft Project XML | [`Plan::from_msproject`] | [`Plan::to_msproject`] |
//! | Primavera P6 XML | [`Plan::from_p6`] | [`Plan::to_p6`] |
//! | IFC4, IFC4X3 | [`Plan::from_model`] | [`Plan::add_to_model`] |
//!
//! In the model a plan is an `IfcWorkSchedule` that controls its top tasks.
//! Tasks nest by `IfcRelNests`, links are `IfcRelSequence` with an
//! `IfcLagTime`, and calendars are `IfcWorkCalendar`s that control the tasks
//! that follow them.
//!
//! Nothing is scheduled here: dates are those of the source. What a plan has no
//! place for, such as resources, costs and baselines, is counted in
//! [`Plan::not_carried`], by the name it has in the source.

#![cfg(feature = "plan-exchange")]

mod model;
mod msproject;
mod p6;
mod tree;

use std::collections::BTreeMap;
use std::fmt;

use crate::AuthoringError;

pub use model::AddedPlan;

/// A schedule, apart from any format.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Plan {
    /// Its name.
    pub name: String,
    /// Its start, `2026-12-24T08:00:00`.
    pub start: Option<String>,
    /// Its finish.
    pub finish: Option<String>,
    /// The calendars tasks can follow.
    pub calendars: Vec<PlanCalendar>,
    /// The calendar of tasks that name none, as an index into `calendars`.
    pub calendar: Option<usize>,
    /// The tasks, each after the one it is part of.
    pub tasks: Vec<PlanTask>,
    /// The links between them.
    pub links: Vec<PlanLink>,
    /// What the source states and a plan has no place for, with how often.
    pub not_carried: BTreeMap<String, usize>,
}

/// A task, or a summary of tasks.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct PlanTask {
    /// Its name.
    pub name: String,
    /// Its code, such as a work breakdown code or an activity id.
    pub code: Option<String>,
    /// Notes.
    pub notes: Option<String>,
    /// The task it is part of, an index into [`Plan::tasks`].
    pub parent: Option<usize>,
    /// Whether it is a moment rather than a stretch of work.
    pub milestone: bool,
    /// Whether a delay delays the whole.
    pub critical: Option<bool>,
    /// 0 to 1000, as Microsoft Project counts.
    pub priority: Option<i64>,
    /// Scheduled start.
    pub start: Option<String>,
    /// Scheduled finish.
    pub finish: Option<String>,
    /// Working time, seconds.
    pub duration: Option<f64>,
    /// Actual start.
    pub actual_start: Option<String>,
    /// Actual finish.
    pub actual_finish: Option<String>,
    /// How much is done, 0 to 1.
    pub completion: Option<f64>,
    /// How long it can slip without delaying the whole, seconds of work.
    pub total_float: Option<f64>,
    /// Its calendar when it does not follow the plan's.
    pub calendar: Option<usize>,
}

/// Which ends a link ties.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LinkKind {
    /// The second starts when the first is finished.
    #[default]
    FinishStart,
    /// Both start together.
    StartStart,
    /// Both finish together.
    FinishFinish,
    /// The second finishes when the first starts.
    StartFinish,
}

/// A dependency.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[non_exhaustive]
pub struct PlanLink {
    /// The task before, an index into [`Plan::tasks`].
    pub before: usize,
    /// The task after.
    pub after: usize,
    /// Which ends it ties.
    pub kind: LinkKind,
    /// The time between, seconds of work; negative for an overlap.
    pub lag: f64,
}

/// When work is done.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct PlanCalendar {
    /// Its name.
    pub name: String,
    /// The hours worked on each weekday, Monday first; none on a day off.
    pub week: [Vec<Shift>; 7],
    /// Days that differ.
    pub exceptions: Vec<PlanException>,
}

/// A stretch of work on a day, `08:00:00` to `12:00:00`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Shift {
    /// When it starts.
    pub from: String,
    /// When it ends.
    pub to: String,
}

/// Days with other hours than their weekday.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct PlanException {
    /// Its name.
    pub name: Option<String>,
    /// The first day, `2026-12-24`.
    pub from: String,
    /// The last day.
    pub to: String,
    /// The hours worked; none on a holiday.
    pub shifts: Vec<Shift>,
}

/// Why a plan could not be read or written.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum PlanExchangeError {
    /// The bytes are no XML, or nest too deeply.
    Xml(String),
    /// The document is of another kind.
    WrongDocument {
        /// The root element that was expected.
        expected: &'static str,
        /// The one that is there.
        found: String,
    },
    /// A value cannot be read.
    Value {
        /// The element.
        element: String,
        /// What it holds.
        value: String,
    },
    /// A task, link or calendar names one that is not there, or the tasks are
    /// part of each other in a circle.
    Reference {
        /// The element.
        element: String,
        /// What it names.
        value: String,
    },
    /// The model is of a release that states schedules otherwise, or none.
    Schema {
        /// The `FILE_SCHEMA` token.
        token: String,
    },
    /// The entity is no `IfcWorkSchedule`.
    NoSchedule {
        /// The entity.
        entity: ifc_model::EntityId,
    },
    /// The model refused the plan.
    Authoring(AuthoringError),
}

impl fmt::Display for PlanExchangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Xml(error) => write!(f, "not readable as XML: {error}"),
            Self::WrongDocument { expected, found } => {
                write!(f, "the document is a {found:?}, not a {expected:?}")
            }
            Self::Value { element, value } => write!(f, "{element}: cannot read {value:?}"),
            Self::Reference { element, value } => {
                write!(f, "{element}: names {value:?}, which is not there")
            }
            Self::Schema { token } => write!(f, "schedules are not exchanged for {token:?}"),
            Self::NoSchedule { entity } => write!(f, "#{} is no IfcWorkSchedule", entity.0),
            Self::Authoring(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for PlanExchangeError {}

/// `PT8H0M0S` as seconds, a day being 24 hours; `None` with years or months.
fn seconds(element: &str, text: &str) -> Result<f64, PlanExchangeError> {
    text.parse::<ifc_schedule::time::Duration>()
        .ok()
        .and_then(ifc_schedule::time::Duration::as_seconds)
        .ok_or_else(|| PlanExchangeError::Value {
            element: element.to_owned(),
            value: text.to_owned(),
        })
}

/// Seconds as an ISO 8601 duration in hours, minutes and seconds.
fn duration(seconds: f64) -> String {
    let sign = if seconds < 0.0 { "-" } else { "" };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let whole = seconds.abs().round() as u64;
    format!(
        "{sign}PT{}H{}M{}S",
        whole / 3600,
        whole / 60 % 60,
        whole % 60
    )
}
