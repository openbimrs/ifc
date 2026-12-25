//! Alignments (#491) over `synthetic-alignments/alignments_ifc4x3.ifc`, which
//! is in millimetres and degrees; the view is in metres and radians.

use openbim_ifc_binding_core::IfcModel;

fn path() -> String {
    let path = "/../../test/fixtures/synthetic-alignments/alignments_ifc4x3.ifc";
    format!("{}{path}", env!("CARGO_MANIFEST_DIR"))
}

#[cfg(not(feature = "alignments"))]
#[test]
fn alignments_refuse_without_the_feature() {
    let model = IfcModel::open(std::path::Path::new(&path())).expect("fixture reads");
    assert_eq!(model.alignments().unwrap_err().code(), "feature-disabled");
}

#[cfg(all(feature = "alignments", not(feature = "ifc4x3")))]
#[test]
fn a_build_without_the_release_refuses_it() {
    let model = IfcModel::open(std::path::Path::new(&path())).expect("fixture reads");
    assert_eq!(model.alignments().unwrap_err().code(), "unsupported-schema");
}

#[cfg(all(feature = "alignments", feature = "ifc4x3"))]
mod read {
    use super::*;

    fn edited(from: &str, to: &str) -> IfcModel {
        let text = std::fs::read_to_string(path()).expect("fixture");
        assert!(text.contains(from), "{from}");
        IfcModel::parse(text.replacen(from, to, 1).as_bytes()).expect("parses")
    }

    fn close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "{actual} is not {expected}"
        );
    }

    #[test]
    fn layouts_are_in_metres_and_radians() {
        let model = IfcModel::open(std::path::Path::new(&path())).expect("fixture reads");
        let alignments = model.alignments().expect("reads");
        let railway = &alignments[0];
        assert_eq!(
            (railway.name.as_deref(), railway.horizontal_layout),
            (Some("Railway"), Some(30))
        );
        let [line, curve, end] = &railway.horizontal[..] else {
            panic!("three segments");
        };
        assert_eq!(
            (&*line.predefined_type, &*curve.predefined_type),
            ("LINE", "CLOTHOID")
        );
        close(line.length, 100.0);
        close(line.start_direction, std::f64::consts::FRAC_PI_2);
        assert_eq!(curve.start_point, [0.0, 100.0]);
        assert_eq!(
            (curve.start_radius, curve.end_radius, end.length),
            (0.0, -500.0, 0.0)
        );
        let grade = &railway.vertical[0];
        assert_eq!(
            (grade.start_height, grade.start_gradient, grade.length),
            (12.0, 0.02, 160.0)
        );
        close(railway.rail_head_distance.expect("a cant layout"), 1.5);
        let ramp = &railway.cant[1];
        close(ramp.start_distance, 100.0);
        close(ramp.end_cant_left.expect("a ramp"), 0.12);
        assert_eq!(railway.cant[0].end_cant_left, None);
    }

    #[test]
    fn a_child_reuses_the_horizontal_layout_of_its_parent() {
        let model = IfcModel::open(std::path::Path::new(&path())).expect("fixture reads");
        let alignments = model.alignments().expect("reads");
        let [railway, track] = &alignments[..] else {
            panic!("two alignments");
        };
        assert_eq!((railway.parent, &railway.children[..]), (None, &[21][..]));
        assert_eq!(
            (track.parent, track.horizontal_layout),
            (Some(20), Some(30))
        );
        assert!(track.horizontal.is_empty() && track.stations.is_empty());
        assert_eq!(track.vertical[0].start_height, 12.5);
        assert_eq!(track.rail_head_distance, None);
    }

    #[test]
    fn stations_jump_at_an_equation() {
        let model = IfcModel::open(std::path::Path::new(&path())).expect("fixture reads");
        let railway = &model.alignments().expect("reads")[0];
        let [start, equation] = &railway.stations[..] else {
            panic!("two stations");
        };
        assert_eq!(
            (start.referent, start.distance, start.station),
            (80, 0.0, 1000.0)
        );
        assert_eq!((start.incoming_station, start.is_increasing), (None, true));
        close(equation.distance, 50.0);
        close(equation.station, 2000.0);
        close(equation.incoming_station.expect("an equation"), 1050.0);
        assert_eq!(railway.positioned, [80, 81]);
    }

    #[test]
    fn what_does_not_fit_is_refused() {
        let code = |model: IfcModel| model.alignments().unwrap_err().code();
        assert_eq!(
            code(edited("(('IFC4X3_ADD2'))", "(('IFC4'))")),
            "unsupported-schema"
        );
        // The equation continues another station than the first counts to.
        assert_eq!(code(edited("(1050000.)", "(1060000.)")), "invalid-model");
        assert_eq!(
            code(edited("(#32,#33,#34)", "(#32,#33,#99)")),
            "missing-reference"
        );
        assert_eq!(code(edited("(#4,#7)", "(#7)")), "invalid-model");
    }
}
