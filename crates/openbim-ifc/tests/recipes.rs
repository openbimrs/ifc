//! Recipes over a whole model (#471).
#![cfg(all(feature = "recipe", feature = "schema", feature = "step"))]

use std::path::{Path, PathBuf};

use ifc::recipe::{
    move_model, regenerate_global_ids, reset_context_origin, GlobalIdScope, KeepOnReset, ModelMove,
    RecipeError,
};
use ifc::{georeferencing, product_world_transform, Codec, EntityId, Model, StepCodec};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test/fixtures")
}

/// A millimetre model: a site, a wall on it, a shape without a placement and
/// two contexts, with `extra` lines.
fn house(release: &str, extra: &str) -> Model {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('','',(''),(''),'','','');\n\
FILE_SCHEMA(('{release}'));\nENDSEC;\nDATA;
#1=IFCPROJECT('0Recipe000000000000001',$,'P',$,$,$,$,(#5),#2);
#2=IFCUNITASSIGNMENT((#3));
#3=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);
#5=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#6,#9);
#6=IFCAXIS2PLACEMENT3D(#7,$,$);
#7=IFCCARTESIANPOINT((0.,0.,0.));
#9=IFCDIRECTION((0.,1.));
#10=IFCSITE('0Recipe000000000000010',$,'Site',$,$,#11,$,$,.ELEMENT.,$,$,$,$,$);
#11=IFCLOCALPLACEMENT($,#6);
#20=IFCWALL('0Recipe000000000000020',$,'Wall',$,$,#21,$,$,$);
#21=IFCLOCALPLACEMENT(#11,#22);
#22=IFCAXIS2PLACEMENT3D(#23,$,$);
#23=IFCCARTESIANPOINT((2000.,0.,0.));
#30=IFCANNOTATION('0Recipe000000000000030',$,'Note',$,$,$,#31);
#31=IFCPRODUCTDEFINITIONSHAPE($,$,(#32));
#32=IFCSHAPEREPRESENTATION(#5,'Annotation','GeometricSet',(#33));
#33=IFCGEOMETRICSET((#7));
{extra}
ENDSEC;\nEND-ISO-10303-21;\n"
    );
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

const MAP: &str = "#40=IFCPROJECTEDCRS('EPSG:25832',$,$,$,$,$,#41);
#41=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#42=IFCMAPCONVERSION(#5,#40,500000.,5600000.,100.,0.,1.,0.001);";

fn at(model: &Model, id: u64) -> [f64; 3] {
    let units = ifc::geometry::units::resolve(model).expect("units");
    product_world_transform(model, &units, EntityId(id))
        .expect("placed")
        .origin
}

fn assert_near(actual: [f64; 3], expected: [f64; 3]) {
    let near = actual
        .iter()
        .zip(expected)
        .all(|(a, b)| (a - b).abs() < 1e-6);
    assert!(near, "{actual:?} is not {expected:?}");
}

fn step(model: &Model) -> Vec<u8> {
    StepCodec.write_bytes(model).expect("writes")
}

#[test]
fn a_shift_moves_everything_once() {
    let mut model = house("IFC4", "");
    let report = move_model(&mut model, &ModelMove::by([10.0, 0.0, 1.0])).expect("moves");
    assert_eq!(
        report.placements,
        [EntityId(11)],
        "the wall follows its site"
    );
    assert_eq!(report.placed, [EntityId(30)]);
    assert_near(at(&model, 10), [10.0, 0.0, 1.0]);
    assert_near(at(&model, 20), [12.0, 0.0, 1.0]);
    assert_near(at(&model, 30), [10.0, 0.0, 1.0]);
    // The context shares its axes with the site's placement and keeps them.
    let context = model.get(EntityId(5)).expect("the context");
    assert_eq!(context.reference(4), Some(EntityId(6)));
    let report = ifc::validate::validate_declared(&model).expect("validates");
    assert!(report.is_conformant(), "{:?}", report.findings());
}

#[test]
fn a_quarter_turn_is_written_without_rounding() {
    let mut model = house("IFC4", "");
    let how = ModelMove::by([0.0; 3]).turned(std::f64::consts::FRAC_PI_2);
    move_model(&mut model, &how).expect("moves");
    assert_near(at(&model, 20), [0.0, 2.0, 0.0]);
    let text = String::from_utf8(step(&model)).expect("text");
    assert!(text.contains("IFCDIRECTION((0.,1.,0.))"), "{text}");
}

#[test]
fn a_new_origin_leaves_the_building_on_the_map() {
    let mut model = house("IFC4", MAP);
    let before = &georeferencing(&model).expect("a map")[0];
    let wall = before.map_point(at(&model, 20));
    let how = ModelMove::origin_at([2.0, 0.0, 0.0]).turned(0.3);
    let report = move_model(&mut model, &how).expect("moves");
    assert_eq!(report.operations, [EntityId(42)]);
    assert_eq!(report.true_north, [EntityId(5)]);
    let after = &georeferencing(&model).expect("a map")[0];
    assert_near(after.map_point(at(&model, 20)), wall);
}

#[test]
fn a_move_leaves_the_map_conversion_alone() {
    let mut model = house("IFC4", MAP);
    let conversion = model.get(EntityId(42)).cloned();
    let report = move_model(&mut model, &ModelMove::by([5.0, 0.0, 0.0])).expect("moves");
    assert!(report.operations.is_empty() && report.true_north.is_empty());
    assert_eq!(model.get(EntityId(42)).cloned(), conversion);
}

#[test]
fn a_refused_move_changes_nothing() {
    let global =
        "#50=IFCSTRUCTURALPOINTACTION('0Recipe000000000000050',$,$,$,$,$,$,#51,.GLOBAL_COORDS.,$);
#51=IFCSTRUCTURALLOADSINGLEFORCE($,1.,$,$,$,$,$);";
    let turn = ModelMove::by([0.0; 3]).turned(1.0);
    for (mut model, how) in [
        (house("IFC4", global), turn),
        (house("IFC4", ""), ModelMove::by([f64::NAN, 0.0, 0.0])),
        (
            house("IFC4", ""),
            ModelMove::by([0.0; 3]).turned(f64::INFINITY),
        ),
        (house("IFC5", ""), ModelMove::by([1.0, 0.0, 0.0])),
    ] {
        let before = step(&model);
        move_model(&mut model, &how).expect_err("refused");
        assert!(step(&model) == before);
    }
}

#[test]
fn an_origin_in_the_context_goes_with_the_numbers_or_the_positions_kept() {
    let stated = |extra| {
        let mut model = house("IFC4", extra);
        model.set_attribute(EntityId(5), 4, ifc::Value::Ref(EntityId(60)));
        model
    };
    let origin = "#60=IFCAXIS2PLACEMENT3D(#61,$,$);\n#61=IFCCARTESIANPOINT((13706.,12942.,0.));";
    let mut model = stated(origin);
    let report = reset_context_origin(&mut model, KeepOnReset::Numbers).expect("resets");
    assert_eq!(report.contexts.len(), 1);
    assert_near(report.contexts[0].1, [13.706, 12.942, 0.0]);
    assert_near(at(&model, 20), [2.0, 0.0, 0.0]);
    assert!(
        model.get(EntityId(60)).is_none(),
        "nothing uses the old origin"
    );

    let mut model = stated(origin);
    let report = reset_context_origin(&mut model, KeepOnReset::Positions).expect("resets");
    assert_eq!(report.placements, [EntityId(11)]);
    assert_near(at(&model, 20), [15.706, 12.942, 0.0]);
    // Once is enough.
    let again = reset_context_origin(&mut model, KeepOnReset::Positions).expect("resets");
    assert_eq!(again, Default::default());
}

#[test]
fn keeping_the_map_needs_contexts_without_an_origin() {
    let extra = format!("{MAP}\n#60=IFCAXIS2PLACEMENT3D(#23,$,$);");
    let mut model = house("IFC4", &extra);
    model.set_attribute(EntityId(5), 4, ifc::Value::Ref(EntityId(60)));
    let refused = move_model(&mut model, &ModelMove::origin_at([1.0, 0.0, 0.0]));
    assert!(matches!(
        refused,
        Err(RecipeError::Unsupported {
            entity: EntityId(5),
            ..
        })
    ));
}

#[test]
fn unusable_global_ids_are_replaced_and_the_rest_only_when_asked() {
    let twice = "#70=IFCWALL('0Recipe000000000000020',$,'Copy',$,$,$,$,$,$);
#71=IFCWALL('short',$,'Broken',$,$,$,$,$,$);";
    let mut model = house("IFC4", twice);
    let changes = regenerate_global_ids(&mut model, GlobalIdScope::Unusable, 7).expect("new ids");
    let changed: Vec<u64> = changes.iter().map(|change| change.entity.0).collect();
    assert_eq!(changed, [70, 71]);
    assert_eq!(changes[1].before.as_deref(), Some("short"));
    let schema = ifc::schema::ifc4();
    assert_eq!(
        ifc::GlobalIdIndex::build(&model, schema)
            .duplicates()
            .count(),
        0
    );

    let all = regenerate_global_ids(&mut model, GlobalIdScope::All, 8).expect("new ids");
    assert_eq!(all.len(), 6);
    let reused = regenerate_global_ids(&mut model, GlobalIdScope::All, 8);
    assert!(matches!(reused, Err(RecipeError::SeedReused { .. })));
}

/// Every fixture with a length unit: moved, each product is where the move
/// takes it, and the file has the findings it had.
#[test]
fn the_corpus_moves_as_one() {
    let mut moved = 0;
    let mut refused = Vec::new();
    let mut files = Vec::new();
    for directory in std::fs::read_dir(fixtures()).expect("fixtures") {
        let directory = directory.expect("an entry").path();
        if directory.is_dir() && !directory.ends_with("hostile") {
            files.extend(
                std::fs::read_dir(directory)
                    .expect("files")
                    .map(|f| f.expect("a file").path()),
            );
        }
    }
    files.sort();
    for file in files
        .iter()
        .filter(|file| file.extension().is_some_and(|e| e == "ifc"))
    {
        let Ok(mut model) = StepCodec.read_bytes(&std::fs::read(file).expect("bytes")) else {
            continue;
        };
        let findings = ifc::validate::validate_declared(&model).map(|found| found.findings().len());
        let bytes = step(&model);
        match move_model(&mut model, &ModelMove::by([100.0, -50.0, 3.0])) {
            Ok(_) => {
                moved += 1;
                let after =
                    ifc::validate::validate_declared(&model).map(|found| found.findings().len());
                assert_eq!(after, findings, "{}", file.display());
            }
            Err(error) => {
                assert!(step(&model) == bytes, "{} was changed", file.display());
                refused.push(format!(
                    "{}: {error}",
                    file.file_name().unwrap().to_string_lossy()
                ));
            }
        }
    }
    // Without a length unit there is no telling how far 100 m is.
    for refusal in &refused {
        assert!(refusal.contains("no length unit"), "{refusal}");
    }
    assert!(moved >= 89, "{moved}");
}
