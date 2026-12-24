//! Approvals, constraints and controls (#491) over
//! `synthetic-governance/governance_ifc4.ifc`, and what IFC2X3 has instead.

use openbim_ifc_binding_core::IfcModel;

fn fixture() -> IfcModel {
    let path = "/../../test/fixtures/synthetic-governance/governance_ifc4.ifc";
    let path = format!("{}{path}", env!("CARGO_MANIFEST_DIR"));
    IfcModel::open(std::path::Path::new(&path)).expect("fixture reads")
}

#[cfg(not(feature = "governance"))]
#[test]
fn governance_refuses_without_the_feature() {
    let model = fixture();
    let refused = [
        model.approvals().map(drop),
        model.constraints().map(drop),
        model.controls().map(drop),
    ];
    for refused in refused {
        assert_eq!(refused.unwrap_err().code(), "feature-disabled");
    }
}

#[cfg(all(feature = "governance", feature = "ifc4"))]
mod read {
    use openbim_ifc_binding_core::value::Tagged;

    use super::*;

    fn text(text: &str) -> Option<Tagged> {
        Some(Tagged::Text(text.into()))
    }

    fn file(schema: &str, records: &str) -> IfcModel {
        let text = format!(
            "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('{schema}'));\nENDSEC;\nDATA;\n\
{records}\nENDSEC;\nEND-ISO-10303-21;\n"
        );
        IfcModel::parse(text.as_bytes()).expect("parses")
    }

    #[test]
    fn an_approval_names_what_it_applies_to() {
        let approvals = fixture().approvals().expect("reads");
        let [concept, facade] = &approvals[..] else {
            panic!("two approvals");
        };
        assert_eq!(concept.identifier.as_deref(), Some("A-1"));
        assert_eq!(concept.time_of_approval, text("2027-02-01T09:00:00"));
        assert_eq!(concept.status.as_deref(), Some("Approved"));
        assert_eq!(
            (concept.requesting_approval, concept.giving_approval),
            (Some(8), Some(7))
        );
        assert_eq!(
            (&concept.objects[..], &concept.resources[..]),
            (&[10, 11][..], &[12][..])
        );
        assert_eq!(concept.related_approvals, [21]);
        assert_eq!((facade.level.as_deref(), facade.objects.len()), (None, 0));
    }

    #[test]
    fn a_constraint_keeps_its_typed_value_and_the_order_of_its_benchmarks() {
        let constraints = fixture().constraints().expect("reads");
        let ids: Vec<u64> = constraints.iter().map(|constraint| constraint.id).collect();
        assert_eq!(ids, [30, 31, 32]);
        let width = &constraints[0];
        assert_eq!((&*width.type_name, &*width.grade), ("IFCMETRIC", "HARD"));
        assert_eq!(width.benchmark.as_deref(), Some("LESSTHANOREQUALTO"));
        let Some(Tagged::Typed { type_name, value }) = &width.data_value else {
            panic!("a typed value");
        };
        assert_eq!(
            (&**type_name, &**value),
            ("IFCPOSITIVELENGTHMEASURE", &Tagged::Real(0.4))
        );
        assert_eq!(
            (width.creating_actor, &width.resources[..]),
            (Some(7), &[12][..])
        );
        assert_eq!(constraints[1].reference_path, Some(34));
        let quality = &constraints[2];
        assert_eq!(quality.benchmark_values, [31, 30]);
        assert_eq!(quality.logical_aggregator.as_deref(), Some("LOGICALAND"));
        assert_eq!(quality.qualifier.as_deref(), Some("DESIGNINTENT"));
        assert_eq!(quality.user_defined_grade.as_deref(), Some("Preferred"));
        assert_eq!(
            (quality.benchmark.as_ref(), &quality.objects[..]),
            (None, &[10][..])
        );
    }

    #[test]
    fn a_control_names_what_it_governs() {
        let controls = fixture().controls().expect("reads");
        let [permit, order] = &controls[..] else {
            panic!("two controls");
        };
        assert_eq!(
            (&*permit.type_name, permit.identification.as_deref()),
            ("IFCPERMIT", Some("P-7"))
        );
        assert_eq!(
            permit.long_description.as_deref(),
            Some("Without the garage")
        );
        assert!(permit.objects.is_empty());
        assert_eq!(
            order.predefined_type.as_deref(),
            Some("MAINTENANCEWORKORDER")
        );
        assert_eq!(order.objects, [11, 10]);
    }

    #[test]
    fn a_record_that_does_not_fit_and_an_unread_release_are_refused() {
        let codes = |model: &IfcModel| {
            [
                model.approvals().map(drop),
                model.constraints().map(drop),
                model.controls().map(drop),
            ]
            .map(|result| result.err().map(|error| error.code()))
        };
        // Refused though there is nothing to read.
        assert_eq!(codes(&file("IFC4X1", "")), [Some("unsupported-schema"); 3]);
        assert_eq!(codes(&file("IFC4", "")), [None; 3]);
        let broken = file(
            "IFC4",
            "#1=IFCAPPROVAL(1,$,$,$,$,$,$,$,$);\n\
#2=IFCMETRIC('M',$,.FIRM.,$,$,$,$,.EQUALTO.,$,$,$);\n\
#3=IFCPERMIT($,$,$,$,$,$,$,$,$);",
        );
        assert_eq!(codes(&broken), [Some("invalid-model"); 3]);
        let dangling = file(
            "IFC4",
            "#1=IFCAPPROVAL($,$,$,$,$,$,$,$,$);\n#2=IFCAPPROVALRELATIONSHIP($,$,#1,(#9));",
        );
        assert_eq!(codes(&dangling)[0], Some("missing-reference"));
    }

    #[cfg(feature = "ifc2x3")]
    #[test]
    fn ifc2x3_has_date_records_and_fewer_attributes() {
        let model = file(
            "IFC2X3",
            "#1=IFCPERSON($,'P',$,$,$,$,$,$);\n#2=IFCORGANIZATION($,'O',$,$,$);\n\
#3=IFCPERSONANDORGANIZATION(#1,#2,$);\n#4=IFCAPPLICATION(#2,'1','A','A');\n\
#5=IFCOWNERHISTORY(#3,#4,$,.ADDED.,$,$,$,0);\n#6=IFCCALENDARDATE(1,2,2027);\n\
#10=IFCAPPROVAL($,#6,$,$,$,'Fire concept','A-1');\n\
#11=IFCPERMIT('3Gover0000000000000011',#5,'Permit',$,$,'P-7');",
        );
        let approvals = model.approvals().expect("reads");
        assert_eq!(approvals[0].name.as_deref(), Some("Fire concept"));
        assert_eq!(approvals[0].time_of_approval, Some(Tagged::Ref(6)));
        assert_eq!(
            (&approvals[0].giving_approval, &approvals[0].qualifier),
            (&None, &None)
        );
        let controls = model.controls().expect("reads");
        assert_eq!(controls[0].identification.as_deref(), Some("P-7"));
        assert_eq!(controls[0].status, None);
    }
}
