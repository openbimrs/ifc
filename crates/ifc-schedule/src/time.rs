//! Dates, times and durations as values (#468).
//!
//! IFC4 and IFC4X3 state them as text in the extended ISO 8601 forms XML
//! Schema Part 2 admits: `IfcDate` `YYYY-MM-DD`, `IfcTime` `hh:mm:ss`,
//! `IfcDateTime` `YYYY-MM-DDThh:mm:ss`, each with optional fractional seconds
//! and time zone, and `IfcDuration` `PnYnMnDTnHnMnS`. Every type here parses
//! with [`str::parse`] and writes the same form with `Display`. Text of any
//! other form is a [`TimeError`]: nothing is guessed, and no field that is
//! left out is filled in.
//!
//! The calendar is the proleptic Gregorian one. A time zone is kept, not
//! applied: a value without one is local time and compares with others of the
//! same kind only.

use std::fmt;
use std::str::FromStr;

/// Text that is no value of its type.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct TimeError {
    /// The IFC type it was read as.
    pub type_name: &'static str,
    /// The text.
    pub text: String,
    /// What is wrong.
    pub detail: &'static str,
}

impl fmt::Display for TimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:?} is no {}: {}",
            self.text, self.type_name, self.detail
        )
    }
}

impl std::error::Error for TimeError {}

/// A calendar day (`IfcDate` without its zone).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub struct Date {
    /// The year; 0 is 1 BC.
    pub year: i32,
    /// 1 to 12.
    pub month: u8,
    /// 1 to the last day of the month.
    pub day: u8,
}

/// Days in `month` of `year`.
#[must_use]
pub fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        _ => 31,
    }
}

impl Date {
    /// The day, when the calendar has it.
    #[must_use]
    pub fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        ((1..=12).contains(&month) && day >= 1 && day <= days_in_month(year, month))
            .then_some(Self { year, month, day })
    }

    /// Days since 1970-01-01.
    #[must_use]
    pub fn days(self) -> i64 {
        // Counted from 1 March, so that the leap day ends a year.
        let year = i64::from(self.year) - i64::from(self.month <= 2);
        let month = (i64::from(self.month) + 9) % 12;
        let era = year.div_euclid(400);
        let of_era = year.rem_euclid(400);
        let of_year = (153 * month + 2) / 5 + i64::from(self.day) - 1;
        era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
    }

    /// The day `days` after 1970-01-01; `None` past the years an `i32` holds.
    #[must_use]
    pub fn from_days(days: i64) -> Option<Self> {
        let days = days.checked_add(719_468)?;
        let era = days.div_euclid(146_097);
        let of_era = days.rem_euclid(146_097);
        let year = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * year + year / 4 - year / 100);
        let shifted = (5 * of_year + 2) / 153;
        let day = of_year - (153 * shifted + 2) / 5 + 1;
        let month = if shifted < 10 {
            shifted + 3
        } else {
            shifted - 9
        };
        let year = year + era * 400 + i64::from(month <= 2);
        Self::new(
            i32::try_from(year).ok()?,
            u8::try_from(month).ok()?,
            u8::try_from(day).ok()?,
        )
    }

    /// The day `days` later, earlier when negative.
    #[must_use]
    pub fn plus_days(self, days: i64) -> Option<Self> {
        Self::from_days(self.days().checked_add(days)?)
    }

    /// `IfcDayInWeekNumber`: 1 for Monday to 7 for Sunday.
    #[must_use]
    pub fn weekday(self) -> u8 {
        // 1970-01-01 was a Thursday.
        u8::try_from((self.days() + 3).rem_euclid(7) + 1).unwrap_or(1)
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.year < 0 { "-" } else { "" };
        write!(
            f,
            "{sign}{:04}-{:02}-{:02}",
            self.year.unsigned_abs(),
            self.month,
            self.day
        )
    }
}

impl FromStr for Date {
    type Err = TimeError;

    /// `YYYY-MM-DD`. A zone after it, which XML Schema admits, is refused: a
    /// day has none here.
    fn from_str(text: &str) -> Result<Self, TimeError> {
        date(text).map_err(|detail| error("IfcDate", text, detail))
    }
}

/// A time of day (`IfcTime`).
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct TimeOfDay {
    /// Seconds since midnight, 0 to 86 400; 24:00:00 is the end of the day.
    pub seconds: f64,
    /// Minutes ahead of Coordinated Universal Time, when stated.
    pub offset: Option<i16>,
}

/// Seconds in a day.
pub const DAY: f64 = 86_400.0;

impl fmt::Display for TimeOfDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let whole = self.seconds.trunc();
        // Below 86 400, so exact.
        #[allow(clippy::cast_possible_truncation)]
        let seconds = whole as i64;
        write!(f, "{:02}:{:02}:", seconds / 3600, seconds / 60 % 60)?;
        write_seconds(f, self.seconds - (seconds / 60 * 60) as f64, 2)?;
        match self.offset {
            None => Ok(()),
            Some(0) => f.write_str("Z"),
            Some(offset) => {
                let sign = if offset < 0 { '-' } else { '+' };
                let offset = offset.unsigned_abs();
                write!(f, "{sign}{:02}:{:02}", offset / 60, offset % 60)
            }
        }
    }
}

impl FromStr for TimeOfDay {
    type Err = TimeError;

    /// `hh:mm:ss`, with an optional fraction and zone (`Z`, `+hh`, `+hh:mm`).
    fn from_str(text: &str) -> Result<Self, TimeError> {
        time(text).map_err(|detail| error("IfcTime", text, detail))
    }
}

/// A point in time (`IfcDateTime`).
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct DateTime {
    /// The day.
    pub date: Date,
    /// The time on it.
    pub time: TimeOfDay,
}

impl DateTime {
    /// `time` on `date`.
    #[must_use]
    pub const fn new(date: Date, time: TimeOfDay) -> Self {
        Self { date, time }
    }

    /// An `IfcTimeStamp`: whole seconds since 1970-01-01T00:00:00Z.
    #[must_use]
    pub fn from_time_stamp(seconds: i64) -> Option<Self> {
        let date = Date::from_days(seconds.div_euclid(86_400))?;
        let of_day = i32::try_from(seconds.rem_euclid(86_400)).ok()?;
        Some(Self {
            date,
            time: TimeOfDay {
                seconds: f64::from(of_day),
                offset: Some(0),
            },
        })
    }

    /// The `IfcTimeStamp`, its fraction of a second cut; `None` without a time
    /// zone, which leaves the instant open.
    #[must_use]
    pub fn time_stamp(self) -> Option<i64> {
        let offset = i64::from(self.time.offset?);
        // At most 86 400, so exact.
        #[allow(clippy::cast_possible_truncation)]
        let seconds = self.time.seconds.floor() as i64;
        Some(self.date.days() * 86_400 + seconds - offset * 60)
    }
}

impl fmt::Display for DateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}T{}", self.date, self.time)
    }
}

impl FromStr for DateTime {
    type Err = TimeError;

    /// `YYYY-MM-DDThh:mm:ss`, with an optional fraction and zone.
    fn from_str(text: &str) -> Result<Self, TimeError> {
        let read = || {
            let (day, clock) = text.split_once('T').ok_or("no `T` between date and time")?;
            Ok(Self {
                date: date(day)?,
                time: time(clock)?,
            })
        };
        read().map_err(|detail| error("IfcDateTime", text, detail))
    }
}

/// A length of time (`IfcDuration`), as the file states it: a month is no
/// number of days, so nothing is carried from one field into another.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[non_exhaustive]
pub struct Duration {
    /// Whether the whole is negative.
    pub negative: bool,
    /// `nY`.
    pub years: u32,
    /// `nM` before `T`.
    pub months: u32,
    /// `nD`, seven for each week of the `PnW` form.
    pub days: u32,
    /// `nH`.
    pub hours: u32,
    /// `nM` after `T`.
    pub minutes: u32,
    /// `nS`, with its fraction.
    pub seconds: f64,
}

impl Duration {
    /// `days` whole days.
    #[must_use]
    pub fn from_days(days: u32) -> Self {
        Self {
            days,
            ..Self::default()
        }
    }

    /// Its seconds, a day being 24 hours; `None` with years or months, whose
    /// length depends on where they start.
    #[must_use]
    pub fn as_seconds(self) -> Option<f64> {
        if self.years != 0 || self.months != 0 {
            return None;
        }
        let whole = f64::from(self.days) * DAY
            + f64::from(self.hours) * 3600.0
            + f64::from(self.minutes) * 60.0
            + self.seconds;
        Some(if self.negative { -whole } else { whole })
    }
}

impl fmt::Display for Duration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.negative {
            f.write_str("-")?;
        }
        f.write_str("P")?;
        for (value, unit) in [(self.years, 'Y'), (self.months, 'M'), (self.days, 'D')] {
            if value != 0 {
                write!(f, "{value}{unit}")?;
            }
        }
        let clock = self.hours != 0 || self.minutes != 0 || self.seconds != 0.0;
        if clock {
            f.write_str("T")?;
            for (value, unit) in [(self.hours, 'H'), (self.minutes, 'M')] {
                if value != 0 {
                    write!(f, "{value}{unit}")?;
                }
            }
            if self.seconds != 0.0 {
                write_seconds(f, self.seconds, 1)?;
                f.write_str("S")?;
            }
        } else if self.years == 0 && self.months == 0 && self.days == 0 {
            f.write_str("0D")?;
        }
        Ok(())
    }
}

impl FromStr for Duration {
    type Err = TimeError;

    /// `PnYnMnDTnHnMnS`, any field left out but not all, or `PnW`.
    fn from_str(text: &str) -> Result<Self, TimeError> {
        duration(text).map_err(|detail| error("IfcDuration", text, detail))
    }
}

fn error(type_name: &'static str, text: &str, detail: &'static str) -> TimeError {
    TimeError {
        type_name,
        text: text.to_owned(),
        detail,
    }
}

/// Seconds with at least `width` whole digits and the shortest fraction that
/// reads back, to the nanosecond a day's `f64` still resolves.
fn write_seconds(f: &mut fmt::Formatter<'_>, seconds: f64, width: usize) -> fmt::Result {
    let text = format!("{seconds:.9}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    let digits = text.split('.').next().map_or(0, str::len);
    for _ in digits..width {
        f.write_str("0")?;
    }
    f.write_str(text)
}

/// Exactly `len` digits, or at least that many with `more`.
fn digits(text: &str, len: usize, more: bool) -> Option<u32> {
    let right = text.len() == len || (more && text.len() > len);
    (right && text.bytes().all(|b| b.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

fn date(text: &str) -> Result<Date, &'static str> {
    let (negative, rest) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let mut fields = rest.split('-');
    let (Some(year), Some(month), Some(day), None) =
        (fields.next(), fields.next(), fields.next(), fields.next())
    else {
        return Err("a date is YYYY-MM-DD");
    };
    let year = digits(year, 4, true)
        .and_then(|year| i32::try_from(year).ok())
        .ok_or("a year has at least four digits")?;
    let field = |text| digits(text, 2, false).and_then(|value| u8::try_from(value).ok());
    let (month, day) = field(month)
        .zip(field(day))
        .ok_or("a month and a day have two digits")?;
    Date::new(if negative { -year } else { year }, month, day).ok_or("the calendar has no such day")
}

fn seconds(text: &str) -> Result<f64, &'static str> {
    let (whole, fraction) = match text.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (text, None),
    };
    let bad = "seconds are digits with an optional fraction";
    if whole.is_empty()
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || fraction.is_some_and(|f| f.is_empty() || !f.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(bad);
    }
    text.parse().map_err(|_| bad)
}

fn time(text: &str) -> Result<TimeOfDay, &'static str> {
    let zone = text.find(['Z', '+', '-']).unwrap_or(text.len());
    let (clock, zone) = text.split_at(zone);
    let mut fields = clock.split(':');
    let (Some(hour), Some(minute), Some(second), None) =
        (fields.next(), fields.next(), fields.next(), fields.next())
    else {
        return Err("a time is hh:mm:ss");
    };
    let (hour, minute) = digits(hour, 2, false)
        .zip(digits(minute, 2, false))
        .ok_or("an hour and a minute have two digits")?;
    if second.split('.').next().map(str::len) != Some(2) {
        return Err("seconds have two whole digits");
    }
    let second = seconds(second)?;
    let of_day = f64::from(hour) * 3600.0 + f64::from(minute) * 60.0 + second;
    if minute > 59 || second >= 60.0 || of_day > DAY {
        return Err("the time is not on the clock");
    }
    Ok(TimeOfDay {
        seconds: of_day,
        offset: offset(zone)?,
    })
}

fn offset(zone: &str) -> Result<Option<i16>, &'static str> {
    if zone.is_empty() {
        return Ok(None);
    }
    if zone == "Z" {
        return Ok(Some(0));
    }
    let bad = "a time zone is Z, +hh or +hh:mm";
    let (sign, rest) = zone.split_at(1);
    let (hours, minutes) = rest.split_once(':').unwrap_or((rest, "00"));
    let (hours, minutes) = digits(hours, 2, false)
        .zip(digits(minutes, 2, false))
        .ok_or(bad)?;
    // XML Schema: at most 14 hours either way.
    if minutes > 59 || hours * 60 + minutes > 840 {
        return Err("a time zone is at most 14 hours from UTC");
    }
    let total = i16::try_from(hours * 60 + minutes).map_err(|_| bad)?;
    match sign {
        "+" => Ok(Some(total)),
        "-" => Ok(Some(-total)),
        _ => Err(bad),
    }
}

fn duration(text: &str) -> Result<Duration, &'static str> {
    let (negative, rest) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let rest = rest.strip_prefix('P').ok_or("a duration starts with `P`")?;
    let mut found = Duration {
        negative,
        ..Duration::default()
    };
    let whole = |text: &str| digits(text, 1, true).ok_or("a field is a whole number");
    if let Some(weeks) = rest.strip_suffix('W') {
        found.days = whole(weeks)?.checked_mul(7).ok_or("a field is too large")?;
        return Ok(found);
    }
    let (days, clock) = match rest.split_once('T') {
        Some((_, "")) => return Err("nothing follows `T`"),
        Some((days, clock)) => (days, clock),
        None => (rest, ""),
    };
    if days.is_empty() && clock.is_empty() {
        return Err("no field is stated");
    }
    let mut left = days;
    for (unit, field) in [
        ('Y', &mut found.years),
        ('M', &mut found.months),
        ('D', &mut found.days),
    ] {
        if let Some((value, after)) = left.split_once(unit) {
            *field = whole(value)?;
            left = after;
        }
    }
    let mut clock = clock;
    for (unit, field) in [('H', &mut found.hours), ('M', &mut found.minutes)] {
        if let Some((value, after)) = clock.split_once(unit) {
            *field = whole(value)?;
            clock = after;
        }
    }
    if let Some((value, after)) = clock.split_once('S') {
        found.seconds = seconds(value)?;
        clock = after;
    }
    if left.is_empty() && clock.is_empty() {
        Ok(found)
    } else {
        Err("fields are nY, nM, nD, then T and nH, nM, nS, in that order")
    }
}

#[cfg(test)]
mod tests;
