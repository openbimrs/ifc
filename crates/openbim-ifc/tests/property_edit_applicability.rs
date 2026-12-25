//! Which buildingSMART sets an edit may create on an object (#567).

#![cfg(all(feature = "step", feature = "properties", feature = "property-catalog"))]

use ifc::{
    apply_property_edits, Codec, EntityId, Model, PropertyEdit, PropertyEditFailure, StepCodec,
    Value,
};

const SLAB: u64 = 10;
const WALL: u64 = 11;
const WALL_CASE: u64 = 12;
const WALL_TYPE: u64 = 13;
const PUMP_TYPE: u64 = 14;
const VALVE: u64 = 15;
const TYPED_VALVE: u64 = 16;
const PLAIN_VALVE: u64 = 17;

fn model(schema: &str) -> Model {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
         FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('{schema}'));\nENDSEC;\nDATA;
#1=IFCPROJECT('0YvctVUKr0kugbFTf53O9L',$,'P',$,$,$,$,$,$);
#10=IFCSLAB('1YvctVUKr0kugbFTf53O10',$,'Slab',$,$,$,$,$,$);
#11=IFCWALL('1YvctVUKr0kugbFTf53O11',$,'Wall',$,$,$,$,$,$);
#12=IFCWALLSTANDARDCASE('1YvctVUKr0kugbFTf53O12',$,'Case',$,$,$,$,$,$);
#13=IFCWALLTYPE('1YvctVUKr0kugbFTf53O13',$,'Wall type',$,$,$,$,$,$,.STANDARD.);
#14=IFCPUMPTYPE('1YvctVUKr0kugbFTf53O14',$,'Pump type',$,$,$,$,$,$,.CIRCULATOR.);
#15=IFCVALVE('1YvctVUKr0kugbFTf53O15',$,'Valve',$,$,$,$,$,.GASTAP.);
#16=IFCVALVE('1YvctVUKr0kugbFTf53O16',$,'Typed valve',$,$,$,$,$,.NOTDEFINED.);
#17=IFCVALVE('1YvctVUKr0kugbFTf53O17',$,'Plain valve',$,$,$,$,$,$);
#18=IFCVALVETYPE('1YvctVUKr0kugbFTf53O18',$,'Valve type',$,$,$,$,$,$,.GASTAP.);
#19=IFCRELDEFINESBYTYPE('1YvctVUKr0kugbFTf53O19',$,$,$,(#16),#18);
#20=IFCPROPERTYSET('1YvctVUKr0kugbFTf53O20',$,'Pset_WallCommon',$,(#21));
#21=IFCPROPERTYSINGLEVALUE('IsExternal',$,IFCBOOLEAN(.T.),$);
#22=IFCPROPERTYSET('1YvctVUKr0kugbFTf53O22',$,'Pset_Ours',$,(#21));
ENDSEC;\nEND-ISO-10303-21;\n"
    );
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

fn set(
    model: &mut Model,
    object: u64,
    set: &str,
    name: &str,
    value: (&str, Value),
) -> Result<(), String> {
    let value = Value::Typed {
        type_name: value.0.into(),
        value: Box::new(value.1),
    };
    let edits = [PropertyEdit::set(EntityId(object), set, name, value)];
    match apply_property_edits(model, &edits, 7) {
        Ok(_) => Ok(()),
        Err(error) => match error.failure {
            PropertyEditFailure::Template(reason) => Err(reason),
            other => panic!("{set}: {other:?}"),
        },
    }
}

fn external() -> (&'static str, Value) {
    ("IFCBOOLEAN", Value::Bool(true))
}

fn label() -> (&'static str, Value) {
    ("IFCLABEL", Value::Text("a".into()))
}

#[test]
fn a_reserved_name_the_catalog_lacks_is_refused() {
    let mut model = model("IFC4");
    let before = model.len();
    for name in ["Pset_NoSuchSet", "Qto_NoSuchQuantities", "PSET_WallCommon"] {
        let reason = set(&mut model, WALL, name, "X", label()).expect_err(name);
        assert!(reason.contains(name) && reason.contains("none"), "{reason}");
    }
    assert_eq!(model.len(), before, "nothing is written");
    set(&mut model, WALL, "Acme_Data", "X", label()).expect("an own set has its own name");
}

#[test]
fn a_set_is_created_on_what_it_applies_to() {
    for schema in ["IFC4", "IFC4X3_ADD2"] {
        let mut model = model(schema);
        let reason = set(
            &mut model,
            SLAB,
            "Pset_WallCommon",
            "IsExternal",
            external(),
        )
        .expect_err("a slab is no wall");
        assert!(
            reason.contains("IfcWall") && reason.contains("IFCSLAB"),
            "{schema}: {reason}"
        );
        // The wall, a subtype of it, and its type object.
        for object in [WALL, WALL_CASE, WALL_TYPE] {
            set(
                &mut model,
                object,
                "Pset_WallCommon",
                "IsExternal",
                external(),
            )
            .unwrap_or_else(|reason| panic!("{schema} #{object}: {reason}"));
        }
        let reason = set(
            &mut model,
            PUMP_TYPE,
            "Pset_WallCommon",
            "IsExternal",
            external(),
        )
        .expect_err("a pump type is no wall type");
        assert!(reason.contains("IFCPUMPTYPE"), "{reason}");
    }
}

/// `Pset_ValveTypeGasTap` applies to `IfcValve/GASTAP`: stated on the valve,
/// or by its type when the valve leaves it open.
#[test]
fn a_predefined_type_narrows_the_applicability() {
    let mut model = model("IFC4");
    let mut gas_tap = |object| {
        set(
            &mut model,
            object,
            "Pset_ValveTypeGasTap",
            "HasHoseUnion",
            external(),
        )
    };
    gas_tap(VALVE).expect("a gas tap");
    gas_tap(TYPED_VALVE).expect("a gas tap by its type");
    let reason = gas_tap(PLAIN_VALVE).expect_err("not known to be one");
    assert!(
        reason.contains("GASTAP") && reason.contains("without a PredefinedType"),
        "{reason}"
    );
}

/// What a file already states stays editable, wherever it states it.
#[test]
fn a_set_the_file_states_is_edited_as_it_is() {
    let mut model = model("IFC4");
    for (rel, set) in [("90", 20), ("91", 22)] {
        model.push(ifc::Entity::new(
            "IFCRELDEFINESBYPROPERTIES",
            vec![
                Value::Text(format!("1YvctVUKr0kugbFTf53O{rel}").into()),
                Value::Null,
                Value::Null,
                Value::Null,
                Value::List(vec![Value::Ref(EntityId(SLAB))]),
                Value::Ref(EntityId(set)),
            ],
        ));
    }
    for name in ["Pset_WallCommon", "Pset_Ours"] {
        set(
            &mut model,
            SLAB,
            name,
            "IsExternal",
            ("IFCBOOLEAN", Value::Bool(false)),
        )
        .unwrap_or_else(|reason| panic!("{name}: {reason}"));
    }
}
