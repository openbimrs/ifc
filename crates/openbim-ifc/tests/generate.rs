//! Shapes from parameters (#482), measured against numbers worked out by hand,
//! in every release.
#![cfg(all(
    feature = "generate",
    feature = "measure",
    feature = "validate",
    feature = "schema",
    feature = "step"
))]

use std::f64::consts::PI;

use ifc::generate::{
    door, railing, slab, wall, window, GenerateError, Generated, OpeningFillDraft, RailingDraft,
    SlabDraft, SlabThickness, WallDraft,
};
use ifc::geometry::compile::{compile_product_mesh, Tolerance};
use ifc::validate::Severity;
use ifc::{product_measures, Codec, EntityId, LayerBody, Model, StepCodec, Value};

const RELEASES: [&str; 3] = ["IFC2X3", "IFC4", "IFC4X3_ADD2"];

/// A model in millimetres with a wall, a slab, a railing, two typed doors and
/// a typed window, none with a shape; a layer set of 100 and 200 mm.
fn model(release: &str) -> Model {
    let old = release == "IFC2X3";
    let pick = |new: &str, before: &str| {
        if old {
            before.to_owned()
        } else {
            new.to_owned()
        }
    };
    let more = |new: &str| pick(new, "");
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('','',(''),(''),'','','');\n\
FILE_SCHEMA(('{release}'));\nENDSEC;\nDATA;
#1=IFCPROJECT('0Generate0000000000001',#90,'P',$,$,$,$,(#2),#3);
#2=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#7,$);
#3=IFCUNITASSIGNMENT((#4,#5,#6));
#4=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);
#5=IFCSIUNIT(*,.AREAUNIT.,$,.SQUARE_METRE.);
#6=IFCSIUNIT(*,.VOLUMEUNIT.,$,.CUBIC_METRE.);
#7=IFCAXIS2PLACEMENT3D(#8,$,$);
#8=IFCCARTESIANPOINT((0.,0.,0.));
#9=IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Body','Model',*,*,*,*,#2,$,.MODEL_VIEW.,$);
#10=IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Axis','Model',*,*,*,*,#2,$,.GRAPH_VIEW.,$);
#11=IFCLOCALPLACEMENT($,#7);
#12=IFCMATERIAL('Brick'{a});
#13=IFCMATERIALLAYER(#12,100.,${b});
#14=IFCMATERIALLAYER(#12,200.,${b});
#15=IFCMATERIALLAYERSET((#13,#14),'L'{c});
#16=IFCSITE('0Generate0000000000016',#90,'S',$,$,#11,$,$,.ELEMENT.,$,$,$,$,$);
#17=IFCRELAGGREGATES('0Generate0000000000017',#90,$,$,#1,(#16));
#18=IFCRELCONTAINEDINSPATIALSTRUCTURE('0Generate0000000000018',#90,$,$,(#20,#21,#22,#30,#40),#16);
#20=IFCWALL('0Generate0000000000020',#90,'W',$,$,#120,$,${c});
#21=IFCSLAB('0Generate0000000000021',#90,'F',$,$,#121,$,$,$);
#22=IFCRAILING('0Generate0000000000022',#90,'R',$,$,#122,$,$,$);
#30=IFCDOOR('0Generate0000000000030',#90,'D',$,$,#130,$,$,2100.,1000.{d});
#31={door_type};
#32=IFCRELDEFINESBYTYPE('0Generate0000000000032',#90,$,$,(#30),#31);
#33=IFCDOORLININGPROPERTIES('0Generate0000000000033',#90,$,$,200.,50.,100.,20.,$,$,$,$,60.,10.,${e});
#34=IFCDOORPANELPROPERTIES('0Generate0000000000034',#90,$,$,40.,.SWINGING.,$,.LEFT.,$);
#40=IFCWINDOW('0Generate0000000000040',#90,'V',$,$,#140,$,$,1500.,2000.{d});
#41={window_type};
#42=IFCRELDEFINESBYTYPE('0Generate0000000000042',#90,$,$,(#40),#41);
#43=IFCWINDOWLININGPROPERTIES('0Generate0000000000043',#90,$,$,100.,50.,40.,60.,0.75,$,0.5,$,${e2});
#44=IFCWINDOWPANELPROPERTIES('0Generate0000000000044',#90,$,$,.SIDEHUNGLEFTHAND.,.LEFT.,60.,70.,$);
#45=IFCWINDOWPANELPROPERTIES('0Generate0000000000045',#90,$,$,.SIDEHUNGRIGHTHAND.,.RIGHT.,60.,70.,$);
#46=IFCWINDOWPANELPROPERTIES('0Generate0000000000046',#90,$,$,.FIXEDCASEMENT.,.TOP.,60.,70.,$);
#90=IFCOWNERHISTORY(#91,#92,$,.NOCHANGE.,$,$,$,1735027200);
#91=IFCPERSONANDORGANIZATION(#93,#94,$);
#92=IFCAPPLICATION(#94,'1','M','M');
#93=IFCPERSON($,'Doe',$,$,$,$,$,$);
#94=IFCORGANIZATION($,'O',$,$,$);
#120=IFCLOCALPLACEMENT(#11,#7);
#121=IFCLOCALPLACEMENT(#11,#7);
#122=IFCLOCALPLACEMENT(#11,#7);
#130=IFCLOCALPLACEMENT(#11,#7);
#140=IFCLOCALPLACEMENT(#11,#7);
ENDSEC;\nEND-ISO-10303-21;\n",
        a = more(",$,$"),
        b = more(",$,$,$,$"),
        c = more(",$"),
        d = more(",$,$,$"),
        e = more(",$,$"),
        e2 = more(",$,$,$"),
        door_type = pick(
            "IFCDOORTYPE('0Generate0000000000031',#90,'DT',$,$,(#33,#34),$,$,$,.DOOR.,.SINGLE_SWING_LEFT.,.T.,$)",
            "IFCDOORSTYLE('0Generate0000000000031',#90,'DT',$,$,(#33,#34),$,$,.SINGLE_SWING_LEFT.,.WOOD.,.T.,.F.)"
        ),
        window_type = pick(
            "IFCWINDOWTYPE('0Generate0000000000041',#90,'VT',$,$,(#43,#44,#45,#46),$,$,$,.WINDOW.,.TRIPLE_PANEL_TOP.,.T.,$)",
            "IFCWINDOWSTYLE('0Generate0000000000041',#90,'VT',$,$,(#43,#44,#45,#46),$,$,.WOOD.,.TRIPLE_PANEL_TOP.,.T.,.F.)"
        ),
    );
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

/// Volume in m³ and bounds in m of a product's Body.
#[track_caller]
fn assert_shape(model: &Model, id: u64, volume: f64, min: [f64; 3], max: [f64; 3]) {
    let mut found = product_measures(model, Some(&[EntityId(id)]), LayerBody::Gross);
    let found = found.remove(0).1.expect("measures").expect("a Body");
    let own = found.volume.expect("a solid").value;
    assert!(
        (own - volume).abs() < 1e-3 * volume,
        "{own} is not {volume}"
    );
    let bounds = found.bounds;
    let ends = [(bounds.min, min), (bounds.max, max)];
    for (own, expected) in ends {
        let own = [own.x, own.y, own.z];
        let near = own.iter().zip(expected).all(|(a, b)| (a - b).abs() < 1e-3);
        assert!(near, "{own:?} is not {expected:?}");
    }
}

fn errors(model: &Model) -> Vec<String> {
    let report = ifc::validate::validate_declared(model).expect("validates");
    let errors = report.findings().iter();
    let errors = errors.filter(|finding| finding.severity == Severity::Error);
    errors
        .map(|e| format!("{} {:?}", e.rule, e.message))
        .collect()
}

fn text(model: &Model, id: Option<EntityId>, slot: usize) -> &Value {
    &model.get(id.expect("made")).expect("there").attributes[slot]
}

#[test]
fn a_wall_stands_between_its_points() {
    for release in RELEASES {
        let mut model = model(release);
        assert_eq!(errors(&model), [""; 0], "{release}");
        // Along y, so its layers to the left of it go towards -x.
        let draft = WallDraft::new(EntityId(20), [1.0, 2.0], [1.0, 6.0], 2.5, EntityId(15));
        let made = wall(&mut model, &draft, 1).expect("makes");
        assert_shape(
            &model,
            20,
            4.0 * 0.3 * 2.5,
            [0.7, 2.0, 0.0],
            [1.0, 6.0, 2.5],
        );
        assert_eq!(
            text(&model, made.body, 2),
            &Value::Text("SweptSolid".into())
        );
        assert_eq!(text(&model, made.axis, 2), &Value::Text("Curve2D".into()));
        assert_eq!(text(&model, made.axis, 0), &Value::Ref(EntityId(10)));
        let usage = model.get(made.usage.expect("a usage")).expect("there");
        assert_eq!(usage.attributes[1], Value::Enum("AXIS2".into()));
        assert_eq!(usage.attributes[2], Value::Enum("POSITIVE".into()));
        assert_eq!(errors(&model), [""; 0], "{release}");

        // Again, longer, turned and with the axis in its middle.
        let count = model.len();
        let again = WallDraft::new(EntityId(20), [0.0, 0.0], [5.0, 0.0], 3.0, EntityId(15));
        let made = wall(&mut model, &again.centred(0.3), 2).expect("makes");
        assert_eq!(made.replaced.len(), 2);
        assert_shape(
            &model,
            20,
            5.0 * 0.3 * 3.0,
            [0.0, -0.15, 0.0],
            [5.0, 0.15, 3.0],
        );
        // Less the two directions of the turned placement.
        assert_eq!(model.len(), count - 2, "{release}: nothing is left over");
        assert_eq!(model.ids_of_type("IFCRELASSOCIATESMATERIAL").len(), 1);
        assert_eq!(errors(&model), [""; 0], "{release}");
    }
}

#[test]
fn the_layers_of_a_wall_can_go_to_the_right() {
    let mut model = model("IFC4");
    let mut draft = WallDraft::new(EntityId(20), [0.0, 0.0], [5.0, 0.0], 3.0, EntityId(15));
    draft.to_the_left = false;
    draft.elevation = 1.0;
    wall(&mut model, &draft, 1).expect("makes");
    assert_shape(&model, 20, 4.5, [0.0, -0.3, 1.0], [5.0, 0.0, 4.0]);
}

#[test]
fn a_slab_has_its_outline_and_thickness() {
    let outline = vec![[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]];
    for release in RELEASES {
        let mut model = model(release);
        let layers = SlabThickness::Layers(EntityId(15));
        let mut draft = SlabDraft::new(EntityId(21), outline.clone(), layers);
        draft.upwards = false;
        draft.holes = vec![vec![[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0]]];
        let made = slab(&mut model, &draft, 1).expect("makes");
        assert_shape(&model, 21, 23.0 * 0.3, [0.0, 0.0, -0.3], [6.0, 4.0, 0.0]);
        let usage = model.get(made.usage.expect("a usage")).expect("there");
        assert_eq!(usage.attributes[1], Value::Enum("AXIS3".into()));
        assert_eq!(usage.attributes[2], Value::Enum("NEGATIVE".into()));
        assert_eq!(errors(&model), [""; 0], "{release}");
    }
    let mut model = model("IFC4");
    let draft = SlabDraft::new(EntityId(21), outline, SlabThickness::Metres(0.2));
    let made = slab(&mut model, &draft, 1).expect("makes");
    assert_eq!(made.usage, None);
    assert_shape(&model, 21, 4.8, [0.0; 3], [6.0, 4.0, 0.2]);
}

/// The door: lining 200 x 50, casing 60 x 10 on both sides, threshold
/// 100 x 20, panel 40.
fn door_volume() -> f64 {
    // Two posts and a head, `a` to `b` from the edge of the opening.
    let portal = |a: f64, b: f64| (a - b) * (2.0 * (2.1 - b) + 1.0 - 2.0 * a);
    let lining = portal(0.05, 0.0) * 0.2;
    let casing = portal(0.05, -0.01) * 0.01 * 2.0;
    let threshold = 0.9 * 0.02 * 0.1;
    let panel = 0.9 * (2.05 - 0.02) * 0.04;
    lining + casing + threshold + panel
}

#[test]
fn a_door_follows_the_parameters_of_its_type() {
    for release in RELEASES {
        let mut model = model(release);
        let made = door(&mut model, &OpeningFillDraft::new(EntityId(30)), 1).expect("makes");
        // The casing covers the wall by 10 mm around and in front of it.
        let (min, max) = ([-0.01, -0.01, 0.0], [1.01, 0.21, 2.11]);
        assert_shape(&model, 30, door_volume(), min, max);
        let items = text(&model, made.body, 3).as_list().expect("items").len();
        assert_eq!(items, 5, "{release}");
        assert_eq!(errors(&model), [""; 0], "{release}");
    }
}

#[test]
fn a_door_type_gets_a_map() {
    let mut model = model("IFC4");
    let mut draft = OpeningFillDraft::new(EntityId(31));
    let refused = door(&mut model, &draft, 1);
    assert!(
        matches!(
            refused,
            Err(GenerateError::Missing {
                what: "OverallWidth",
                ..
            })
        ),
        "a type has no size: {refused:?}"
    );
    draft.size = Some([1.0, 2.1]);
    let made = door(&mut model, &draft, 1).expect("makes");
    let maps = model.ids_of_type("IFCREPRESENTATIONMAP");
    let map = model.get(maps[0]).expect("there");
    assert_eq!(map.attributes[1].as_ref_id(), made.body);
    assert_eq!(errors(&model), [""; 0]);
    let again = door(&mut model, &draft, 2).expect("makes");
    assert_eq!(again.replaced.len(), 1);
    assert_eq!(model.ids_of_type("IFCREPRESENTATIONMAP").len(), 1);
}

/// `IFC4` with other parameters of the door.
fn changed(changes: &[(&str, &str)]) -> Model {
    let bytes = StepCodec.write_bytes(&model("IFC4")).expect("writes");
    let mut text = String::from_utf8(bytes).expect("text").replace("= ", "=");
    for (from, to) in changes {
        assert!(text.contains(from), "{from} is not in {text}");
        text = text.replace(from, to);
    }
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

#[test]
fn a_door_of_two_panels_under_a_transom() {
    let second = "#34=IFCDOORPANELPROPERTIES('0Generate0000000000034',#90,$,$,40.,.SWINGING.,0.25,.RIGHT.,$);
#35=IFCDOORPANELPROPERTIES('0Generate0000000000035',#90,$,$,40.,.SWINGING.,0.75,.LEFT.,$);";
    let mut model = changed(&[
        ("(#33,#34)", "(#33,#34,#35)"),
        (".SINGLE_SWING_LEFT.", ".DOUBLE_DOOR_SINGLE_SWING."),
        ("#34=IFCDOORPANELPROPERTIES('0Generate0000000000034',#90,$,$,40.,.SWINGING.,$,.LEFT.,$);", second),
        // No casing or threshold, a transom at 1.6 m, and the panel 5 mm over
        // the lining and 100 mm into the wall.
        (
            "200.,50.,100.,20.,$,$,$,$,60.,10.,$,$,$)",
            "200.,50.,$,$,40.,1600.,30.,$,$,$,$,45.,100.)",
        ),
    ]);
    let made = door(&mut model, &OpeningFillDraft::new(EntityId(30)), 1).expect("makes");
    let lining = 0.05 * (2.0 * 2.1 + 0.9) * 0.2;
    let transom = 0.9 * 0.04 * 0.2;
    let pane = 0.9 * (2.05 - 1.64) * 0.024;
    let panels = 0.91 * 1.6 * 0.04;
    let volume = lining + transom + pane + panels;
    assert_shape(&model, 30, volume, [0.0, 0.03, 0.0], [1.0, 0.23, 2.1]);
    let items = text(&model, made.body, 3).as_list().expect("items");
    assert_eq!(items.len(), 5);
    assert_eq!(errors(&model), [""; 0]);
}

#[test]
fn what_a_door_does_not_state_is_refused() {
    let refused = |changes: &[(&str, &str)], draft: OpeningFillDraft| {
        let mut model = changed(changes);
        let before = model.clone();
        let error = door(&mut model, &draft, 1).expect_err("refused");
        assert!(before.iter().eq(model.iter()), "{error}: nothing changed");
        error
    };
    let draft = OpeningFillDraft::new(EntityId(30));
    let id = EntityId;
    let revolving = refused(&[(".SINGLE_SWING_LEFT.", ".REVOLVING.")], draft.clone());
    assert!(
        matches!(revolving, GenerateError::Unsupported { .. }),
        "{revolving}"
    );
    let double = [(".SINGLE_SWING_LEFT.", ".DOUBLE_DOOR_SLIDING.")];
    let double = refused(&double, draft.clone());
    assert!(matches!(double, GenerateError::Invalid { .. }), "{double}");
    let thick = refused(&[("200.,50.,100.", "200.,600.,100.")], draft.clone());
    assert!(matches!(thick, GenerateError::Invalid { .. }), "{thick}");
    let panel = refused(&[("$,$,40.,.SWINGING.", "$,$,$,.SWINGING.")], draft.clone());
    let expected = GenerateError::Missing {
        entity: id(34),
        what: "PanelDepth",
    };
    assert_eq!(panel, expected);
    let expected = GenerateError::NotA {
        entity: id(40),
        expected: "IfcDoor",
    };
    assert_eq!(refused(&[], OpeningFillDraft::new(id(40))), expected);

    // As deep as the wall, which has to be said.
    let deep = [("200.,50.,100.,20.", "$,50.,100.,20.")];
    let error = refused(&deep, draft.clone());
    assert_eq!(
        error,
        GenerateError::Missing {
            entity: id(33),
            what: "LiningDepth"
        }
    );
    let mut model = changed(&deep);
    let mut draft = draft;
    draft.wall_thickness = Some(0.2);
    door(&mut model, &draft, 1).expect("makes");
    assert_shape(
        &model,
        30,
        door_volume(),
        [-0.01, -0.01, 0.0],
        [1.01, 0.21, 2.11],
    );
}

#[test]
fn a_window_has_its_bars_and_panels() {
    for release in RELEASES {
        let mut model = model(release);
        let made = window(&mut model, &OpeningFillDraft::new(EntityId(40)), 1).expect("makes");
        // 2000 x 1500, lining 50 x 100; the transom 40 thick at 1125, below it
        // a mullion of 60 in the middle. Frames 70 x 60, panes 24.
        let ring = |x: f64, z: f64, b: f64| x * z - (x - 2.0 * b) * (z - 2.0 * b);
        let panel = |x: f64, z: f64| ring(x, z, 0.07) * 0.06 + (x - 0.14) * (z - 0.14) * 0.024;
        let lining = ring(2.0, 1.5, 0.05) * 0.1;
        let transom = 1.9 * 0.04 * 0.1;
        let mullion = 0.06 * (1.105 - 0.05) * 0.1;
        let below = 2.0 * panel(0.97 - 0.05, 1.105 - 0.05);
        let above = panel(1.9, 1.45 - 1.145);
        let volume = lining + transom + mullion + below + above;
        assert_shape(&model, 40, volume, [0.0; 3], [2.0, 0.1, 1.5]);
        let items = text(&model, made.body, 3).as_list().expect("items").len();
        assert_eq!(items, 1 + 2 + 6, "{release}");
        assert_eq!(errors(&model), [""; 0], "{release}");
    }
}

#[test]
fn every_partitioning_of_a_window_fills_it() {
    let names = [
        ("SINGLE_PANEL", 1),
        ("DOUBLE_PANEL_VERTICAL", 2),
        ("DOUBLE_PANEL_HORIZONTAL", 2),
        ("TRIPLE_PANEL_VERTICAL", 3),
        ("TRIPLE_PANEL_HORIZONTAL", 3),
        ("TRIPLE_PANEL_BOTTOM", 3),
        ("TRIPLE_PANEL_TOP", 3),
        ("TRIPLE_PANEL_LEFT", 3),
        ("TRIPLE_PANEL_RIGHT", 3),
    ];
    let positions = |name: &str| match name {
        "DOUBLE_PANEL_VERTICAL" => ["LEFT", "RIGHT", ""],
        "DOUBLE_PANEL_HORIZONTAL" => ["TOP", "BOTTOM", ""],
        "TRIPLE_PANEL_VERTICAL" => ["LEFT", "MIDDLE", "RIGHT"],
        "TRIPLE_PANEL_HORIZONTAL" => ["TOP", "MIDDLE", "BOTTOM"],
        "TRIPLE_PANEL_BOTTOM" => ["LEFT", "RIGHT", "BOTTOM"],
        "TRIPLE_PANEL_LEFT" => ["LEFT", "TOP", "BOTTOM"],
        "TRIPLE_PANEL_RIGHT" => ["RIGHT", "TOP", "BOTTOM"],
        _ => ["LEFT", "RIGHT", "TOP"],
    };
    for (name, count) in names {
        let [a, b, c] = positions(name).map(|position| format!(".{position}.,60.,70."));
        let sets = ["(#43,#44)", "(#43,#44,#45)", "(#43,#44,#45,#46)"][count - 1];
        // The bars without thickness: then the lights fill the opening.
        let mut changes = vec![
            (".TRIPLE_PANEL_TOP.", format!(".{name}.")),
            ("(#43,#44,#45,#46)", sets.to_owned()),
            ("40.,60.,0.75,$,0.5,$", "0.,0.,0.3,0.6,0.3,0.6".to_owned()),
            (".LEFT.,60.,70.", a),
        ];
        if count > 1 {
            changes.push((".RIGHT.,60.,70.", b));
        }
        if count > 2 {
            changes.push((".TOP.,60.,70.", c));
        }
        // Each replaced once, or the second would hit what the first wrote.
        let bytes = StepCodec.write_bytes(&model("IFC4")).expect("writes");
        let mut text = String::from_utf8(bytes).expect("text");
        for (index, (from, _)) in changes.iter().enumerate() {
            text = text.replace(from, &format!("@{index}@"));
        }
        for (index, (_, to)) in changes.iter().enumerate() {
            text = text.replace(&format!("@{index}@"), to);
        }
        let mut model = StepCodec.read_bytes(text.as_bytes()).expect("parses");
        window(&mut model, &OpeningFillDraft::new(EntityId(40)), 1)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        let mut found = product_measures(&model, Some(&[EntityId(40)]), LayerBody::Gross);
        let found = found.remove(0).1.expect("measures").expect("a Body");
        // Seen from the front it has no gap. The footprint is seen from above,
        // so turn to the volume: frames and panes of all lights.
        let own = found.volume.expect("a solid").value;
        let lining = (2.0 * 1.5 - 1.9 * 1.4) * 0.1;
        let frames = own - lining - 1.9 * 1.4 * 0.024;
        // What the frames have over the panes: their length times section.
        let length = frames / (0.06 - 0.024) / 0.07;
        assert!(length > 2.0 * (1.9 + 1.4) - 0.3, "{name}: {length}");
        assert!(found.bounds.max.x <= 2.0 + 1e-9 && found.bounds.min.x >= 0.0);
        assert_eq!(errors(&model), [""; 0], "{name}");
    }
}

#[test]
fn a_railing_follows_its_path() {
    for release in RELEASES {
        let mut model = model(release);
        let path = vec![[0.0, 0.0, 0.0], [3.0, 0.0, 0.0]];
        let mut draft = RailingDraft::new(EntityId(22), path);
        draft.rails_between = vec![0.5];
        let made: Generated = railing(&mut model, &draft, 1).expect("makes");
        // Two rails of 50 mm and four posts of 40 mm up to the rail's middle.
        let round = |d: f64| PI * d * d / 4.0;
        let volume = 2.0 * 3.0 * round(0.05) + 4.0 * 0.975 * round(0.04);
        let (min, max) = ([-0.02, -0.025, 0.0], [3.02, 0.025, 1.0]);
        let mut found = product_measures(&model, Some(&[EntityId(22)]), LayerBody::Gross);
        let found = found.remove(0).1.expect("measures").expect("a Body");
        let own = found.volume.expect("a solid").value;
        // The bars are meshed, not exact.
        assert!(
            (own - volume).abs() < 0.05 * volume,
            "{own} is not {volume}"
        );
        for (own, expected) in [
            (found.bounds.min.x, min[0]),
            (found.bounds.min.z, min[2]),
            (found.bounds.max.x, max[0]),
            (found.bounds.max.z, max[2]),
        ] {
            assert!((own - expected).abs() < 2e-3, "{own} is not {expected}");
        }
        assert_eq!(
            text(&model, made.body, 3).as_list().expect("items").len(),
            6
        );
        assert_eq!(errors(&model), [""; 0], "{release}");
    }
}

#[test]
fn a_railing_turns_and_climbs() {
    let mut model = model("IFC4");
    let path = vec![[0.0, 0.0, 0.0], [2.0, 0.0, 1.0], [2.0, 2.0, 1.0]];
    railing(&mut model, &RailingDraft::new(EntityId(22), path), 1).expect("makes");
    let mesh = compile_product_mesh(&model, EntityId(22), Tolerance::MILLIMETRE);
    let mesh = mesh.expect("meshes").expect("a Body");
    let top = mesh.positions.iter().fold(0.0_f64, |top, p| top.max(p.z));
    assert!((top - 2.0).abs() < 0.02, "{top}");
    let flat = RailingDraft::new(EntityId(22), vec![[0.0; 3], [0.0; 3]]);
    let refused = railing(&mut model, &flat, 2);
    assert!(matches!(refused, Err(GenerateError::Invalid { .. })));
}
