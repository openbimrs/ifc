//! The critical path (#488) against plans worked out on paper. 7 December
//! 2026 is a Monday.

use ifc_model::{Codec, EntityId, Model};
use ifc_schedule::time::Date;
use ifc_schedule::{critical_path, CriticalPath, PlanError, ScheduleReadError};
use ifc_step::StepCodec;

const START: &str = "2026-12-07";

/// A Monday to Friday calendar `#1`, off on 25 December.
const CALENDAR: &str = "#1=IFCWORKCALENDAR('0YvctVUKr0kugbFTf53O01',$,'Week',$,$,$,(#2),(#4),$);
#2=IFCWORKTIME('Mon-Fri',$,$,#3,$,$);
#3=IFCRECURRENCEPATTERN(.WEEKLY.,$,(1,2,3,4,5),$,$,$,$,$);
#4=IFCWORKTIME('Christmas',$,$,$,'2026-12-25','2026-12-25');
#5=IFCWORKSCHEDULE('0YvctVUKr0kugbFTf53O05',$,'S',$,$,$,'2026-12-01T00:00:00',$,$,$,$,'2026-12-07T00:00:00',$,.PLANNED.);
#6=IFCRELASSIGNSTOCONTROL('0YvctVUKr0kugbFTf53O06',$,$,$,(#5),$,#1);";

struct Plan(Vec<String>, Vec<u64>);

impl Plan {
    fn new() -> Self {
        Self(vec![CALENDAR.to_owned()], Vec::new())
    }

    /// Task `id` (100, 101, ...) with a `ScheduleDuration` and its type.
    fn task(mut self, id: u64, duration: &str, kind: &str) -> Self {
        self.0.push(format!(
            "#{id}=IFCTASK('0YvctVUKr0kugbFTf53{id}',$,'T{id}',$,$,$,$,$,$,.F.,$,#{time},$);
#{time}=IFCTASKTIME($,$,$,{kind},'{duration}',$,$,$,$,$,$,$,$,$,$,$,$,$,$,$);",
            time = id + 100
        ));
        self.1.push(id);
        self
    }

    fn work(self, id: u64, days: u32) -> Self {
        self.task(id, &format!("P{days}D"), ".WORKTIME.")
    }

    fn link(self, id: u64, from: u64, to: u64, kind: &str) -> Self {
        self.lagged(id, from, to, kind, "$", "$")
    }

    /// Sequence `id` (300, ...) with a lag value and its duration type.
    fn lagged(mut self, id: u64, from: u64, to: u64, kind: &str, lag: &str, unit: &str) -> Self {
        let time = if lag == "$" {
            "$".to_owned()
        } else {
            self.0
                .push(format!("#{}=IFCLAGTIME($,$,$,{lag},{unit});", id + 100));
            format!("#{}", id + 100)
        };
        self.0.push(format!(
            "#{id}=IFCRELSEQUENCE('0YvctVUKr0kugbFTf53{id}',$,$,$,#{from},#{to},{time},{kind},$);"
        ));
        self
    }

    fn raw(mut self, records: &str) -> Self {
        self.0.push(records.to_owned());
        self
    }

    fn model(&self) -> Model {
        let tasks: Vec<_> = self.1.iter().map(|id| format!("#{id}")).collect();
        let text = format!(
            "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
             FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;
{}
#7=IFCRELASSIGNSTOCONTROL('0YvctVUKr0kugbFTf53O07',$,$,$,({}),$,#5);
ENDSEC;\nEND-ISO-10303-21;\n",
            self.0.join("\n"),
            tasks.join(",")
        );
        StepCodec.read_bytes(text.as_bytes()).expect("parses")
    }

    fn plan(&self) -> Result<CriticalPath, PlanError> {
        let start = START.parse::<Date>().expect("a date");
        critical_path(&self.model(), Some(EntityId(5)), start)
    }

    /// `(task, early start, early finish, late start, late finish, total,
    /// free)`, the dates as days of December (32 is 1 January).
    #[track_caller]
    fn gives(&self, expected: &[(u64, [i64; 4], u32, u32)]) -> CriticalPath {
        let plan = self.plan().unwrap_or_else(|error| panic!("{error}"));
        let zero = "2026-11-30".parse::<Date>().expect("a date").days();
        for (id, dates, total, free) in expected {
            let task = plan.task(EntityId(*id)).expect("planned");
            let found = [
                task.early_start,
                task.early_finish,
                task.late_start,
                task.late_finish,
            ]
            .map(|date| date.days() - zero);
            assert_eq!(found, *dates, "dates of #{id}");
            assert_eq!(
                (task.total_float, task.free_float),
                (*total, *free),
                "#{id}"
            );
            assert_eq!(task.is_critical(), *total == 0);
        }
        plan
    }
}

const FS: &str = ".FINISH_START.";

/// Excavate 3, then found 5 or order steel 2 (which waits 1 more), then erect
/// 4, hand over. Christmas and three weekends lie on the way.
#[test]
fn a_network_has_its_dates_float_and_critical_path() {
    let plan = Plan::new()
        .work(100, 3)
        .work(101, 5)
        .work(102, 2)
        .work(103, 1)
        .work(104, 4)
        .task(105, "P0D", "$")
        .link(300, 100, 101, FS)
        .link(301, 100, 102, FS)
        .link(302, 102, 103, FS)
        .link(303, 101, 104, FS)
        .link(304, 103, 104, FS)
        .link(305, 104, 105, FS);
    let found = plan.gives(&[
        (100, [7, 9, 7, 9], 0, 0),
        (101, [10, 16, 10, 16], 0, 0),
        (102, [10, 11, 14, 15], 2, 0),
        (103, [14, 14, 16, 16], 2, 2),
        (104, [17, 22, 17, 22], 0, 0),
        (105, [23, 23, 23, 23], 0, 0),
    ]);
    let critical: Vec<_> = found.critical().map(|task| task.task.0).collect();
    assert_eq!(critical, [100, 101, 104, 105]);
    assert_eq!(found.finish.to_string(), "2026-12-22");
    assert_eq!(found.tasks[0].calendar, Some(EntityId(1)));
}

/// Each type with a lag of two working days: the predecessor works Thursday
/// 10 and Friday 11 after a first task, its successor three days.
#[test]
fn the_four_sequence_types_follow_their_lag() {
    let two = "IFCDURATION('P2D')";
    let chain = |kind| {
        Plan::new()
            .work(100, 3)
            .work(101, 2)
            .work(102, 3)
            .link(300, 100, 101, FS)
            .lagged(301, 101, 102, kind, two, ".WORKTIME.")
    };
    // Mon 14 and Tue 15 pass; Wed to Fri.
    chain(FS).gives(&[(101, [10, 11, 10, 11], 0, 0), (102, [16, 18, 16, 18], 0, 0)]);
    // Two days after Thursday morning is after Friday: Monday.
    chain(".START_START.").gives(&[(102, [14, 16, 14, 16], 0, 0)]);
    // Two days after Friday is Tuesday; three days that end on it.
    chain(".FINISH_FINISH.").gives(&[(102, [11, 15, 11, 15], 0, 0)]);
    // Two days after Thursday morning is Friday evening; Wed to Fri.
    chain(".START_FINISH.").gives(&[(102, [9, 11, 9, 11], 0, 0)]);
}

#[test]
fn a_lag_may_be_negative_elapsed_or_a_ratio() {
    let chain = |lag, unit| {
        Plan::new()
            .work(100, 4)
            .work(101, 2)
            .lagged(300, 100, 101, FS, lag, unit)
    };
    // Monday to Thursday, then two of its days back: Wednesday.
    chain("IFCDURATION('-P2D')", ".WORKTIME.")
        .gives(&[(100, [7, 10, 7, 10], 0, 0), (101, [9, 10, 9, 10], 0, 0)]);
    // Fri, Sat, Sun: concrete hardens over the weekend.
    chain("IFCDURATION('P3D')", ".ELAPSEDTIME.").gives(&[(101, [14, 15, 14, 15], 0, 0)]);
    // Fri, Mon, Tue.
    chain("IFCDURATION('P3D')", ".WORKTIME.").gives(&[(101, [16, 17, 16, 17], 0, 0)]);
    // A quarter of four days.
    chain("IFCRATIOMEASURE(0.25)", ".WORKTIME.").gives(&[(101, [14, 15, 14, 15], 0, 0)]);
}

/// Curing takes four elapsed days, over the weekend; Christmas is worked by
/// nobody else.
#[test]
fn elapsed_time_counts_every_day() {
    Plan::new()
        .work(100, 4)
        .task(101, "P4D", ".ELAPSEDTIME.")
        .work(102, 9)
        .link(300, 100, 101, FS)
        .link(301, 101, 102, FS)
        .gives(&[
            (101, [11, 14, 11, 14], 0, 0),
            // 15 to 18, 21 to 24, then not the 25th but the 28th.
            (102, [15, 28, 15, 28], 0, 0),
        ]);
}

/// A task's own calendar comes before the schedule's, and one it is nested in
/// lends its own.
#[test]
fn a_nested_task_works_on_the_calendar_around_it() {
    let plan = Plan::new()
        .work(100, 6)
        .raw(
            "#101=IFCTASK('0YvctVUKr0kugbFTf53101',$,'Site',$,$,$,$,$,$,.F.,$,$,$);
#102=IFCTASK('0YvctVUKr0kugbFTf53102',$,'Guard',$,$,$,$,$,$,.F.,$,#202,$);
#202=IFCTASKTIME($,$,$,.WORKTIME.,'P6D',$,$,$,$,$,$,$,$,$,$,$,$,$,$,$);
#103=IFCTASK('0YvctVUKr0kugbFTf53103',$,'Done',$,$,$,$,$,$,.T.,$,$,$);
#120=IFCRELNESTS('0YvctVUKr0kugbFTf53120',$,$,$,#101,(#102,#103));
#121=IFCWORKCALENDAR('0YvctVUKr0kugbFTf53121',$,'Always',$,$,$,(#122),$,$);
#122=IFCWORKTIME('Always',$,$,#123,$,$);
#123=IFCRECURRENCEPATTERN(.DAILY.,$,$,$,$,$,$,$);
#124=IFCRELASSIGNSTOCONTROL('0YvctVUKr0kugbFTf53124',$,$,$,(#101),$,#121);",
        )
        .link(300, 102, 103, FS);
    let mut plan = plan;
    plan.1.push(101);
    let found = plan.gives(&[
        (100, [7, 14, 7, 14], 0, 0),
        (102, [7, 12, 9, 14], 2, 0),
        (103, [13, 13, 15, 15], 2, 2),
    ]);
    assert_eq!(
        found.tasks.len(),
        3,
        "the summary is done when its parts are"
    );
    assert_eq!(
        found.task(EntityId(102)).expect("planned").calendar,
        Some(EntityId(121))
    );
}

/// Without a duration the days between the stated dates count.
#[test]
fn a_duration_is_derived_from_start_and_finish() {
    let plan = Plan::new().raw(
        "#100=IFCTASK('0YvctVUKr0kugbFTf53100',$,'T',$,$,$,$,$,$,.F.,$,#200,$);
#200=IFCTASKTIME($,$,$,$,$,'2026-12-24T08:00:00','2026-12-29T17:00:00',$,$,$,$,$,$,$,$,$,$,$,$,$);",
    );
    let mut plan = plan;
    plan.1.push(100);
    // Thursday 24, Monday 28, Tuesday 29.
    let found = plan.gives(&[(100, [7, 9, 7, 9], 0, 0)]);
    assert_eq!(found.tasks[0].duration, 3);
}

#[test]
fn what_cannot_be_planned_is_named() {
    let two = || Plan::new().work(100, 1).work(101, 1);
    let loops = two().link(300, 100, 101, FS).link(301, 101, 100, FS);
    assert!(matches!(
        loops.plan(),
        Err(PlanError::Read(ScheduleReadError::Cycle(_)))
    ));
    for (plan, expected) in [
        (
            two().link(300, 100, 101, "$"),
            PlanError::SequenceType {
                sequence: EntityId(300),
            },
        ),
        (
            two().link(300, 100, 101, ".NOTDEFINED."),
            PlanError::SequenceType {
                sequence: EntityId(300),
            },
        ),
        (
            Plan::new().task(100, "PT12H", ".WORKTIME."),
            PlanError::NotWholeDays {
                entity: EntityId(100),
            },
        ),
        (
            two().lagged(300, 100, 101, FS, "IFCRATIOMEASURE(0.5)", "$"),
            PlanError::NotWholeDays {
                entity: EntityId(300),
            },
        ),
        (
            two()
                .raw("#120=IFCRELNESTS('0YvctVUKr0kugbFTf53120',$,$,$,#100,(#101));\n#130=IFCTASK('0YvctVUKr0kugbFTf53130',$,'T',$,$,$,$,$,$,.T.,$,$,$);")
                .link(300, 100, 130, FS),
            PlanError::SummaryTask {
                sequence: EntityId(300),
                task: EntityId(100),
            },
        ),
    ] {
        assert_eq!(plan.plan(), Err(expected));
    }
    let bare =
        Plan::new().raw("#100=IFCTASK('0YvctVUKr0kugbFTf53100',$,'T',$,$,$,$,$,$,.F.,$,$,$);");
    let mut bare = bare;
    bare.1.push(100);
    assert_eq!(
        bare.plan(),
        Err(PlanError::NoDuration {
            task: EntityId(100)
        })
    );
    assert!(matches!(
        Plan::new().task(100, "3 Tage", "$").plan(),
        Err(PlanError::Text { .. })
    ));
    let start = START.parse::<Date>().expect("a date");
    let empty = StepCodec
        .read_bytes(b"ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\nENDSEC;\nEND-ISO-10303-21;\n")
        .expect("parses");
    assert_eq!(critical_path(&empty, None, start), Err(PlanError::Empty));
}
