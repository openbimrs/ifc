//! An `IfcWorkCalendar` as working days (#468).
//!
//! # What a day is
//!
//! A day has the working periods of every `WorkingTimes` entry that applies to
//! it, less those of every `ExceptionTimes` entry that does. An entry without
//! `TimePeriods` stands for the whole day: `IfcWorkTime` "begins at 0:00 on
//! the start date and ends at 24:00 on the finish date". A day with anything
//! left is a working day.
//!
//! # When an entry applies
//!
//! Between its `Start` and `Finish`, both included, on the days its recurrence
//! pattern names, or on all of them without one. `Interval` counts the days,
//! weeks (from Monday), months or years since `Start`, and `Occurrences` how
//! many of those intervals the pattern lasts; either needs a `Start` to count
//! from.
//!
//! # What is refused
//!
//! [`CalendarError`], when the calendar is read, before any day is asked
//! about: a pattern without the components its type needs, text that is no
//! date or time, a period that ends before it starts, a calendar without
//! working times (the standard then falls back on "the next applicable
//! calendar", which a calendar does not name), and `BY_DAY_COUNT` and
//! `BY_WEEKDAY_COUNT`, whose difference from `DAILY` and `WEEKLY` the
//! standard does not state.

use std::fmt;

use ifc_model::{EntityId, Model};

use super::{Recurrence, RecurrenceType, WorkCalendar, WorkTime};
use crate::time::{days_in_month, Date, DateTime, TimeError, TimeOfDay, DAY};

/// How many days a search for the next working day looks at: 100 years.
const HORIZON: i64 = 36_525;

/// Why a calendar cannot be evaluated.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CalendarError {
    /// The calendar states no `WorkingTimes`.
    NoWorkingTimes {
        /// The calendar.
        calendar: EntityId,
    },
    /// A date or time is no text of its type.
    Text {
        /// The entity that states it.
        entity: EntityId,
        /// What is wrong with it.
        error: TimeError,
    },
    /// A work time or pattern states a combination without a meaning.
    Pattern {
        /// The entity.
        entity: EntityId,
        /// What is wrong.
        detail: &'static str,
    },
}

impl fmt::Display for CalendarError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoWorkingTimes { calendar } => {
                write!(f, "work calendar {calendar} states no working times")
            }
            Self::Text { entity, error } => write!(f, "{entity}: {error}"),
            Self::Pattern { entity, detail } => write!(f, "{entity}: {detail}"),
        }
    }
}

impl std::error::Error for CalendarError {}

/// A stretch of a day, in seconds since midnight.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct WorkingPeriod {
    /// Where it starts.
    pub start: f64,
    /// Where it ends, up to 86 400.
    pub end: f64,
}

/// The working days of an `IfcWorkCalendar`, read once.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkingDays {
    working: Vec<Rule>,
    exceptions: Vec<Rule>,
}

/// One `IfcWorkTime`, checked.
#[derive(Debug, Clone, PartialEq)]
struct Rule {
    start: Option<Date>,
    finish: Option<Date>,
    pattern: Pattern,
    interval: i64,
    occurrences: Option<i64>,
    /// Disjoint and ascending.
    periods: Vec<WorkingPeriod>,
}

#[derive(Debug, Clone, PartialEq)]
enum Pattern {
    Daily,
    Weekly(Vec<i64>),
    Monthly(Days),
    Yearly(Vec<i64>, Days),
}

/// Which days of a month.
#[derive(Debug, Clone, PartialEq)]
enum Days {
    Of(Vec<i64>),
    /// The `position`th of each weekday, from the end when negative.
    At(Vec<i64>, i64),
}

impl WorkingDays {
    /// Read `calendar`.
    ///
    /// # Errors
    ///
    /// [`CalendarError`], see the module docs.
    pub fn new(calendar: &WorkCalendar<'_>, model: &Model) -> Result<Self, CalendarError> {
        let rules =
            |times: Vec<WorkTime>| times.iter().map(Rule::new).collect::<Result<Vec<_>, _>>();
        let working = rules(calendar.working_times(model))?;
        if working.is_empty() {
            return Err(CalendarError::NoWorkingTimes {
                calendar: calendar.id(),
            });
        }
        Ok(Self {
            working,
            exceptions: rules(calendar.exception_times(model))?,
        })
    }

    /// The working periods of `date`, ascending; empty for a day off.
    #[must_use]
    pub fn periods(&self, date: Date) -> Vec<WorkingPeriod> {
        let of = |rules: &[Rule]| {
            let applying = rules.iter().filter(|rule| rule.applies(date));
            union(
                applying
                    .flat_map(|rule| rule.periods.iter().copied())
                    .collect(),
            )
        };
        let mut periods = of(&self.working);
        if periods.is_empty() {
            return periods;
        }
        for off in of(&self.exceptions) {
            periods = periods
                .into_iter()
                .flat_map(|on| {
                    [
                        WorkingPeriod {
                            start: on.start,
                            end: on.end.min(off.start),
                        },
                        WorkingPeriod {
                            start: on.start.max(off.end),
                            end: on.end,
                        },
                    ]
                })
                .filter(|period| period.start < period.end)
                .collect();
        }
        periods
    }

    /// Whether anything of `date` is worked.
    #[must_use]
    pub fn is_working_day(&self, date: Date) -> bool {
        !self.periods(date).is_empty()
    }

    /// The seconds worked on `date`.
    #[must_use]
    pub fn working_seconds(&self, date: Date) -> f64 {
        self.periods(date)
            .iter()
            .map(|period| period.end - period.start)
            .sum()
    }

    /// The working days from `from` to `to`, both included; 0 when `to` is
    /// earlier.
    #[must_use]
    pub fn count(&self, from: Date, to: Date) -> usize {
        (from.days()..=to.days())
            .filter_map(Date::from_days)
            .filter(|date| self.is_working_day(*date))
            .count()
    }

    /// The `days`th working day after `date`, or before it when negative;
    /// `date` itself, worked or not, for 0. `None` when 100 years go by
    /// without the next one: the calendar has ended, or never starts.
    #[must_use]
    pub fn offset(&self, date: Date, days: i64) -> Option<Date> {
        let step = days.signum();
        let mut found = date;
        for _ in 0..days.unsigned_abs() {
            found = self.next(found.plus_days(step)?, step)?;
        }
        Some(found)
    }

    /// The first working day from `date` on, `date` included.
    #[must_use]
    pub fn first_from(&self, date: Date) -> Option<Date> {
        self.next(date, 1)
    }

    fn next(&self, from: Date, step: i64) -> Option<Date> {
        (0..=HORIZON)
            .map_while(|k| from.plus_days(k * step))
            .find(|date| self.is_working_day(*date))
    }
}

impl Rule {
    fn new(time: &WorkTime) -> Result<Self, CalendarError> {
        let pattern = |entity, detail| CalendarError::Pattern { entity, detail };
        let start = time.start.as_deref().map(|text| day(time.id, text));
        let finish = time.finish.as_deref().map(|text| day(time.id, text));
        let (start, finish) = (start.transpose()?, finish.transpose()?);
        if start
            .zip(finish)
            .is_some_and(|(start, finish)| finish < start)
        {
            return Err(pattern(time.id, "it finishes before it starts"));
        }
        let Some(recurrence) = &time.recurrence else {
            // "Non-recurring time periods should have a start date and a
            // finish date"; without either, nothing says when.
            if start.is_none() || finish.is_none() {
                return Err(pattern(
                    time.id,
                    "a work time without a recurrence pattern needs a start and a finish",
                ));
            }
            return Ok(Self {
                start,
                finish,
                pattern: Pattern::Daily,
                interval: 1,
                occurrences: None,
                periods: vec![WHOLE_DAY],
            });
        };
        let refuse = |detail| pattern(recurrence.id, detail);
        let interval = recurrence.interval.unwrap_or(1);
        if interval < 1 || recurrence.occurrences.is_some_and(|n| n < 1) {
            return Err(refuse("Interval and Occurrences are at least 1"));
        }
        if start.is_none() && (interval > 1 || recurrence.occurrences.is_some()) {
            return Err(refuse(
                "Interval and Occurrences need the work time's start to count from",
            ));
        }
        Ok(Self {
            start,
            finish,
            pattern: Pattern::new(recurrence).map_err(refuse)?,
            interval,
            occurrences: recurrence.occurrences,
            periods: periods(recurrence)?,
        })
    }

    fn applies(&self, date: Date) -> bool {
        if self.start.is_some_and(|start| date < start)
            || self.finish.is_some_and(|finish| date > finish)
            || !self.pattern.names(date)
        {
            return false;
        }
        let Some(start) = self.start else {
            return true;
        };
        let elapsed = match self.pattern {
            Pattern::Daily => date.days() - start.days(),
            // Weeks begin on Monday, as `IfcDayInWeekNumber` counts them.
            Pattern::Weekly(_) => monday(date) - monday(start),
            Pattern::Monthly(_) => months(date) - months(start),
            Pattern::Yearly(..) => i64::from(date.year) - i64::from(start.year),
        };
        elapsed % self.interval == 0
            && self
                .occurrences
                .is_none_or(|occurrences| elapsed / self.interval < occurrences)
    }
}

/// Weeks since the one of 1970-01-01.
fn monday(date: Date) -> i64 {
    (date.days() + 3).div_euclid(7)
}

fn months(date: Date) -> i64 {
    i64::from(date.year) * 12 + i64::from(date.month)
}

impl Pattern {
    fn new(recurrence: &Recurrence) -> Result<Self, &'static str> {
        use RecurrenceType as T;
        let within = |values: &[i64], most: i64, detail| {
            if values.is_empty() || values.iter().any(|value| !(1..=most).contains(value)) {
                Err(detail)
            } else {
                Ok(values.to_vec())
            }
        };
        let weekdays = || {
            within(
                &recurrence.weekdays,
                7,
                "the pattern needs weekdays from 1 to 7",
            )
        };
        let of = || within(&recurrence.days, 31, "the pattern needs days from 1 to 31");
        let at = || match recurrence.position {
            Some(position) if position != 0 && position.abs() <= 5 => {
                Ok(Days::At(weekdays()?, position))
            }
            _ => Err("the pattern needs a Position from 1 to 5, or -1 to -5"),
        };
        let months = || {
            within(
                &recurrence.months,
                12,
                "the pattern needs months from 1 to 12",
            )
        };
        Ok(match recurrence.recurrence_type {
            Some(T::Daily) => Self::Daily,
            Some(T::Weekly) => Self::Weekly(weekdays()?),
            Some(T::MonthlyByDayOfMonth) => Self::Monthly(Days::Of(of()?)),
            Some(T::MonthlyByPosition) => Self::Monthly(at()?),
            Some(T::YearlyByDayOfMonth) => Self::Yearly(months()?, Days::Of(of()?)),
            Some(T::YearlyByPosition) => Self::Yearly(months()?, at()?),
            Some(T::ByDayCount | T::ByWeekdayCount) => {
                return Err("the standard does not say what a recurrence by count means")
            }
            None => return Err("the pattern has no known RecurrenceType"),
        })
    }

    fn names(&self, date: Date) -> bool {
        match self {
            Self::Daily => true,
            Self::Weekly(weekdays) => weekdays.contains(&i64::from(date.weekday())),
            Self::Monthly(days) => days.names(date),
            Self::Yearly(months, days) => {
                months.contains(&i64::from(date.month)) && days.names(date)
            }
        }
    }
}

impl Days {
    fn names(&self, date: Date) -> bool {
        match self {
            Self::Of(days) => days.contains(&i64::from(date.day)),
            Self::At(weekdays, position) => {
                let from_end = days_in_month(date.year, date.month) - date.day;
                let place = if *position > 0 {
                    i64::from((date.day - 1) / 7) + 1
                } else {
                    -i64::from(from_end / 7) - 1
                };
                place == *position && weekdays.contains(&i64::from(date.weekday()))
            }
        }
    }
}

const WHOLE_DAY: WorkingPeriod = WorkingPeriod {
    start: 0.0,
    end: DAY,
};

/// A work time's bound: a date, or, as some files write it, a date and time
/// at midnight.
fn day(entity: EntityId, text: &str) -> Result<Date, CalendarError> {
    match text.parse::<Date>() {
        Ok(date) => Ok(date),
        Err(error) => match text.parse::<DateTime>() {
            Ok(at) if at.time.seconds == 0.0 => Ok(at.date),
            _ => Err(CalendarError::Text { entity, error }),
        },
    }
}

fn periods(recurrence: &Recurrence) -> Result<Vec<WorkingPeriod>, CalendarError> {
    if recurrence.time_periods.is_empty() {
        return Ok(vec![WHOLE_DAY]);
    }
    let mut found = Vec::with_capacity(recurrence.time_periods.len());
    for period in &recurrence.time_periods {
        let refuse = |detail| CalendarError::Pattern {
            entity: period.id,
            detail,
        };
        let read = |text: &Option<String>| {
            text.as_deref()
                .ok_or_else(|| refuse("a time period needs its start and end time"))?
                .parse::<TimeOfDay>()
                .map(|time| time.seconds)
                .map_err(|error| CalendarError::Text {
                    entity: period.id,
                    error,
                })
        };
        let (start, end) = (read(&period.start_time)?, read(&period.end_time)?);
        // Midnight as an end is the end of the day.
        let end = if end == 0.0 { DAY } else { end };
        if end <= start {
            return Err(refuse("the time period ends before it starts"));
        }
        found.push(WorkingPeriod { start, end });
    }
    Ok(union(found))
}

/// Overlapping and touching periods joined, ascending.
fn union(mut periods: Vec<WorkingPeriod>) -> Vec<WorkingPeriod> {
    periods.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut joined: Vec<WorkingPeriod> = Vec::with_capacity(periods.len());
    for period in periods {
        match joined.last_mut() {
            Some(last) if period.start <= last.end => last.end = last.end.max(period.end),
            _ => joined.push(period),
        }
    }
    joined
}
