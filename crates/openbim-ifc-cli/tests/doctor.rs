//! `doctor` (#734) through the built binary: a finding, its fix, and silence.

mod support;

use support::{fixture, run, scratch};

const HOUSE: &str = "synthetic-relations/cascade_ifc4.ifc";

#[test]
fn a_moved_model_is_found_and_put_back() {
    let directory = scratch("doctor");
    let at = |name: &str| directory.join(name).display().to_string();
    let (house, moved, fixed) = (fixture(HOUSE), at("moved.ifc"), at("fixed.ifc"));
    let out = run(&["patch", "move", &house, "--by", "300,0,0", "-o", &moved]);
    assert_eq!(out.code, 0, "{}", out.stderr);

    let same = run(&["doctor", &house, &house]);
    assert_eq!(
        (same.code, same.stdout.contains("nothing found")),
        (0, true)
    );

    let found = run(&["doctor", &house, &moved, "--format", "json"]);
    assert_eq!(found.code, 1, "{}", found.stderr);
    let report: serde_json::Value = serde_json::from_str(&found.stdout).expect("JSON");
    let diagnosis = &report["files"][0]["diagnoses"][0];
    assert_eq!(diagnosis["problem"], "objects-apart");
    assert_eq!(diagnosis["certain"], false);
    assert_eq!(diagnosis["fixes"][0]["fix"], "move");

    let fix = run(&[
        "doctor",
        &house,
        &moved,
        "--fix",
        "objects-apart",
        "-o",
        &fixed,
    ]);
    assert_eq!(fix.code, 0, "{}", fix.stderr);
    assert_eq!(run(&["doctor", "--reference", &house, &fixed]).code, 0);

    let none = run(&[
        "doctor",
        &house,
        &moved,
        "--fix",
        "turned",
        "-o",
        &at("no.ifc"),
    ]);
    assert_eq!(none.code, 2);
    assert!(none.stderr.contains("no problem"), "{}", none.stderr);
    assert!(!directory.join("no.ifc").exists());
}
