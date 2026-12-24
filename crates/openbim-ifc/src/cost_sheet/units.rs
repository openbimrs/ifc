//! The units of a cost table.

use ifc_model::{EntityId, Model, Value};
use ifc_properties::{exact_unit, resolve_unit};

/// A unit a table can name.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum TableUnit {
    /// A measured one: the measure, the quantity entity with its value
    /// attribute, and the `IfcSIUnit` as `(type, prefix, name)`, or the
    /// seconds of a time that is no SI unit.
    Measured {
        measure: &'static str,
        quantity: (&'static str, &'static str),
        si: Option<(&'static str, Option<&'static str>, &'static str)>,
        seconds: Option<(&'static str, f64)>,
    },
    /// Pieces, by the name of one.
    Piece(String),
}

impl TableUnit {
    pub(super) fn parse(text: &str) -> Self {
        let length = ("IFCLENGTHMEASURE", ("IfcQuantityLength", "LengthValue"));
        let area = ("IFCAREAMEASURE", ("IfcQuantityArea", "AreaValue"));
        let volume = ("IFCVOLUMEMEASURE", ("IfcQuantityVolume", "VolumeValue"));
        let mass = ("IFCMASSMEASURE", ("IfcQuantityWeight", "WeightValue"));
        let time = ("IFCTIMEMEASURE", ("IfcQuantityTime", "TimeValue"));
        let si = |of: (&'static str, _), unit, prefix, name| Self::Measured {
            measure: of.0,
            quantity: of.1,
            si: Some((unit, prefix, name)),
            seconds: None,
        };
        let clock = |name, seconds| Self::Measured {
            measure: time.0,
            quantity: time.1,
            si: None,
            seconds: Some((name, seconds)),
        };
        match text.trim() {
            "m" => si(length, "LENGTHUNIT", None, "METRE"),
            "mm" => si(length, "LENGTHUNIT", Some("MILLI"), "METRE"),
            "cm" => si(length, "LENGTHUNIT", Some("CENTI"), "METRE"),
            "km" => si(length, "LENGTHUNIT", Some("KILO"), "METRE"),
            "m2" | "m²" => si(area, "AREAUNIT", None, "SQUARE_METRE"),
            "cm2" | "cm²" => si(area, "AREAUNIT", Some("CENTI"), "SQUARE_METRE"),
            "mm2" | "mm²" => si(area, "AREAUNIT", Some("MILLI"), "SQUARE_METRE"),
            "m3" | "m³" => si(volume, "VOLUMEUNIT", None, "CUBIC_METRE"),
            "mm3" | "mm³" => si(volume, "VOLUMEUNIT", Some("MILLI"), "CUBIC_METRE"),
            "g" => si(mass, "MASSUNIT", None, "GRAM"),
            "kg" => si(mass, "MASSUNIT", Some("KILO"), "GRAM"),
            "t" => si(mass, "MASSUNIT", Some("MEGA"), "GRAM"),
            "s" => si(time, "TIMEUNIT", None, "SECOND"),
            "min" => clock("MINUTE", 60.0),
            "h" => clock("HOUR", 3_600.0),
            "d" => clock("DAY", 86_400.0),
            piece => Self::Piece(piece.to_owned()),
        }
    }

    /// The unit whose symbol is that of entity `unit`.
    pub(super) fn symbol(model: &Model, unit: EntityId) -> Option<String> {
        let entity = model.get(unit)?;
        if entity.is_type("IFCCONTEXTDEPENDENTUNIT") {
            return entity.text(2).map(str::to_owned);
        }
        resolve_unit(model, unit)
            .ok()?
            .symbol
            .map(|s| s.to_string())
    }

    /// The symbol of the project's unit of `measure`.
    pub(super) fn project_symbol(model: &Model, measure: &str) -> Option<String> {
        Self::symbol(model, exact_unit(model, measure, None).ok()?.unit?)
    }
}

/// The measure that is the quantity entity `type_name`'s.
pub(super) fn measure_of(type_name: &str) -> Option<&'static str> {
    Some(match type_name {
        "IFCQUANTITYLENGTH" => "IFCLENGTHMEASURE",
        "IFCQUANTITYAREA" => "IFCAREAMEASURE",
        "IFCQUANTITYVOLUME" => "IFCVOLUMEMEASURE",
        "IFCQUANTITYWEIGHT" => "IFCMASSMEASURE",
        "IFCQUANTITYTIME" => "IFCTIMEMEASURE",
        "IFCQUANTITYCOUNT" => "IFCCOUNTMEASURE",
        _ => return None,
    })
}

pub(super) fn typed(measure: &str, value: f64) -> Value {
    #[allow(clippy::cast_possible_truncation)]
    let value = if measure == "IFCCOUNTMEASURE" && value.fract() == 0.0 && value.abs() < 1e15 {
        Value::Integer(value as i64)
    } else {
        Value::Real(value)
    };
    Value::Typed {
        type_name: measure.into(),
        value: Box::new(value),
    }
}
