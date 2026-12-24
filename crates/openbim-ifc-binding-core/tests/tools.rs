//! The tools every host runs by name (#801). The facade's suites cover what
//! they do; this one the names, arguments, reports and codes.
#![cfg(all(feature = "ifc2x3", feature = "ifc4", feature = "ifc4x3"))]
#![cfg(all(
    feature = "recipes",
    feature = "doctor",
    feature = "costing",
    feature = "cost-sheet",
    feature = "plan-exchange",
    feature = "cobie",
    feature = "sheet-xlsx"
))]

use openbim_ifc_binding_core::tools::TOOLS;
use openbim_ifc_binding_core::{
    BindingError, IfcModel, Plain, ToRecord, ToolInput, ToolOutcome, ToolReport,
};

fn open(name: &str) -> IfcModel {
    let path = format!("{}/../../test/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    IfcModel::open(std::path::Path::new(&path)).expect("fixture reads")
}

fn house() -> IfcModel {
    open("synthetic-relations/cascade_ifc4.ifc")
}

fn text(value: &str) -> Plain {
    Plain::Text(value.to_owned())
}

fn run(
    model: &mut IfcModel,
    name: &str,
    arguments: &[(&str, Plain)],
    input: ToolInput<'_>,
) -> Result<ToolOutcome, BindingError> {
    let arguments = arguments.iter();
    let arguments = arguments.map(|(name, value)| ((*name).to_owned(), value.clone()));
    model.run_tool(name, arguments.collect(), input)
}

fn plain(model: &mut IfcModel, name: &str, arguments: &[(&str, Plain)]) -> ToolOutcome {
    run(model, name, arguments, ToolInput::default())
        .unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn count(report: &ToolReport, what: &str) -> usize {
    let own = report.changes.iter().find(|change| change.what == what);
    own.map_or(0, |change| change.entities.len())
}

#[test]
fn a_model_is_moved_and_a_dry_run_moves_nothing() {
    let mut model = house();
    model.set_history_limit(5);
    let before = model.write().expect("writes");
    let by = Plain::List(vec![Plain::Integer(5), Plain::Real(1.5), Plain::Integer(0)]);
    let dry = [("by", by.clone()), ("dry_run", Plain::Bool(true))];
    let planned = plain(&mut model, "move", &dry).report;
    assert!(!planned.applied);
    assert_eq!(model.write().expect("writes"), before);

    let done = plain(&mut model, "move", &[("by", by)]).report;
    assert!(done.applied);
    assert_eq!(done.changes, planned.changes, "the dry run said the same");
    assert!(count(&done, "placements changed") > 0);
    assert_ne!(model.write().expect("writes"), before);
    model.undo().expect("undoes");
    assert_eq!(model.write().expect("writes"), before, "one step to undo");
}

#[test]
fn a_model_is_reduced_split_joined_and_migrated() {
    let mut model = house();
    let all = model.len();
    let other = house();
    let doors = [("include", text("IfcDoor"))];
    let report = plain(&mut model, "extract", &doors).report;
    assert!(count(&report, "elements removed") > 0 && model.len() < all);
    let input = ToolInput {
        other: Some(&other),
        data: None,
    };
    let joined = run(&mut model, "merge", &[], input).expect("joins").report;
    assert!(count(&joined, "entities added") > 0);

    let split = plain(&mut model, "split", &[]);
    assert!(!split.report.applied);
    assert_eq!(split.report.files.len(), split.files.len());
    let part = IfcModel::parse(&split.files[0].data).expect("an IFC file");
    assert!(!part.is_empty());

    let migrated = plain(&mut model, "migrate", &[("to", text("ifc2x3"))]).report;
    assert!(migrated.applied);
    assert!(migrated
        .notes
        .iter()
        .any(|note| note.code == "attribute-lost"));
    assert_eq!(model.header().schema, ["IFC2X3"]);
}

#[test]
fn the_doctor_names_a_fix_and_applies_it() {
    let reference = house();
    let mut model = house();
    let far = Plain::List([700_000, 5_300_000, 0].map(Plain::Integer).to_vec());
    plain(&mut model, "move", &[("by", far)]);
    let input = ToolInput {
        other: Some(&reference),
        data: None,
    };
    let found = run(&mut model, "doctor", &[], input)
        .expect("examines")
        .report;
    let fix = found.notes.iter().flat_map(|note| &note.fixes).next();
    let fix = fix.expect("a fix").clone();
    let fixed = run(&mut model, "doctor", &[("fix", text(&fix))], input).expect("fixes");
    assert!(fixed.report.applied);
    let again = run(&mut model, "doctor", &[], input)
        .expect("examines")
        .report;
    assert!(again.notes.len() < found.notes.len(), "{again:?}");
}

#[test]
fn costs_and_plans_go_in_and_come_out() {
    let mut model = house();
    let table = b"Index,Name,Unit,Quantity,Query,Property,Value\n\
1,Doors,,,,,\n2,Leaves,piece,,IfcDoor,Count,250\n2,Transport,h,2.5,,,80\n";
    let input = ToolInput {
        data: Some(table),
        other: None,
    };
    let made = run(
        &mut model,
        "import-costs",
        &[("name", text("Doors"))],
        input,
    );
    let made = made.expect("imports").report;
    assert_eq!(count(&made, "cost items added"), 3);
    assert!(made.entity.is_some());
    let item = Plain::Integer(made.changes[0].entities[2] as i64);
    let cost = plain(&mut model, "cost", &[("item", item)]).report;
    let total = cost.values.iter().find(|value| value.name == "total");
    assert_eq!(total.expect("a total").amount, Some(200.0));
    let book = plain(&mut model, "export-costs", &[("format", text("xlsx"))]);
    assert_eq!(book.report.files, ["costs.xlsx"]);
    assert!(book.files[0].data.starts_with(b"PK"));

    let mut planned = open("synthetic-schedule/schedule_ifc4.ifc");
    let schedule = planned.ids_of_type("IFCWORKSCHEDULE")[0];
    let arguments = [("schedule", Plain::Ref(schedule)), ("format", text("p6"))];
    let xml = plain(&mut planned, "export-plan", &arguments);
    let input = ToolInput {
        data: Some(&xml.files[0].data),
        other: None,
    };
    let made = run(&mut model, "import-plan", &[], input)
        .expect("imports")
        .report;
    assert!(count(&made, "tasks added") > 0);
}

#[test]
fn a_handover_is_written_with_its_gaps() {
    let mut model = house();
    let book = plain(&mut model, "export-cobie", &[]);
    assert_eq!(book.report.files, ["cobie.xlsx"]);
    assert!(book.report.notes.iter().any(|note| note.code == "missing"));
    let sheets = plain(&mut model, "export-cobie", &[("format", text("csv"))]);
    assert_eq!(sheets.files.len(), 15);

    // Reading leaves nothing to undo.
    model.set_history_limit(5);
    plain(&mut model, "export-cobie", &[]);
    plain(&mut model, "split", &[]);
    assert_eq!(model.history().undo, 0);
}

#[test]
fn what_a_tool_does_not_take_is_refused() {
    let mut model = house();
    let before = model.write().expect("writes");
    let mut code = |name: &str, arguments: &[(&str, Plain)]| {
        run(&mut model, name, arguments, ToolInput::default())
            .expect_err("refused")
            .code()
    };
    assert_eq!(code("fly", &[]), "invalid-value");
    assert_eq!(
        code("move", &[("speed", Plain::Integer(1))]),
        "invalid-value"
    );
    assert_eq!(code("move", &[("by", text("far"))]), "invalid-value");
    assert_eq!(code("origin", &[]), "invalid-value");
    assert_eq!(code("migrate", &[("to", text("ifc5"))]), "invalid-value");
    assert_eq!(code("extract", &[]), "invalid-value");
    assert_eq!(
        code("extract", &[("include", text("!!"))]),
        "invalid-selector"
    );
    assert_eq!(code("merge", &[]), "invalid-value");
    assert_eq!(code("import-costs", &[]), "invalid-value");
    assert_eq!(
        code("cost", &[("item", Plain::Integer(999_999))]),
        "missing-entity"
    );
    assert_eq!(code("export-costs", &[]), "invalid-model");
    assert_eq!(model.write().expect("writes"), before);
}

#[test]
fn every_tool_is_in_the_documentation_and_reports_its_name() {
    let docs = include_str!("../src/tools.rs");
    for (name, _) in TOOLS {
        assert!(docs.contains(&format!("//! | `{name}` |")), "{name}");
    }
    let mut model = house();
    let report = plain(&mut model, "global-ids", &[]).report;
    assert_eq!(report.tool, "global-ids");
    assert!(!report.applied, "none is unusable");
    let record = report.to_record();
    assert_eq!((record.name, record.fields.len()), ("ToolReport", 7));
}
