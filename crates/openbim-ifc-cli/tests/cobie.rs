//! `export-cobie` (#477) through the built binary.

mod support;

use support::{fixture, run, scratch};

#[test]
fn a_handover_is_written_and_its_gaps_are_named() {
    let directory = scratch("cobie");
    let at = |name: &str| directory.join(name).display().to_string();
    let (book, sheets) = (at("house.xlsx"), at("sheets"));
    let source = fixture("synthetic-relations/cascade_ifc4.ifc");

    let made = run(&["export-cobie", &source, &book]);
    assert_eq!(made.code, 0, "{}", made.stderr);
    assert!(made.stderr.contains("Component"), "{}", made.stderr);
    assert!(made.stderr.contains("Space: no rows"), "{}", made.stderr);
    assert!(std::fs::read(&book).expect("a workbook").starts_with(b"PK"));
    assert_eq!(run(&["export-cobie", &source, &book]).code, 2, "it exists");

    let strict = [
        "export-cobie",
        &source,
        &sheets,
        "--strict",
        "--format",
        "json",
    ];
    let json = run(&strict);
    assert_eq!(json.code, 1, "{}", json.stderr);
    let report: serde_json::Value = serde_json::from_str(&json.stdout).expect("JSON");
    assert_eq!(report["sheets"].as_array().map(Vec::len), Some(15));
    assert_eq!(report["findings"][0]["column"], "Email");
    assert_eq!(report["findings"][0]["problem"], "missing");
    let floors = std::fs::read_to_string(directory.join("sheets/Floor.csv")).expect("a sheet");
    assert!(
        floors.starts_with("Name,CreatedBy,CreatedOn,Category,"),
        "{floors}"
    );

    let unknown = run(&["export-cobie", &source, &at("x"), "--include", "IfcDoor"]);
    assert_eq!(unknown.code, 2);
    assert!(unknown.stderr.contains("IfcCovering"), "{}", unknown.stderr);
}
