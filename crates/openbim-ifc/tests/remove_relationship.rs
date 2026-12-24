//! Removing a relationship with the resources only it uses (#721).
//!
//! `test/fixtures/synthetic-surfaces/synthetic_space_boundary_face_surface.ifc`
//! holds two space boundaries of space #13: #38 with wall #14 and connection
//! geometry #37, #47 with slab #15 and #46. They share points #20 and #21 and
//! direction #30.

#![cfg(all(
    feature = "step",
    feature = "author",
    feature = "ifc2x3",
    feature = "ifc4",
    feature = "ifc4x3"
))]

use ifc::{
    apply_authoring, AuthorOp, AuthoringFailure, AuthoringOutcome, Codec, EntityId, History,
    KeepReason, Model, RemovalReport, Schema, SchemaVersion, StepCodec, Value,
};

const BOUNDARY: EntityId = EntityId(38);

fn read(name: &str) -> Model {
    let path = format!("{}/../../test/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    StepCodec
        .read_path(std::path::Path::new(&path))
        .unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn boundaries() -> Model {
    read("synthetic-surfaces/synthetic_space_boundary_face_surface.ifc")
}

fn ifc4() -> &'static Schema {
    ifc::schema::for_version(SchemaVersion::Ifc4).expect("bundled")
}

fn remove(relationship: u64) -> AuthorOp {
    AuthorOp::RemoveRelationship {
        relationship: EntityId(relationship),
    }
}

fn apply(model: &mut Model, schema: &Schema, ops: &[AuthorOp]) -> AuthoringOutcome {
    apply_authoring(model, schema, ops, 721).expect("applies")
}

fn report(outcome: AuthoringOutcome) -> RemovalReport {
    outcome
        .reports
        .into_iter()
        .flatten()
        .next_back()
        .expect("a report")
}

fn removed(report: &RemovalReport) -> Vec<u64> {
    report.removed.iter().map(|entity| entity.id.0).collect()
}

fn written(model: &Model) -> Vec<u8> {
    let mut bytes = Vec::new();
    StepCodec.write(model, &mut bytes).expect("writes");
    bytes
}

/// Resource entities nothing references.
fn orphans(model: &Model, schema: &Schema) -> Vec<u64> {
    let mut used = std::collections::BTreeSet::new();
    for (_, entity) in model.iter() {
        for value in &entity.attributes {
            value.for_each_ref(&mut |id| {
                used.insert(id);
            });
        }
    }
    model
        .iter()
        .filter(|(id, entity)| !used.contains(id) && !schema.is_a(&entity.type_name, "IfcRoot"))
        .map(|(id, _)| id.0)
        .collect()
}

#[test]
fn a_space_boundary_goes_with_its_connection_geometry() {
    let mut model = boundaries();
    assert!(orphans(&model, ifc4()).is_empty());
    let report = report(apply(&mut model, ifc4(), &[remove(38)]));
    assert_eq!(removed(&report), [22, 23, 31, 32, 33, 34, 35, 36, 37, 38]);
    assert!(orphans(&model, ifc4()).is_empty());
    assert!(model.dangling_references().is_empty());

    // What the other boundary uses stays, and so do the related objects.
    for (id, reason) in [
        (20, KeepReason::Shared),
        (21, KeepReason::Shared),
        (30, KeepReason::Shared),
        (13, KeepReason::RelatedObject),
        (14, KeepReason::RelatedObject),
    ] {
        let kept = report.kept.iter().find(|kept| kept.id.0 == id);
        assert_eq!(kept.map(|kept| kept.reason), Some(reason), "#{id}");
        assert!(model.get(EntityId(id)).is_some());
    }
    assert!(report.detached.is_empty());

    // The second one frees what the two shared.
    let mut both = boundaries();
    apply(&mut both, ifc4(), &[remove(38), remove(47)]);
    assert!(both.get(EntityId(21)).is_none());
    assert!(both.get(EntityId(20)).is_none());
    assert!(orphans(&both, ifc4()).is_empty());
}

#[test]
fn unrelated_unused_data_is_left_alone() {
    let mut model = boundaries();
    let unused = apply(
        &mut model,
        ifc4(),
        &[AuthorOp::Create {
            type_name: "IfcCartesianPoint".to_owned(),
            attributes: vec![(
                "Coordinates".to_owned(),
                Value::List(vec![Value::Real(7.0), Value::Real(8.0)]),
            )],
        }],
    )
    .ids[0]
        .expect("a point");
    apply(&mut model, ifc4(), &[remove(38)]);
    assert!(model.get(unused).is_some());
}

#[test]
fn undo_restores_the_bytes() {
    let mut model = boundaries();
    let before = written(&model);
    let mut history = History::new(1);
    history.track(&mut model, |model| apply(model, ifc4(), &[remove(38)]));
    assert_ne!(written(&model), before);
    history.undo(&mut model).expect("undoes");
    assert_eq!(
        String::from_utf8(written(&model)),
        String::from_utf8(before)
    );
}

/// Second level boundaries name each other and their parent in optional
/// attributes: the survivors lose the reference, not their existence.
#[test]
fn boundaries_that_name_a_removed_one_stay() {
    let text = String::from_utf8(written(&boundaries())).expect("text");
    let boundary = |id: u64, guid: &str, parent: &str, other: &str| {
        format!(
            "#{id}=IFCRELSPACEBOUNDARY2NDLEVEL('{guid}',$,'2ndLevel',$,#13,#14,$,.PHYSICAL.,.INTERNAL.,{parent},{other});\n"
        )
    };
    let data = [
        boundary(50, "1aaaaaaaaaaaaaaaaaaaa1", "$", "$"),
        boundary(51, "1aaaaaaaaaaaaaaaaaaaa2", "#50", "#52"),
        boundary(52, "1aaaaaaaaaaaaaaaaaaaa3", "#50", "#51"),
    ]
    .concat();
    let at = text.rfind("ENDSEC;").expect("a data section");
    let text = format!("{}{data}{}", &text[..at], &text[at..]);
    let mut model = StepCodec.read_bytes(text.as_bytes()).expect("reads");

    let pair = report(apply(&mut model, ifc4(), &[remove(51)]));
    assert_eq!(removed(&pair), [51]);
    assert_eq!(pair.detached, [EntityId(52)]);
    let kept = &model.get(EntityId(52)).expect("stays").attributes;
    assert_eq!(kept[9], Value::Ref(EntityId(50)));
    assert_eq!(kept[10], Value::Null);

    let parent = report(apply(&mut model, ifc4(), &[remove(50)]));
    assert_eq!(removed(&parent), [50]);
    assert_eq!(parent.detached, [EntityId(52)]);
    assert_eq!(
        model.get(EntityId(52)).expect("stays").attributes[9],
        Value::Null
    );
}

/// The cascade fixture's wall A has its own property set #64 (#65); the set
/// #61 it shares with wall B stays with both.
#[test]
fn a_property_set_goes_only_with_its_last_relationship() {
    for (name, version) in [
        ("cascade_ifc2x3.ifc", SchemaVersion::Ifc2x3),
        ("cascade_ifc4.ifc", SchemaVersion::Ifc4),
        ("cascade_ifc4x3.ifc", SchemaVersion::Ifc4x3),
    ] {
        let mut model = read(&format!("synthetic-relations/{name}"));
        let schema = ifc::schema::for_version(version).expect("bundled");
        let own = model
            .iter()
            .find(|(_, entity)| {
                entity.is_type("IFCRELDEFINESBYPROPERTIES")
                    && entity.attributes[5] == Value::Ref(EntityId(64))
            })
            .map(|(id, _)| id)
            .expect("the relationship");
        let report = report(apply(&mut model, schema, &[remove(own.0)]));
        let gone = removed(&report);
        assert!(gone.contains(&64) && gone.contains(&65), "{name}: {gone:?}");
        assert_eq!(gone.len(), 3, "{name}: {gone:?}");
        assert!(model.get(EntityId(20)).is_some(), "{name}: the wall stays");
        assert!(model.dangling_references().is_empty(), "{name}");
    }
}

#[test]
fn only_relationships_are_removed_this_way() {
    let mut model = boundaries();
    for (id, missing) in [(14, false), (37, false), (9999, true)] {
        let before = model.revision();
        let error = apply_authoring(&mut model, ifc4(), &[remove(id)], 721).expect_err("refused");
        match *error.failure {
            AuthoringFailure::MissingEntity(entity) => assert!(missing && entity.0 == id),
            AuthoringFailure::NotA { expected, .. } => {
                assert!(!missing);
                assert_eq!(expected, "IfcRelationship");
            }
            other => panic!("#{id}: {other:?}"),
        }
        assert_eq!(model.revision(), before);
    }
    assert!(model.get(BOUNDARY).is_some());
}

/// An opening voids exactly one element (`IfcFeatureElementSubtraction.
/// VoidsElements`), so neither the wall it voids nor the relationship goes
/// while it stays (#671).
#[test]
fn a_removal_that_strands_an_opening_is_refused() {
    for (name, version) in [
        ("cascade_ifc2x3.ifc", SchemaVersion::Ifc2x3),
        ("cascade_ifc4.ifc", SchemaVersion::Ifc4),
        ("cascade_ifc4x3.ifc", SchemaVersion::Ifc4x3),
    ] {
        let mut model = read(&format!("synthetic-relations/{name}"));
        let schema = ifc::schema::for_version(version).expect("bundled");
        let wall = AuthorOp::Remove {
            entity: EntityId(20),
        };
        let first = |entity| AuthorOp::Remove {
            entity: EntityId(entity),
        };
        for op in [wall.clone(), remove(91)] {
            let before = model.revision();
            let error = apply_authoring(&mut model, schema, &[op], 671).expect_err("refused");
            assert!(
                matches!(
                    *error.failure,
                    AuthoringFailure::RelationshipRequired { lower: 1, .. }
                ),
                "{name}: {error}"
            );
            assert_eq!(model.revision(), before);
        }
        let error = apply_authoring(&mut model, schema, &[remove(91)], 671).expect_err("refused");
        let AuthoringFailure::RelationshipRequired {
            relationship,
            entity,
            inverse,
            ..
        } = *error.failure
        else {
            panic!("{name}");
        };
        assert_eq!((relationship, entity), (EntityId(91), EntityId(81)));
        assert_eq!(inverse, "VoidsElements", "{name}");
        // The openings first, and from IFC4 on the wall's own layer set usage
        // (`IfcMaterialUsageDefinition.AssociatedTo` holds at least one): then
        // nothing is stranded.
        apply(&mut model, schema, &[first(81), first(92), first(73), wall]);
        assert!(model.get(EntityId(20)).is_none(), "{name}");
        assert!(model.dangling_references().is_empty(), "{name}");
    }
}
