//! Readings, refusals and calendar arithmetic, against dates known by hand.

use super::{days_in_month, Date, DateTime, Duration, TimeOfDay};

fn day(text: &str) -> Date {
    text.parse().unwrap_or_else(|error| panic!("{error}"))
}

#[test]
fn days_count_across_leap_years_and_eras() {
    for (text, days, weekday) in [
        ("1970-01-01", 0, 4),
        ("1969-12-31", -1, 3),
        ("2000-02-29", 11_016, 2),
        ("2000-03-01", 11_017, 3),
        ("2026-12-24", 20_811, 4),
        ("0000-03-01", -719_468, 3),
    ] {
        let date = day(text);
        assert_eq!(date.days(), days, "{text}");
        assert_eq!(date.weekday(), weekday, "{text}");
        assert_eq!(Date::from_days(days), Some(date), "{text}");
        assert_eq!(date.to_string(), text);
    }
    // Every day of four centuries, once each.
    let mut date = day("1899-12-31");
    for _ in 0..146_097 {
        let next = date.plus_days(1).expect("in range");
        let last = date.day == days_in_month(date.year, date.month);
        assert_eq!(next.day, if last { 1 } else { date.day + 1 });
        date = next;
    }
    assert_eq!(date, day("2299-12-31"));
}

#[test]
fn values_read_and_write_the_same_form() {
    for text in ["-0044-03-15", "12026-01-01"] {
        assert_eq!(day(text).to_string(), text);
    }
    for (text, seconds, offset) in [
        ("13:20:00-05:00", 48_000.0, Some(-300)),
        ("00:00:00", 0.0, None),
        ("24:00:00", 86_400.0, None),
        ("07:05:09.25Z", 25_509.25, Some(0)),
    ] {
        let time: TimeOfDay = text.parse().expect(text);
        assert_eq!((time.seconds, time.offset), (seconds, offset), "{text}");
        assert_eq!(time.to_string(), text);
    }
    let short: TimeOfDay = "08:00:00+01".parse().expect("an hour offset");
    assert_eq!(short.to_string(), "08:00:00+01:00");
    for (text, written) in [
        ("P2Y10M15DT10H30M20S", "P2Y10M15DT10H30M20S"),
        ("-PT0.5S", "-PT0.5S"),
        ("P3W", "P21D"),
        ("P0D", "P0D"),
        ("PT0S", "P0D"),
        ("P1M", "P1M"),
        ("PT1M", "PT1M"),
    ] {
        let duration: Duration = text.parse().expect(text);
        assert_eq!(duration.to_string(), written, "{text}");
    }
    let hours = |text: &str| text.parse::<Duration>().expect(text).as_seconds();
    assert_eq!(hours("P1DT2H"), Some(93_600.0));
    assert_eq!(hours("-PT90S"), Some(-90.0));
    assert_eq!(hours("P1M"), None, "a month has no fixed length");
}

#[test]
fn a_time_stamp_is_an_instant() {
    let stamp = DateTime::from_time_stamp(1_798_070_400).expect("in range");
    assert_eq!(stamp.to_string(), "2026-12-24T00:00:00Z");
    assert_eq!(stamp.time_stamp(), Some(1_798_070_400));
    let read = |text: &str| text.parse::<DateTime>().expect(text).time_stamp();
    assert_eq!(read("2026-12-24T01:00:00+01:00"), Some(1_798_070_400));
    assert_eq!(read("1969-12-31T23:59:59Z"), Some(-1));
    assert_eq!(read("2026-12-24T00:00:00"), None, "whose midnight?");
}

#[test]
fn other_text_is_refused() {
    for text in [
        "",
        "2026",
        "2026-1-01",
        "2026-02-29",
        "2026-13-01",
        "2026-00-10",
        "26-01-01",
        "2026-01-01Z",
        "2026-01-01-",
        "+2026-01-01",
    ] {
        assert!(text.parse::<Date>().is_err(), "{text:?}");
    }
    for text in [
        "8:00:00",
        "08:00",
        "24:00:01",
        "08:60:00",
        "08:00:60",
        "08:00:0",
        "08:00:00.",
        "08:00:00+15:00",
        "08:00:00+1",
        "08:00:00 Z",
        "08:00:00ZZ",
    ] {
        assert!(text.parse::<TimeOfDay>().is_err(), "{text:?}");
    }
    for text in [
        "", "P", "PT", "1D", "P1", "P1DT", "P1S", "PT1D", "P1D1Y", "P1.5D", "PT-1H", "P1W2D",
        "PT1S1H", "--P1D",
    ] {
        assert!(text.parse::<Duration>().is_err(), "{text:?}");
    }
    let error = "2026-02-29T00:00:00"
        .parse::<DateTime>()
        .expect_err("no leap day");
    assert_eq!(error.type_name, "IfcDateTime");
    assert!(error.to_string().contains("2026-02-29"), "{error}");
}
