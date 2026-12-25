//! `import-plan` and `export-plan` (#475) through the built binary.

mod support;

use support::{fixture, run, scratch};

const PLAN: &str = r#"<Project xmlns="http://schemas.microsoft.com/project"><Name>House</Name>
<StartDate>2026-03-02T08:00:00</StartDate><Tasks>
<Task><UID>1</UID><Name>Walls</Name><OutlineLevel>1</OutlineLevel><Duration>PT8H0M0S</Duration></Task>
<Task><UID>2</UID><Name>Roof</Name><OutlineLevel>1</OutlineLevel><PredecessorLink><PredecessorUID>1</PredecessorUID></PredecessorLink></Task>
</Tasks><Resources><Resource><UID>1</UID></Resource></Resources></Project>"#;

#[test]
fn a_plan_goes_in_and_comes_out_in_either_format() {
    let directory = scratch("plan");
    let at = |name: &str| directory.join(name).display().to_string();
    let (xml, model, p6) = (at("plan.xml"), at("model.ifc"), at("p6.xml"));
    std::fs::write(&xml, PLAN).expect("writes");
    let source = fixture("synthetic-relations/cascade_ifc4.ifc");
    let made = run(&["import-plan", &source, &xml, "-o", &model]);
    assert_eq!(made.code, 0, "{}", made.stderr);
    assert!(made.stdout.contains("2 tasks, 1 links"), "{}", made.stdout);
    assert!(
        made.stderr.contains("not carried over: Resource (1)"),
        "{}",
        made.stderr
    );
    assert_eq!(run(&["validate", &model]).code, 0);

    let out = run(&["export-plan", &model, &p6, "--to", "p6"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let again = run(&[
        "import-plan",
        &source,
        &p6,
        "--dry-run",
        "--created",
        "2026-12-24T08:00:00",
    ]);
    assert!(
        again.stdout.contains("2 tasks, 1 links"),
        "{}",
        again.stderr
    );
    let ms = run(&["export-plan", &model, "-", "--to", "msproject"]);
    assert!(ms.stdout.contains("<Name>Roof</Name>"), "{}", ms.stdout);

    assert_eq!(run(&["export-plan", &source, "-", "--to", "p6"]).code, 2);
    std::fs::write(&xml, "<Other/>").expect("writes");
    let other = run(&["import-plan", &source, &xml, "--dry-run"]);
    assert_eq!(other.code, 2);
    assert!(other.stderr.contains("parse"), "{}", other.stderr);
}
