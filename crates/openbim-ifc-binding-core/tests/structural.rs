//! Structural analysis (#491) over `synthetic-structural/structural_ifc4.ifc`:
//! a beam on a pin and a spring, with snow, a crane and one reaction.

use openbim_ifc_binding_core::IfcModel;

fn path() -> String {
    let path = "/../../test/fixtures/synthetic-structural/structural_ifc4.ifc";
    format!("{}{path}", env!("CARGO_MANIFEST_DIR"))
}

#[cfg(not(feature = "structural"))]
#[test]
fn structural_analysis_refuses_without_the_feature() {
    let model = IfcModel::open(std::path::Path::new(&path())).expect("fixture reads");
    let error = model.structural_analysis().unwrap_err();
    assert_eq!(error.code(), "feature-disabled");
}

#[cfg(all(feature = "structural", feature = "ifc4"))]
mod read {
    use openbim_ifc_binding_core::structural::{StructuralAnalysis, StructuralLoad};
    use openbim_ifc_binding_core::value::Tagged;

    use super::*;

    fn edited(from: &str, to: &str) -> IfcModel {
        let text = std::fs::read_to_string(path()).expect("fixture");
        assert!(text.contains(from), "{from}");
        IfcModel::parse(text.replacen(from, to, 1).as_bytes()).expect("parses")
    }

    fn read() -> StructuralAnalysis {
        let model = IfcModel::open(std::path::Path::new(&path())).expect("fixture reads");
        model.structural_analysis().expect("reads")
    }

    fn components(load: &StructuralLoad) -> Vec<(&str, f64)> {
        let components = load.components.iter();
        components.map(|c| (c.name.as_str(), c.value)).collect()
    }

    #[test]
    fn a_model_names_its_items_groups_and_results() {
        let found = read();
        let model = &found.models[0];
        assert_eq!(
            (&*model.predefined_type, &model.items[..]),
            ("LOADING_3D", &[20, 21, 22, 23][..])
        );
        assert_eq!(
            (&model.loaded_by[..], &model.result_groups[..]),
            (&[40][..], &[50][..])
        );
        assert_eq!(model.shared_placement, Some(9));
        let snow = &found.load_groups[0];
        assert_eq!(
            (&*snow.type_name, &*snow.action_source),
            ("IFCSTRUCTURALLOADCASE", "SNOW_S")
        );
        assert_eq!(
            (snow.coefficient, &snow.items[..]),
            (Some(1.5), &[43, 44][..])
        );
        let results = &found.result_groups[0];
        assert_eq!(
            (results.result_for_load_group, results.is_linear),
            (Some(40), true)
        );
        assert_eq!(results.items, [51]);
    }

    #[test]
    fn members_are_held_by_conditions() {
        let found = read();
        let [beam, shell] = &found.members[..] else {
            panic!("two members");
        };
        assert_eq!((beam.axis, beam.thickness), (Some(8), None));
        assert_eq!((shell.axis, shell.thickness), (None, Some(0.2)));
        let pin = found.connections[0]
            .applied_condition
            .as_ref()
            .expect("a pin");
        assert_eq!(pin.translational_z, Some(Tagged::Bool(true)));
        assert_eq!(
            (&pin.rotational_x, &pin.rotational_y),
            (&Some(Tagged::Bool(false)), &None)
        );
        let spring = found.connections[1]
            .applied_condition
            .as_ref()
            .expect("a spring");
        assert_eq!(spring.translational_z, Some(Tagged::Real(5_000_000.0)));
        let [first, second] = &found.member_connections[..] else {
            panic!("two member connections");
        };
        assert_eq!((first.member, first.connection), (20, 21));
        assert!(first.applied_condition.is_none());
        assert_eq!(
            (second.connection, second.supported_length),
            (22, Some(0.3))
        );
        assert_eq!(second.applied_condition.as_ref().map(|c| c.id), Some(24));
    }

    #[test]
    fn activities_name_their_target_and_load() {
        let found = read();
        let [snow, crane, reaction] = &found.activities[..] else {
            panic!("three activities");
        };
        assert_eq!(
            (snow.target, snow.load, snow.is_reaction),
            (Some(20), 30, false)
        );
        assert_eq!(snow.projected_or_true.as_deref(), Some("TRUE_LENGTH"));
        assert_eq!(
            (snow.destabilizing_load, &*snow.coordinate_system),
            (Some(false), "GLOBAL_COORDS")
        );
        assert_eq!(
            (crane.load, crane.predefined_type.as_deref()),
            (32, Some("DISCRETE"))
        );
        assert_eq!((reaction.target, reaction.is_reaction), (Some(21), true));

        let load = |id| {
            found
                .loads
                .iter()
                .find(|load| load.id == id)
                .expect("a load")
        };
        assert_eq!(components(load(30)), [("LinearForceZ", -1500.0)]);
        assert_eq!(
            components(load(31)),
            [("ForceZ", -10_000.0), ("MomentY", 250.0)]
        );
        let wheels = load(32);
        assert_eq!(
            (&wheels.values[..], wheels.components.len()),
            (&[31, 31][..], 0)
        );
        let at: Vec<f64> = wheels
            .locations
            .iter()
            .map(|at| at.coordinates[0])
            .collect();
        assert_eq!(at, [1.0, 3.5]);
    }

    #[test]
    fn what_does_not_fit_is_refused() {
        let code = |model: IfcModel| model.structural_analysis().unwrap_err().code();
        assert_eq!(
            code(edited("FILE_SCHEMA(('IFC4'))", "FILE_SCHEMA(('IFC4X1'))")),
            "unsupported-schema"
        );
        assert_eq!(code(edited("#20,#43)", "#99,#43)")), "missing-reference");
        assert_eq!(
            code(edited(".LOADING_3D.", ".LOADING_4D.")),
            "invalid-model"
        );
        assert_eq!(code(edited("#20,#44)", "#21,#43)")), "invalid-model");
        assert_eq!(
            code(edited("('Snow',$,$,-1500.", "('Snow',$,$,'much'")),
            "invalid-model"
        );
    }

    #[cfg(feature = "ifc2x3")]
    #[test]
    fn ifc2x3_reads_plain_stiffnesses_and_causes() {
        let file = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('IFC2X3'));\nENDSEC;\nDATA;
#1=IFCSTRUCTURALCURVEMEMBER('3Struc0000000000000001',$,'B',$,$,$,$,.RIGID_JOINED_MEMBER.);
#2=IFCSTRUCTURALPOINTCONNECTION('3Struc0000000000000002',$,'P',$,$,$,$,#3);
#3=IFCBOUNDARYNODECONDITION('C',1000.,$,2000.,$,$,$);
#4=IFCSTRUCTURALLOADSINGLEFORCE('F',$,$,-5.,$,$,$);
#5=IFCSTRUCTURALPOINTACTION('3Struc0000000000000005',$,'A',$,$,$,$,#4,.GLOBAL_COORDS.,.F.,#6);
#6=IFCSTRUCTURALPOINTREACTION('3Struc0000000000000006',$,'R',$,$,$,$,#4,.GLOBAL_COORDS.);
ENDSEC;\nEND-ISO-10303-21;\n";
        let model = IfcModel::parse(file.as_bytes()).expect("parses");
        let found = model.structural_analysis().expect("reads");
        assert_eq!(found.members[0].axis, None);
        let condition = found.connections[0]
            .applied_condition
            .as_ref()
            .expect("stated");
        assert_eq!(condition.translational_x, Some(Tagged::Real(1000.0)));
        assert_eq!(
            (found.activities[0].caused_by, found.activities[0].target),
            (Some(6), None)
        );
    }
}
