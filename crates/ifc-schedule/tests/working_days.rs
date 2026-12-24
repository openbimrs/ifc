//! Working days of an `IfcWorkCalendar` (#468), against a paper calendar of
//! December 2026 and January 2027: 1 December 2026 is a Tuesday.

use ifc_model::{Codec, EntityId, Model};
use ifc_schedule::time::Date;
use ifc_schedule::{read_work_calendars, CalendarError, WorkingDays};
use ifc_step::StepCodec;

fn model(schema: &str, data: &str) -> Model {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
         FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('{schema}'));\nENDSEC;\nDATA;
{data}\nENDSEC;\nEND-ISO-10303-21;\n"
    );
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

fn read(schema: &str, data: &str) -> Result<WorkingDays, CalendarError> {
    let model = model(schema, data);
    let calendars = read_work_calendars(&model).expect("bound");
    WorkingDays::new(&calendars[0], &model)
}

fn day(text: &str) -> Date {
    text.parse().expect(text)
}

/// One working time with `pattern`, applying from `start`.
fn only(pattern: &str, start: &str) -> Result<WorkingDays, CalendarError> {
    read(
        "IFC4",
        &format!(
            "#1=IFCWORKCALENDAR('0YvctVUKr0kugbFTf53O01',$,'C',$,$,$,(#2),$,$);
#2=IFCWORKTIME('T',$,$,#3,{start},$);
#3=IFCRECURRENCEPATTERN({pattern});
#4=IFCTIMEPERIOD('08:00:00','12:00:00');
#5=IFCTIMEPERIOD('13:00:00','17:00:00');
#6=IFCTIMEPERIOD('17:00:00','08:00:00');
#7=IFCTIMEPERIOD('8 Uhr','17:00:00');"
        ),
    )
}

/// Monday to Thursday 8 to 12 and 13 to 17, Friday 8 to 14; off on 25 and 26
/// December every year, from 28 to 31 December 2026, and after 12 on the
/// first Monday of each month.
const SITE: &str = "#1=IFCWORKCALENDAR('0YvctVUKr0kugbFTf53O01',$,'Site',$,$,$,(#10,#20),(#30,#40,#50),.FIRSTSHIFT.);
#10=IFCWORKTIME('Mon-Thu',$,$,#11,'2026-12-01','2027-11-30');
#11=IFCRECURRENCEPATTERN(.WEEKLY.,$,(1,2,3,4),$,$,$,$,(#12,#13));
#12=IFCTIMEPERIOD('08:00:00','12:00:00');
#13=IFCTIMEPERIOD('13:00:00','17:00:00');
#20=IFCWORKTIME('Fri',$,$,#21,'2026-12-01','2027-11-30');
#21=IFCRECURRENCEPATTERN(.WEEKLY.,$,(5),$,$,$,$,(#22));
#22=IFCTIMEPERIOD('08:00:00','14:00:00');
#30=IFCWORKTIME('Christmas',$,$,#31,$,$);
#31=IFCRECURRENCEPATTERN(.YEARLY_BY_DAY_OF_MONTH.,(25,26),$,(12),$,$,$,$);
#40=IFCWORKTIME('Closed',$,$,$,'2026-12-28','2026-12-31');
#50=IFCWORKTIME('Meeting',$,$,#51,$,$);
#51=IFCRECURRENCEPATTERN(.MONTHLY_BY_POSITION.,$,(1),$,1,$,$,(#52));
#52=IFCTIMEPERIOD('12:00:00','00:00:00');";

#[test]
fn a_site_calendar_is_evaluated_to_working_days() {
    for schema in ["IFC4", "IFC4X3_ADD2"] {
        let site = read(schema, SITE).expect("evaluates");
        for (text, hours) in [
            ("2026-12-01", 8.0), // Tuesday, the first day
            ("2026-11-30", 0.0), // before it starts
            ("2026-12-04", 6.0), // Friday
            ("2026-12-05", 0.0), // Saturday
            ("2026-12-07", 4.0), // the first Monday: until noon
            ("2026-12-14", 8.0), // the second
            ("2026-12-25", 0.0), // Christmas, a Friday
            ("2026-12-28", 0.0), // closed, Monday
            ("2026-12-31", 0.0), // closed, its last day
            ("2027-01-01", 6.0), // Friday, not excepted
            ("2027-12-01", 0.0), // after it ends
        ] {
            let date = day(text);
            assert_eq!(
                site.working_seconds(date),
                hours * 3600.0,
                "{schema} {text}"
            );
            assert_eq!(site.is_working_day(date), hours > 0.0, "{text}");
        }
        let monday: Vec<_> = site
            .periods(day("2026-12-14"))
            .iter()
            .map(|period| (period.start / 3600.0, period.end / 3600.0))
            .collect();
        assert_eq!(monday, [(8.0, 12.0), (13.0, 17.0)]);

        // 23 weekdays less the 25th and the four closed days.
        assert_eq!(site.count(day("2026-12-01"), day("2026-12-31")), 18);
        assert_eq!(site.count(day("2026-12-31"), day("2026-12-01")), 0);
        assert_eq!(site.count(day("2026-12-05"), day("2026-12-07")), 1);

        assert_eq!(site.offset(day("2026-12-24"), 1), Some(day("2027-01-01")));
        assert_eq!(site.offset(day("2026-12-24"), 2), Some(day("2027-01-04")));
        assert_eq!(site.offset(day("2027-01-04"), -3), Some(day("2026-12-23")));
        assert_eq!(site.offset(day("2026-12-05"), 0), Some(day("2026-12-05")));
        assert_eq!(site.first_from(day("2026-12-25")), Some(day("2027-01-01")));
        assert_eq!(site.offset(day("2027-11-30"), 1), None, "it has ended");
        assert_eq!(site.offset(day("2026-12-01"), -1), None, "it has not begun");
    }
}

/// The days of December 2026 a pattern names, counted from the 1st.
fn december(pattern: &str) -> Vec<u8> {
    let days = only(pattern, "'2026-12-01'").unwrap_or_else(|error| panic!("{pattern}: {error}"));
    (1..=31)
        .filter(|d| days.is_working_day(Date::new(2026, 12, *d).expect("a day")))
        .collect()
}

#[test]
fn every_pattern_names_its_days() {
    for (pattern, expected) in [
        (".DAILY.,$,$,$,$,10,$,$", vec![1, 11, 21, 31]),
        (".DAILY.,$,$,$,$,10,2,$", vec![1, 11]),
        // Weeks from Monday: the 1st is in the first, the 7th in the second.
        (".WEEKLY.,$,(1,2),$,$,2,$,$", vec![1, 14, 15, 28, 29]),
        (".WEEKLY.,$,(1,2),$,$,$,2,$", vec![1, 7, 8]),
        (
            ".MONTHLY_BY_DAY_OF_MONTH.,(15,31),$,$,$,$,$,$",
            vec![15, 31],
        ),
        (".MONTHLY_BY_POSITION.,$,(2),$,3,$,$,$", vec![15]),
        (".MONTHLY_BY_POSITION.,$,(2,7),$,-1,$,$,$", vec![27, 29]),
        (".MONTHLY_BY_POSITION.,$,(2),$,5,$,$,$", vec![29]),
        (".MONTHLY_BY_POSITION.,$,(1),$,5,$,$,$", vec![]),
        (".YEARLY_BY_DAY_OF_MONTH.,(24),$,(11,12),$,$,$,$", vec![24]),
        (".YEARLY_BY_POSITION.,$,(4),(12),4,$,$,$", vec![24]),
        (".YEARLY_BY_POSITION.,$,(4),(11),4,$,$,$", vec![]),
    ] {
        assert_eq!(december(pattern), expected, "{pattern}");
    }
    // Every second month from December, twice: December and February.
    let months =
        only(".MONTHLY_BY_DAY_OF_MONTH.,(1),$,$,$,2,2,$", "'2026-12-01'").expect("evaluates");
    let named: Vec<_> = (0..200)
        .filter_map(|k| day("2026-12-01").plus_days(k))
        .filter(|date| months.is_working_day(*date))
        .map(|date| date.to_string())
        .collect();
    assert_eq!(named, ["2026-12-01", "2027-02-01"]);
}

#[test]
fn what_has_no_meaning_is_refused_by_the_entity_that_states_it() {
    for (pattern, start, entity) in [
        (".BY_DAY_COUNT.,$,$,$,$,2,$,$", "'2026-12-01'", 3),
        (".BY_WEEKDAY_COUNT.,$,(1),$,$,2,$,$", "'2026-12-01'", 3),
        (".WEEKLY.,$,$,$,$,$,$,$", "$", 3),
        (".WEEKLY.,$,(8),$,$,$,$,$", "$", 3),
        (".MONTHLY_BY_POSITION.,$,(1),$,$,$,$,$", "$", 3),
        (".MONTHLY_BY_POSITION.,$,(1),$,0,$,$,$", "$", 3),
        (".YEARLY_BY_DAY_OF_MONTH.,(1),$,$,$,$,$,$", "$", 3),
        (".DAILY.,$,$,$,$,0,$,$", "'2026-12-01'", 3),
        // Every second day of what?
        (".DAILY.,$,$,$,$,2,$,$", "$", 3),
        (".DAILY.,$,$,$,$,$,5,$", "$", 3),
        (".DAILY.,$,$,$,$,$,$,(#6)", "$", 6),
        (".DAILY.,$,$,$,$,$,$,(#7)", "$", 7),
        (".DAILY.,$,$,$,$,$,$,$", "'1.12.2026'", 2),
    ] {
        let found = match only(pattern, start).expect_err(pattern) {
            CalendarError::Pattern { entity, .. } | CalendarError::Text { entity, .. } => entity,
            other => panic!("{pattern}: {other}"),
        };
        assert_eq!(found, EntityId(entity), "{pattern}");
    }
    let bare = "#1=IFCWORKCALENDAR('0YvctVUKr0kugbFTf53O01',$,'C',$,$,$,$,$,$);";
    assert_eq!(
        read("IFC4", bare),
        Err(CalendarError::NoWorkingTimes {
            calendar: EntityId(1)
        })
    );
}
