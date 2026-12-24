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

const HOUSE: &str = "synthetic-relations/cascade_ifc4.ifc";

fn count(path: &str, class: &str) -> usize {
    let text = std::fs::read_to_string(path).expect("a file");
    text.matches(&format!("={class}(")).count()
}

#[test]
fn a_split_model_merges_back() {
    let directory = scratch("patch-split");
    let file = fixture(HOUSE);
    let into = directory.join("parts").display().to_string();
    let dry = run(&["patch", "split", &file, "-o", &into, "--dry-run"]);
    assert_eq!(dry.code, 0, "{}", dry.stderr);
    assert!(!directory.join("parts").exists());
    let out = run(&["patch", "split", &file, "-o", &into, "--format", "json"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let report: serde_json::Value = serde_json::from_str(&out.stdout).expect("JSON");
    let parts: Vec<&str> = report["storeys"]
        .as_array()
        .expect("storeys")
        .iter()
        .map(|part| part["file"].as_str().expect("a path"))
        .collect();
    assert!(!parts.is_empty());
    let whole = directory.join("whole.ifc").display().to_string();
    let mut args = vec!["patch", "merge", parts[0], "-o", &whole];
    for part in &parts[1..] {
        args.extend(["--with", part]);
    }
    if parts.len() == 1 {
        args.extend(["--with", parts[0]]);
    }
    let merged = run(&args);
    assert_eq!(merged.code, 0, "{}", merged.stderr);
    let original = support::root().join(&file).display().to_string();
    for class in ["IFCPROJECT", "IFCBUILDINGSTOREY", "IFCSITE"] {
        assert_eq!(count(&whole, class), count(&original, class), "{class}");
    }
    let again = run(&["patch", "split", &file, "-o", &into]);
    assert_eq!(again.code, 2, "the files are there");
}

#[test]
fn an_extract_keeps_the_selected_elements() {
    let output = scratch("patch-extract").join("out.ifc");
    let path = output.display().to_string();
    let file = fixture(HOUSE);
    let out = run(&[
        "patch",
        "extract",
        &file,
        "--include",
        "IfcDoor",
        "-o",
        &path,
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("elements removed"), "{}", out.stdout);
    assert!(count(&path, "IFCDOOR") > 0);
    assert_eq!(count(&path, "IFCSLAB"), 0);
    let bad = run(&[
        "patch",
        "extract",
        &file,
        "--include",
        "IfcDor",
        "--dry-run",
    ]);
    assert_eq!(bad.code, 2);
}

#[test]
fn a_migration_says_what_does_not_carry_over() {
    let output = scratch("patch-migrate").join("out.ifc");
    let path = output.display().to_string();
    let file = fixture(HOUSE);
    let out = run(&["patch", "migrate", &file, "--to", "ifc2x3", "-o", &path]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("attributes left out"), "{}", out.stdout);
    let note = "IFCPIPESEGMENT: is an IfcFlowSegment now";
    assert!(out.stderr.contains(note), "{}", out.stderr);
    let valid = run(&["validate", &path]);
    assert_eq!(valid.code, 0, "{}", valid.stdout);
}

#[test]
fn a_far_shape_is_brought_near() {
    let output = scratch("patch-absolute").join("out.ifc");
    let path = output.display().to_string();
    let file = fixture(HOUSE);
    let near = run(&["patch", "absolute-coordinates", &file, "-o", &path]);
    assert_eq!(near.code, 0, "{}", near.stderr);
    let wrong = run(&[
        "patch",
        "absolute-coordinates",
        &file,
        "--beyond",
        "0",
        "--dry-run",
    ]);
    assert_eq!(wrong.code, 2, "{}", wrong.stdout);
}
