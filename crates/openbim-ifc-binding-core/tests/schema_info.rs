//! Schema facts by type name and the entities one needs (#491).

use openbim_ifc_binding_core::IfcModel;

fn model(release: &str) -> IfcModel {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('','',(''),(''),'','','');\n\
FILE_SCHEMA(('{release}'));\nENDSEC;\nDATA;\n#1=IFCLOCALPLACEMENT(#2,#3);\n#2=IFCLOCALPLACEMENT($,#3);\n\
#3=IFCAXIS2PLACEMENT3D(#4,$,$);\n#4=IFCCARTESIANPOINT((0.,0.,0.));\n#5=IFCLOCALPLACEMENT(#9,#3);\nENDSEC;\nEND-ISO-10303-21;\n"
    );
    IfcModel::parse(text.as_bytes()).expect("parses")
}

#[cfg(feature = "ifc4")]
#[test]
fn an_entity_type_has_its_place_and_attributes() {
    let model = model("IFC4");
    let wall = model.entity_info("IFCWALL").expect("an entity");
    assert_eq!((&*wall.name, wall.is_abstract), ("IfcWall", false));
    assert_eq!(wall.supertypes[..2], ["IfcBuildingElement", "IfcElement"]);
    assert_eq!(wall.supertypes.last().map(String::as_str), Some("IfcRoot"));
    assert_eq!(
        wall.subtypes,
        ["IfcWallElementedCase", "IfcWallStandardCase"]
    );
    let names: Vec<&str> = wall.attributes.iter().map(|a| &*a.name).collect();
    assert_eq!((names[0], names[8]), ("GlobalId", "PredefinedType"));
    assert!(wall
        .inverse_attributes
        .iter()
        .any(|a| a.name == "HasOpenings"));
    assert!(model.entity_info("IfcRoot").expect("an entity").is_abstract);
}

#[cfg(all(feature = "ifc4", feature = "ifc2x3"))]
#[test]
fn the_answer_is_the_declared_releases() {
    let attributes = |release| {
        model(release)
            .entity_info("IfcWall")
            .expect("one")
            .attributes
            .len()
    };
    assert_eq!((attributes("IFC2X3"), attributes("IFC4")), (8, 9));
}

#[cfg(feature = "ifc4")]
#[test]
fn a_type_is_an_enumeration_a_select_or_a_defined_type() {
    let model = model("IFC4");
    let side = model.type_info("ifcsurfaceside").expect("a type");
    assert_eq!(
        (&*side.name, &*side.kind),
        ("IfcSurfaceSide", "ENUMERATION")
    );
    assert_eq!(side.items, ["POSITIVE", "NEGATIVE", "BOTH"]);
    let select = model.type_info("IfcLayeredItem").expect("a type");
    assert_eq!(select.kind, "SELECT");
    assert_eq!(select.items, ["IfcRepresentation", "IfcRepresentationItem"]);
    let positive = model.type_info("IfcPositiveLengthMeasure").expect("a type");
    assert_eq!(positive.definition.as_deref(), Some("IfcLengthMeasure"));
    assert!(positive.items.is_empty());
}

#[cfg(feature = "ifc4")]
#[test]
fn a_name_the_release_lacks_is_refused() {
    let ifc4 = model("IFC4");
    for name in ["IfcWal", "IfcSurfaceSide", ""] {
        assert_eq!(ifc4.entity_info(name).unwrap_err().code(), "invalid-value");
    }
    assert_eq!(
        ifc4.type_info("IfcWall").unwrap_err().code(),
        "invalid-value"
    );
    let unknown = model("IFC9").entity_info("IfcWall").unwrap_err();
    assert_eq!(unknown.code(), "unsupported-schema");
}

#[test]
fn references_are_followed_nearest_first() {
    let model = model("IFC4");
    assert_eq!(
        model.referenced_entities(1, None).expect("follows"),
        [2, 3, 4]
    );
    assert_eq!(
        model.referenced_entities(1, Some(1)).expect("follows"),
        [2, 3]
    );
    assert_eq!(model.referenced_entities(4, None).expect("follows"), [0; 0]);
    assert_eq!(
        model.referenced_entities(1, Some(0)).expect("follows"),
        [0; 0]
    );
    assert_eq!(
        model.referenced_entities(5, None).unwrap_err().code(),
        "missing-reference"
    );
    assert_eq!(
        model.referenced_entities(7, None).unwrap_err().code(),
        "missing-entity"
    );
}
