//! `convert --include` and `--exclude` (#473): the elements left out are gone
//! with what only they use, the rest is untouched, and the result is valid.

mod support;

use support::{fixture, run};

const RELEASES: [&str; 3] = [
    "synthetic-relations/selector_ifc2x3.ifc",
    "synthetic-relations/selector_ifc4.ifc",
    "synthetic-relations/selector_ifc4x3.ifc",
];

fn converted(name: &str, file: &str, filters: &[&str]) -> (String, support::Run) {
    let directory = support::scratch(&format!("filter-{name}"));
    let out = directory.join("out.ifc").display().to_string();
    let mut arguments = vec!["convert", file, &out, "--force"];
    arguments.extend(filters);
    let done = run(&arguments);
    (out, done)
}

/// The classes of what `query` selects, with ids.
fn selected(file: &str, query: &str) -> Vec<u64> {
    let rows = run(&["select", file, query, "--format", "json"]).json();
    let rows = rows["entities"].as_array().expect("entities");
    rows.iter()
        .map(|row| row["id"].as_u64().expect("an id"))
        .collect()
}

#[test]
fn only_the_chosen_elements_remain_in_every_release() {
    for (index, release) in RELEASES.iter().enumerate() {
        let file = fixture(release);
        let before = run(&["validate", &file, "--format", "json"]).code;
        let walls = selected(&file, "IfcWall");
        let (out, done) = converted(&format!("walls{index}"), &file, &["--include", "IfcWall"]);
        assert_eq!(done.code, 0, "{release}: {}", done.stderr);
        assert!(done.stderr.contains("elements left out"), "{}", done.stderr);
        assert_eq!(selected(&out, "IfcWall"), walls, "{release}");
        for gone in ["IfcDoor", "IfcSlab"] {
            assert!(selected(&out, gone).is_empty(), "{release}: {gone}");
        }
        // The structure and the walls' openings stay.
        for stays in ["IfcBuildingStorey", "IfcOpeningElement"] {
            assert_eq!(
                selected(&out, stays),
                selected(&file, stays),
                "{release}: {stays}"
            );
        }
        assert_eq!(
            run(&["validate", &out, "--format", "json"]).code,
            before,
            "{release}"
        );

        let (rest, done) = converted(&format!("rest{index}"), &file, &["--exclude", "IfcWall"]);
        assert_eq!(done.code, 0, "{release}: {}", done.stderr);
        assert!(selected(&rest, "IfcWall").is_empty(), "{release}");
        assert!(
            selected(&rest, "IfcOpeningElement").is_empty(),
            "{release}: with their walls"
        );
        assert_eq!(
            run(&["validate", &rest, "--format", "json"]).code,
            before,
            "{release}"
        );
    }
}

#[test]
fn a_filter_that_does_not_parse_writes_nothing() {
    let (out, done) = converted("slip", &fixture(RELEASES[1]), &["--include", "IfcWal"]);
    assert_eq!(done.code, 2);
    assert!(done.stderr.contains("invalid-selector"), "{}", done.stderr);
    assert!(!std::path::Path::new(&out).exists());
}
