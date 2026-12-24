//! Microsoft Project XML (`http://schemas.microsoft.com/project`).

use std::collections::HashMap;

use super::tree::{Node, Writer};
use super::{
    duration, seconds, LinkKind, Plan, PlanCalendar, PlanException, PlanExchangeError, PlanLink,
    PlanTask, Shift,
};

/// Task elements that are read, or follow from those that are.
const READ: [&str; 34] = [
    "UID",
    "ID",
    "GUID",
    "Name",
    "WBS",
    "OutlineNumber",
    "OutlineLevel",
    "Notes",
    "Milestone",
    "Summary",
    "Critical",
    "Priority",
    "Start",
    "Finish",
    "Duration",
    "DurationFormat",
    "ActualStart",
    "ActualFinish",
    "PercentComplete",
    "TotalSlack",
    "CalendarUID",
    "PredecessorLink",
    "Type",
    "IsNull",
    "CreateDate",
    "EarlyStart",
    "EarlyFinish",
    "LateStart",
    "LateFinish",
    "FreeSlack",
    "RemainingDuration",
    "ActualDuration",
    "Manual",
    "Active",
];

impl Plan {
    /// Read a Microsoft Project XML file. The project summary (`UID` 0) gives
    /// the plan's name and is no task.
    ///
    /// # Errors
    ///
    /// [`PlanExchangeError`] for anything but a well-formed file of that kind
    /// whose links and calendars are there.
    pub fn from_msproject(bytes: &[u8]) -> Result<Self, PlanExchangeError> {
        let root = Node::parse(bytes)?.expect("Project")?;
        let mut plan = Self {
            name: root
                .owned("Title")
                .or_else(|| root.owned("Name"))
                .unwrap_or_default(),
            start: root.owned("StartDate"),
            finish: root.owned("FinishDate"),
            ..Self::default()
        };
        let calendars = read_calendars(&root, &mut plan)?;
        plan.calendar = root
            .text("CalendarUID")
            .and_then(|uid| calendars.get(uid).copied());
        let tasks: Vec<&Node> = root
            .child("Tasks")
            .map(|tasks| tasks.all("Task").collect())
            .unwrap_or_default();
        let mut by_uid: HashMap<&str, usize> = HashMap::new();
        let mut open: Vec<(usize, usize)> = Vec::new();
        let mut read = Vec::new();
        for node in tasks {
            let uid = node.text("UID").unwrap_or_default();
            let level: usize = node.value("OutlineLevel")?.unwrap_or(1);
            if uid == "0" || level == 0 {
                if plan.name.is_empty() {
                    plan.name = node.owned("Name").unwrap_or_default();
                }
                continue;
            }
            // Blank rows of the table.
            if node.text("IsNull") == Some("1") || node.text("Name").is_none() {
                continue;
            }
            open.retain(|(of, _)| *of < level);
            let mut task = read_task(node, &calendars)?;
            task.parent = open.last().map(|(_, task)| *task);
            open.push((level, plan.tasks.len()));
            by_uid.insert(uid, plan.tasks.len());
            read.push((node, plan.tasks.len()));
            plan.tasks.push(task);
            for child in &node.children {
                if !READ.contains(&child.name.as_str()) && !child.is_default() {
                    count(&mut plan, format!("Task/{}", child.name));
                }
            }
        }
        for (node, after) in read {
            for link in node.all("PredecessorLink") {
                let uid = link.text("PredecessorUID").unwrap_or_default();
                let before = *by_uid
                    .get(uid)
                    .ok_or_else(|| PlanExchangeError::Reference {
                        element: "PredecessorLink/PredecessorUID".to_owned(),
                        value: uid.to_owned(),
                    })?;
                let kind = match link.text("Type") {
                    Some("0") => LinkKind::FinishFinish,
                    None | Some("1") => LinkKind::FinishStart,
                    Some("2") => LinkKind::StartFinish,
                    Some("3") => LinkKind::StartStart,
                    Some(other) => {
                        return Err(PlanExchangeError::Value {
                            element: "PredecessorLink/Type".to_owned(),
                            value: other.to_owned(),
                        })
                    }
                };
                // Tenths of a minute, except for the percent formats.
                let lag: f64 = link.value("LinkLag")?.unwrap_or(0.0);
                let percent = matches!(link.text("LagFormat"), Some("19" | "20" | "51" | "52"));
                if percent && lag != 0.0 {
                    count(&mut plan, "PredecessorLink/LinkLag in percent".to_owned());
                }
                plan.links.push(PlanLink {
                    before,
                    after,
                    kind,
                    lag: if percent { 0.0 } else { lag * 6.0 },
                });
            }
        }
        for (list, one) in [
            ("Resources", "Resource"),
            ("Assignments", "Assignment"),
            ("ExtendedAttributes", "ExtendedAttribute"),
            ("OutlineCodes", "OutlineCode"),
        ] {
            let found = root.child(list).map_or(0, |list| list.all(one).count());
            if found > 0 {
                plan.not_carried.insert(one.to_owned(), found);
            }
        }
        Ok(plan)
    }

    /// Write Microsoft Project XML.
    #[must_use]
    pub fn to_msproject(&self) -> Vec<u8> {
        let mut out = Writer::new("Project", "http://schemas.microsoft.com/project");
        out.text("SaveVersion", 14);
        out.text("Name", &self.name);
        out.text("Title", &self.name);
        out.some("StartDate", self.start.as_ref());
        out.some("FinishDate", self.finish.as_ref());
        out.some("CalendarUID", self.calendar.map(|calendar| calendar + 1));
        out.open("Calendars");
        for (index, calendar) in self.calendars.iter().enumerate() {
            write_calendar(&mut out, index + 1, calendar);
        }
        out.close();
        out.open("Tasks");
        let numbers = self.outline();
        for (index, task) in self.tasks.iter().enumerate() {
            let number = &numbers[index];
            let summary = self.tasks.iter().any(|other| other.parent == Some(index));
            out.open("Task");
            out.text("UID", index + 1);
            out.text("ID", index + 1);
            out.text("Name", &task.name);
            out.some("WBS", task.code.as_ref());
            out.text("OutlineNumber", number);
            out.text("OutlineLevel", number.matches('.').count() + 1);
            out.some("Priority", task.priority);
            out.some("Start", task.start.as_ref());
            out.some("Finish", task.finish.as_ref());
            out.some("Duration", task.duration.map(duration));
            out.text("Milestone", u8::from(task.milestone));
            out.text("Summary", u8::from(summary));
            out.some("Critical", task.critical.map(u8::from));
            // Tenths of a minute.
            out.some(
                "TotalSlack",
                task.total_float.map(|float| (float / 6.0).round()),
            );
            let percent = task.completion.map(|done| (done * 100.0).round());
            out.some("PercentComplete", percent);
            out.some("ActualStart", task.actual_start.as_ref());
            out.some("ActualFinish", task.actual_finish.as_ref());
            out.some("CalendarUID", task.calendar.map(|calendar| calendar + 1));
            out.some("Notes", task.notes.as_ref());
            for link in self.links.iter().filter(|link| link.after == index) {
                out.open("PredecessorLink");
                out.text("PredecessorUID", link.before + 1);
                let kind = match link.kind {
                    LinkKind::FinishFinish => 0,
                    LinkKind::FinishStart => 1,
                    LinkKind::StartFinish => 2,
                    LinkKind::StartStart => 3,
                };
                out.text("Type", kind);
                out.text("LinkLag", (link.lag / 6.0).round());
                // Shown in hours.
                out.text("LagFormat", 5);
                out.close();
            }
            out.close();
        }
        out.finish()
    }

    /// `1`, `1.1`, `1.2`, `2` ... for each task.
    pub(super) fn outline(&self) -> Vec<String> {
        let mut children = HashMap::new();
        let mut numbers: Vec<String> = Vec::with_capacity(self.tasks.len());
        for task in &self.tasks {
            let place = children.entry(task.parent).or_insert(0);
            *place += 1;
            let above = task.parent.and_then(|parent| numbers.get(parent));
            numbers.push(match above {
                Some(above) => format!("{above}.{place}"),
                None => place.to_string(),
            });
        }
        numbers
    }
}

pub(super) fn count(plan: &mut Plan, what: String) {
    *plan.not_carried.entry(what).or_default() += 1;
}

fn read_task(
    node: &Node,
    calendars: &HashMap<String, usize>,
) -> Result<PlanTask, PlanExchangeError> {
    let calendar = node.text("CalendarUID").filter(|uid| *uid != "-1");
    let flag = |name| node.text(name).map(|text| text == "1" || text == "true");
    Ok(PlanTask {
        name: node.owned("Name").unwrap_or_default(),
        code: node.owned("WBS"),
        notes: node.owned("Notes"),
        parent: None,
        milestone: flag("Milestone").unwrap_or(false),
        critical: flag("Critical"),
        priority: node.value("Priority")?,
        start: node.owned("Start"),
        finish: node.owned("Finish"),
        duration: node
            .text("Duration")
            .map(|text| seconds("Task/Duration", text))
            .transpose()?,
        actual_start: node.owned("ActualStart"),
        actual_finish: node.owned("ActualFinish"),
        completion: node
            .value::<f64>("PercentComplete")?
            .map(|percent| percent / 100.0),
        total_float: node.value::<f64>("TotalSlack")?.map(|slack| slack * 6.0),
        calendar: calendar
            .map(|uid| {
                calendars
                    .get(uid)
                    .copied()
                    .ok_or_else(|| PlanExchangeError::Reference {
                        element: "Task/CalendarUID".to_owned(),
                        value: uid.to_owned(),
                    })
            })
            .transpose()?,
    })
}

/// Read the calendars; one that belongs to a resource comes along only when
/// it is a base calendar.
fn read_calendars(
    root: &Node,
    plan: &mut Plan,
) -> Result<HashMap<String, usize>, PlanExchangeError> {
    let mut by_uid = HashMap::new();
    let Some(list) = root.child("Calendars") else {
        return Ok(by_uid);
    };
    for node in list.all("Calendar") {
        if node.text("IsBaseCalendar") == Some("0") {
            count(plan, "Calendar of a resource".to_owned());
            continue;
        }
        let mut calendar = PlanCalendar {
            name: node.owned("Name").unwrap_or_default(),
            ..PlanCalendar::default()
        };
        for day in node
            .child("WeekDays")
            .iter()
            .flat_map(|days| days.all("WeekDay"))
        {
            let number: usize = day.value("DayType")?.unwrap_or(0);
            match number {
                // Before 2007 an exception was a weekday of type 0.
                0 => calendar.exceptions.extend(exception(day)),
                // Sunday is 1.
                1..=7 => calendar.week[(number + 5) % 7] = shifts(day),
                _ => {
                    return Err(PlanExchangeError::Value {
                        element: "WeekDay/DayType".to_owned(),
                        value: number.to_string(),
                    })
                }
            }
        }
        for one in node
            .child("Exceptions")
            .iter()
            .flat_map(|list| list.all("Exception"))
        {
            let kind = one.text("Type");
            // 1 is daily, without gaps; the others repeat by a rule.
            if !matches!(kind, None | Some("1")) {
                count(plan, "Calendar/Exception that repeats".to_owned());
                continue;
            }
            calendar.exceptions.extend(exception(one));
        }
        calendar.exceptions.sort_by(|a, b| a.from.cmp(&b.from));
        calendar.exceptions.dedup();
        by_uid.insert(node.owned("UID").unwrap_or_default(), plan.calendars.len());
        plan.calendars.push(calendar);
    }
    Ok(by_uid)
}

fn shifts(day: &Node) -> Vec<Shift> {
    if day.text("DayWorking") == Some("0") {
        return Vec::new();
    }
    day.child("WorkingTimes")
        .iter()
        .flat_map(|times| times.all("WorkingTime"))
        .filter_map(|time| {
            Some(Shift {
                from: time.owned("FromTime")?,
                to: time.owned("ToTime")?,
            })
        })
        .collect()
}

fn exception(node: &Node) -> Option<PlanException> {
    let period = node.child("TimePeriod")?;
    let day = |name| period.text(name)?.get(..10).map(str::to_owned);
    Some(PlanException {
        name: node.owned("Name"),
        from: day("FromDate")?,
        to: day("ToDate")?,
        shifts: shifts(node),
    })
}

fn write_calendar(out: &mut Writer, uid: usize, calendar: &PlanCalendar) {
    let write_shifts = |out: &mut Writer, shifts: &[Shift]| {
        out.text("DayWorking", u8::from(!shifts.is_empty()));
        if !shifts.is_empty() {
            out.open("WorkingTimes");
            for shift in shifts {
                out.open("WorkingTime");
                out.text("FromTime", &shift.from);
                out.text("ToTime", &shift.to);
                out.close();
            }
            out.close();
        }
    };
    out.open("Calendar");
    out.text("UID", uid);
    out.text("Name", &calendar.name);
    out.text("IsBaseCalendar", 1);
    out.text("BaseCalendarUID", -1);
    out.open("WeekDays");
    for number in 1..=7 {
        out.open("WeekDay");
        out.text("DayType", number);
        write_shifts(out, &calendar.week[(number + 5) % 7]);
        out.close();
    }
    out.close();
    if !calendar.exceptions.is_empty() {
        out.open("Exceptions");
        for exception in &calendar.exceptions {
            out.open("Exception");
            out.text("EnteredByOccurrences", 0);
            out.open("TimePeriod");
            out.text("FromDate", format!("{}T00:00:00", exception.from));
            out.text("ToDate", format!("{}T23:59:00", exception.to));
            out.close();
            out.some("Name", exception.name.as_ref());
            out.text("Type", 1);
            write_shifts(out, &exception.shifts);
            out.close();
        }
        out.close();
    }
    out.close();
}
