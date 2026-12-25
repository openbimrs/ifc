//! What a removal report says of an entity many others use (#743).

#![cfg(all(
    feature = "step",
    feature = "author",
    feature = "ifc2x3",
    feature = "ifc4",
    feature = "ifc4x3"
))]

use ifc::{
    apply_authoring, AuthorOp, Codec, Entity, EntityId, KeepReason, KeptEntity, Model,
    RemoveProductOptions, SchemaVersion, StepCodec, Value,
};

const FIXTURES: [(&str, SchemaVersion); 3] = [
    ("cascade_ifc2x3.ifc", SchemaVersion::Ifc2x3),
    ("cascade_ifc4.ifc", SchemaVersion::Ifc4),
    ("cascade_ifc4x3.ifc", SchemaVersion::Ifc4x3),
];

fn read(name: &str) -> Model {
    let path = format!(
        "{}/../../test/fixtures/synthetic-relations/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    StepCodec
        .read_path(std::path::Path::new(&path))
        .unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn remove_product(product: u64, options: RemoveProductOptions) -> AuthorOp {
    AuthorOp::RemoveProduct {
        product: EntityId(product),
        options,
    }
}

fn refs(model: &Model, id: u64, slot: usize) -> Vec<u64> {
    let mut found = Vec::new();
    model.get(EntityId(id)).expect("present").attributes[slot]
        .for_each_ref(&mut |target| found.push(target.0));
    found
}

/// Many walls on one placement, removed one by one in a batch that also adds
/// and rewrites users: each report counts those left then and lists the first
/// (#743). In debug builds the planner checks every count against a scan.
#[test]
fn a_report_counts_every_user_and_lists_the_first() {
    for (name, version) in FIXTURES {
        let mut model = read(name);
        let schema = ifc::schema::for_version(version).expect("bundled");
        let place = |model: &mut Model, parent: u64, relative: u64| {
            model.push(Entity::new(
                "IFCLOCALPLACEMENT",
                vec![Value::Ref(EntityId(parent)), Value::Ref(EntityId(relative))],
            ))
        };
        // Wall B's placement, cloned with its wall: every wall uses its parent.
        let wall = model.get(EntityId(40)).expect("Wall B").clone();
        let placement = refs(&model, 40, 5)[0];
        let parent = refs(&model, placement, 0)[0];
        let relative = refs(&model, placement, 1)[0];
        let count = |model: &Model| {
            model
                .iter()
                .filter(|(_, entity)| {
                    entity.attributes.iter().any(|value| {
                        let mut found = false;
                        value.for_each_ref(&mut |target| found |= target.0 == relative);
                        found
                    })
                })
                .count()
        };
        let walls: Vec<EntityId> = (0..100)
            .map(|index| {
                let own = place(&mut model, parent, relative);
                let mut wall = wall.clone();
                wall.attributes[0] = Value::Text(format!("0YvctVUKr0kugbFTf5W{index:03}").into());
                wall.attributes[5] = Value::Ref(own);
                wall.attributes[6] = Value::Null;
                model.push(wall)
            })
            .collect();
        let before = count(&model);
        assert!(before > 100, "{name}");

        let mut ops: Vec<AuthorOp> = walls[..50]
            .iter()
            .map(|wall| remove_product(wall.0, RemoveProductOptions::new()))
            .collect();
        // Halfway, one more placement uses it and one lets go of it.
        ops.insert(
            20,
            AuthorOp::Create {
                type_name: "IfcLocalPlacement".to_owned(),
                attributes: vec![(
                    "RelativePlacement".to_owned(),
                    Value::Ref(EntityId(relative)),
                )],
            },
        );
        let last = refs(&model, walls[99].0, 5)[0];
        ops.insert(
            30,
            AuthorOp::Edit {
                entity: EntityId(last),
                attributes: vec![(
                    "RelativePlacement".to_owned(),
                    Value::Ref(EntityId(refs(&model, 21, 1)[0])),
                )],
            },
        );
        let reports = apply_authoring(&mut model, schema, &ops, 743)
            .expect("applies")
            .reports;
        let mut expected = before;
        for (index, report) in reports.iter().enumerate() {
            match index {
                20 => expected += 1,
                30 => expected -= 1,
                _ => {
                    expected -= 1;
                    let report = report.as_ref().expect("a removal");
                    let shared = report
                        .kept
                        .iter()
                        .find(|kept| kept.id.0 == relative)
                        .expect("still used");
                    assert_eq!(shared.reason, KeepReason::Shared);
                    assert_eq!(shared.user_count, expected, "{name}: {index}");
                    assert_eq!(shared.users.len(), KeptEntity::MAX_USERS);
                    assert!(shared.users.is_sorted());
                }
            }
        }
        assert_eq!(count(&model), expected, "{name}");
    }
}
