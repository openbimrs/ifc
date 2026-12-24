//! `reassign_class` (#637) and `remove_relationship` (#721) in the tape form
//! every host converts to, and their refusal codes. The facade's suites check
//! the operations themselves.

#![cfg(all(feature = "author", feature = "ifc4"))]

mod support;

use openbim_ifc_binding_core::value::Tagged;
use openbim_ifc_binding_core::IfcModel;
use support::{attributes, code, op, text, token};

/// The `cascade_ifc4.ifc` fixture: a contained, voided wall whose opening is
/// filled.
fn fixture() -> IfcModel {
    let path = format!(
        "{}/../../test/fixtures/synthetic-relations/cascade_ifc4.ifc",
        env!("CARGO_MANIFEST_DIR")
    );
    IfcModel::open(std::path::Path::new(&path)).expect("fixture reads")
}

fn one(model: &IfcModel, type_name: &str) -> u64 {
    model.ids_of_type(type_name)[0]
}

fn reassign(entity: u64, to: &str, flags: &[&'static str]) -> openbim_ifc_binding_core::AuthorOp {
    let mut fields = vec![
        ("entity", Tagged::Ref(entity)),
        ("type", text(to)),
        // The wall's own SOLIDWALL is a member of no other class's type.
        (
            "attributes",
            attributes(&[("PredefinedType", token("NOTDEFINED"))]),
        ),
    ];
    fields.extend(flags.iter().map(|flag| (*flag, Tagged::Bool(true))));
    op("REASSIGN_CLASS", &fields)
}

/// The wall is typed by an `IfcWallType`, which no proxy takes: refused, until
/// the options give the typing up.
#[test]
fn an_element_keeps_its_id_in_its_new_class() {
    let mut model = fixture();
    let wall = one(&model, "IFCWALL");
    let guid = model.attribute(wall, 0).expect("a GlobalId");
    let before = model.len();
    let to = "IfcBuildingElementProxy";
    assert_eq!(
        code(model.author(vec![reassign(wall, to, &[])])),
        "invalid-model"
    );
    assert_eq!(
        code(model.author(vec![reassign(wall, "IfcNoSuchClass", &[])])),
        "unsupported-schema"
    );
    assert_eq!(model.len(), before, "nothing is written");

    let result = model
        .author(vec![reassign(wall, to, &["remove_relationships"])])
        .expect("reassigns");
    assert_eq!(result.ids, [Some(wall)]);
    assert_eq!(model.ids_of_type("IFCBUILDINGELEMENTPROXY"), [wall]);
    assert_eq!(model.attribute(wall, 0).expect("kept"), guid);
    assert!(!model.openings_of(wall).expect("still voided").is_empty());
}

#[test]
fn a_relationship_goes_and_its_ends_stay() {
    let mut model = fixture();
    let rel = one(&model, "IFCRELFILLSELEMENT");
    let (walls, openings) = (
        model.ids_of_type("IFCWALL"),
        model.ids_of_type("IFCOPENINGELEMENT"),
    );
    let remove = |id| op("REMOVE_RELATIONSHIP", &[("relationship", Tagged::Ref(id))]);
    let result = model.author(vec![remove(rel)]).expect("removes");
    assert_eq!(result.ids, [None]);
    assert_eq!(result.removed, [rel]);
    assert_eq!(model.ids_of_type("IFCWALL"), walls);
    assert_eq!(model.ids_of_type("IFCOPENINGELEMENT"), openings);
    assert_eq!(
        code(model.author(vec![remove(walls[0])])),
        "wrong-entity-type"
    );
}
