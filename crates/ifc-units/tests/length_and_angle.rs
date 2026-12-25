//! What `length_and_angle` accepts and refuses (#590).

use ifc_model::{Entity, EntityId, Model, Value};
use ifc_units::{length_and_angle, UnitError};

fn id(n: u64) -> EntityId {
    EntityId(n)
}

fn si(unit_type: &str, prefix: Option<&str>, name: &str) -> Entity {
    Entity::new(
        "IFCSIUNIT",
        vec![
            Value::Derived,
            Value::Enum(unit_type.into()),
            prefix.map_or(Value::Null, |prefix| Value::Enum(prefix.into())),
            Value::Enum(name.into()),
        ],
    )
}

fn measure(factor: f64, unit: u64) -> Entity {
    let value = Value::Typed {
        type_name: "IFCLENGTHMEASURE".into(),
        value: Box::new(Value::Real(factor)),
    };
    Entity::new("IFCMEASUREWITHUNIT", vec![value, Value::Ref(id(unit))])
}

fn conversion(dimensions: Option<u64>, factor: u64) -> Entity {
    Entity::new(
        "IFCCONVERSIONBASEDUNIT",
        vec![
            dimensions.map_or(Value::Null, |at| Value::Ref(id(at))),
            Value::Enum("LENGTHUNIT".into()),
            Value::Text("X".into()),
            Value::Ref(id(factor)),
        ],
    )
}

fn exponents(length: i64) -> Entity {
    let mut slots = vec![Value::Integer(0); 7];
    slots[0] = Value::Integer(length);
    Entity::new("IFCDIMENSIONALEXPONENTS", slots)
}

/// `#90` the assignment of `units`, `#91` the project; no header.
fn model(entities: Vec<(u64, Entity)>, units: &[u64]) -> Model {
    let mut model = Model::new();
    for (n, entity) in entities {
        model.insert(id(n), entity);
    }
    let units = units.iter().map(|unit| Value::Ref(id(*unit))).collect();
    model.insert(
        id(90),
        Entity::new("IFCUNITASSIGNMENT", vec![Value::List(units)]),
    );
    let mut slots = vec![Value::Null; 9];
    slots[8] = Value::Ref(id(90));
    model.insert(id(91), Entity::new("IFCPROJECT", slots));
    model
}

fn cause(model: &Model) -> UnitError {
    match length_and_angle(model) {
        Err(UnitError::ProjectUnit { cause, .. }) => *cause,
        other => panic!("not a refused unit: {other:?}"),
    }
}

#[test]
fn a_foot_of_twelve_inches_is_followed() {
    let foot = model(
        vec![
            (1, si("LENGTHUNIT", Some("MILLI"), "METRE")),
            (2, measure(25.4, 1)),
            (3, conversion(Some(6), 2)),
            (4, measure(12.0, 3)),
            (5, conversion(Some(6), 4)),
            (6, exponents(1)),
        ],
        &[5],
    );
    let units = length_and_angle(&foot).expect("resolves");
    assert!((units.length_to_metres - 0.3048).abs() < 1e-15);
    assert_eq!(units.angle_to_radians, None);
}

#[test]
fn units_that_define_each_other_are_refused() {
    let cyclic = model(
        vec![
            (2, measure(2.0, 5)),
            (3, conversion(None, 2)),
            (4, measure(3.0, 3)),
            (5, conversion(None, 4)),
        ],
        &[5],
    );
    assert_eq!(
        cause(&cyclic),
        UnitError::CyclicConversion {
            cycle: vec![id(5), id(3), id(5)]
        }
    );
}

/// A contradiction makes the factor doubtful; an unset `Dimensions` does not.
#[test]
fn dimensions_must_not_contradict_the_unit_type() {
    let inch = |dimensions, length| {
        model(
            vec![
                (1, si("LENGTHUNIT", None, "METRE")),
                (2, measure(0.0254, 1)),
                (3, conversion(dimensions, 2)),
                (6, exponents(length)),
            ],
            &[3],
        )
    };
    for accepted in [inch(None, 1), inch(Some(6), 1)] {
        assert_eq!(
            length_and_angle(&accepted).map(|units| units.length_to_metres),
            Ok(0.0254)
        );
    }
    assert!(matches!(
        cause(&inch(Some(6), 2)),
        UnitError::DimensionMismatch { unit, .. } if unit == id(3)
    ));
}

#[test]
fn a_wrong_number_of_slots_is_refused_in_the_length_unit_only() {
    let mut long = si("LENGTHUNIT", None, "METRE");
    long.attributes.push(Value::Null);
    assert!(matches!(
        cause(&model(vec![(1, long)], &[1])),
        UnitError::MalformedSlots {
            expected: 4,
            actual: 5,
            ..
        }
    ));

    let mut pressure = si("PRESSUREUNIT", Some("BOGUS"), "PASCAL");
    pressure.attributes.push(Value::Null);
    let units = length_and_angle(&model(
        vec![(1, si("LENGTHUNIT", None, "METRE")), (2, pressure)],
        &[1, 2],
    ));
    assert_eq!(units.map(|units| units.length_to_metres), Ok(1.0));
}
