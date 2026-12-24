//! A baseline of a work schedule (#488): what is copied, what is shared, and
//! that the plan of the copy stays when the original changes.

use ifc_model::guid::Guid;
use ifc_model::{Codec, EntityId, Model, Transaction, Value};
use ifc_schedule::error::ScheduleAuthoringError;
use ifc_schedule::time::{Date, DateTime};
use ifc_schedule::{
    create_baseline, critical_path, sequences, subtasks_of, tasks, tasks_of_schedule,
    work_schedules,
};
use ifc_step::StepCodec;

const DATA: &str = "#1=IFCPROJECT('0YvctVUKr0kugbFTf53O01',$,'P',$,$,$,$,$,$);
#5=IFCWORKSCHEDULE('0YvctVUKr0kugbFTf53O05',$,'Plan',$,$,$,'2026-12-01T00:00:00',$,$,$,$,'2026-12-07T00:00:00',$,.PLANNED.);
#6=IFCWORKCALENDAR('0YvctVUKr0kugbFTf53O06',$,'Week',$,$,$,(#7),$,$);
#7=IFCWORKTIME('Mon-Fri',$,$,#8,$,$);
#8=IFCRECURRENCEPATTERN(.WEEKLY.,$,(1,2,3,4,5),$,$,$,$,$);
#9=IFCRELASSIGNSTOCONTROL('0YvctVUKr0kugbFTf53O09',$,$,$,(#5),$,#6);
#10=IFCRELASSIGNSTOCONTROL('0YvctVUKr0kugbFTf53O10',$,$,$,(#20),$,#5);
#11=IFCRELDECLARES('0YvctVUKr0kugbFTf53O11',$,$,$,#1,(#5,#20,#40));
#12=IFCRELNESTS('0YvctVUKr0kugbFTf53O12',$,$,$,#20,(#21,#22));
#20=IFCTASK('0YvctVUKr0kugbFTf53O20',$,'House',$,$,$,$,$,$,.F.,$,$,$);
#21=IFCTASK('0YvctVUKr0kugbFTf53O21',$,'Walls',$,$,$,$,$,$,.F.,$,#31,$);
#22=IFCTASK('0YvctVUKr0kugbFTf53O22',$,'Roof',$,$,$,$,$,$,.F.,$,#32,$);
#31=IFCTASKTIME($,$,$,.WORKTIME.,'P3D',$,$,$,$,$,$,$,$,$,$,$,$,$,$,$);
#32=IFCTASKTIMERECURRING($,$,$,.WORKTIME.,'P2D',$,$,$,$,$,$,$,$,$,$,$,$,$,$,$,#33);
#33=IFCRECURRENCEPATTERN(.DAILY.,$,$,$,$,$,$,$);
#35=IFCRELSEQUENCE('0YvctVUKr0kugbFTf53O35',$,$,$,#21,#22,#36,.FINISH_START.,$);
#36=IFCLAGTIME($,$,$,IFCDURATION('P1D'),.WORKTIME.);
#40=IFCTASK('0YvctVUKr0kugbFTf53O40',$,'Another plan',$,$,$,$,$,$,.F.,$,#31,$);
#41=IFCRELSEQUENCE('0YvctVUKr0kugbFTf53O41',$,$,$,#22,#40,$,.FINISH_START.,$);";

fn model(schema: &str) -> Model {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
         FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('{schema}'));\nENDSEC;\nDATA;
{DATA}\nENDSEC;\nEND-ISO-10303-21;\n"
    );
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

fn guids() -> impl FnMut() -> Guid {
    let mut next = 0u128;
    move || {
        next += 1;
        Guid::from_uuid(next.to_be_bytes())
    }
}

fn now() -> DateTime {
    "2026-12-24T10:00:00".parse().expect("a time")
}

#[test]
fn a_baseline_is_a_schedule_of_its_own() {
    for schema in ["IFC4", "IFC4X3_ADD2"] {
        let mut model = model(schema);
        let start: Date = "2026-12-07".parse().expect("a date");
        let before = critical_path(&model, Some(EntityId(5)), start).expect("plans");

        let mut tx = Transaction::new(&model);
        let made = create_baseline(&mut tx, &model, EntityId(5), Some("Bid"), now(), guids())
            .expect("stages");
        tx.commit(&mut model).expect("commits");

        let originals: Vec<_> = made.tasks.iter().map(|(task, _)| task.0).collect();
        assert_eq!(originals, [20, 21, 22]);
        assert_eq!(made.open_sequences, [EntityId(41)]);
        let copy = |id| {
            made.tasks
                .iter()
                .find(|pair| pair.0 .0 == id)
                .expect("copied")
                .1
        };

        let schedules = work_schedules(&model).expect("reads");
        let baseline = schedules
            .iter()
            .find(|s| s.id() == made.schedule)
            .expect("made");
        assert_eq!(baseline.name(), Some("Bid"));
        assert_eq!(baseline.predefined_type(), Some("BASELINE"));
        assert_eq!(schedules[0].predefined_type(), Some("PLANNED"));

        assert_eq!(tasks_of_schedule(&model, made.schedule), Ok(vec![copy(20)]));
        assert_eq!(
            tasks_of_schedule(&model, EntityId(5)),
            Ok(vec![EntityId(20)])
        );
        assert_eq!(subtasks_of(&model, copy(20)), Ok(vec![copy(21), copy(22)]));
        let links = sequences(&model).expect("reads");
        assert_eq!(links.len(), 3);
        let link = links.last().expect("three");
        assert_eq!((link.predecessor, link.successor), (copy(21), copy(22)));
        assert_ne!(link.lag.as_ref().expect("copied").id, EntityId(36));
        let all = tasks(&model).expect("reads");
        let time = |id| {
            let task = all.iter().find(|task| task.id() == id).expect("a task");
            task.time(&model).0.expect("timed").recurrence_ref()
        };
        assert!(time(copy(22)).is_some_and(|pattern| pattern != EntityId(33)));

        // Declared in the project, the other plan's task not again.
        let declared: Vec<_> = model
            .of_type("IFCRELDECLARES")
            .map(|(_, relation)| relation.attributes[5].clone())
            .collect();
        let refs = |ids: &[EntityId]| Value::List(ids.iter().map(|id| Value::Ref(*id)).collect());
        assert_eq!(declared[1], refs(&[made.schedule, copy(20)]));

        // The original slips; the baseline, on the same calendar, does not.
        let mut tx = Transaction::new(&model);
        tx.set_attribute(EntityId(31), 4, Value::Text("P9D".into()));
        tx.commit(&mut model).expect("commits");
        let plan = |schedule| critical_path(&model, Some(schedule), start).expect("plans");
        assert_ne!(plan(EntityId(5)).finish, before.finish);
        let kept = plan(made.schedule);
        assert_eq!(kept.finish, before.finish);
        assert_eq!(kept.tasks[0].calendar, Some(EntityId(6)));
        assert_eq!(kept.tasks.len(), before.tasks.len());
    }
}

#[test]
fn a_refused_baseline_stages_nothing() {
    let refused = |model: &Model, schedule, guid: &mut dyn FnMut() -> Guid| {
        let mut tx = Transaction::new(model);
        let error = create_baseline(&mut tx, model, EntityId(schedule), None, now(), guid)
            .expect_err("refused");
        assert!(tx.edits().is_empty());
        error
    };
    let ifc4 = model("IFC4");
    assert!(matches!(
        refused(&ifc4, 999, &mut guids()),
        ScheduleAuthoringError::MissingReference { target, .. } if target == EntityId(999)
    ));
    assert!(matches!(
        refused(&ifc4, 20, &mut guids()),
        ScheduleAuthoringError::WrongReferenceType { .. }
    ));
    assert!(matches!(
        refused(&ifc4, 5, &mut || Guid::from_uuid(1u128.to_be_bytes())),
        ScheduleAuthoringError::InvalidValue { .. }
    ));
    // One the project has already.
    let taken = Guid::parse("0YvctVUKr0kugbFTf53O01").expect("valid");
    assert!(matches!(
        refused(&ifc4, 5, &mut || taken),
        ScheduleAuthoringError::InvalidValue { .. }
    ));
    assert!(matches!(
        refused(&model("IFC2X3"), 5, &mut guids()),
        ScheduleAuthoringError::EntityNotInSchema { .. }
    ));
}
