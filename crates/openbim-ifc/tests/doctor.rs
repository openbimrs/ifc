//! The doctor (#734): every diagnosis on a model that has the problem, gone
//! after its fix, and silence where the models agree.
#![cfg(all(feature = "doctor", feature = "schema", feature = "step"))]

use ifc::doctor::{Fix, Problem, Survey};
use ifc::recipe::KeepOnReset;
use ifc::{Codec, Model, StepCodec};

/// What a model of the house states, and where its walls stand.
struct House {
    unit: &'static str,
    origin: &'static str,
    place: &'static str,
    map: Option<&'static str>,
    walls: Vec<[f64; 3]>,
    storeys: [f64; 2],
}

impl Default for House {
    /// Architecture, as in the issue: x 0 to 25, y -20 to 7, metres.
    fn default() -> Self {
        Self {
            unit: "$",
            origin: "0.,0.,0.",
            place: "(50,58,0),(11,19,0)",
            map: None,
            walls: grid([0.0, -20.0], [25.0, 7.0]),
            storeys: [0.0, 3.5],
        }
    }
}

/// Eleven by eleven walls between two corners.
fn grid(low: [f64; 2], high: [f64; 2]) -> Vec<[f64; 3]> {
    let at = |i: usize, axis: usize| low[axis] + (high[axis] - low[axis]) * i as f64 / 10.0;
    (0..121)
        .map(|i| [at(i % 11, 0), at(i / 11, 1), 0.0])
        .collect()
}

fn model(house: &House) -> Model {
    let mut data = format!(
        "#1=IFCPROJECT('0Doctor000000000000001',$,'P',$,$,$,$,(#5),#2);
#2=IFCUNITASSIGNMENT((#3));
#3=IFCSIUNIT(*,.LENGTHUNIT.,{},.METRE.);
#5=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#6,$);
#6=IFCAXIS2PLACEMENT3D(#7,$,$);
#7=IFCCARTESIANPOINT(({}));
#8=IFCAXIS2PLACEMENT3D(#9,$,$);
#9=IFCCARTESIANPOINT((0.,0.,0.));
#10=IFCSITE('0Doctor000000000000010',$,'Site',$,$,#11,$,$,.ELEMENT.,{},$,$,$);
#11=IFCLOCALPLACEMENT($,#8);\n",
        house.unit, house.origin, house.place
    );
    if let Some(map) = house.map {
        data += &format!(
            "#12=IFCPROJECTEDCRS('EPSG:25832',$,$,$,$,$,#13);
#13=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#14=IFCMAPCONVERSION(#5,#12,{map},0.,$,$,$);\n"
        );
    }
    let mut id = 100;
    let mut placed = |kind: &str, rest: &str, at: [f64; 3]| {
        let [x, y, z] = at;
        data += &format!(
            "#{id}={kind}('{}',$,$,$,$,#{},$,{rest});
#{}=IFCLOCALPLACEMENT(#11,#{});
#{}=IFCAXIS2PLACEMENT3D(#{},$,$);
#{}=IFCCARTESIANPOINT(({x:?},{y:?},{z:?}));\n",
            ifc::name_based_guid(&["doctor", &id.to_string()]),
            id + 1,
            id + 1,
            id + 2,
            id + 2,
            id + 3,
            id + 3,
        );
        id += 4;
    };
    for height in house.storeys {
        placed("IFCBUILDINGSTOREY", "$,.ELEMENT.,$", [0.0, 0.0, height]);
    }
    for wall in &house.walls {
        placed("IFCWALL", "$,$", *wall);
    }
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('','',(''),(''),'','','');\n\
FILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n{data}ENDSEC;\nEND-ISO-10303-21;\n"
    );
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

/// The problems of `own` beside the default house, and none after the first
/// fix of each.
fn problems(own: &House, reference: &House) -> Vec<(Problem, bool)> {
    let reference = Survey::of(&model(reference)).expect("measures");
    let mut own = model(own);
    let found = Survey::of(&own).expect("measures").compare(&reference);
    for diagnosis in &found {
        if let Some(fix) = diagnosis.fixes.first() {
            fix.apply(&mut own).expect("fixes");
        }
    }
    let after = Survey::of(&own).expect("measures").compare(&reference);
    for diagnosis in after {
        assert!(diagnosis.fixes.is_empty(), "still there: {diagnosis:?}");
    }
    found
        .into_iter()
        .map(|diagnosis| (diagnosis.problem, diagnosis.certain))
        .collect()
}

#[test]
fn models_that_agree_have_no_problem() {
    let pipes = House {
        walls: grid([2.0, -17.0], [23.0, 5.0]),
        storeys: [-0.15, 3.35],
        ..House::default()
    };
    assert_eq!(problems(&pipes, &House::default()), []);
    // Half on the reference: nothing can be told.
    let beside = House {
        walls: grid([12.0, -20.0], [37.0, 7.0]),
        ..House::default()
    };
    assert_eq!(problems(&beside, &House::default()), []);
}

/// The first delivery of the issue: the stated frames agree, the objects are
/// about 95 m away.
#[test]
fn objects_apart_are_moved_only_when_asked() {
    let first = House {
        walls: grid([-61.0, 55.0], [-40.0, 77.0]),
        ..House::default()
    };
    let found = problems(&first, &House::default());
    let [(Problem::ObjectsApart { offset, gap }, false)] = &found[..] else {
        panic!("{found:?}");
    };
    assert!((offset[0] - 63.0).abs() < 1e-6 && (offset[1] + 72.5).abs() < 1e-6);
    assert!((gap - 62.48).abs() < 0.01, "{gap}");
}

/// The second: the objects lie right, the stated frame is 18.85 m off.
#[test]
fn an_origin_stated_by_mistake_is_cleared() {
    let second = House {
        origin: "13.706,12.942,0.",
        walls: grid([2.0, -17.0], [23.0, 5.0]),
        ..House::default()
    };
    let own = Survey::of(&model(&second)).expect("measures");
    let reference = Survey::of(&model(&House::default())).expect("measures");
    let [diagnosis] = &own.compare(&reference)[..] else {
        panic!("one problem");
    };
    assert_eq!(diagnosis.problem.code(), "context-origin");
    let keep = KeepOnReset::Numbers;
    assert_eq!(diagnosis.fixes, [Fix::ContextOrigin { keep }]);
    assert!(diagnosis.certain);
    assert_eq!(problems(&second, &House::default()).len(), 1);
}

/// The opposite: read strictly the model lies right, and only its numbers are
/// apart.
#[test]
fn an_origin_that_is_meant_goes_into_the_placements() {
    let meant = House {
        origin: "500.,0.,0.",
        walls: grid([-498.0, -17.0], [-477.0, 5.0]),
        ..House::default()
    };
    let found = problems(&meant, &House::default());
    assert!(
        matches!(found[..], [(Problem::ContextOrigin { .. }, true)]),
        "{found:?}"
    );
}

#[test]
fn a_turned_model_is_turned_back() {
    let turned = House {
        walls: grid([-7.0, 200.0], [20.0, 225.0]),
        ..House::default()
    };
    let reference = House {
        walls: grid([200.0, -20.0], [225.0, 7.0]),
        ..House::default()
    };
    let found = problems(&turned, &reference);
    let [(Problem::Turned { degrees }, false)] = found[..] else {
        panic!("{found:?}");
    };
    assert!((degrees + 90.0).abs() < 1e-9);
}

#[test]
fn different_origins_with_right_map_conversions_become_one() {
    let near = |map, walls| House {
        map: Some(map),
        walls,
        ..House::default()
    };
    let own = near("500000.,5600000.", grid([1000.0, 480.0], [1025.0, 507.0]));
    let reference = near("501000.,5600500.", House::default().walls);
    let found = problems(&own, &reference);
    let [(Problem::LocalOrigins { reference_origin }, true)] = &found[..] else {
        panic!("{found:?}");
    };
    assert!(
        (reference_origin[0] - 1000.0).abs() < 1e-6,
        "{reference_origin:?}"
    );
}

#[test]
fn a_place_a_unit_and_storeys_that_differ_are_named() {
    let default_place = House {
        place: "(42,21,31,181945),(-71,-3,-24,-263305)",
        ..House::default()
    };
    let found = problems(&default_place, &House::default());
    let [(Problem::SitePlace { distance, .. }, false)] = found[..] else {
        panic!("{found:?}");
    };
    assert!((5.5e6..6.5e6).contains(&distance), "{distance}");

    // Millimetre numbers under a unit of metres.
    let large = House {
        walls: grid([0.0, -20_000.0], [25_000.0, 7_000.0]),
        ..House::default()
    };
    let found = problems(&large, &House::default());
    assert!(matches!(found[..], [(Problem::LengthUnit { factor, .. }, false)] if factor == 1000.0));

    let high = House {
        storeys: [100.0, 103.5],
        ..House::default()
    };
    let found = problems(&high, &House::default());
    assert!(matches!(found[..], [(Problem::StoreysShifted { by }, false)] if by == 100.0));
}

#[test]
fn a_model_on_grid_coordinates_and_a_stray_object_show_alone() {
    let mut walls = grid([512_000.0, 5_648_000.0], [512_030.0, 5_648_020.0]);
    walls.push([500.0, 0.0, 0.0]);
    let mut far = model(&House {
        walls,
        ..House::default()
    });
    let found = Survey::of(&far).expect("measures").examine();
    let codes: Vec<_> = found.iter().map(|d| d.problem.code()).collect();
    assert_eq!(codes, ["far-from-origin", "outliers"]);
    assert_eq!(found[1].entities.len(), 1);
    assert!(
        !found[0].certain,
        "no map conversion would remember the place"
    );
    found[0].fixes[0].apply(&mut far).expect("fixes");
    let after = Survey::of(&far).expect("measures").examine();
    assert!(after.iter().all(|d| d.problem.code() == "outliers"));
    let house = Survey::of(&model(&House::default())).expect("measures");
    assert!(house.examine().is_empty());
}

/// Every wall stands on the storey's origin, and its shape holds the
/// coordinates: the placements say nothing about where the model is.
#[test]
fn a_model_with_its_positions_in_the_shapes_is_not_moved() {
    let in_shapes = House {
        walls: vec![[0.0, 0.0, 0.0], [0.0, 0.0, 1.2], [0.0, 0.0, 3.5]],
        ..House::default()
    };
    let beside = House {
        walls: grid([1.0, 1.0], [25.0, 20.0]),
        ..House::default()
    };
    let survey = Survey::of(&model(&in_shapes)).expect("measures");
    assert_eq!((survey.extent, survey.unplaced.len()), (None, 3));
    assert_eq!(problems(&in_shapes, &beside), []);
    assert_eq!(problems(&beside, &in_shapes), []);
    // One object with a placement of its own is not joined by the others.
    let mixed = House {
        walls: [in_shapes.walls, beside.walls.clone()].concat(),
        ..House::default()
    };
    let survey = Survey::of(&model(&mixed)).expect("measures");
    assert_eq!(survey.extent.map(|e| e.min[0]), Some(1.0));
    assert!(survey.examine().is_empty());
}
