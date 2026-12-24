//! `edit --si` and `import-table --si` (#754) on a millimetre and a foot
//! model: attributes, properties and quantities in one transaction.

mod support;

use support::{run, scratch, Run};

/// Lengths in `length`, areas in square metres, angles in degrees; no volume
/// unit. The door is 2100 x 900 of the length unit.
fn model(length: &str) -> String {
    format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;
#1=IFCPROJECT('0YvctVUKr0kugbFTf53O01',$,'P',$,$,$,$,$,#2);
#2=IFCUNITASSIGNMENT((#3,#4,#5));
{length}
#4=IFCSIUNIT(*,.AREAUNIT.,$,.SQUARE_METRE.);
#5=IFCCONVERSIONBASEDUNIT(#6,.PLANEANGLEUNIT.,'DEGREE',#7);
#6=IFCDIMENSIONALEXPONENTS(0,0,0,0,0,0,0);
#7=IFCMEASUREWITHUNIT(IFCPLANEANGLEMEASURE(0.0174532925199433),#8);
#8=IFCSIUNIT(*,.PLANEANGLEUNIT.,$,.RADIAN.);
#20=IFCDOOR('0YvctVUKr0kugbFTf53O20',$,'D',$,$,$,$,'T1',2100.,900.,$,$,$);
#30=IFCPROPERTYSET('0YvctVUKr0kugbFTf53O30',$,'Works',$,(#31,#32,#33,#34));
#31=IFCPROPERTYSINGLEVALUE('Gap',$,IFCLENGTHMEASURE(5.),$);
#32=IFCPROPERTYSINGLEVALUE('GapInMetres',$,IFCLENGTHMEASURE(0.005),#40);
#33=IFCPROPERTYSINGLEVALUE('Swing',$,IFCPLANEANGLEMEASURE(90.),$);
#34=IFCPROPERTYSINGLEVALUE('Share',$,IFCRATIOMEASURE(0.5),$);
#35=IFCRELDEFINESBYPROPERTIES('0YvctVUKr0kugbFTf53O35',$,$,$,(#20),#30);
#36=IFCELEMENTQUANTITY('0YvctVUKr0kugbFTf53O36',$,'WorksQuantities',$,$,(#37,#38));
#37=IFCQUANTITYAREA('Leaf',$,$,1.89,$);
#38=IFCQUANTITYVOLUME('Void',$,$,0.1,$);
#39=IFCRELDEFINESBYPROPERTIES('0YvctVUKr0kugbFTf53O39',$,$,$,(#20),#36);
#40=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
ENDSEC;\nEND-ISO-10303-21;\n"
    )
}

const MILLIMETRE: &str = "#3=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);";
const FOOT: &str = "#3=IFCCONVERSIONBASEDUNIT(#9,.LENGTHUNIT.,'FOOT',#10);
#9=IFCDIMENSIONALEXPONENTS(1,0,0,0,0,0,0);
#10=IFCMEASUREWITHUNIT(IFCLENGTHMEASURE(0.3048),#40);";

fn written(name: &str, length: &str) -> (std::path::PathBuf, String) {
    let directory = scratch(&format!("si-{name}"));
    let file = directory.join("in.ifc");
    std::fs::write(&file, model(length)).expect("written");
    (directory, file.display().to_string())
}

fn edit(file: &str, sets: &[(&str, &str)], extra: &[&str]) -> Run {
    let mut arguments = vec!["edit", file, "IfcDoor", "--format", "json"];
    for (path, value) in sets {
        arguments.extend(["--set", path, value]);
    }
    arguments.extend(extra);
    run(&arguments)
}

/// `after` of the change at `path`, as a number.
fn after(report: &serde_json::Value, path: &str) -> f64 {
    let changes = report["changes"].as_array().expect("changes");
    let change = changes
        .iter()
        .find(|change| change["path"] == path)
        .unwrap_or_else(|| panic!("{path} in {report}"));
    change["after"]
        .as_str()
        .expect("text")
        .parse()
        .expect("a number")
}

#[test]
fn si_numbers_land_in_the_unit_that_applies() {
    for (name, length, per_metre) in [("mm", MILLIMETRE, 1000.0), ("foot", FOOT, 1.0 / 0.3048)] {
        let (directory, file) = written(name, length);
        let out = directory.join("out.ifc").display().to_string();
        let done = edit(
            &file,
            &[
                ("OverallHeight", "2.5"),
                ("Tag", "2.5"),
                ("Works.Gap", "0.01"),
                ("Works.GapInMetres", "0.01"),
                ("Works.Swing", "1.5707963267948966"),
                ("Works.Share", "0.25"),
                ("WorksQuantities.Leaf", "2.25"),
            ],
            &["--si", "--output", &out],
        );
        assert_eq!(done.code, 0, "{name}: {}", done.stderr);
        let report = done.json();
        assert_eq!(report["input_units"], "si");
        for (path, expected) in [
            ("OverallHeight", 2.5 * per_metre),
            // A label that looks like a number, and a ratio, are not converted.
            ("Tag", 2.5),
            ("Works.Gap", 0.01 * per_metre),
            // Its own unit wins over the project's.
            ("Works.GapInMetres", 0.01),
            ("Works.Share", 0.25),
            ("WorksQuantities.Leaf", 2.25),
        ] {
            let found = after(&report, path);
            assert!(
                (found - expected).abs() < 1e-9,
                "{name} {path}: {found}, not {expected}"
            );
        }
        // 90 degrees already: the comparison is of converted numbers.
        let changed = report["changes"].as_array().expect("changes");
        assert!(
            changed.iter().all(|change| change["path"] != "Works.Swing"),
            "{report}"
        );
        // The file holds what the report says.
        let read = run(&[
            "select",
            &out,
            "IfcDoor",
            "--value",
            "OverallHeight",
            "--format",
            "json",
        ]);
        let height = &read.json()["entities"][0]["values"]["OverallHeight"];
        let height = height
            .as_f64()
            .or_else(|| height["value"].as_f64())
            .expect("a number");
        assert!((height - 2.5 * per_metre).abs() < 1e-9);
    }
}

/// `2100` is what the file holds, and in SI 2100 metres: not a no-op.
#[test]
fn the_same_text_means_another_number_in_si() {
    let (_, file) = written("same", MILLIMETRE);
    let raw = edit(&file, &[("OverallHeight", "2100")], &["--dry-run"]);
    assert_eq!(raw.json()["changes"], serde_json::json!([]));
    assert_eq!(raw.json()["input_units"], "model");
    let si = edit(&file, &[("OverallHeight", "2100")], &["--dry-run", "--si"]);
    assert!((after(&si.json(), "OverallHeight") - 2_100_000.0).abs() < 1e-6);
    let human = run(&[
        "edit",
        &file,
        "IfcDoor",
        "--set",
        "OverallHeight",
        "2.5",
        "--si",
        "--dry-run",
    ]);
    assert!(
        human.stdout.contains("shown in the model's units"),
        "{}",
        human.stdout
    );
}

/// The project declares no volume unit: refused by path, nothing written.
#[test]
fn a_number_no_unit_applies_to_is_refused() {
    let (directory, file) = written("refused", MILLIMETRE);
    let out = directory.join("out.ifc");
    let done = edit(
        &file,
        &[("OverallHeight", "2.5"), ("WorksQuantities.Void", "0.2")],
        &["--si", "--output", &out.display().to_string()],
    );
    assert_eq!(done.code, 3, "{}", done.stderr);
    let report = done.json();
    assert_eq!(report["refusals"][0]["path"], "WorksQuantities.Void");
    assert_eq!(report["refusals"][0]["kind"], "unit-conversion", "{report}");
    assert!(!out.exists());
}

#[test]
fn a_table_is_read_in_si_by_cell() {
    let (directory, file) = written("table", FOOT);
    let table = directory.join("t.csv");
    std::fs::write(&table, "id,OverallHeight,Works.Gap\n20,3.048,0.3048\n").expect("written");
    let table = table.display().to_string();
    let done = run(&[
        "import-table",
        &file,
        &table,
        "--si",
        "--dry-run",
        "--format",
        "json",
    ]);
    assert_eq!(done.code, 0, "{}", done.stderr);
    let report = done.json();
    assert!((after(&report, "OverallHeight") - 10.0).abs() < 1e-9);
    assert!((after(&report, "Works.Gap") - 1.0).abs() < 1e-9);
    std::fs::write(&table, "id,WorksQuantities.Void\n20,0.2\n").expect("written");
    let done = run(&[
        "import-table",
        &file,
        &table,
        "--si",
        "--dry-run",
        "--format",
        "json",
    ]);
    assert_eq!(done.code, 3);
    let refusal = &done.json()["refusals"][0];
    assert_eq!(
        (&refusal["row"], &refusal["column"]),
        (&2.into(), &2.into())
    );
}
