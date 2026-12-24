//! Display symbols of units (#594).
//!
//! SI symbols and the way they combine are the SI Brochure's (9th edition,
//! also ISO 80000-1): the prefix symbol joined to the unit's, a power as a
//! superscript that covers the prefix (`mm²`), products with a middle dot and
//! one solidus with the divisor in brackets (`W/(m²·K)`). The micro prefix is
//! U+00B5. The conversion-based units have the symbols of NIST SP 811
//! Appendix B.8. The IFC4 names that differ between the UK and the US (ton,
//! gallon, pint, fluid ounce), the acre and the US survey foot have none.

use std::sync::Arc;

use super::named::named_unit;

/// How far a unit's factor may lie from its namesake's before the name is not
/// believed: IFC4 Table 673 itself rounds the pound to 0.454 kg.
const NAME_TOLERANCE: f64 = 0.01;

/// A symbol and the power it stands in: `m²` is `("m", 2)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Symbol {
    base: String,
    power: i32,
}

impl Symbol {
    fn new(base: impl Into<String>, power: i32) -> Self {
        Self {
            base: base.into(),
            power,
        }
    }

    /// The symbol of an `IfcSIUnit`, from upper-case enumeration constants.
    pub(crate) fn si(prefix: Option<&str>, name: &str) -> Option<Self> {
        let (base, power) = si_name_symbol(name)?;
        let prefix = match prefix {
            None => "",
            Some(prefix) => prefix_symbol(prefix)?,
        };
        Some(Self::new(format!("{prefix}{base}"), power))
    }

    /// The symbol of a conversion-based unit by its IFC name, when its
    /// dimensions and factor are those the name stands for.
    pub(crate) fn named(name: &str, dimensions: [i32; 7], scale: f64) -> Option<Self> {
        let unit = named_unit(name)?;
        let near = (scale / unit.scale() - 1.0).abs() <= NAME_TOLERANCE;
        if unit.dimensions != dimensions || !near {
            return None;
        }
        let (base, power) = match unit.name {
            "inch" => ("in", 1),
            "foot" => ("ft", 1),
            "yard" => ("yd", 1),
            "mile" => ("mi", 1),
            "square inch" => ("in", 2),
            "square foot" => ("ft", 2),
            "square yard" => ("yd", 2),
            "square mile" => ("mi", 2),
            "cubic inch" => ("in", 3),
            "cubic foot" => ("ft", 3),
            "cubic yard" => ("yd", 3),
            "litre" => ("L", 1),
            "degree" => ("°", 1),
            "ounce" => ("oz", 1),
            "pound" => ("lb", 1),
            "lbf" => ("lbf", 1),
            "kip" => ("kip", 1),
            "psi" => ("psi", 1),
            "ksi" => ("ksi", 1),
            "minute" => ("min", 1),
            "hour" => ("h", 1),
            "day" => ("d", 1),
            "btu" => ("Btu", 1),
            _ => return None,
        };
        Some(Self::new(base, power))
    }

    /// The symbol on its own: `mm²`.
    pub(crate) fn text(&self) -> Arc<str> {
        format!("{}{}", self.base, superscript(self.power)).into()
    }
}

/// The symbol of a product of powers, in the order given: `W/(m²·K)`.
/// `None` when everything cancels.
pub(crate) fn product(factors: impl IntoIterator<Item = (Symbol, i32)>) -> Option<Arc<str>> {
    let mut merged: Vec<Symbol> = Vec::new();
    for (symbol, exponent) in factors {
        let power = symbol.power.checked_mul(exponent)?;
        match merged.iter_mut().find(|other| other.base == symbol.base) {
            Some(other) => other.power = other.power.checked_add(power)?,
            None => merged.push(Symbol::new(symbol.base, power)),
        }
    }
    let join = |symbols: &[Symbol]| {
        let texts: Vec<_> = symbols.iter().map(Symbol::text).collect();
        texts.join("·")
    };
    merged.retain(|symbol| symbol.power != 0);
    let (over, mut under): (Vec<_>, Vec<_>) =
        merged.iter().cloned().partition(|symbol| symbol.power > 0);
    if over.is_empty() {
        return (!under.is_empty()).then(|| join(&under).into());
    }
    for symbol in &mut under {
        symbol.power = symbol.power.checked_neg()?;
    }
    Some(match under.len() {
        0 => join(&over).into(),
        1 => format!("{}/{}", join(&over), join(&under)).into(),
        _ => format!("{}/({})", join(&over), join(&under)).into(),
    })
}

/// `²`, `⁻¹`; nothing for the first power.
fn superscript(power: i32) -> String {
    if power == 1 {
        return String::new();
    }
    power
        .to_string()
        .chars()
        .map(|c| match c {
            '-' => '⁻',
            '1' => '¹',
            '2' => '²',
            '3' => '³',
            // U+2070 and U+2074 to U+2079 are the other digits.
            digit => char::from_u32(0x2070 + digit.to_digit(10).unwrap_or(0)).unwrap_or(digit),
        })
        .collect()
}

fn prefix_symbol(prefix: &str) -> Option<&'static str> {
    Some(match prefix {
        "EXA" => "E",
        "PETA" => "P",
        "TERA" => "T",
        "GIGA" => "G",
        "MEGA" => "M",
        "KILO" => "k",
        "HECTO" => "h",
        "DECA" => "da",
        "DECI" => "d",
        "CENTI" => "c",
        "MILLI" => "m",
        "MICRO" => "\u{b5}",
        "NANO" => "n",
        "PICO" => "p",
        "FEMTO" => "f",
        "ATTO" => "a",
        _ => return None,
    })
}

/// `IfcSIUnitName` as a symbol and a power.
fn si_name_symbol(name: &str) -> Option<(&'static str, i32)> {
    Some(match name {
        "METRE" => ("m", 1),
        "SQUARE_METRE" => ("m", 2),
        "CUBIC_METRE" => ("m", 3),
        "GRAM" => ("g", 1),
        "SECOND" => ("s", 1),
        "AMPERE" => ("A", 1),
        "KELVIN" => ("K", 1),
        "DEGREE_CELSIUS" => ("°C", 1),
        "MOLE" => ("mol", 1),
        "CANDELA" => ("cd", 1),
        "RADIAN" => ("rad", 1),
        "STERADIAN" => ("sr", 1),
        "HERTZ" => ("Hz", 1),
        "NEWTON" => ("N", 1),
        "PASCAL" => ("Pa", 1),
        "JOULE" => ("J", 1),
        "WATT" => ("W", 1),
        "COULOMB" => ("C", 1),
        "VOLT" => ("V", 1),
        "FARAD" => ("F", 1),
        "OHM" => ("Ω", 1),
        "SIEMENS" => ("S", 1),
        "WEBER" => ("Wb", 1),
        "TESLA" => ("T", 1),
        "HENRY" => ("H", 1),
        "LUMEN" => ("lm", 1),
        "LUX" => ("lx", 1),
        "BECQUEREL" => ("Bq", 1),
        "GRAY" => ("Gy", 1),
        "SIEVERT" => ("Sv", 1),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_product_groups_its_divisor() {
        let si = |prefix, name| Symbol::si(prefix, name).expect("a symbol");
        let text = |factors: Vec<(Symbol, i32)>| product(factors).as_deref().map(str::to_owned);
        let (metre, second) = (si(None, "METRE"), si(None, "SECOND"));
        assert_eq!(
            text(vec![
                (si(None, "WATT"), 1),
                (si(None, "SQUARE_METRE"), -1),
                (si(None, "KELVIN"), -1)
            ])
            .as_deref(),
            Some("W/(m²·K)")
        );
        assert_eq!(
            text(vec![(metre.clone(), 1), (second, -1)]).as_deref(),
            Some("m/s")
        );
        assert_eq!(text(vec![(metre.clone(), -1)]).as_deref(), Some("m⁻¹"));
        assert_eq!(
            text(vec![(si(None, "SQUARE_METRE"), 2), (metre.clone(), 6)]).as_deref(),
            Some("m¹⁰")
        );
        assert_eq!(text(vec![(metre.clone(), 1), (metre, -1)]), None);
    }

    #[test]
    fn every_si_name_of_the_schemas_has_a_symbol() {
        let mut count = 0;
        for schema in [
            ifc_schema::ifc2x3(),
            ifc_schema::ifc4(),
            ifc_schema::ifc4x3(),
        ] {
            for (name, table) in [("IFCSIUNITNAME", true), ("IFCSIPREFIX", false)] {
                let kind = &schema.type_def(name).expect("declared").kind;
                let ifc_schema::TypeKind::Enumeration(values) = kind else {
                    panic!("{name} is an enumeration")
                };
                for value in values {
                    let value = value.to_ascii_uppercase();
                    count += 1;
                    let known = if table {
                        si_name_symbol(&value).is_some()
                    } else {
                        prefix_symbol(&value).is_some()
                    };
                    assert!(known, "{name}.{value}");
                }
            }
        }
        assert_eq!(count, 3 * (30 + 16));
    }
}
