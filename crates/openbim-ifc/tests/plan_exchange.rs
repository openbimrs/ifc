//! Schedules from and to Microsoft Project and Primavera P6 (#475).
#![cfg(all(feature = "plan-exchange", feature = "schema", feature = "step"))]

use ifc::plan_exchange::{LinkKind, Plan, PlanExchangeError};
use ifc::{Codec, EntityId, Model, StepCodec};

const MS_PROJECT: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Project xmlns="http://schemas.microsoft.com/project">
  <SaveVersion>14</SaveVersion>
  <Name>house.xml</Name>
  <Title>House &amp; garage</Title>
  <StartDate>2026-03-02T08:00:00</StartDate>
  <FinishDate>2026-03-13T17:00:00</FinishDate>
  <CalendarUID>1</CalendarUID>
  <Calendars>
    <Calendar>
      <UID>1</UID><Name>Standard</Name><IsBaseCalendar>1</IsBaseCalendar>
      <WeekDays>
        <WeekDay><DayType>1</DayType><DayWorking>0</DayWorking></WeekDay>
        <WeekDay><DayType>2</DayType><DayWorking>1</DayWorking><WorkingTimes>
          <WorkingTime><FromTime>08:00:00</FromTime><ToTime>12:00:00</ToTime></WorkingTime>
          <WorkingTime><FromTime>13:00:00</FromTime><ToTime>17:00:00</ToTime></WorkingTime>
        </WorkingTimes></WeekDay>
        <WeekDay><DayType>6</DayType><DayWorking>1</DayWorking><WorkingTimes>
          <WorkingTime><FromTime>08:00:00</FromTime><ToTime>12:00:00</ToTime></WorkingTime>
        </WorkingTimes></WeekDay>
      </WeekDays>
      <Exceptions>
        <Exception><TimePeriod><FromDate>2026-03-09T00:00:00</FromDate><ToDate>2026-03-10T23:59:00</ToDate></TimePeriod>
          <Name>Holiday</Name><Type>1</Type><DayWorking>0</DayWorking></Exception>
        <Exception><TimePeriod><FromDate>2026-03-14T00:00:00</FromDate><ToDate>2026-03-14T23:59:00</ToDate></TimePeriod>
          <Name>Saturday shift</Name><Type>1</Type><DayWorking>1</DayWorking><WorkingTimes>
          <WorkingTime><FromTime>07:00:00</FromTime><ToTime>11:00:00</ToTime></WorkingTime></WorkingTimes></Exception>
      </Exceptions>
    </Calendar>
    <Calendar><UID>2</UID><Name>Crane driver</Name><IsBaseCalendar>0</IsBaseCalendar></Calendar>
  </Calendars>
  <Tasks>
    <Task><UID>0</UID><Name>House &amp; garage</Name><OutlineLevel>0</OutlineLevel></Task>
    <Task><UID>1</UID><Name>Shell</Name><WBS>A</WBS><OutlineLevel>1</OutlineLevel><Summary>1</Summary>
      <Start>2026-03-02T08:00:00</Start><Finish>2026-03-06T12:00:00</Finish><Duration>PT24H0M0S</Duration></Task>
    <Task><UID>4</UID><Name>Walls</Name><WBS>A.1</WBS><OutlineLevel>2</OutlineLevel><Priority>500</Priority><Critical>1</Critical>
      <Start>2026-03-02T08:00:00</Start><Finish>2026-03-02T17:00:00</Finish><Duration>PT8H0M0S</Duration>
      <PercentComplete>50</PercentComplete><ActualStart>2026-03-02T08:00:00</ActualStart>
      <TotalSlack>4800</TotalSlack><CalendarUID>-1</CalendarUID><Cost>1200</Cost><FixedCost>0</FixedCost></Task>
    <Task><UID>5</UID><Name>Roof</Name><WBS>A.2</WBS><OutlineLevel>2</OutlineLevel><CalendarUID>1</CalendarUID>
      <Start>2026-03-06T08:00:00</Start><Finish>2026-03-06T12:00:00</Finish><Duration>PT4H0M0S</Duration><Notes>In dry weather</Notes>
      <PredecessorLink><PredecessorUID>4</PredecessorUID><Type>1</Type><LinkLag>4800</LinkLag><LagFormat>7</LagFormat></PredecessorLink></Task>
    <Task><UID>6</UID><IsNull>1</IsNull></Task>
    <Task><UID>9</UID><Name>Handover</Name><OutlineLevel>1</OutlineLevel><Milestone>1</Milestone><Duration>PT0H0M0S</Duration>
      <Start>2026-03-13T17:00:00</Start><Finish>2026-03-13T17:00:00</Finish>
      <PredecessorLink><PredecessorUID>5</PredecessorUID><Type>0</Type><LinkLag>-600</LinkLag></PredecessorLink></Task>
  </Tasks>
  <Resources><Resource><UID>1</UID></Resource><Resource><UID>2</UID></Resource></Resources>
</Project>"#;

fn model(release: &str) -> Model {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('','',(''),(''),'','','');\n\
FILE_SCHEMA(('{release}'));\nENDSEC;\nDATA;
#1=IFCPROJECT('0Plan00000000000000001',$,'P',$,$,$,$,$,$);
ENDSEC;\nEND-ISO-10303-21;\n"
    );
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

const TODAY: &str = "2026-12-24T12:00:00";

#[test]
fn a_microsoft_project_file_is_read() {
    let plan = Plan::from_msproject(MS_PROJECT.as_bytes()).expect("reads");
    assert_eq!(plan.name, "House & garage");
    let names: Vec<_> = plan.tasks.iter().map(|t| (&*t.name, t.parent)).collect();
    let expected = [
        ("Shell", None),
        ("Walls", Some(0)),
        ("Roof", Some(0)),
        ("Handover", None),
    ];
    assert_eq!(names, expected);
    let walls = &plan.tasks[1];
    assert_eq!(
        (walls.duration, walls.completion),
        (Some(28_800.0), Some(0.5))
    );
    assert_eq!(
        (walls.critical, walls.total_float),
        (Some(true), Some(28_800.0))
    );
    assert_eq!((walls.calendar, plan.tasks[2].calendar), (None, Some(0)));
    assert!(plan.tasks[3].milestone);
    let links: Vec<_> = plan
        .links
        .iter()
        .map(|l| (l.before, l.after, l.kind, l.lag))
        .collect();
    // A working day on, and an hour back.
    let expected = [
        (1, 2, LinkKind::FinishStart, 28_800.0),
        (2, 3, LinkKind::FinishFinish, -3_600.0),
    ];
    assert_eq!(links, expected);
    let [standard] = &plan.calendars[..] else {
        panic!("one calendar: the other is a resource's");
    };
    let hours: Vec<usize> = standard.week.iter().map(Vec::len).collect();
    assert_eq!(hours, [2, 0, 0, 0, 1, 0, 0], "Monday first");
    assert_eq!(standard.exceptions.len(), 2);
    assert_eq!(standard.exceptions[0].to, "2026-03-10");
    let lost: Vec<_> = plan
        .not_carried
        .iter()
        .map(|(what, n)| (&**what, *n))
        .collect();
    assert_eq!(
        lost,
        [
            ("Calendar of a resource", 1),
            ("Resource", 2),
            ("Task/Cost", 1)
        ]
    );
}

#[test]
fn a_plan_survives_the_model_and_both_formats() {
    let mut plan = Plan::from_msproject(MS_PROJECT.as_bytes()).expect("reads");
    plan.not_carried.clear();
    for release in ["IFC4", "IFC4X3_ADD2"] {
        let mut model = model(release);
        let made = plan.add_to_model(&mut model, TODAY, 5).expect("adds");
        assert_eq!((made.tasks.len(), made.calendars.len()), (4, 1));
        let report = ifc::validate::validate_declared(&model).expect("validates");
        assert!(report.is_conformant(), "{release}: {:?}", report.findings());
        let bytes = StepCodec.write_bytes(&model).expect("writes");
        let again = StepCodec.read_bytes(&bytes).expect("reads");
        let read = Plan::from_model(&again, made.schedule).expect("reads");
        assert_eq!(read, plan, "{release}");
    }
    let again = Plan::from_msproject(&plan.to_msproject()).expect("reads");
    assert_eq!(again, plan);

    // P6 works summaries out itself, has no notes or priority, no names for
    // holidays and one day for each.
    let p6 = Plan::from_p6(&plan.to_p6()).expect("reads");
    let mut expected = plan.clone();
    let shell = &mut expected.tasks[0];
    (shell.start, shell.finish, shell.duration) = (None, None, None);
    for task in &mut expected.tasks {
        (task.notes, task.priority, task.critical) = (None, None, None);
        task.calendar = None;
    }
    // A task without a code gets its place in the tree.
    expected.tasks[3].code = Some("2".to_owned());
    let holiday = &mut expected.calendars[0].exceptions;
    let mut second = holiday[0].clone();
    holiday[0].to = holiday[0].from.clone();
    second.from = second.to.clone();
    holiday.insert(1, second);
    for day in holiday {
        day.name = None;
    }
    assert_eq!(p6, expected);
}

const P6: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<APIBusinessObjects xmlns="http://xmlns.oracle.com/Primavera/P6/V19.12/API/BusinessObjects" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
  <Calendar><ObjectId>597</ObjectId><Name>5 x 8</Name><IsDefault>1</IsDefault>
    <StandardWorkWeek>
      <StandardWorkHours><DayOfWeek>Sunday</DayOfWeek><WorkTime xsi:nil="true"/></StandardWorkHours>
      <StandardWorkHours><DayOfWeek>Monday</DayOfWeek>
        <WorkTime><Start>08:00:00</Start><Finish>11:59:00</Finish></WorkTime>
        <WorkTime><Start>13:00:00</Start><Finish>16:59:00</Finish></WorkTime></StandardWorkHours>
    </StandardWorkWeek>
    <HolidayOrExceptions><HolidayOrException><Date>2026-12-25T00:00:00</Date><WorkTime xsi:nil="true"/></HolidayOrException></HolidayOrExceptions>
  </Calendar>
  <Resource><ObjectId>1</ObjectId><Name>Crew</Name></Resource>
  <Project>
    <ObjectId>4001</ObjectId><Id>HOUSE</Id><Name>House</Name><PlannedStartDate>2026-03-02T08:00:00</PlannedStartDate>
    <WBS><ObjectId>12</ObjectId><ParentObjectId>11</ParentObjectId><Code>W</Code><Name>Walls</Name></WBS>
    <WBS><ObjectId>11</ObjectId><ParentObjectId xsi:nil="true"/><Code>S</Code><Name>Shell</Name></WBS>
    <Activity><ObjectId>101</ObjectId><Id>A1010</Id><Name>Lay bricks</Name><WBSObjectId>12</WBSObjectId><CalendarObjectId>597</CalendarObjectId>
      <Type>Task Dependent</Type><PlannedStartDate>2026-03-02T08:00:00</PlannedStartDate><PlannedFinishDate>2026-03-03T17:00:00</PlannedFinishDate>
      <PlannedDuration>16</PlannedDuration><PercentComplete>0.25</PercentComplete></Activity>
    <Activity><ObjectId>102</ObjectId><Id>A1020</Id><Name>Shell done</Name><WBSObjectId>11</WBSObjectId><Type>Finish Milestone</Type><PlannedDuration>0</PlannedDuration></Activity>
    <Relationship><ObjectId>7</ObjectId><PredecessorActivityObjectId>101</PredecessorActivityObjectId><SuccessorActivityObjectId>102</SuccessorActivityObjectId><Type>Start to Start</Type><Lag>4</Lag></Relationship>
  </Project>
</APIBusinessObjects>"#;

#[test]
fn a_primavera_file_is_read_in_the_order_of_its_tree() {
    let plan = Plan::from_p6(P6.as_bytes()).expect("reads");
    let names: Vec<_> = plan.tasks.iter().map(|t| (&*t.name, t.parent)).collect();
    let expected = [
        ("Shell", None),
        ("Walls", Some(0)),
        ("Lay bricks", Some(1)),
        ("Shell done", Some(0)),
    ];
    assert_eq!(names, expected);
    assert_eq!(plan.tasks[2].duration, Some(57_600.0));
    assert_eq!(plan.tasks[2].completion, Some(0.25));
    assert_eq!(plan.tasks[2].calendar, None, "it is the plan's own");
    let link = plan.links[0];
    assert_eq!(
        (link.before, link.after, link.kind),
        (2, 3, LinkKind::StartStart)
    );
    assert_eq!(link.lag, 14_400.0);
    // Work until 12:00 is written as 11:59.
    assert_eq!(plan.calendars[0].week[0][0].to, "12:00:00");
    assert_eq!(plan.calendars[0].exceptions[0].from, "2026-12-25");
    assert_eq!(plan.not_carried.get("Resource"), Some(&1));
    let mut model = model("IFC4");
    let made = plan.add_to_model(&mut model, TODAY, 1).expect("adds");
    let read = Plan::from_model(&model, made.schedule).expect("reads");
    assert_eq!(read.tasks, plan.tasks);
}

#[test]
fn what_cannot_be_read_is_refused() {
    let ms = |from: &str, to: &str| {
        assert!(MS_PROJECT.contains(from), "{from}");
        Plan::from_msproject(MS_PROJECT.replacen(from, to, 1).as_bytes()).unwrap_err()
    };
    let link = ms("<PredecessorUID>4<", "<PredecessorUID>77<");
    assert!(
        matches!(link, PlanExchangeError::Reference { .. }),
        "{link}"
    );
    let duration = ms("PT8H0M0S", "8 hours");
    assert!(
        matches!(duration, PlanExchangeError::Value { .. }),
        "{duration}"
    );
    let open = ms("</Project>", "");
    assert!(matches!(open, PlanExchangeError::Xml(_)), "{open}");
    let bomb = ms(
        "<Project xml",
        "<!DOCTYPE a [<!ENTITY b \"c\">]><Project xml",
    );
    assert!(matches!(bomb, PlanExchangeError::Xml(_)), "{bomb}");
    let other = Plan::from_p6(MS_PROJECT.as_bytes()).unwrap_err();
    assert!(
        matches!(other, PlanExchangeError::WrongDocument { .. }),
        "{other}"
    );
    let circle = P6.replace(
        r#"<ParentObjectId xsi:nil="true"/>"#,
        "<ParentObjectId>12</ParentObjectId>",
    );
    let circle = Plan::from_p6(circle.as_bytes()).unwrap_err();
    assert!(
        matches!(circle, PlanExchangeError::Reference { .. }),
        "{circle}"
    );

    let plan = Plan::from_msproject(MS_PROJECT.as_bytes()).expect("reads");
    let old = plan
        .add_to_model(&mut model("IFC2X3"), TODAY, 1)
        .unwrap_err();
    assert!(matches!(old, PlanExchangeError::Schema { .. }), "{old}");
    let none = Plan::from_model(&model("IFC4"), EntityId(1)).unwrap_err();
    assert!(
        matches!(none, PlanExchangeError::NoSchedule { .. }),
        "{none}"
    );
}
