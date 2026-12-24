//! Early and late dates, float and the critical path of a schedule (#488).
//!
//! [`critical_path`] runs a forward and a backward pass over the
//! `IfcRelSequence`s between the tasks that do the work: those without
//! subtasks. Everything is planned in **whole days**. A task of five working
//! days that starts on a Monday finishes on that Friday, both days worked.
//!
//! # Durations and calendars
//!
//! A task takes its `IfcTaskTime.ScheduleDuration`; without one, a milestone
//! takes no time, and a task that states its `ScheduleStart` and
//! `ScheduleFinish` takes the days between them on its calendar. A duration of
//! `ELAPSEDTIME` counts every day, any other the days worked on the task's
//! calendar: the `IfcWorkCalendar` assigned to it, else to the task it is
//! nested in, else to the schedule. [`PlannedTask::calendar`] names it; a task
//! without one works every day.
//!
//! # Links
//!
//! `FINISH_START` with no lag starts the successor on the first day after the
//! predecessor's last; the other three types follow the same reading. A lag is
//! a duration on the successor's calendar, or a ratio of the predecessor's
//! duration, and may be negative.
//!
//! # What does not count
//!
//! Dates the file states are not constraints: `ScheduleStart`, `EarlyStart`
//! and the rest are results of an earlier plan. The one date given is the
//! first day the project can work on. Resources are not levelled.
//!
//! # What is refused
//!
//! [`PlanError`] names the task or sequence that cannot be planned: a loop, a
//! sequence without one of the four types, one that ends at a summary task,
//! a task without a duration, and a duration or lag that is not a whole number
//! of days. Hours are not turned into days, because the file does not say how
//! many make one.

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::rc::Rc;

use ifc_model::{EntityId, Model};

use crate::calendar::{read_work_calendars, CalendarError, WorkingDays};
use crate::error::ScheduleReadError;
use crate::query::structure::Structure;
use crate::sequence::{find_cycle, sequences, Sequence, SequenceType};
use crate::task::{tasks, DurationType, Task};
use crate::time::{Date, DateTime, Duration, TimeError};

/// The plan of a schedule.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CriticalPath {
    /// Each planned task, a predecessor before its successors.
    pub tasks: Vec<PlannedTask>,
    /// The last day worked.
    pub finish: Date,
}

impl CriticalPath {
    /// The tasks without float, in order: what the finish depends on.
    pub fn critical(&self) -> impl Iterator<Item = &PlannedTask> {
        self.tasks.iter().filter(|task| task.is_critical())
    }

    /// The plan of `task`.
    #[must_use]
    pub fn task(&self, task: EntityId) -> Option<&PlannedTask> {
        self.tasks.iter().find(|planned| planned.task == task)
    }
}

/// When one task can and must be done.
///
/// The dates are days worked, first and last. A milestone has one day, the
/// first that follows what it waits for, for all four of its pairs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct PlannedTask {
    /// The `IfcTask`.
    pub task: EntityId,
    /// The `IfcWorkCalendar` it was planned on.
    pub calendar: Option<EntityId>,
    /// The days it takes.
    pub duration: u32,
    /// The first day it can start.
    pub early_start: Date,
    /// Its last day when it does.
    pub early_finish: Date,
    /// The last day it can start without moving the project's finish.
    pub late_start: Date,
    /// Its last day when it does.
    pub late_finish: Date,
    /// The days it works on by which it can slip without moving the finish.
    pub total_float: u32,
    /// The same without moving any successor's early dates.
    pub free_float: u32,
}

impl PlannedTask {
    /// Whether any delay moves the project's finish.
    #[must_use]
    pub const fn is_critical(&self) -> bool {
        self.total_float == 0
    }
}

/// Why a schedule cannot be planned.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PlanError {
    /// The header or the sequence graph could not be read.
    Read(ScheduleReadError),
    /// A calendar cannot be evaluated.
    Calendar(CalendarError),
    /// There is no task to plan.
    Empty,
    /// A task states no duration, nor a start and a finish.
    NoDuration {
        /// The task.
        task: EntityId,
    },
    /// A date or duration is no text of its type.
    Text {
        /// The task or sequence.
        entity: EntityId,
        /// What is wrong.
        error: TimeError,
    },
    /// A duration or lag is no whole number of days.
    NotWholeDays {
        /// The task or sequence.
        entity: EntityId,
    },
    /// A sequence has no type a plan can follow.
    SequenceType {
        /// The `IfcRelSequence`.
        sequence: EntityId,
    },
    /// A sequence starts or ends at a task that has subtasks, which is done
    /// when they are.
    SummaryTask {
        /// The `IfcRelSequence`.
        sequence: EntityId,
        /// The summary task.
        task: EntityId,
    },
    /// A calendar runs out of working days before the plan does.
    CalendarEnds {
        /// The task that needs another day.
        task: EntityId,
    },
}

impl fmt::Display for PlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(error) => write!(f, "{error}"),
            Self::Calendar(error) => write!(f, "{error}"),
            Self::Empty => f.write_str("the schedule has no task to plan"),
            Self::NoDuration { task } => write!(
                f,
                "task {task} states no ScheduleDuration, nor a ScheduleStart and ScheduleFinish"
            ),
            Self::Text { entity, error } => write!(f, "{entity}: {error}"),
            Self::NotWholeDays { entity } => {
                write!(f, "{entity}: the duration is no whole number of days")
            }
            Self::SequenceType { sequence } => write!(
                f,
                "sequence {sequence} has none of the four sequence types a plan follows"
            ),
            Self::SummaryTask { sequence, task } => write!(
                f,
                "sequence {sequence} ends at {task}, a summary of other tasks"
            ),
            Self::CalendarEnds { task } => {
                write!(f, "the calendar of task {task} has no further working day")
            }
        }
    }
}

impl std::error::Error for PlanError {}

impl From<ScheduleReadError> for PlanError {
    fn from(error: ScheduleReadError) -> Self {
        Self::Read(error)
    }
}

/// Plan the tasks of `schedule`, or every task of the model, from `start` on.
///
/// The tasks of an `IfcWorkSchedule` are those assigned to it and everything
/// nested in them; a sequence that leaves them is not followed. See the module
/// docs for how durations, calendars and links are read.
///
/// # Errors
///
/// [`PlanError`].
pub fn critical_path(
    model: &Model,
    schedule: Option<EntityId>,
    start: Date,
) -> Result<CriticalPath, PlanError> {
    let network = Network::read(model, schedule)?;
    let early = network.forward(start.days())?;
    let end = early.iter().map(|span| span.finish).max();
    let end = end.ok_or(PlanError::Empty)?;
    let late = network.backward(end, None)?;
    let free = network.backward(end, Some(&early))?;

    let date = |day: i64, i: usize| {
        Date::from_days(day).ok_or(PlanError::CalendarEnds {
            task: network.nodes[i].task,
        })
    };
    let mut planned = Vec::with_capacity(network.nodes.len());
    for &i in &network.order {
        let node = &network.nodes[i];
        // The last day of a span; a milestone's only one.
        let last = |span: Span| span.finish - i64::from(node.duration > 0);
        let float = |latest: Span| node.days.between(early[i].start, latest.start);
        planned.push(PlannedTask {
            task: node.task,
            calendar: node.calendar,
            duration: node.duration,
            early_start: date(early[i].start, i)?,
            early_finish: date(last(early[i]), i)?,
            late_start: date(late[i].start, i)?,
            late_finish: date(last(late[i]), i)?,
            total_float: float(late[i]),
            free_float: float(free[i]),
        });
    }
    Ok(CriticalPath {
        finish: date(end - i64::from(end > start.days()), 0)?,
        tasks: planned,
    })
}

/// From the first day of a task to the day after its last, as days since
/// 1970-01-01: boundaries between days, so that no time is no distance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Span {
    start: i64,
    finish: i64,
}

/// The days something counts.
#[derive(Debug, Clone)]
enum Days {
    Every,
    Of(Rc<WorkingDays>),
}

/// How far a search for a working day goes: 100 years.
const HORIZON: i64 = 36_525;

impl Days {
    fn counts(&self, day: i64) -> bool {
        match self {
            Self::Every => true,
            Self::Of(days) => Date::from_days(day).is_some_and(|date| days.is_working_day(date)),
        }
    }

    /// The first counted day from `at` on.
    fn next(&self, at: i64) -> Option<i64> {
        (at..=at + HORIZON).find(|day| self.counts(*day))
    }

    /// The last counted day before `at`.
    fn before(&self, at: i64) -> Option<i64> {
        (at - HORIZON..at).rev().find(|day| self.counts(*day))
    }

    /// The boundary after `count` counted days from `at` on.
    fn after(&self, mut at: i64, count: u32) -> Option<i64> {
        for _ in 0..count {
            at = self.next(at)? + 1;
        }
        Some(at)
    }

    /// The boundary before `count` counted days that end by `at`.
    fn back(&self, mut at: i64, count: u32) -> Option<i64> {
        for _ in 0..count {
            at = self.before(at)?;
        }
        Some(at)
    }

    /// The counted days from boundary `from` to `to`.
    fn between(&self, from: i64, to: i64) -> u32 {
        let days = (from..to).filter(|day| self.counts(*day)).count();
        u32::try_from(days).unwrap_or(u32::MAX)
    }

    /// `at` moved by a lag.
    fn shift(&self, at: i64, lag: i64) -> Option<i64> {
        let count = u32::try_from(lag.unsigned_abs()).ok()?;
        if lag >= 0 {
            self.after(at, count)
        } else {
            self.back(at, count)
        }
    }

    /// The latest boundary that [`Self::shift`] by `lag` leaves at `limit` or
    /// before.
    fn unshift(&self, limit: i64, lag: i64) -> Option<i64> {
        let count = u32::try_from(lag.unsigned_abs()).ok()?;
        if lag >= 0 {
            return self.back(limit, count);
        }
        // Back `count` days from the answer is the last counted day that is
        // `limit` or earlier.
        let first = self.before(limit + 1)?;
        self.next(self.after(first + 1, count - 1)?)
    }
}

struct Node {
    task: EntityId,
    calendar: Option<EntityId>,
    duration: u32,
    /// What its duration counts.
    days: Days,
    /// Its calendar, which a lag into it counts.
    calendar_days: Days,
}

struct Link {
    from: usize,
    to: usize,
    kind: SequenceType,
    lag: i64,
    /// Whether the lag counts every day.
    elapsed: bool,
}

struct Network {
    nodes: Vec<Node>,
    links: Vec<Link>,
    /// The links that end at each node, and those that start from it.
    into: Vec<Vec<usize>>,
    out_of: Vec<Vec<usize>>,
    /// Every node after its predecessors.
    order: Vec<usize>,
}

impl Network {
    fn read(model: &Model, schedule: Option<EntityId>) -> Result<Self, PlanError> {
        let structure = Structure::read(model, schedule)?;
        let mut calendars = Calendars::default();
        let mut nodes = Vec::new();
        let mut index = HashMap::new();
        for task in tasks(model)? {
            let id = task.id();
            if !structure.planned(id) {
                continue;
            }
            let calendar = structure.calendar_of(id, schedule);
            let calendar_days = calendars.days(model, calendar)?;
            let (duration, elapsed) = duration(&task, model, &calendar_days)?;
            index.insert(id, nodes.len());
            nodes.push(Node {
                task: id,
                calendar,
                duration,
                days: if elapsed {
                    Days::Every
                } else {
                    calendar_days.clone()
                },
                calendar_days,
            });
        }
        let mut links = Vec::new();
        for sequence in sequences(model)? {
            let ends = [sequence.predecessor, sequence.successor];
            if let Some(summary) = ends.into_iter().find(|id| structure.is_summary(*id)) {
                return Err(PlanError::SummaryTask {
                    sequence: sequence.id,
                    task: summary,
                });
            }
            let [Some(&from), Some(&to)] = ends.map(|id| index.get(&id)) else {
                continue;
            };
            links.push(Link::new(&sequence, from, to, nodes[from].duration)?);
        }
        let (mut into, mut out_of) = (vec![Vec::new(); nodes.len()], vec![Vec::new(); nodes.len()]);
        for (k, link) in links.iter().enumerate() {
            into[link.to].push(k);
            out_of[link.from].push(k);
        }
        let mut waiting: Vec<usize> = into.iter().map(Vec::len).collect();
        let mut ready: VecDeque<usize> = (0..nodes.len()).filter(|i| waiting[*i] == 0).collect();
        let mut order = Vec::with_capacity(nodes.len());
        while let Some(i) = ready.pop_front() {
            order.push(i);
            for &k in &out_of[i] {
                let to = links[k].to;
                waiting[to] -= 1;
                if waiting[to] == 0 {
                    ready.push_back(to);
                }
            }
        }
        if order.len() < nodes.len() {
            // The model's own report names the loop.
            let cycle = find_cycle(model)?.expect("some node waits for itself");
            return Err(PlanError::Read(cycle.into()));
        }
        Ok(Self {
            nodes,
            links,
            into,
            out_of,
            order,
        })
    }

    /// The earliest span of every node.
    fn forward(&self, start: i64) -> Result<Vec<Span>, PlanError> {
        let mut early = vec![
            Span {
                start,
                finish: start
            };
            self.nodes.len()
        ];
        for &i in &self.order {
            let node = &self.nodes[i];
            let place = || {
                let mut from = start;
                let mut finish = None;
                for link in self.into[i].iter().map(|k| &self.links[*k]) {
                    let before = early[link.from];
                    let at = link.days(node).shift(link.kind.leaves(before), link.lag)?;
                    if link.kind.sets_start() {
                        from = from.max(at);
                    } else {
                        finish = finish.max(Some(at));
                    }
                }
                let mut span = node.span_from(from)?;
                if let Some(finish) = finish {
                    if span.finish < finish {
                        span = node.span_to(finish)?;
                        if span.finish < finish {
                            // It ends before a day off the bound lies behind.
                            span = node.span_from(span.start + 1)?;
                        }
                    }
                }
                Some(span)
            };
            early[i] = place().ok_or(PlanError::CalendarEnds { task: node.task })?;
        }
        Ok(early)
    }

    /// The latest span of every node that moves neither `end` nor its
    /// successors: their latest spans, or, when given, `fixed` ones.
    fn backward(&self, end: i64, fixed: Option<&[Span]>) -> Result<Vec<Span>, PlanError> {
        let mut late = vec![
            Span {
                start: end,
                finish: end
            };
            self.nodes.len()
        ];
        for &i in self.order.iter().rev() {
            let node = &self.nodes[i];
            let place = || {
                let (mut start, mut finish) = (None::<i64>, end);
                for link in self.out_of[i].iter().map(|k| &self.links[*k]) {
                    let after = fixed.map_or(late[link.to], |fixed| fixed[link.to]);
                    let limit = if link.kind.sets_start() {
                        after.start
                    } else {
                        after.finish
                    };
                    let at = link.days(&self.nodes[link.to]).unshift(limit, link.lag)?;
                    if link.kind.leaves_finish() {
                        finish = finish.min(at);
                    } else {
                        start = Some(start.map_or(at, |start| start.min(at)));
                    }
                }
                let mut span = node.span_to(finish)?;
                if let Some(start) = start.filter(|start| *start < span.start) {
                    // The last day it counts that is `start` or earlier.
                    let first = if node.duration == 0 {
                        start
                    } else {
                        node.days.before(start + 1)?
                    };
                    span = node.span_from(first)?;
                }
                Some(span)
            };
            late[i] = place().ok_or(PlanError::CalendarEnds { task: node.task })?;
        }
        Ok(late)
    }
}

impl Node {
    /// Its span when it starts on the first day it counts from `at` on. A
    /// milestone stands at `at` itself.
    fn span_from(&self, at: i64) -> Option<Span> {
        let start = if self.duration == 0 {
            at
        } else {
            self.days.next(at)?
        };
        Some(Span {
            start,
            finish: self.days.after(start, self.duration)?,
        })
    }

    /// Its latest span that finishes by `at`.
    fn span_to(&self, at: i64) -> Option<Span> {
        self.span_from(self.days.back(at, self.duration)?)
    }
}

impl SequenceType {
    /// Whether it bounds the successor's start; else its finish.
    fn sets_start(self) -> bool {
        matches!(self, Self::FinishStart | Self::StartStart)
    }

    /// Whether it counts from the predecessor's finish; else its start.
    fn leaves_finish(self) -> bool {
        matches!(self, Self::FinishStart | Self::FinishFinish)
    }

    fn leaves(self, before: Span) -> i64 {
        if self.leaves_finish() {
            before.finish
        } else {
            before.start
        }
    }
}

impl Link {
    fn new(
        sequence: &Sequence,
        from: usize,
        to: usize,
        predecessor: u32,
    ) -> Result<Self, PlanError> {
        use SequenceType as T;
        let kind = sequence
            .sequence_type
            .filter(|kind| {
                matches!(
                    kind,
                    T::FinishStart | T::StartStart | T::FinishFinish | T::StartFinish
                )
            })
            .ok_or(PlanError::SequenceType {
                sequence: sequence.id,
            })?;
        let not_whole = || PlanError::NotWholeDays {
            entity: sequence.id,
        };
        let mut lag = 0;
        let mut elapsed = false;
        if let Some(stated) = &sequence.lag {
            elapsed = stated.duration_type == Some(DurationType::ElapsedTime);
            lag = match (&stated.duration, stated.ratio) {
                (Some(text), _) => {
                    let duration: Duration = text.parse().map_err(|error| PlanError::Text {
                        entity: sequence.id,
                        error,
                    })?;
                    whole_days(duration).ok_or_else(not_whole)?
                }
                (None, Some(ratio)) => {
                    let days = ratio * f64::from(predecessor);
                    // A percentage of whole days, off by rounding only.
                    if !days.is_finite() || (days - days.round()).abs() > 1e-9 || days.abs() > 1e9 {
                        return Err(not_whole());
                    }
                    #[allow(clippy::cast_possible_truncation)]
                    let days = days.round() as i64;
                    days
                }
                (None, None) => return Err(not_whole()),
            };
        } else if sequence.time_lag_measure.is_some_and(|lag| lag != 0.0) {
            // IFC2X3 states a time measure: seconds, which are no days.
            return Err(not_whole());
        }
        Ok(Self {
            from,
            to,
            kind,
            lag,
            elapsed,
        })
    }

    /// What its lag counts, `successor` being the node it ends at.
    fn days(&self, successor: &Node) -> Days {
        if self.elapsed {
            Days::Every
        } else {
            successor.calendar_days.clone()
        }
    }
}

/// The days of a duration that states nothing but days.
fn whole_days(duration: Duration) -> Option<i64> {
    let days = i64::from(duration.days);
    let only = duration
        == Duration {
            negative: duration.negative,
            ..Duration::from_days(duration.days)
        };
    only.then_some(if duration.negative { -days } else { days })
}

/// How many days `task` takes, and whether they are elapsed ones.
fn duration(task: &Task<'_>, model: &Model, calendar: &Days) -> Result<(u32, bool), PlanError> {
    let id = task.id();
    let text = |error| PlanError::Text { entity: id, error };
    let (time, _) = task.time(model);
    if let Some(stated) = time.as_ref().and_then(|time| time.schedule_duration()) {
        let days = whole_days(stated.parse().map_err(text)?)
            .and_then(|days| u32::try_from(days).ok())
            .ok_or(PlanError::NotWholeDays { entity: id })?;
        let elapsed = time.and_then(|time| time.duration_type()) == Some(DurationType::ElapsedTime);
        return Ok((days, elapsed));
    }
    if task.is_milestone() == Some(true) {
        return Ok((0, false));
    }
    let bounds = time.and_then(|time| time.schedule_start().zip(time.schedule_finish()));
    let Some((start, finish)) = bounds else {
        return Err(PlanError::NoDuration { task: id });
    };
    let day = |stated: &str| -> Result<Date, PlanError> {
        match stated.parse::<DateTime>() {
            Ok(at) => Ok(at.date),
            Err(error) => stated.parse::<Date>().map_err(|_| text(error)),
        }
    };
    let (start, finish) = (day(start)?, day(finish)?);
    match calendar.between(start.days(), finish.days() + 1) {
        0 => Err(PlanError::NoDuration { task: id }),
        days => Ok((days, false)),
    }
}

/// The evaluated calendars, each once.
#[derive(Default)]
struct Calendars {
    read: HashMap<EntityId, Days>,
}

impl Calendars {
    fn days(&mut self, model: &Model, calendar: Option<EntityId>) -> Result<Days, PlanError> {
        let Some(id) = calendar else {
            return Ok(Days::Every);
        };
        if let Some(days) = self.read.get(&id) {
            return Ok(days.clone());
        }
        let calendar = read_work_calendars(model)?
            .into_iter()
            .find(|calendar| calendar.id() == id)
            .expect("the structure names a calendar of the model");
        let days = WorkingDays::new(&calendar, model).map_err(PlanError::Calendar)?;
        let days = Days::Of(Rc::new(days));
        self.read.insert(id, days.clone());
        Ok(days)
    }
}
