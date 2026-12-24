//! `patch` (#471) through the built binary: what each recipe reports, what it
//! writes, and that a refusal writes nothing.

mod support;

use support::{fixture, run, scratch};

const MAP: &str = "synthetic-georef/map_conversion_ifc4.ifc";

#[test]
fn a_new_origin_is_written_with_its_map_conversion() {
    let output = scratch("patch-origin").join("out.ifc");
    let path = output.display().to_string();
    let file = fixture(MAP);
    let out = run(&["patch", "origin", &file, "--at", "10,-5,2", "-o", &path]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.contains("origin: 1 map conversions changed"),
        "{}",
        out.stdout
    );
    let written = std::fs::read_to_string(&output).expect("written");
    assert!(
        written.contains("IFCCARTESIANPOINT((-10000.,5000.,-2000.))"),
        "{written}"
    );
    let valid = run(&["validate", &path]);
    assert_eq!(valid.code, 0, "{}", valid.stdout);
}

#[test]
fn a_dry_run_reports_and_writes_nothing() {
    let file = fixture(MAP);
    let out = run(&[
        "patch",
        "move",
        &file,
        "--by",
        "-1,0,0",
        "--dry-run",
        "--format",
        "json",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let report: serde_json::Value = serde_json::from_str(&out.stdout).expect("JSON");
    assert_eq!(report["recipe"], "move");
    assert!(report["written"].is_null());
    assert_eq!(
        report["changes"]["placements_changed"],
        serde_json::json!([18])
    );
    let ids = run(&["patch", "global-ids", &file, "--all", "--dry-run"]);
    assert!(
        ids.stdout.contains("3 GlobalIds replaced"),
        "{}",
        ids.stdout
    );
    for recipe in [
        &["purge", &file][..],
        &["context-origin", &file, "--keep", "numbers"],
    ] {
        let out = run(&[&["patch"], recipe, &["--dry-run"]].concat());
        assert_eq!(out.code, 0, "{}", out.stderr);
        assert!(out.stdout.contains("nothing to change"), "{}", out.stdout);
    }
}

#[test]
fn a_refusal_writes_nothing() {
    let output = scratch("patch-refused").join("out.ifc");
    let path = output.display().to_string();
    // No project, so no length unit.
    let file = fixture("nurbs/ifc4_rational_bspline_curve_surface.ifc");
    let out = run(&["patch", "move", &file, "--by", "1,0,0", "-o", &path]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("no length unit"), "{}", out.stderr);
    assert!(!output.exists());
    let two = run(&["patch", "move", &file, "--by", "1,0", "--dry-run"]);
    assert!(two.stderr.contains("three numbers"), "{}", two.stderr);
}
