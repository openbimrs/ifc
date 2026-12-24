//! Construction resources and inventories (#491) over
//! `synthetic-resources/resources_ifc4.ifc`, and what IFC2X3 has instead.

use openbim_ifc_binding_core::IfcModel;

fn fixture() -> IfcModel {
    let path = "/../../test/fixtures/synthetic-resources/resources_ifc4.ifc";
    let path = format!("{}{path}", env!("CARGO_MANIFEST_DIR"));
    IfcModel::open(std::path::Path::new(&path)).expect("fixture reads")
}

#[cfg(not(feature = "resources"))]
#[test]
fn resources_refuse_without_the_feature() {
    let model = fixture();
    assert_eq!(model.resources().unwrap_err().code(), "feature-disabled");
    assert_eq!(model.inventories().unwrap_err().code(), "feature-disabled");
}

#[cfg(all(feature = "resources", feature = "ifc4"))]
mod read {
    use openbim_ifc_binding_core::value::Tagged;

    use super::*;

    fn file(schema: &str, records: &str) -> IfcModel {
        let text = format!(
            "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA({schema});\nENDSEC;\nDATA;\n\
{records}\nENDSEC;\nEND-ISO-10303-21;\n"
        );
        IfcModel::parse(text.as_bytes()).expect("parses")
    }

    #[test]
    fn a_crew_nests_its_members_and_is_assigned_to_its_task() {
        let resources = fixture().resources().expect("reads");
        let [crew, mason, mixer] = &resources[..] else {
            panic!("three resources");
        };
        assert_eq!(
            (&*crew.type_name, &crew.children[..]),
            ("IFCCREWRESOURCE", &[22, 21][..])
        );
        assert_eq!((crew.parent, &crew.objects[..]), (None, &[10][..]));
        assert_eq!((mason.parent, mixer.parent), (Some(20), Some(20)));
        assert_eq!(mason.predefined_type.as_deref(), Some("MASONRY"));
        assert_eq!(
            (&mason.base_costs[..], mason.base_quantity),
            (&[31][..], Some(32))
        );
        let usage = mason.usage.as_ref().expect("a usage");
        assert_eq!((usage.id, usage.schedule_usage), (30, Some(2.0)));
        assert_eq!(usage.schedule_work.as_deref(), Some("PT64H"));
        assert_eq!(
            (usage.is_over_allocated, usage.completion),
            (Some(false), Some(0.25))
        );
        assert!(mixer.usage.is_none() && mixer.objects.is_empty());
        assert_eq!((&crew.resource_group, crew.usage_ratio), (&None, None));
    }

    #[test]
    fn an_inventory_lists_its_items() {
        let inventories = fixture().inventories().expect("reads");
        let [furniture] = &inventories[..] else {
            panic!("one inventory");
        };
        assert_eq!(
            furniture.predefined_type.as_deref(),
            Some("FURNITUREINVENTORY")
        );
        assert_eq!(
            (furniture.jurisdiction, &furniture.responsible_persons[..]),
            (Some(8), &[7][..])
        );
        assert_eq!(
            furniture.last_update_date,
            Some(Tagged::Text("2027-02-01".into()))
        );
        assert_eq!(
            (furniture.current_value, furniture.original_value),
            (Some(41), None)
        );
        assert_eq!(furniture.items, [11]);
    }

    #[test]
    fn a_record_that_does_not_fit_and_an_unread_release_are_refused() {
        let code = |model: &IfcModel| model.resources().err().map(|error| error.code());
        assert_eq!(code(&file("('IFC4X1')", "")), Some("unsupported-schema"));
        assert_eq!(
            code(&file("('IFC4','IFC4')", "")),
            Some("unsupported-schema")
        );
        assert_eq!(code(&file("('IFC4')", "")), None);
        let labour = |time: &str| {
            file(
                "('IFC4')",
                &format!(
                    "#1=IFCLABORRESOURCE('3Resou0000000000000001',$,'L',$,$,$,$,{time},$,$,$);"
                ),
            )
        };
        assert_eq!(code(&labour("$")), None);
        assert_eq!(code(&labour("#9")), Some("missing-reference"));
        assert_eq!(code(&labour("'soon'")), Some("invalid-model"));
    }

    #[cfg(feature = "ifc2x3")]
    #[test]
    fn ifc2x3_keeps_its_own_attributes() {
        let model = file(
            "('IFC2X3')",
            "#1=IFCPERSON($,'P',$,$,$,$,$,$);\n#2=IFCORGANIZATION($,'O',$,$,$);\n\
#3=IFCPERSONANDORGANIZATION(#1,#2,$);\n#4=IFCAPPLICATION(#2,'1','A','A');\n\
#5=IFCOWNERHISTORY(#3,#4,$,.ADDED.,$,$,$,0);\n#6=IFCCALENDARDATE(1,2,2027);\n\
#7=IFCLABORRESOURCE('3Resou0000000000000007',#5,'L',$,$,'L-1','G',.OCCUPIED.,$,'Bricks');\n\
#8=IFCCONSTRUCTIONMATERIALRESOURCE('3Resou0000000000000008',#5,'M',$,$,'M-1',$,$,$,(#2),0.5);\n\
#9=IFCINVENTORY('3Resou0000000000000009',#5,'I',$,$,.ASSETINVENTORY.,#2,(#1),#6,$,$);",
        );
        let resources = model.resources().expect("reads");
        let (labour, material) = (&resources[0], &resources[1]);
        assert_eq!(labour.identification.as_deref(), Some("L-1"));
        assert_eq!(labour.resource_consumption.as_deref(), Some("OCCUPIED"));
        assert_eq!(labour.skill_set.as_deref(), Some("Bricks"));
        assert!(labour.usage.is_none() && labour.suppliers.is_empty());
        assert_eq!(
            (&material.suppliers[..], material.usage_ratio),
            (&[2][..], Some(0.5))
        );
        let inventory = &model.inventories().expect("reads")[0];
        assert_eq!(inventory.last_update_date, Some(Tagged::Ref(6)));
    }
}
