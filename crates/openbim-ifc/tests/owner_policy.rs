//! Owner histories an authoring batch writes when asked (#485).

#![cfg(all(
    feature = "step",
    feature = "authoring",
    feature = "properties",
    feature = "schema"
))]

use ifc::schema::{for_version, Schema, SchemaVersion};
use ifc::{
    apply_authoring, apply_authoring_with, AuthorOp, AuthoringOptions, Codec, EntityId, Model,
    OwnerHistoryOp, RelateOptions, StepCodec, Value,
};

const NOW: i64 = 1_798_070_400;

/// A storey, two walls of one history, a third with its own. `bare` is a wall
/// without a history, which IFC2X3 does not admit.
fn model(schema: &str, bare: bool) -> (Model, &'static Schema) {
    let tail = if schema == "IFC2X3" { "" } else { ",$" };
    let bare = if bare {
        format!("#23=IFCWALL('0YvctVUKr0kugbFTf53O23',$,'D',$,$,$,$,${tail});")
    } else {
        String::new()
    };
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
         FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('{schema}'));\nENDSEC;\nDATA;
#2=IFCPERSON($,'Before',$,$,$,$,$,$);
#3=IFCORGANIZATION($,'Before Ltd',$,$,$);
#4=IFCPERSONANDORGANIZATION(#2,#3,$);
#5=IFCAPPLICATION(#3,'1','Old tool','old');
#6=IFCOWNERHISTORY(#4,#5,$,.ADDED.,1000,$,$,1000);
#7=IFCOWNERHISTORY(#4,#5,$,.ADDED.,2000,$,$,2000);
#10=IFCBUILDINGSTOREY('0YvctVUKr0kugbFTf53O10',#6,'S',$,$,$,$,$,.ELEMENT.,$);
#20=IFCWALL('0YvctVUKr0kugbFTf53O20',#6,'A',$,$,$,$,${tail});
#21=IFCWALL('0YvctVUKr0kugbFTf53O21',#6,'B',$,$,$,$,${tail});
#22=IFCWALL('0YvctVUKr0kugbFTf53O22',#7,'C',$,$,$,$,${tail});
{bare}
ENDSEC;\nEND-ISO-10303-21;\n"
    );
    let model = StepCodec.read_bytes(text.as_bytes()).expect("parses");
    let release = SchemaVersion::from_header_token(schema).expect("known");
    (model, for_version(release).expect("bundled"))
}

fn options() -> AuthoringOptions {
    let mut owner = OwnerHistoryOp::new("Us", "New tool", "2", "new", NOW);
    owner.family_name = Some("Now".into());
    AuthoringOptions::default().with_owner(owner)
}

fn rename(entity: u64) -> AuthorOp {
    AuthorOp::Edit {
        entity: EntityId(entity),
        attributes: vec![("Description".into(), Value::Text("seen".into()))],
    }
}

/// `(history, change action, created, modified, owner's family name,
/// modifier's family name)`.
type Read = (EntityId, String, i64, Option<i64>, String, Option<String>);

fn history(model: &Model, root: EntityId) -> Read {
    let id = model.get(root).expect("held").attributes[1]
        .as_ref_id()
        .expect("a history");
    let slots = &model.get(id).expect("held").attributes;
    let family = |value: &Value| {
        let user = model.get(value.as_ref_id()?)?;
        let person = model.get(user.attributes[0].as_ref_id()?)?;
        person.text(1).map(str::to_owned)
    };
    let integer = |value: &Value| match value {
        Value::Integer(value) => Some(*value),
        _ => None,
    };
    let Value::Enum(action) = &slots[3] else {
        panic!("a change action: {slots:?}")
    };
    (
        id,
        action.to_string(),
        integer(&slots[7]).expect("a creation date"),
        integer(&slots[4]),
        family(&slots[0]).expect("an owner"),
        family(&slots[5]),
    )
}

#[test]
fn created_and_changed_roots_say_who_and_when() {
    for schema in ["IFC2X3", "IFC4", "IFC4X3_ADD2"] {
        let (mut model, tables) = model(schema, false);
        let ops = [
            AuthorOp::Create {
                type_name: "IfcColumn".into(),
                attributes: vec![],
            },
            AuthorOp::Contain {
                structure: EntityId(10),
                elements: vec![EntityId(20), EntityId(ifc::HANDLE_BASE)],
                owner_history: None,
                options: RelateOptions::new(),
            },
            rename(20),
            rename(22),
        ];
        let outcome =
            apply_authoring_with(&mut model, tables, &ops, 7, &options()).expect("applies");
        assert!(model.dangling_references().is_empty(), "{schema}");
        let column = outcome.ids[0].expect("created");
        let contained = outcome.ids[1].expect("created");
        let added = history(&model, column);
        assert_eq!(added.1, "ADDED", "{schema}");
        assert_eq!((added.2, added.3), (NOW, Some(NOW)));
        assert_eq!(added.4, "Now");
        assert_eq!(history(&model, contained), added, "one for the batch");

        // The wall that shared its history got its own; the others keep it.
        let edited = history(&model, EntityId(20));
        assert_eq!(edited.1, "MODIFIED", "{schema}");
        assert_eq!((edited.2, edited.3), (1000, Some(NOW)));
        assert_eq!(
            (edited.4.as_str(), edited.5.as_deref()),
            ("Before", Some("Now"))
        );
        for untouched in [10, 21] {
            let kept = history(&model, EntityId(untouched));
            assert_eq!(kept.0, EntityId(6));
            assert_eq!((kept.1.as_str(), kept.3), ("ADDED", Some(1000)));
        }
        // The one alone with its history keeps the record.
        let alone = history(&model, EntityId(22));
        assert_eq!(alone.0, EntityId(7), "{schema}");
        assert_eq!(
            (alone.1.as_str(), alone.2, alone.3),
            ("MODIFIED", 2000, Some(NOW))
        );
    }
}

#[test]
fn a_root_without_a_history_gets_one_when_it_changes() {
    let (mut model, tables) = model("IFC4", true);
    apply_authoring_with(&mut model, tables, &[rename(23)], 7, &options()).expect("applies");
    let edited = history(&model, EntityId(23));
    assert_eq!(
        (edited.1.as_str(), edited.2, edited.3),
        ("MODIFIED", NOW, Some(NOW))
    );
    assert_eq!(edited.4, "Now");
    assert_eq!(model.ids_of_type("IFCOWNERHISTORY").len(), 3, "no spare");
}

#[test]
fn what_an_operation_states_is_left_and_nothing_is_written_unasked() {
    let (mut stated, tables) = model("IFC4", false);
    let ops = [
        AuthorOp::Create {
            type_name: "IfcColumn".into(),
            attributes: vec![("OwnerHistory".into(), Value::Ref(EntityId(7)))],
        },
        AuthorOp::Edit {
            entity: EntityId(20),
            attributes: vec![("OwnerHistory".into(), Value::Ref(EntityId(7)))],
        },
    ];
    let outcome = apply_authoring_with(&mut stated, tables, &ops, 7, &options()).expect("applies");
    for root in [outcome.ids[0].expect("created"), EntityId(20)] {
        assert_eq!(history(&stated, root).0, EntityId(7));
    }
    assert_eq!(stated.ids_of_type("IFCOWNERHISTORY").len(), 2);

    let (mut plain, tables) = model("IFC4", false);
    apply_authoring(&mut plain, tables, &[rename(20)], 7).expect("applies");
    assert_eq!(history(&plain, EntityId(20)).1, "ADDED");
    let (mut old, tables) = model("IFC2X3", false);
    let column = AuthorOp::Create {
        type_name: "IfcColumn".into(),
        attributes: vec![],
    };
    apply_authoring(&mut old, tables, &[column], 7).expect_err("IFC2X3 requires one");
}
