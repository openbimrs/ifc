//! Primavera P6 XML (`APIBusinessObjects`, the PMXML export).

use std::collections::HashMap;

use super::msproject::count;
use super::tree::{Node, Writer};
use super::{
    LinkKind, Plan, PlanCalendar, PlanException, PlanExchangeError, PlanLink, PlanTask, Shift,
};

const NAMESPACE: &str = "http://xmlns.oracle.com/Primavera/P6/V8.3/API/BusinessObjects";
const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
const KINDS: [(LinkKind, &str); 4] = [
    (LinkKind::FinishStart, "Finish to Start"),
    (LinkKind::StartStart, "Start to Start"),
    (LinkKind::FinishFinish, "Finish to Finish"),
    (LinkKind::StartFinish, "Start to Finish"),
];

impl Plan {
    /// Read a Primavera P6 XML file. The breakdown structure (`WBS`) gives the
    /// summary tasks. Of several projects the first is read, and the others
    /// are counted in [`Plan::not_carried`].
    ///
    /// # Errors
    ///
    /// [`PlanExchangeError`] for anything but a well-formed file of that kind
    /// whose activities, links and calendars are there.
    pub fn from_p6(bytes: &[u8]) -> Result<Self, PlanExchangeError> {
        let root = Node::parse(bytes)?.expect("APIBusinessObjects")?;
        let mut projects = root.all("Project");
        let project = projects
            .next()
            .ok_or_else(|| PlanExchangeError::Reference {
                element: "APIBusinessObjects".to_owned(),
                value: "Project".to_owned(),
            })?;
        let mut plan = Self {
            name: project
                .owned("Name")
                .or_else(|| project.owned("Id"))
                .unwrap_or_default(),
            start: project.owned("PlannedStartDate"),
            finish: project
                .owned("FinishDate")
                .or_else(|| project.owned("MustFinishByDate")),
            ..Self::default()
        };
        for _ in projects {
            count(&mut plan, "Project".to_owned());
        }
        let mut calendars = HashMap::new();
        // Global calendars stand beside the project, its own within it.
        for node in root.all("Calendar").chain(project.all("Calendar")) {
            if node.text("IsDefault") == Some("1") && plan.calendar.is_none() {
                plan.calendar = Some(plan.calendars.len());
            }
            let id = node.owned("ObjectId").unwrap_or_default();
            calendars.insert(id, plan.calendars.len());
            plan.calendars.push(read_calendar(node)?);
        }
        if let Some(named) = project
            .text("ActivityDefaultCalendarObjectId")
            .and_then(|id| calendars.get(id))
        {
            plan.calendar = Some(*named);
        }

        let summaries = read_structure(project, &mut plan)?;
        let mut activities = HashMap::new();
        for node in project.all("Activity") {
            let mut task = read_activity(node, &plan, &calendars)?;
            if let Some(id) = node.text("WBSObjectId") {
                task.parent =
                    Some(
                        *summaries
                            .get(id)
                            .ok_or_else(|| PlanExchangeError::Reference {
                                element: "Activity/WBSObjectId".to_owned(),
                                value: id.to_owned(),
                            })?,
                    );
            }
            let id = node.owned("ObjectId").unwrap_or_default();
            activities.insert(id, plan.tasks.len());
            plan.tasks.push(task);
        }
        for node in project.all("Relationship") {
            let find = |name: &str| {
                let id = node.text(name).unwrap_or_default();
                activities
                    .get(id)
                    .copied()
                    .ok_or_else(|| PlanExchangeError::Reference {
                        element: format!("Relationship/{name}"),
                        value: id.to_owned(),
                    })
            };
            let kind = node.text("Type").unwrap_or("Finish to Start");
            let kind = KINDS.iter().find(|(_, text)| *text == kind);
            plan.links.push(PlanLink {
                before: find("PredecessorActivityObjectId")?,
                after: find("SuccessorActivityObjectId")?,
                kind: kind
                    .ok_or_else(|| PlanExchangeError::Value {
                        element: "Relationship/Type".to_owned(),
                        value: node.owned("Type").unwrap_or_default(),
                    })?
                    .0,
                lag: node.value::<f64>("Lag")?.unwrap_or(0.0) * 3600.0,
            });
        }
        for node in project.children.iter().chain(&root.children) {
            let read = ["WBS", "Activity", "Relationship", "Calendar", "Project"];
            // An object, not one of the project's own fields.
            if !node.children.is_empty() && !read.contains(&node.name.as_str()) {
                count(&mut plan, node.name.clone());
            }
        }
        plan.in_order()
    }

    /// Write Primavera P6 XML. Tasks with others in them become the breakdown
    /// structure, the rest activities; a breakdown element states no dates or
    /// duration, since P6 works them out.
    #[must_use]
    pub fn to_p6(&self) -> Vec<u8> {
        let mut out = Writer::new("APIBusinessObjects", NAMESPACE);
        for (index, calendar) in self.calendars.iter().enumerate() {
            write_calendar(&mut out, index, calendar, self.calendar == Some(index));
        }
        let project = 1;
        out.open("Project");
        out.text("ObjectId", project);
        out.text("Id", "PLAN");
        out.text("Name", &self.name);
        out.some("PlannedStartDate", self.start.as_ref());
        out.some("MustFinishByDate", self.finish.as_ref());
        let calendar = self.calendar.map(|calendar| calendar + 1);
        out.some("ActivityDefaultCalendarObjectId", calendar);
        let is_summary = |index: usize| self.tasks.iter().any(|task| task.parent == Some(index));
        let numbers = self.outline();
        for (index, task) in self
            .tasks
            .iter()
            .enumerate()
            .filter(|(i, _)| is_summary(*i))
        {
            out.open("WBS");
            out.text("ObjectId", index + 1);
            out.text("ProjectObjectId", project);
            out.some("ParentObjectId", task.parent.map(|parent| parent + 1));
            out.text("Code", task.code.as_ref().unwrap_or(&numbers[index]));
            out.text("Name", &task.name);
            out.text("SequenceNumber", index + 1);
            out.close();
        }
        for (index, task) in self
            .tasks
            .iter()
            .enumerate()
            .filter(|(i, _)| !is_summary(*i))
        {
            out.open("Activity");
            out.text("ObjectId", index + 1);
            out.text("ProjectObjectId", project);
            out.some("WBSObjectId", task.parent.map(|parent| parent + 1));
            out.text("Id", task.code.as_ref().unwrap_or(&numbers[index]));
            out.text("Name", &task.name);
            let kind = if task.milestone {
                "Start Milestone"
            } else {
                "Task Dependent"
            };
            out.text("Type", kind);
            out.text("Status", status(task));
            let calendar = task.calendar.or(self.calendar);
            out.some("CalendarObjectId", calendar.map(|calendar| calendar + 1));
            out.some("PlannedStartDate", task.start.as_ref());
            out.some("PlannedFinishDate", task.finish.as_ref());
            let hours = |seconds: Option<f64>| seconds.map(|seconds| seconds / 3600.0);
            out.some("PlannedDuration", hours(task.duration));
            out.some("ActualStartDate", task.actual_start.as_ref());
            out.some("ActualFinishDate", task.actual_finish.as_ref());
            out.text("PercentCompleteType", "Duration");
            out.some("PercentComplete", task.completion);
            out.some("TotalFloat", hours(task.total_float));
            out.close();
        }
        for (index, link) in self.links.iter().enumerate() {
            let kind = KINDS.iter().find(|(kind, _)| *kind == link.kind);
            out.open("Relationship");
            out.text("ObjectId", index + 1);
            out.text("PredecessorActivityObjectId", link.before + 1);
            out.text("SuccessorActivityObjectId", link.after + 1);
            out.some("Type", kind.map(|(_, text)| text));
            out.text("Lag", link.lag / 3600.0);
            out.close();
        }
        out.finish()
    }

    /// The tasks in the order of the tree, each after the one it is part of.
    fn in_order(mut self) -> Result<Self, PlanExchangeError> {
        let mut order = Vec::with_capacity(self.tasks.len());
        let mut children: HashMap<Option<usize>, Vec<usize>> = HashMap::new();
        for (index, task) in self.tasks.iter().enumerate() {
            children.entry(task.parent).or_default().push(index);
        }
        let mut stack: Vec<usize> = children.remove(&None).unwrap_or_default();
        stack.reverse();
        while let Some(index) = stack.pop() {
            order.push(index);
            let below = children.remove(&Some(index)).unwrap_or_default();
            stack.extend(below.into_iter().rev());
        }
        if order.len() != self.tasks.len() {
            return Err(PlanExchangeError::Reference {
                element: "WBS/ParentObjectId".to_owned(),
                value: "itself, by way of others".to_owned(),
            });
        }
        let mut place = vec![0; order.len()];
        for (new, old) in order.iter().enumerate() {
            place[*old] = new;
        }
        let mut tasks: Vec<Option<PlanTask>> = self.tasks.into_iter().map(Some).collect();
        self.tasks = order.iter().filter_map(|old| tasks[*old].take()).collect();
        for task in &mut self.tasks {
            task.parent = task.parent.map(|parent| place[parent]);
        }
        for link in &mut self.links {
            link.before = place[link.before];
            link.after = place[link.after];
        }
        Ok(self)
    }
}

fn status(task: &PlanTask) -> &'static str {
    if task.actual_finish.is_some() {
        "Completed"
    } else if task.actual_start.is_some() {
        "In Progress"
    } else {
        "Not Started"
    }
}

/// The `WBS` elements as summary tasks, by object id.
fn read_structure(
    project: &Node,
    plan: &mut Plan,
) -> Result<HashMap<String, usize>, PlanExchangeError> {
    let mut found = HashMap::new();
    let mut parents = Vec::new();
    for node in project.all("WBS") {
        found.insert(node.owned("ObjectId").unwrap_or_default(), plan.tasks.len());
        parents.push((plan.tasks.len(), node.text("ParentObjectId")));
        plan.tasks.push(PlanTask {
            name: node.owned("Name").unwrap_or_default(),
            code: node.owned("Code"),
            start: node.owned("StartDate"),
            finish: node.owned("FinishDate"),
            ..PlanTask::default()
        });
    }
    // The project itself is the parent of the top elements in some exports.
    let itself = project.text("WBSObjectId");
    for (index, parent) in parents {
        plan.tasks[index].parent = match parent {
            Some(id) if Some(id) != itself => {
                Some(*found.get(id).ok_or_else(|| PlanExchangeError::Reference {
                    element: "WBS/ParentObjectId".to_owned(),
                    value: id.to_owned(),
                })?)
            }
            _ => None,
        };
    }
    Ok(found)
}

fn read_activity(
    node: &Node,
    plan: &Plan,
    calendars: &HashMap<String, usize>,
) -> Result<PlanTask, PlanExchangeError> {
    let calendar = node
        .text("CalendarObjectId")
        .map(|id| {
            calendars
                .get(id)
                .copied()
                .ok_or_else(|| PlanExchangeError::Reference {
                    element: "Activity/CalendarObjectId".to_owned(),
                    value: id.to_owned(),
                })
        })
        .transpose()?;
    let hours = |name| Ok(node.value::<f64>(name)?.map(|hours| hours * 3600.0));
    let kind = node.text("Type").unwrap_or_default();
    let total_float: Option<f64> = hours("TotalFloat")?;
    Ok(PlanTask {
        name: node.owned("Name").unwrap_or_default(),
        code: node.owned("Id"),
        notes: None,
        parent: None,
        milestone: kind.ends_with("Milestone"),
        critical: node.text("IsCritical").map(|text| text == "1"),
        priority: None,
        start: node
            .owned("PlannedStartDate")
            .or_else(|| node.owned("StartDate")),
        finish: node
            .owned("PlannedFinishDate")
            .or_else(|| node.owned("FinishDate")),
        duration: hours("PlannedDuration")?,
        actual_start: node.owned("ActualStartDate"),
        actual_finish: node.owned("ActualFinishDate"),
        completion: node.value("PercentComplete")?,
        total_float,
        calendar: calendar.filter(|calendar| plan.calendar != Some(*calendar)),
    })
}

fn read_calendar(node: &Node) -> Result<PlanCalendar, PlanExchangeError> {
    let mut calendar = PlanCalendar {
        name: node.owned("Name").unwrap_or_default(),
        ..PlanCalendar::default()
    };
    let week = node.child("StandardWorkWeek");
    for day in week.iter().flat_map(|week| week.all("StandardWorkHours")) {
        let name = day.text("DayOfWeek").unwrap_or_default();
        let at = DAYS.iter().position(|day| *day == name);
        let at = at.ok_or_else(|| PlanExchangeError::Value {
            element: "StandardWorkHours/DayOfWeek".to_owned(),
            value: name.to_owned(),
        })?;
        calendar.week[at] = shifts(day);
    }
    let holidays = node.child("HolidayOrExceptions");
    for day in holidays
        .iter()
        .flat_map(|days| days.all("HolidayOrException"))
    {
        if let Some(date) = day.text("Date").and_then(|date| date.get(..10)) {
            calendar.exceptions.push(PlanException {
                name: None,
                from: date.to_owned(),
                to: date.to_owned(),
                shifts: shifts(day),
            });
        }
    }
    Ok(calendar)
}

/// P6 states the last minute worked, `16:59:00` for work until 17:00.
fn shifts(day: &Node) -> Vec<Shift> {
    day.all("WorkTime")
        .filter_map(|time| {
            let to = time.text("Finish")?;
            Some(Shift {
                from: time.owned("Start")?,
                to: shifted(to, 1).unwrap_or_else(|| to.to_owned()),
            })
        })
        .collect()
}

/// `time` a minute on or back when that makes it end on the hour's own minute
/// the other format writes.
fn shifted(time: &str, by: i64) -> Option<String> {
    let mut parts = time.split(':');
    let hour: i64 = parts.next()?.parse().ok()?;
    let minute: i64 = parts.next()?.parse().ok()?;
    if by > 0 && minute % 10 != 9 {
        return None;
    }
    let total = hour * 60 + minute + by;
    // Midnight at the end of a day is the first moment of the next.
    let total = total.rem_euclid(24 * 60);
    Some(format!("{:02}:{:02}:00", total / 60, total % 60))
}

fn write_calendar(out: &mut Writer, index: usize, calendar: &PlanCalendar, is_default: bool) {
    let write_shifts = |out: &mut Writer, shifts: &[Shift]| {
        for shift in shifts {
            out.open("WorkTime");
            out.text("Start", &shift.from);
            let to = shifted(&shift.to, -1);
            out.text("Finish", to.as_ref().unwrap_or(&shift.to));
            out.close();
        }
    };
    out.open("Calendar");
    out.text("ObjectId", index + 1);
    out.text("Name", &calendar.name);
    out.text("Type", "Global");
    out.text("IsDefault", u8::from(is_default));
    out.open("StandardWorkWeek");
    for (day, shifts) in DAYS.iter().zip(&calendar.week) {
        out.open("StandardWorkHours");
        out.text("DayOfWeek", day);
        write_shifts(out, shifts);
        out.close();
    }
    out.close();
    if !calendar.exceptions.is_empty() {
        out.open("HolidayOrExceptions");
        for exception in &calendar.exceptions {
            for day in days(&exception.from, &exception.to) {
                out.open("HolidayOrException");
                out.text("Date", format!("{day}T00:00:00"));
                write_shifts(out, &exception.shifts);
                out.close();
            }
        }
        out.close();
    }
    out.close();
}

/// Every day from `from` to `to`; P6 has no ranges.
fn days(from: &str, to: &str) -> Vec<String> {
    let parse = |day: &str| day.parse::<ifc_schedule::time::Date>().ok();
    let (Some(first), Some(last)) = (parse(from), parse(to)) else {
        return vec![from.to_owned()];
    };
    // A century of holidays is a mistake; its first day still says something.
    if !(0..36_525).contains(&(last.days() - first.days())) {
        return vec![from.to_owned()];
    }
    (first.days()..=last.days())
        .filter_map(ifc_schedule::time::Date::from_days)
        .map(|day| day.to_string())
        .collect()
}
