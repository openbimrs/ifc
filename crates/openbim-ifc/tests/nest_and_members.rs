//! Nesting with its order, adding to assignments, and survey points (#486), in
//! IFC2X3, IFC4 and IFC4X3 where the release has them.
#![cfg(all(
    feature = "step",
    feature = "author",
    feature = "validate",
    feature = "geometry-select",
    feature = "ifc2x3",
    feature = "ifc4",
    feature = "ifc4x3"
))]

use ifc::{
    apply_authoring, authoring_handle, AuthorOp, AuthoringFailure, Codec, EntityId, Model,
    RelateOptions, Schema, SchemaVersion, StepCodec, Value,
};

/// Three tasks #20..#22 (IFC4 on), three groups #30..#32, a wall #40 with a
/// styled shape on layer #50, the units #2 with metre #4.
fn model(token: &str) -> (Model, &'static Schema) {
    let history = "#90=IFCOWNERHISTORY(#91,#94,$,.ADDED.,$,$,$,0);
#91=IFCPERSONANDORGANIZATION(#92,#93,$);
#92=IFCPERSON($,'N',$,$,$,$,$,$);
#93=IFCORGANIZATION($,'O',$,$,$);
#94=IFCAPPLICATION(#93,'1','A','A');";
    let groups: String = (30..33)
        .map(|id| format!("#{id}=IFCGROUP('0YvctVUKr0kugbFTf53O{id}',#90,'G{id}',$,$);\n"))
        .collect();
    // IFC4X3 strips `RelatedObjectsType`.
    let objects = if token == "IFC4X3_ADD2" {
        "$"
    } else {
        ".GROUP."
    };
    let tail = if token == "IFC2X3" { "$" } else { "$,$" };
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('{token}'));\nENDSEC;\nDATA;
#1=IFCPROJECT('0YvctVUKr0kugbFTf53O01',#90,'P',$,$,$,$,(#3),#2);
#2=IFCUNITASSIGNMENT((#4));
#3=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-5,#8,$);
#4=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#5=IFCSIUNIT(*,.AREAUNIT.,$,.SQUARE_METRE.);
#6=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);
#7=IFCCARTESIANPOINT((0.,0.,0.));
#8=IFCAXIS2PLACEMENT3D(#7,$,$);
#9=IFCDIRECTION((0.,0.,1.));
{groups}#40=IFCWALL('0YvctVUKr0kugbFTf53O40',#90,'W',$,$,#41,#42,{tail});
#41=IFCLOCALPLACEMENT($,#8);
#42=IFCPRODUCTDEFINITIONSHAPE($,$,(#43));
#43=IFCSHAPEREPRESENTATION(#3,'Body','SweptSolid',(#44));
#44=IFCEXTRUDEDAREASOLID(#45,#8,#9,3.);
#45=IFCRECTANGLEPROFILEDEF(.AREA.,$,#46,4.,0.3);
#46=IFCAXIS2PLACEMENT2D(#47,$);
#47=IFCCARTESIANPOINT((0.,0.));
#50=IFCPRESENTATIONLAYERASSIGNMENT('A',$,(#43),$);
#60=IFCRELASSIGNSTOGROUP('0YvctVUKr0kugbFTf53O60',#90,$,$,(#31),{objects},#30);
#61=IFCRELASSIGNSTOGROUP('0YvctVUKr0kugbFTf53O61',#90,$,$,(#40),$,#31);
#62=IFCRELASSIGNSTOGROUP('0YvctVUKr0kugbFTf53O62',#90,$,$,(#40),$,#32);
{history}
ENDSEC;\nEND-ISO-10303-21;\n"
    )
    .replace(
        ",$,$);\n#41",
        if token == "IFC2X3" {
            ",$);\n#41"
        } else {
            ",$,$);\n#41"
        },
    );
    let version = SchemaVersion::from_header_token(token).expect("known");
    let schema = ifc::schema::for_version(version).expect("bundled");
    let model = StepCodec.read_bytes(text.as_bytes()).expect("parses");
    assert_valid(token, &model, schema);
    (model, schema)
}

fn assert_valid(what: &str, model: &Model, schema: &Schema) {
    let report = ifc::validate::validate(model, schema);
    let errors: Vec<String> = report
        .sorted()
        .iter()
        .filter(|finding| finding.severity == ifc::validate::Severity::Error)
        .map(|finding| format!("{}: {}", finding.rule, finding.message))
        .collect();
    assert!(errors.is_empty(), "{what}: {errors:#?}");
}

const RELEASES: [&str; 3] = ["IFC2X3", "IFC4", "IFC4X3_ADD2"];
const OWNER: Option<EntityId> = Some(EntityId(90));

fn ids(ids: &[u64]) -> Vec<EntityId> {
    ids.iter().copied().map(EntityId).collect()
}

fn nest(parent: u64, parts: &[u64], into: Option<EntityId>, replace: bool) -> AuthorOp {
    AuthorOp::Nest {
        parent: EntityId(parent),
        parts: ids(parts),
        into,
        owner_history: OWNER,
        options: RelateOptions::new().replace(replace),
    }
}

/// Apply one operation and give what it produced.
#[track_caller]
fn apply(model: &mut Model, schema: &Schema, op: AuthorOp, seed: u128) -> EntityId {
    let outcome = apply_authoring(model, schema, &[op], seed).expect("applies");
    outcome.ids[0].expect("produces an entity")
}

#[track_caller]
fn refused(model: &mut Model, schema: &Schema, op: AuthorOp) -> AuthoringFailure {
    let before = model.revision();
    let error = apply_authoring(model, schema, &[op], 999).expect_err("refused");
    assert_eq!(model.revision(), before);
    *error.failure
}

fn parts(model: &Model, relationship: EntityId) -> Vec<u64> {
    let mut found = Vec::new();
    let record = model.get(relationship).expect("present");
    record.attributes[5].for_each_ref(&mut |id| found.push(id.0));
    found
}

#[test]
fn parts_nest_in_order_and_can_be_moved_and_reordered() {
    for token in RELEASES {
        let (mut model, schema) = model(token);
        let first = apply(&mut model, schema, nest(30, &[32, 31], None, false), 1);
        assert_eq!(parts(&model, first), [32, 31], "{token}");
        assert_valid(token, &model, schema);
        // Nested once only, unless it is moved.
        assert!(matches!(
            refused(&mut model, schema, nest(31, &[32], None, false)),
            AuthoringFailure::AlreadyRelated {
                id: EntityId(32),
                ..
            }
        ));
        let order = |parts: &[u64]| AuthorOp::ReorderNesting {
            relationship: first,
            parts: ids(parts),
        };
        apply(&mut model, schema, order(&[31, 32]), 2);
        assert_eq!(parts(&model, first), [31, 32], "{token}");
        for slip in [&[31][..], &[31, 32, 40], &[31, 31]] {
            assert!(matches!(
                refused(&mut model, schema, order(slip)),
                AuthoringFailure::InvalidRelationship { .. }
            ));
        }
        let second = apply(&mut model, schema, nest(31, &[32], None, true), 3);
        assert_eq!(
            (parts(&model, first), parts(&model, second)),
            (vec![31], vec![32])
        );
        assert_valid(token, &model, schema);
        // A loop, and a part under itself.
        for (parent, part) in [(32, 30), (32, 31), (30, 30)] {
            assert!(matches!(
                refused(&mut model, schema, nest(parent, &[part], None, true)),
                AuthoringFailure::InvalidRelationship { .. }
            ));
        }
        // Back into the first by name; naming another parent's is refused.
        apply(&mut model, schema, nest(30, &[32], Some(first), true), 4);
        assert_eq!(parts(&model, first), [31, 32], "{token}");
        assert!(model.get(second).is_none(), "{token}: left without parts");
        assert!(matches!(
            refused(&mut model, schema, nest(31, &[40], Some(first), false)),
            AuthoringFailure::InvalidRelationship { .. }
        ));
        assert_valid(token, &model, schema);
    }
}

/// Without `into` a parent gets a second nesting beside its first.
#[test]
fn a_parent_keeps_separate_nestings() {
    let (mut model, schema) = model("IFC4");
    let first = apply(&mut model, schema, nest(30, &[31], None, false), 1);
    let second = apply(&mut model, schema, nest(30, &[32], None, false), 2);
    assert_ne!(first, second);
    assert_eq!(parts(&model, first), [31]);
}

#[test]
fn members_join_the_assignment_there_is() {
    for token in RELEASES {
        let (mut model, schema) = model(token);
        let add = |to: u64, members: &[u64]| AuthorOp::AddMembers {
            to: EntityId(to),
            members: ids(members),
        };
        for (to, member, slot, expected) in [
            (2, 5, 0, vec![4, 5]),
            (50, 44, 2, vec![43, 44]),
            (60, 32, 4, vec![31, 32]),
        ] {
            // Twice: what it holds already is skipped.
            for _ in 0..2 {
                apply(&mut model, schema, add(to, &[member]), 1);
            }
            let mut found = Vec::new();
            model.get(EntityId(to)).expect("present").attributes[slot]
                .for_each_ref(&mut |id| found.push(id.0));
            assert_eq!(found, expected, "{token}: #{to}");
        }
        assert_valid(token, &model, schema);
        let typed = token != "IFC4X3_ADD2";
        for (to, member, what) in [
            (2, 6, "a second length unit"),
            (2, 40, "no unit"),
            (50, 40, "no layered item"),
            (60, 30, "the group itself"),
            (60, 40, "no group, as RelatedObjectsType says"),
            (40, 31, "no assignment"),
            (2, 999, "missing"),
        ] {
            if (to, member) == (60, 40) && !typed {
                continue;
            }
            let _ = refused(&mut model, schema, add(to, &[member]));
            assert_valid(what, &model, schema);
        }
    }
}

#[test]
fn a_survey_point_is_an_annotation_where_it_was_measured() {
    for token in RELEASES {
        let (mut model, schema) = model(token);
        let point = AuthorOp::SurveyPoint {
            context: EntityId(3),
            location: [512.25, 5403.5, 101.75],
            relative_to: None,
            attributes: vec![("Name".to_owned(), Value::Text("FP 12".into()))],
            owner_history: OWNER,
        };
        let id = apply(&mut model, schema, point, 7);
        assert_valid(token, &model, schema);
        let annotation = model.get(id).expect("made");
        assert!(annotation.is_type("IFCANNOTATION"));
        let marked = annotation.attributes.get(7) == Some(&Value::Enum("SURVEY".into()));
        assert_eq!(marked, token == "IFC4X3_ADD2", "{token}");
        let units = ifc::geometry::units::resolve(&model).expect("a length unit");
        let world = ifc::product_world_transform(&model, &units, id).expect("placed");
        assert_eq!(world.origin, [512.25, 5403.5, 101.75], "{token}");
    }
}

/// Handles work in every new operation: made and nested in one batch.
#[test]
fn one_batch_makes_and_nests() {
    let (mut model, schema) = model("IFC4");
    let group = |name: &str| AuthorOp::Create {
        type_name: "IfcGroup".to_owned(),
        attributes: vec![("Name".to_owned(), Value::Text(name.into()))],
    };
    let ops = [
        group("whole"),
        group("a"),
        group("b"),
        AuthorOp::Nest {
            parent: authoring_handle(0),
            parts: vec![authoring_handle(1)],
            into: None,
            owner_history: None,
            options: RelateOptions::new(),
        },
        AuthorOp::Nest {
            parent: authoring_handle(0),
            parts: vec![authoring_handle(2)],
            into: Some(authoring_handle(3)),
            owner_history: None,
            options: RelateOptions::new(),
        },
    ];
    let outcome = apply_authoring(&mut model, schema, &ops, 5).expect("applies");
    let nested = outcome.ids[3].expect("a relationship");
    assert_eq!(parts(&model, nested).len(), 2);
    assert_valid("batch", &model, schema);
}
