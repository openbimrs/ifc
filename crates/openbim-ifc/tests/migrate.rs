//! Models moved between IFC2X3, IFC4 and IFC4X3 (#466).
#![cfg(all(feature = "recipe", feature = "schema", feature = "step"))]

use std::collections::BTreeMap;
use std::path::Path;

use ifc::recipe::{migrate, MigrationLoss, MigrationReport};
use ifc::validate::Severity;
use ifc::{Codec, EntityId, Model, SchemaVersion, StepCodec, Value};

const RELEASES: [SchemaVersion; 3] = [
    SchemaVersion::Ifc2x3,
    SchemaVersion::Ifc4,
    SchemaVersion::Ifc4x3,
];

/// Errors of a model against its release, by rule.
fn errors(model: &Model) -> BTreeMap<String, usize> {
    let mut found = BTreeMap::new();
    let report = ifc::validate::validate_declared(model).expect("validates");
    for finding in report.findings() {
        if finding.severity == Severity::Error {
            *found.entry(finding.rule.to_string()).or_default() += 1;
        }
    }
    found
}

/// Every fixture in every other release: valid when it was, and with no
/// reference to what is not there.
#[test]
fn the_corpus_is_as_valid_in_every_release() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test/fixtures");
    let mut files = Vec::new();
    for directory in std::fs::read_dir(fixtures).expect("fixtures") {
        let directory = directory.expect("an entry").path();
        if directory.is_dir() && !directory.ends_with("hostile") {
            let entries = std::fs::read_dir(directory).expect("files");
            files.extend(entries.map(|file| file.expect("a file").path()));
        }
    }
    files.sort();
    let (mut moved, mut wrong) = (0, Vec::new());
    for file in files
        .iter()
        .filter(|file| file.extension().is_some_and(|e| e == "ifc"))
    {
        let bytes = std::fs::read(file).expect("bytes");
        let Ok(model) = StepCodec.read_bytes(&bytes) else {
            continue;
        };
        for to in RELEASES {
            let mut moving = model.clone();
            let before = match migrate(&mut moving, to) {
                Ok(report) if report.from != to => errors(&model),
                _ => continue,
            };
            moved += 1;
            let after = errors(&moving);
            let sum = |errors: &BTreeMap<String, usize>| errors.values().sum::<usize>();
            let dangling = moving
                .iter()
                .flat_map(|(_, entity)| entity.references())
                .filter(|id| moving.get(*id).is_none())
                .count();
            if sum(&after) > sum(&before) || dangling > 0 {
                let name = file.file_name().expect("a name").to_string_lossy();
                wrong.push(format!(
                    "{name} -> {to:?}: {before:?} -> {after:?}, {dangling} dangling"
                ));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {moved}:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    assert!(moved > 150, "{moved}");
}

fn parse(release: &str, data: &str) -> Model {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('','',(''),(''),'','','');\n\
FILE_SCHEMA(('{release}'));\nENDSEC;\nDATA;\n{data}\nENDSEC;\nEND-ISO-10303-21;\n"
    );
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

fn moved(from: &str, data: &str, to: SchemaVersion) -> (Model, MigrationReport) {
    let mut model = parse(from, data);
    let report = migrate(&mut model, to).expect("migrates");
    (model, report)
}

fn at(model: &Model, id: u64, slot: usize) -> Value {
    model.get(EntityId(id)).expect("there").attributes[slot].clone()
}

fn is(model: &Model, id: u64) -> &str {
    &model.get(EntityId(id)).expect("there").type_name
}

#[test]
fn dates_change_their_form_both_ways() {
    let old =
        "#1=IFCDOCUMENTINFORMATION('D1','Plan',$,$,$,$,$,$,$,$,#2,#4,$,#3,$,.PUBLIC.,.FINAL.);
#2=IFCDATEANDTIME(#3,#5);\n#3=IFCCALENDARDATE(24,12,2026);\n#5=IFCLOCALTIME(8,30,0.,$,$);
#4=IFCDATEANDTIME(#3,#5);";
    let (new, report) = moved("IFC2X3", old, SchemaVersion::Ifc4);
    let texts: Vec<Value> = [10, 11, 13].iter().map(|slot| at(&new, 1, *slot)).collect();
    let text = |text: &str| Value::Text(text.into());
    let expected = ["2026-12-24T08:30:00", "2026-12-24T08:30:00", "2026-12-24"].map(text);
    assert_eq!(texts, expected);
    assert_eq!(report.findings, []);
    assert_eq!(new.len(), 1, "the records are text now");

    let mut back = new.clone();
    migrate(&mut back, SchemaVersion::Ifc2x3).expect("migrates");
    let id = at(&back, 1, 10).as_ref_id().expect("a record");
    assert_eq!(is(&back, id.0), "IFCDATEANDTIME");
}

#[test]
fn typed_sets_become_property_sets() {
    let data = "#1=IFCMATERIAL('Steel');
#2=IFCMECHANICALSTEELMATERIALPROPERTIES(#1,0.,2.1E11,$,0.3,$,2.35E8,$,$,$,$,$,$);";
    let (new, report) = moved("IFC2X3", data, SchemaVersion::Ifc4);
    assert_eq!(is(&new, 2), "IFCMATERIALPROPERTIES");
    assert_eq!(at(&new, 2, 0), Value::Text("Pset_MaterialSteel".into()));
    let names: Vec<_> = new
        .of_type("IFCPROPERTYSINGLEVALUE")
        .filter_map(|(_, property)| property.text(0))
        .collect();
    let expected = [
        "DynamicViscosity",
        "YoungModulus",
        "PoissonRatio",
        "YieldStress",
    ];
    assert_eq!(names, expected);
    assert_eq!(report.findings.len(), 1);
}

#[test]
fn a_tessellation_becomes_a_faceted_solid() {
    let data = "#1=IFCTRIANGULATEDFACESET(#2,$,.T.,((1,3,2),(1,2,4),(2,3,4),(3,1,4)),$);
#2=IFCCARTESIANPOINTLIST3D(((0.,0.,0.),(1.,0.,0.),(0.,1.,0.),(0.,0.,1.)));
#3=IFCINDEXEDPOLYCURVE(#4,(IFCLINEINDEX((1,2,3)),IFCLINEINDEX((3,1))),$);
#4=IFCCARTESIANPOINTLIST2D(((0.,0.),(1.,0.),(0.,1.)));
#5=IFCINDEXEDPOLYCURVE(#4,(IFCARCINDEX((1,2,3))),$);";
    let (old, report) = moved("IFC4", data, SchemaVersion::Ifc2x3);
    assert_eq!(is(&old, 1), "IFCFACETEDBREP");
    assert_eq!(old.ids_of_type("IFCFACE").len(), 4);
    assert_eq!(is(&old, 3), "IFCPOLYLINE");
    let Value::List(points) = at(&old, 3, 0) else {
        panic!("points");
    };
    assert!(
        points.len() == 4 && points[0] == points[3],
        "closed: {points:?}"
    );
    // An arc has no equal among the polylines, and none is made up.
    assert!(old.get(EntityId(5)).is_none());
    let arc = report
        .findings
        .iter()
        .find(|finding| finding.entity == EntityId(5));
    assert!(matches!(
        arc.expect("said").loss,
        MigrationLoss::Dropped { .. }
    ));
}

#[test]
fn a_word_the_target_lacks_is_kept_as_text() {
    let data = "#1=IFCDOORSTYLE('0Migrate00000000000001',$,'D',$,$,$,$,$,.SINGLE_SWING_LEFT.,.STEEL.,.F.,.F.);
#2=IFCSLABSTANDARDCASE('0Migrate00000000000002',$,'S',$,$,$,$,$,.FLOOR.);
#3=IFCRELDEFINESBYTYPE('0Migrate00000000000003',$,$,$,(#4),#1);
#4=IFCDOOR('0Migrate00000000000004',$,'D',$,$,$,$,$,$,$,.DOOR.,$,$);";
    let (new, report) = moved("IFC4", data, SchemaVersion::Ifc4x3);
    assert_eq!((is(&new, 1), is(&new, 2)), ("IFCDOORTYPE", "IFCSLAB"));
    assert_eq!(at(&new, 1, 10), Value::Enum("SINGLE_SWING_LEFT".into()));
    assert_eq!(new.header().schema, ["IFC4X3_ADD2"]);
    let steel = report.findings.iter().any(|finding| {
        finding.to_string() == "#1 IFCDOORSTYLE: ConstructionType is left out, the target has none"
    });
    assert!(steel, "{:?}", report.findings);

    let bridge = "#1=IFCBRIDGE('0Migrate00000000000001',$,'B',$,$,$,$,$,.ELEMENT.,.ARCHED.);
#2=IFCKERB('0Migrate00000000000002',$,'K',$,$,$,$,$,.T.);";
    let (old, _) = moved("IFC4X3_ADD2", bridge, SchemaVersion::Ifc4);
    assert_eq!(
        (is(&old, 1), is(&old, 2)),
        ("IFCBUILDING", "IFCBUILDINGELEMENTPROXY")
    );
    assert_eq!(at(&old, 2, 4), Value::Text("IfcKerb".into()));
}

#[test]
fn another_release_is_refused_and_the_same_is_left_alone() {
    let data = "#1=IFCCARTESIANPOINT((0.,0.,0.));";
    let mut model = parse("IFC4", data);
    let report = migrate(&mut model, SchemaVersion::Ifc4).expect("nothing to do");
    assert_eq!((report.findings.len(), model.len()), (0, 1));
    assert!(migrate(&mut model, SchemaVersion::Ifc4x1).is_err());
    assert!(migrate(&mut parse("IFC4X1", data), SchemaVersion::Ifc4).is_err());
}

/// There and back again: nothing is lost where nothing was reported.
#[test]
fn a_loss_free_migration_can_be_undone() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test/fixtures");
    for (file, to) in [
        (
            "synthetic-relations/cascade_ifc4.ifc",
            SchemaVersion::Ifc4x3,
        ),
        (
            "synthetic-properties/synthetic_properties.ifc",
            SchemaVersion::Ifc4x3,
        ),
        (
            "synthetic-structural/structural_ifc4.ifc",
            SchemaVersion::Ifc4x3,
        ),
        (
            "synthetic-relations/relations_ifc2x3.ifc",
            SchemaVersion::Ifc4,
        ),
    ] {
        let bytes = std::fs::read(fixtures.join(file)).expect("bytes");
        let model = StepCodec.read_bytes(&bytes).expect("reads");
        let mut there = model.clone();
        let report = migrate(&mut there, to).expect("migrates");
        assert_eq!(report.findings, [], "{file}");
        let back = migrate(&mut there, report.from).expect("migrates back");
        assert_eq!(back.findings, [], "{file}");
        for (id, entity) in model.iter() {
            let same = there
                .get(id)
                .map(|entity| entity.attributes.iter().map(number));
            let expected = entity.attributes.iter().map(number);
            assert!(same.is_some_and(|same| same.eq(expected)), "{file} {id}");
        }
    }
}

/// IFC4X3 counts in integers: `1.` is `1` there, and the same number.
fn number(value: &Value) -> Value {
    match value {
        Value::Integer(number) => Value::Real(*number as f64),
        Value::Typed { type_name, value } => Value::Typed {
            type_name: type_name.clone(),
            value: Box::new(number(value)),
        },
        _ => value.clone(),
    }
}
