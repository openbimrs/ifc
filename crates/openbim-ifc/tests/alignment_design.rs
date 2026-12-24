//! Alignments by points of intersection (#490). The kernel evaluates the
//! curves written and has to come to the points of the design.
#![cfg(all(
    feature = "alignment-design",
    feature = "mesh",
    feature = "recipe",
    feature = "validate",
    feature = "schema",
    feature = "step"
))]

use ifc::alignment::{gradient_curve3, lower_horizontal_plan, AlignmentUnits, AlignmentView};
use ifc::alignment_design::{
    create_alignment, read_design, represent_alignment, update_alignment, AlignmentDesign,
    AlignmentDesignError, HorizontalPoint, Transition, TransitionKind, VerticalCurve,
    VerticalPoint,
};
use ifc::geometry::compile::{compile_product_mesh, Tolerance};
use ifc::recipe::{regenerate_global_ids, GlobalIdScope};
use ifc::validate::Severity;
use ifc::{Codec, EntityId, Model, StepCodec, Value};

const KINDS: [TransitionKind; 5] = [
    TransitionKind::Clothoid,
    TransitionKind::Bloss,
    TransitionKind::Cosine,
    TransitionKind::Sine,
    TransitionKind::Helmert,
];

fn parse(data: &str) -> Model {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('','',(''),(''),'','','');\n\
FILE_SCHEMA(('IFC4X3_ADD2'));\nENDSEC;\nDATA;\n{data}\nENDSEC;\nEND-ISO-10303-21;\n"
    );
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

/// An empty project in metres and radians, or in millimetres and degrees.
fn empty(small: bool) -> Model {
    let units = if small {
        "#4=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);
#5=IFCCONVERSIONBASEDUNIT(#6,.PLANEANGLEUNIT.,'DEGREE',#7);
#6=IFCDIMENSIONALEXPONENTS(0,0,0,0,0,0,0);
#7=IFCMEASUREWITHUNIT(IFCPLANEANGLEMEASURE(0.017453292519943295),#8);
#8=IFCSIUNIT(*,.PLANEANGLEUNIT.,$,.RADIAN.);"
    } else {
        "#4=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);\n#5=IFCSIUNIT(*,.PLANEANGLEUNIT.,$,.RADIAN.);"
    };
    parse(&format!(
        "#1=IFCPROJECT('0Alignment000000000001',$,'P',$,$,$,$,(#2),#3);
#2=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#9,$);
#3=IFCUNITASSIGNMENT((#4,#5));
{units}
#9=IFCAXIS2PLACEMENT3D(#10,$,$);
#10=IFCCARTESIANPOINT((0.,0.,0.));"
    ))
}

/// Right, left and right again, at the coordinates of a map.
fn design(entry: TransitionKind, exit: TransitionKind) -> AlignmentDesign {
    let at = |x: f64, y: f64| [691_000.0 + x, 5_334_000.0 + y];
    let mut first = HorizontalPoint::arc(at(400.0, 0.0), 200.0);
    first.entry = Some(Transition::new(60.0, entry));
    first.exit = Some(Transition::new(35.0, exit));
    let second = HorizontalPoint::arc(at(700.0, -300.0), 150.0);
    let mut design = AlignmentDesign::new(vec![
        HorizontalPoint::end(at(0.0, 0.0)),
        first,
        second.with_transitions(Transition::new(40.0, exit)),
        HorizontalPoint::arc(at(1100.0, -200.0), 400.0),
        HorizontalPoint::end(at(1300.0, -400.0)),
    ]);
    let length = design.plan_length().expect("a plan");
    design.vertical = vec![
        VerticalPoint::new(0.0, 500.0),
        VerticalPoint::new(300.0, 509.0).rounded(VerticalCurve::Parabola(120.0)),
        VerticalPoint::new(700.0, 497.0).rounded(VerticalCurve::Circle(3000.0)),
        VerticalPoint::new(1000.0, 500.0),
        VerticalPoint::new(length, 507.0),
    ];
    design
}

fn errors(model: &Model) -> Vec<String> {
    let report = ifc::validate::validate_declared(model).expect("validates");
    let errors = report.findings().iter();
    let errors = errors.filter(|finding| finding.severity == Severity::Error);
    errors
        .map(|e| format!("{} {:?}", e.rule, e.message))
        .collect()
}

/// The same model with a rod of 1 mm along `curve`, and a block placed on it,
/// which holds the curve.
fn with_rod(model: &Model, curve: EntityId, unit: f64) -> Model {
    let bytes = StepCodec.write_bytes(model).expect("writes");
    let text = String::from_utf8(bytes).expect("text");
    let data = format!(
        "#900000=IFCBUILDINGELEMENTPROXY('0Rod000000000000900000',$,'R',$,$,#900001,#900002,$,$);
#900001=IFCLOCALPLACEMENT($,#9);
#900002=IFCPRODUCTDEFINITIONSHAPE($,$,(#900003));
#900003=IFCSHAPEREPRESENTATION(#2,'Body','AdvancedSweptSolid',(#900004));
#900004=IFCSWEPTDISKSOLID(#{curve},{:?},$,$,$);
#900010=IFCBUILDINGELEMENTPROXY('0Rod000000000000900010',$,'B',$,$,#900011,$,$,$);
#900011=IFCLINEARPLACEMENT($,#900012,$);
#900012=IFCAXIS2PLACEMENTLINEAR(#900013,$,$);
#900013=IFCPOINTBYDISTANCEEXPRESSION(IFCLENGTHMEASURE({:?}),$,$,$,#{curve});\n",
        0.001 / unit,
        1150.0 / unit,
        curve = curve.0,
    );
    let end = text.rfind("ENDSEC;").expect("an end");
    let text = format!("{}{data}{}", &text[..end], &text[end..]);
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

/// The points of the rod, metres. The kernel evaluates the curve for them.
fn rod(model: &Model) -> Vec<[f64; 3]> {
    let mesh = compile_product_mesh(model, EntityId(900_000), Tolerance::MILLIMETRE)
        .unwrap_or_else(|error| panic!("{error}"))
        .expect("a Body");
    mesh.positions.iter().map(|p| [p.x, p.y, p.z]).collect()
}

/// How far the rod passes from a point.
fn distance(rod: &[[f64; 3]], point: [f64; 3]) -> f64 {
    let far = |own: &[f64; 3]| {
        let squares = own.iter().zip(point).map(|(a, b)| (a - b) * (a - b));
        squares.sum::<f64>().sqrt()
    };
    rod.iter().map(far).fold(f64::INFINITY, f64::min)
}

#[test]
fn the_curves_written_lead_through_the_design() {
    for (small, unit) in [(false, 1.0), (true, 0.001)] {
        // The units and the kinds have nothing to do with each other.
        let kinds = if small { &KINDS[..2] } else { &KINDS };
        for (index, entry) in kinds.iter().copied().enumerate() {
            let exit = KINDS[(index + 2) % KINDS.len()];
            let what = format!("{entry:?} {exit:?} in units of {unit} m");
            let design = design(entry, exit);
            let mut model = empty(small);
            let made = create_alignment(&mut model, "A", &design, 1).expect("makes");
            assert_eq!(errors(&model), [""; 0], "{what}");
            let gradient = made.gradient.expect("a gradient curve");
            let rod = rod(&with_rod(&model, gradient, unit));
            // The start, and the end after every transition, arc and grade.
            for (point, height) in [(0, 500.0), (4, 507.0)] {
                let [x, y] = design.horizontal[point].position;
                let off = distance(&rod, [x, y, height]);
                // Its rim is 1 mm from the curve.
                let off = (off - 0.001).abs();
                assert!(off < 2e-5, "{what}: {off} m off point {point}");
            }
        }
    }
}

#[test]
fn the_layouts_say_the_same_as_the_curves() {
    let units = AlignmentUnits {
        length_to_metres: 1.0,
        angle_to_radians: Some(1.0),
    };
    for kind in KINDS {
        let design = design(kind, kind);
        let mut model = empty(false);
        let made = create_alignment(&mut model, "A", &design, 1).expect("makes");
        let view = AlignmentView::for_model(&model).expect("IFC4X3");
        let hierarchy = view.hierarchy(made.alignment).expect("reads");
        let [horizontal] = hierarchy.horizontal[..] else {
            panic!("{hierarchy:?}");
        };
        // Refuses a kink at any seam and a gap after a line or an arc.
        lower_horizontal_plan(&model, horizontal, units, None)
            .unwrap_or_else(|error| panic!("{kind:?}: {error}"));
        gradient_curve3(&model, made.alignment, units)
            .unwrap_or_else(|error| panic!("{kind:?}: {error}"));
        for layout in hierarchy.horizontal.iter().chain(&hierarchy.vertical) {
            let segments = view.layout_segments(*layout).expect("segments");
            let last = model.get(*segments.last().expect("one")).expect("there");
            let zero = Value::Real(0.0);
            assert!(last.attributes.contains(&zero), "ends without a length");
        }
        let codes: Vec<Value> = model
            .of_type("IFCCURVESEGMENT")
            .map(|(_, segment)| segment.attributes[0].clone())
            .collect();
        let ends = codes
            .iter()
            .filter(|c| **c == Value::Enum("DISCONTINUOUS".into()));
        assert_eq!(ends.count(), 2, "one for each curve");
        let kinks = codes
            .iter()
            .filter(|c| **c == Value::Enum("CONTINUOUS".into()));
        assert_eq!(kinks.count(), 1, "the sharp change of grade");
    }
}

fn same(own: &AlignmentDesign, expected: &AlignmentDesign) {
    assert_eq!(own.horizontal.len(), expected.horizontal.len(), "{own:?}");
    assert_eq!(own.vertical.len(), expected.vertical.len(), "{own:?}");
    let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-6, "{a} is not {b}");
    for (own, expected) in own.horizontal.iter().zip(&expected.horizontal) {
        close(own.position[0], expected.position[0]);
        close(own.position[1], expected.position[1]);
        close(own.radius, expected.radius);
        for (own, expected) in [(own.entry, expected.entry), (own.exit, expected.exit)] {
            assert_eq!(own.map(|t| t.kind), expected.map(|t| t.kind));
            if let (Some(own), Some(expected)) = (own, expected) {
                close(own.length, expected.length);
            }
        }
    }
    for (own, expected) in own.vertical.iter().zip(&expected.vertical) {
        close(own.distance, expected.distance);
        close(own.height, expected.height);
        match (own.curve, expected.curve) {
            (VerticalCurve::Parabola(own), VerticalCurve::Parabola(expected))
            | (VerticalCurve::Circle(own), VerticalCurve::Circle(expected)) => {
                close(own, expected);
            }
            (own, expected) => assert_eq!(own, expected),
        }
    }
}

#[test]
fn the_design_can_be_read_back() {
    for small in [false, true] {
        for kind in KINDS {
            let design = design(kind, TransitionKind::Clothoid);
            let mut model = empty(small);
            let made = create_alignment(&mut model, "A", &design, 1).expect("makes");
            same(
                &read_design(&model, made.alignment).expect("reads"),
                &design,
            );
        }
    }
}

#[test]
fn a_point_moves_and_what_is_on_the_curve_follows() {
    let before = design(TransitionKind::Bloss, TransitionKind::Helmert);
    let mut model = empty(false);
    let made = create_alignment(&mut model, "A", &before, 1).expect("makes");
    let gradient = made.gradient.expect("a gradient curve");
    let mut model = with_rod(&model, gradient, 1.0);

    let mut after = read_design(&model, made.alignment).expect("reads");
    after.horizontal[1].position[1] += 25.0;
    after.horizontal[2].radius = 180.0;
    after.vertical.remove(3);
    let length = after.plan_length().expect("a plan");
    after.vertical.last_mut().expect("an end").distance = length;
    let again = update_alignment(&mut model, made.alignment, &after, 2).expect("updates");
    assert_eq!(again, made, "the same entities");
    assert_eq!(errors(&model), [""; 0]);
    same(&read_design(&model, made.alignment).expect("reads"), &after);
    let [x, y] = after.horizontal[4].position;
    let off = distance(&rod(&model), [x, y, 507.0]);
    assert!((off - 0.001).abs() < 2e-5, "the rod follows: {off}");

    // Nothing of the old segments is left.
    let mut fresh = empty(false);
    let made = create_alignment(&mut fresh, "A", &after, 1).expect("makes");
    let gradient = made.gradient.expect("a gradient curve");
    let fresh = with_rod(&fresh, gradient, 1.0);
    for class in [
        "IFCCURVESEGMENT",
        "IFCALIGNMENTSEGMENT",
        "IFCALIGNMENTHORIZONTALSEGMENT",
        "IFCALIGNMENTVERTICALSEGMENT",
        "IFCRELNESTS",
        "IFCSHAPEREPRESENTATION",
        "IFCCARTESIANPOINT",
        "IFCDIRECTION",
        "IFCAXIS2PLACEMENT2D",
    ] {
        let count = |model: &Model| model.ids_of_type(class).len();
        assert_eq!(count(&model), count(&fresh), "{class}");
    }
    assert_eq!(model.len(), fresh.len());
}

#[test]
fn a_profile_can_come_and_go() {
    let with = design(TransitionKind::Clothoid, TransitionKind::Clothoid);
    let without = AlignmentDesign::new(with.horizontal.clone());
    let mut model = empty(false);
    let made = create_alignment(&mut model, "A", &without, 1).expect("makes");
    assert_eq!(made.gradient, None);
    assert_eq!(errors(&model), [""; 0]);
    let count = model.len();
    let shown = |model: &Model| -> Vec<String> {
        let shapes = model.of_type("IFCSHAPEREPRESENTATION");
        let mut names: Vec<String> = shapes
            .filter_map(|(_, shape)| {
                let kind = shape.text(2)?;
                (kind != "Segment").then(|| format!("{} {kind}", shape.text(1).unwrap_or("")))
            })
            .collect();
        names.sort();
        names
    };
    assert_eq!(shown(&model), ["Axis Curve2D"]);

    let gained = update_alignment(&mut model, made.alignment, &with, 2).expect("updates");
    assert_eq!(gained.plan, made.plan);
    assert!(gained.gradient.is_some());
    assert_eq!(shown(&model), ["Axis Curve3D", "FootPrint Curve2D"]);
    assert_eq!(errors(&model), [""; 0]);

    // Something along the profile keeps it.
    let mut held = with_rod(&model, gained.gradient.expect("one"), 1.0);
    let refused = update_alignment(&mut held, made.alignment, &without, 3);
    assert!(matches!(
        refused,
        Err(AlignmentDesignError::Unsupported { .. })
    ));

    update_alignment(&mut model, made.alignment, &without, 3).expect("updates");
    assert_eq!(shown(&model), ["Axis Curve2D"]);
    assert_eq!(model.len(), count, "nothing is left");
    assert_eq!(errors(&model), [""; 0]);
}

#[test]
fn geometry_comes_from_any_layout() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test/fixtures");
    for (file, shown) in [
        ("synthetic-alignments/alignments_ifc4x3.ifc", 1),
        ("synthetic-surfaces/synthetic_alignment_layout.ifc", 1),
        ("synthetic-surfaces/synthetic_alignment_spiral.ifc", 1),
    ] {
        let bytes = std::fs::read(root.join(file)).expect("bytes");
        let mut model = StepCodec.read_bytes(&bytes).expect("reads");
        // Some have GlobalIds that are none, which no edit is let through with.
        regenerate_global_ids(&mut model, GlobalIdScope::Unusable, 9).expect("repairs");
        let before = errors(&model).len();
        let alignments = model.ids_of_type("IFCALIGNMENT").to_vec();
        let mut made = 0;
        for alignment in alignments {
            let old = model.clone();
            match represent_alignment(&mut model, alignment, 1) {
                Ok(_) => made += 1,
                Err(error) => {
                    eprintln!("{file} {alignment}: {error}");
                    assert!(old.iter().eq(model.iter()), "unchanged");
                }
            }
        }
        assert!(made >= shown, "{file}: {made}");
        assert!(
            errors(&model).len() <= before,
            "{file}: {:?}",
            errors(&model)
        );
    }
}

#[test]
fn representing_again_leaves_nothing_behind() {
    let design = design(TransitionKind::Helmert, TransitionKind::Sine);
    let mut model = empty(false);
    let made = create_alignment(&mut model, "A", &design, 1).expect("makes");
    let count = model.len();
    let again = represent_alignment(&mut model, made.alignment, 2).expect("represents");
    assert_eq!(again, made);
    assert_eq!(model.len(), count);
    assert_eq!(errors(&model), [""; 0]);
}

#[test]
fn another_release_or_length_is_refused() {
    let design = design(TransitionKind::Sine, TransitionKind::Cosine);
    let bytes = StepCodec.write_bytes(&empty(false)).expect("writes");
    let text = String::from_utf8(bytes)
        .expect("text")
        .replace("IFC4X3_ADD2", "IFC4");
    let mut old = StepCodec.read_bytes(text.as_bytes()).expect("parses");
    let refused = create_alignment(&mut old, "A", &design, 1);
    assert!(
        matches!(refused, Err(AlignmentDesignError::Schema { .. })),
        "{refused:?}"
    );

    let mut model = empty(false);
    let mut short = design.clone();
    short.vertical.last_mut().expect("an end").distance -= 1.0;
    let refused = create_alignment(&mut model, "A", &short, 1);
    assert!(matches!(
        refused,
        Err(AlignmentDesignError::ProfileLength { .. })
    ));
    let no_angle = parse(
        "#1=IFCPROJECT('0Alignment000000000001',$,'P',$,$,$,$,(#2),#3);
#2=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#9,$);
#3=IFCUNITASSIGNMENT((#4));
#4=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#9=IFCAXIS2PLACEMENT3D(#10,$,$);
#10=IFCCARTESIANPOINT((0.,0.,0.));",
    );
    let refused = create_alignment(&mut no_angle.clone(), "A", &design, 1);
    assert!(
        matches!(refused, Err(AlignmentDesignError::Missing { .. })),
        "{refused:?}"
    );
}
