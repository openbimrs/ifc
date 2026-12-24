//! Work schedules from and to other programs: `ifc::plan_exchange`.

use ifc::plan_exchange::{Plan, PlanExchangeError};
use ifc::Model;

use super::args::Args;
use super::{note, ToolChange, ToolFile, ToolNote, ToolOutcome, ToolReport};
use crate::BindingError;

fn refusal(error: PlanExchangeError) -> BindingError {
    let detail = error.to_string();
    match error {
        PlanExchangeError::Schema { .. } => BindingError::UnsupportedSchema(detail),
        PlanExchangeError::NoSchedule { .. } => BindingError::WrongEntityType(detail),
        PlanExchangeError::Authoring(_) => BindingError::Unsupported(detail),
        _ => BindingError::Parse(format!("the schedule: {detail}")),
    }
}

fn left_out(plan: &Plan) -> Vec<ToolNote> {
    let all = plan.not_carried.iter();
    all.map(|(what, count)| note("not-carried", Vec::new(), format!("{what} ({count})")))
        .collect()
}

pub(super) fn run(
    model: &mut Model,
    name: &str,
    args: &mut Args<'_>,
) -> Result<ToolOutcome, BindingError> {
    if name == "export-plan" {
        let schedule = args.id("schedule")?;
        let p6 = args.choice("format", &[("msproject", false), ("p6", true)], true)?;
        args.done()?;
        let schedule = super::only(model, "IfcWorkSchedule", schedule)?;
        let plan = Plan::from_model(model, schedule).map_err(refusal)?;
        let data = if p6 {
            plan.to_p6()
        } else {
            plan.to_msproject()
        };
        return Ok(ToolOutcome {
            report: ToolReport {
                notes: left_out(&plan),
                ..ToolReport::default()
            },
            files: vec![ToolFile {
                name: "schedule.xml".to_owned(),
                data,
            }],
        });
    }
    let created = args.text("created")?;
    args.done()?;
    let created = match created {
        Some(created) => created,
        None => now()?,
    };
    let data = args.data()?;
    let plan = match Plan::from_msproject(data) {
        Err(PlanExchangeError::WrongDocument { .. }) => Plan::from_p6(data),
        read => read,
    }
    .map_err(refusal)?;
    let seed = crate::relations::fresh_seed()?;
    let made = plan.add_to_model(model, &created, seed).map_err(refusal)?;
    let ids = |ids: &[ifc::EntityId]| ids.iter().map(|id| id.0).collect();
    Ok(ToolOutcome {
        report: ToolReport {
            applied: true,
            entity: Some(made.schedule.0),
            changes: vec![
                ToolChange {
                    what: "tasks added".to_owned(),
                    entities: ids(&made.tasks),
                },
                ToolChange {
                    what: "calendars added".to_owned(),
                    entities: ids(&made.calendars),
                },
            ],
            notes: left_out(&plan),
            ..ToolReport::default()
        },
        files: Vec::new(),
    })
}

/// The clock of the host, in UTC. A browser build has none and says so.
fn now() -> Result<String, BindingError> {
    #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
    {
        use std::time::{SystemTime, UNIX_EPOCH};
        let clock = SystemTime::now().duration_since(UNIX_EPOCH).ok();
        let now = clock
            .and_then(|since| i64::try_from(since.as_secs()).ok())
            .and_then(ifc::schedule::time::DateTime::from_time_stamp);
        if let Some(now) = now {
            return Ok(now.to_string());
        }
    }
    Err(BindingError::InvalidValue(
        "give the time of creation as `created`, YYYY-MM-DDThh:mm:ss".into(),
    ))
}
