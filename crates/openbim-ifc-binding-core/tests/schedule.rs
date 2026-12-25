//! Schedules (#491) over `synthetic-schedule/schedule_ifc4.ifc`: a five-day
//! week from Monday 2027-01-04 with Wednesday the 6th off; Excavate (5 days),
//! then Walls (4), a day of curing, Slab (2), and Order windows (3) beside
//! them. The numbers were counted on a calendar.

use openbim_ifc_binding_core::IfcModel;

fn fixture() -> IfcModel {
    let path = "/../../test/fixtures/synthetic-schedule/schedule_ifc4.ifc";
    let path = format!("{}{path}", env!("CARGO_MANIFEST_DIR"));
    IfcModel::open(std::path::Path::new(&path)).expect("fixture reads")
}

#[cfg(not(feature = "schedule"))]
#[test]
fn schedules_refuse_without_the_feature() {
    let model = fixture();
    let refused = [
        model.schedule().map(drop),
        model.working_days(50, "2027-01-04", "2027-01-08").map(drop),
        model.offset_working_days(50, "2027-01-04", 1).map(drop),
        model.critical_path("2027-01-04", None).map(drop),
    ];
    for refused in refused {
        assert_eq!(refused.unwrap_err().code(), "feature-disabled");
    }
}

#[cfg(all(feature = "schedule", feature = "ifc4"))]
mod read {
    use openbim_ifc_binding_core::value::Tagged;
    use openbim_ifc_binding_core::ToRecord;

    use super::*;

    fn text(text: &str) -> Option<Tagged> {
        Some(Tagged::Text(text.into()))
    }

    #[test]
    fn a_schedule_is_what_the_file_states() {
        let schedule = fixture().schedule().expect("reads");
        let [control] = &schedule.controls[..] else {
            panic!("one schedule");
        };
        assert_eq!(control.type_name, "IFCWORKSCHEDULE");
        assert_eq!(control.tasks, [20, 21, 24, 25]);
        assert_eq!(control.start_time, text("2027-01-04T00:00:00"));
        assert_eq!(control.duration, text("P20D"));
        assert_eq!(control.total_float, None);
        assert_eq!(control.predefined_type.as_deref(), Some("PLANNED"));

        let task = |id| {
            schedule
                .tasks
                .iter()
                .find(|task| task.id == id)
                .expect("a task")
        };
        assert_eq!(
            (task(21).parent, &task(21).children[..]),
            (None, &[22, 23][..])
        );
        assert_eq!((task(22).parent, task(22).children.len()), (Some(21), 0));
        assert_eq!(task(25).is_milestone, Some(true));
        assert!(task(25).times.is_empty());
        let [time] = &task(20).times[..] else {
            panic!("one time");
        };
        assert_eq!(time.duration_type.as_deref(), Some("WORKTIME"));
        assert_eq!(time.schedule_duration, text("P5D"));
        assert_eq!((time.is_critical, time.completion), (Some(true), Some(0.4)));

        let lagged = &schedule.sequences[1];
        assert_eq!((lagged.predecessor, lagged.successor), (22, 23));
        assert_eq!(lagged.sequence_type.as_deref(), Some("FINISH_START"));
        let Some(Tagged::Typed { type_name, value }) = &lagged.lag else {
            panic!("a typed lag");
        };
        assert_eq!(
            (type_name.as_str(), &**value),
            ("IFCDURATION", &Tagged::Text("P1D".into()))
        );

        let calendar = &schedule.calendars[0];
        let pattern = calendar.working_times[0]
            .recurrence
            .as_ref()
            .expect("weekly");
        assert_eq!(pattern.recurrence_type.as_deref(), Some("WEEKLY"));
        assert_eq!(pattern.weekdays, [1, 2, 3, 4, 5]);
        assert_eq!(pattern.time_periods.len(), 2);
        assert_eq!(
            calendar.exception_times[0].name.as_deref(),
            Some("Epiphany")
        );

        let event = &schedule.events[0];
        assert_eq!(event.trigger.as_deref(), Some("EVENTRULE"));
        assert_eq!(event.scheduled.as_deref(), Some("2027-01-04T08:00:00"));
        assert_eq!(schedule.to_record().fields.len(), 5);
    }

    #[test]
    fn a_calendar_counts_its_working_days() {
        let model = fixture();
        let days = model
            .working_days(50, "2027-01-04", "2027-01-11")
            .expect("evaluates");
        let dates: Vec<&str> = days.iter().map(|day| day.date.as_str()).collect();
        // Wednesday the 6th and the weekend are off.
        assert_eq!(
            dates,
            [
                "2027-01-04",
                "2027-01-05",
                "2027-01-07",
                "2027-01-08",
                "2027-01-11"
            ]
        );
        assert_eq!(days[0].seconds, 8.0 * 3600.0);
        assert_eq!(days[0].periods, [28_800.0, 43_200.0, 46_800.0, 61_200.0]);
        assert!(model
            .working_days(50, "2027-01-11", "2027-01-04")
            .unwrap()
            .is_empty());

        let offset = |date, days| model.offset_working_days(50, date, days);
        assert_eq!(offset("2027-01-05", 1).unwrap(), "2027-01-07");
        assert_eq!(offset("2027-01-11", -2).unwrap(), "2027-01-07");
        assert_eq!(offset("2027-01-06", 0).unwrap(), "2027-01-06");

        let code = |result: Result<String, _>| {
            let error: openbim_ifc_binding_core::BindingError = result.unwrap_err();
            error.code()
        };
        assert_eq!(code(offset("4 January", 1)), "invalid-value");
        // The calendar starts in 2027.
        assert_eq!(code(offset("2027-01-04", -5)), "out-of-range");
        assert_eq!(code(offset("2027-01-04", i64::MIN)), "out-of-range");
        assert_eq!(
            code(model.offset_working_days(20, "2027-01-04", 1)),
            "wrong-entity-type"
        );
        assert_eq!(
            code(model.offset_working_days(99, "2027-01-04", 1)),
            "missing-entity"
        );
        let years = model
            .working_days(50, "2027-01-04", "2227-01-04")
            .unwrap_err();
        assert_eq!(years.code(), "out-of-range");
    }

    #[test]
    fn the_critical_path_follows_the_sequences_and_the_calendar() {
        let model = fixture();
        let plan = model.critical_path("2027-01-04", Some(10)).expect("plans");
        let task = |id| {
            plan.tasks
                .iter()
                .find(|task| task.task == id)
                .expect("planned")
        };
        // 4, 5, 7, 8 and 11 January.
        let excavate = task(20);
        assert_eq!(
            (&*excavate.early_start, &*excavate.early_finish),
            ("2027-01-04", "2027-01-11")
        );
        // 12 to 15, then Monday the 18th to cure.
        assert_eq!(
            (&*task(22).early_start, &*task(22).early_finish),
            ("2027-01-12", "2027-01-15")
        );
        assert_eq!(
            (&*task(23).early_start, &*task(23).early_finish),
            ("2027-01-19", "2027-01-20")
        );
        assert_eq!(plan.finish, "2027-01-20");
        for id in [20, 22, 23] {
            assert!(task(id).is_critical, "#{id}");
            assert_eq!(task(id).calendar, Some(50));
        }
        // Three days of the twelve there are.
        assert_eq!((task(24).is_critical, task(24).total_float), (false, 9));
        assert!(plan.tasks.iter().all(|task| task.task != 21), "a summary");

        // The calendar is the schedule's: without it every day is worked.
        let every_day = model.critical_path("2027-01-04", None).expect("plans");
        assert_eq!(every_day.finish, "2027-01-15");
        assert!(every_day.tasks.iter().all(|task| task.calendar.is_none()));

        let code = |start: &str, id| model.critical_path(start, id).unwrap_err().code();
        assert_eq!(code("soon", None), "invalid-value");
        assert_eq!(code("2027-01-04", Some(20)), "wrong-entity-type");
        assert_eq!(code("2027-01-04", Some(99)), "missing-entity");
    }

    #[test]
    fn a_recurrence_by_count_is_unsupported_and_a_broken_calendar_invalid() {
        let path = "/../../test/fixtures/synthetic-schedule/schedule_ifc4.ifc";
        let path = format!("{}{path}", env!("CARGO_MANIFEST_DIR"));
        let file = std::fs::read_to_string(path).expect("fixture");
        let code = |from: &str, to: &str| {
            assert_eq!(file.matches(from).count(), 1, "{from}");
            let model = IfcModel::parse(file.replace(from, to).as_bytes()).expect("parses");
            model
                .working_days(50, "2027-01-04", "2027-01-05")
                .unwrap_err()
                .code()
        };
        assert_eq!(code(".WEEKLY.", ".BY_DAY_COUNT."), "unsupported");
        assert_eq!(code("(1,2,3,4,5)", "(8)"), "invalid-model");
        assert_eq!(code("(#51),(#52)", "$,(#52)"), "invalid-model");
    }

    #[test]
    fn ifc2x3_times_a_task_in_its_schedule() {
        let file = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('IFC2X3'));\nENDSEC;\nDATA;
#1=IFCTASK('3Sched0000000000000001',$,'Dig',$,$,'T1',$,$,.F.,$);
#2=IFCWORKSCHEDULE('3Sched0000000000000002',$,'S',$,$,'W1',#5,$,$,12.,$,#5,$,.PLANNED.,$);
#3=IFCRELASSIGNSTASKS('3Sched0000000000000003',$,$,$,(#1),$,#2,#4);
#4=IFCSCHEDULETIMECONTROL('3Sched0000000000000004',$,$,$,$,$,$,$,#5,$,$,$,$,5.,$,$,$,$,.T.,$,$,$,$);
#5=IFCCALENDARDATE(4,1,2027);
#6=IFCTASK('3Sched0000000000000006',$,'Pour',$,$,'T2',$,$,.F.,$);
#7=IFCRELSEQUENCE('3Sched0000000000000007',$,$,$,#1,#6,2.,.START_START.);
ENDSEC;\nEND-ISO-10303-21;\n";
        if cfg!(not(feature = "ifc2x3")) {
            return;
        }
        let model = IfcModel::parse(file.as_bytes()).expect("parses");
        let schedule = model.schedule().expect("reads");
        let control = &schedule.controls[0];
        assert_eq!(
            (&control.tasks[..], &control.start_time),
            (&[1][..], &Some(Tagged::Ref(5)))
        );
        assert_eq!(control.duration, Some(Tagged::Real(12.0)));
        let [time] = &schedule.tasks[0].times[..] else {
            panic!("one time control");
        };
        assert_eq!((time.id, time.control), (4, Some(2)));
        assert_eq!(time.schedule_start, Some(Tagged::Ref(5)));
        assert_eq!(time.schedule_duration, Some(Tagged::Real(5.0)));
        assert!(matches!(&schedule.sequences[0].lag,
            Some(Tagged::Typed { type_name, .. }) if type_name == "IFCTIMEMEASURE"));
        assert!(schedule.calendars.is_empty() && schedule.events.is_empty());
    }
}
