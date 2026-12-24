//! Bundled-schema `IfcConstructionResource` slot contract checks.
#![cfg(all(feature = "ifc2x3", feature = "ifc4", feature = "ifc4x3"))]

mod support;

use ifc_resource::{ResourceError, ResourceView};
use ifc_schema::{ifc4, ifc4x3};

use support::model;

#[test]
fn bundled_ifc4_slots_match_the_normative_resource_contract() {
    let schema = ifc4();
    assert_eq!(
        schema.attribute_names("IfcConstructionResource"),
        [
            "GlobalId",
            "OwnerHistory",
            "Name",
            "Description",
            "ObjectType",
            "Identification",
            "LongDescription",
            "Usage",
            "BaseCosts",
            "BaseQuantity",
        ]
    );
    assert_eq!(
        schema.attribute_names("IfcRelAssignsToResource"),
        [
            "GlobalId",
            "OwnerHistory",
            "Name",
            "Description",
            "RelatedObjects",
            "RelatedObjectsType",
            "RelatingResource",
        ]
    );
    assert_eq!(
        schema.attribute_names("IfcRelNests"),
        [
            "GlobalId",
            "OwnerHistory",
            "Name",
            "Description",
            "RelatingObject",
            "RelatedObjects",
        ]
    );
}

#[test]
fn view_selects_only_the_proven_ifc4_schema() {
    let missing = ifc_model::Model::new();
    assert!(matches!(
        ResourceView::for_model(&missing),
        Err(ResourceError::MissingSchema)
    ));

    let mut ambiguous = model("IFC4");
    ambiguous.header_mut().schema.push("IFC4".into());
    assert!(matches!(
        ResourceView::for_model(&ambiguous),
        Err(ResourceError::AmbiguousSchema { .. })
    ));

    for token in ["IFC5", "IFC4X1"] {
        let unsupported = model(token);
        assert!(matches!(
            ResourceView::for_model(&unsupported),
            Err(ResourceError::UnsupportedSchema { .. })
        ));
    }

    let mismatched = model("IFC4X3_ADD2");
    assert!(matches!(
        ResourceView::new(&mismatched, ifc4()),
        Err(ResourceError::UnsupportedSchema { .. })
    ));

    ResourceView::for_model(&model("IFC2X3")).expect("IFC2X3 TC1 is read (#237)");
    ResourceView::for_model(&model("IFC4")).expect("IFC4 ADD2 TC1 is supported");
    ResourceView::for_model(&model("IFC4X3_ADD2")).expect("IFC4X3 ADD2 is supported");
}

#[test]
fn bundled_ifc4x3_slots_match_the_ifc4_resource_contract() {
    let schema = ifc4x3();
    assert_eq!(
        schema.attribute_names("IfcConstructionResource"),
        ifc4().attribute_names("IfcConstructionResource"),
    );
    assert_eq!(
        schema.attribute_names("IfcActorRole"),
        ifc4().attribute_names("IfcActorRole"),
    );
    assert_eq!(
        schema.attribute_names("IfcInventory"),
        ifc4().attribute_names("IfcInventory"),
    );
}
