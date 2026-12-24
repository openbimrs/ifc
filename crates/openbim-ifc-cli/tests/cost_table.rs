//! `import-costs` and `export-costs` (#476) through the built binary.

mod support;

use support::{fixture, run, scratch};

#[test]
fn a_cost_table_goes_in_and_comes_out() {
    let directory = scratch("cost-table");
    let at = |name: &str| directory.join(name).display().to_string();
    let (table, model, book) = (at("costs.csv"), at("model.ifc"), at("costs.xlsx"));
    let text = "Index,Name,Unit,Quantity,Query,Property,Material Cost,Total\n\
1,Doors,,,,,,\n2,Door leaves,piece,,IfcDoor,Count,250,\n2,Transport,h,\"2,5\",,,80,\"200,1\"\n";
    std::fs::write(&table, text).expect("writes");
    let source = fixture("synthetic-relations/cascade_ifc4.ifc");
    let refused = run(&["import-costs", &source, &table, "-o", &model]);
    assert_eq!(refused.code, 2);
    assert!(
        refused.stderr.contains("row 4, Quantity"),
        "{}",
        refused.stderr
    );

    let made = run(&[
        "import-costs",
        &source,
        &table,
        "--decimal-comma",
        "-o",
        &model,
    ]);
    assert_eq!(made.code, 0, "{}", made.stderr);
    assert!(made.stdout.contains("with 3 items"), "{}", made.stdout);
    assert!(made.stderr.contains("row 4: the total"), "{}", made.stderr);

    let out = run(&["export-costs", &model, "-"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let transport = out.stdout.lines().last().unwrap_or_default();
    assert_eq!(transport, "2,,Transport,,h,2.5,,,80,200");
    assert_eq!(run(&["export-costs", &model, &book]).code, 0);
    let again = run(&["import-costs", &model, &book, "--dry-run"]);
    assert_eq!(again.code, 0, "{}", again.stderr);
    assert_eq!(run(&["export-costs", &source, "-"]).code, 2);
}
