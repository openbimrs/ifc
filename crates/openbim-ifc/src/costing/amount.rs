//! The value of an `IfcAppliedValue`.

use ifc_cost::value::{ArithmeticOperator, CostValue};
use ifc_model::{EntityId, Model, Value};
use ifc_properties::exact_unit;

use super::CostingError;

/// How deep formulas may nest.
const MAX_DEPTH: usize = 64;

/// What a value comes to.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Worth {
    /// The number; for a rate, per SI unit of `per`.
    pub amount: f64,
    /// Whether it is money, or a plain number such as a percentage.
    pub is_money: bool,
    /// For a rate, the dimensions of what it is per, as exponents of length,
    /// mass, time, current, temperature, substance and light. All 0 for a rate
    /// per piece.
    pub per: Option<[i32; 7]>,
}

/// Evaluate applied value `id`; `None` when it does not apply `on` that date.
pub(super) fn evaluate(
    model: &Model,
    id: EntityId,
    on: Option<&str>,
    depth: usize,
) -> Result<Option<Worth>, CostingError> {
    if depth > MAX_DEPTH {
        return Err(CostingError::TooDeep { entity: id });
    }
    let entity = model.get(id).ok_or(CostingError::WrongEntity {
        entity: id,
        expected: "IfcAppliedValue",
    })?;
    let value = CostValue::new(id, entity);
    if !applies(&value, on)? {
        return Ok(None);
    }
    let undefined = |reason| CostingError::Undefined { entity: id, reason };
    let components = value.component_refs();
    let mut worth = if components.is_empty() {
        stated(&value).ok_or_else(|| undefined("the value states no amount"))?
    } else {
        let mut parts = Vec::with_capacity(components.len());
        for component in components {
            parts.extend(evaluate(model, component, on, depth + 1)?);
        }
        match (parts[..].len(), value.operator()) {
            (0, _) => return Ok(None),
            (1, None) => parts[0],
            (_, None) => return Err(undefined("the components have no operator")),
            (_, Some(operator)) => combine(operator, &parts).map_err(undefined)?,
        }
    };
    if let Some(basis) = basis(model, &value)? {
        match worth.per {
            None => {
                worth.amount /= basis.0;
                worth.per = Some(basis.1);
            }
            // The components' own bases were applied; this one restates them.
            Some(per) if per == basis.1 => {}
            Some(_) => return Err(undefined("the components are per something else")),
        }
    }
    Ok(Some(worth))
}

/// Whether the value applies on the date.
fn applies(value: &CostValue<'_>, on: Option<&str>) -> Result<bool, CostingError> {
    let dates = (value.applicable_date(), value.fixed_until_date());
    let Some(on) = on else {
        return match dates {
            (None, None) => Ok(true),
            _ => Err(CostingError::NeedsDate { entity: value.id() }),
        };
    };
    // Both are ISO 8601 dates, which sort as text; a time after it is cut.
    let day = |date: &str| date.get(..10).map(str::to_owned).unwrap_or_default();
    let from = dates.0.is_none_or(|from| day(from) <= day(on));
    let until = dates.1.is_none_or(|until| day(on) <= day(until));
    Ok(from && until)
}

fn stated(value: &CostValue<'_>) -> Option<Worth> {
    let is_money = value.is_monetary();
    let plain = match value.applied_value()? {
        Value::Typed { type_name, .. } => {
            is_money
                || [
                    "IFCRATIOMEASURE",
                    "IFCPOSITIVERATIOMEASURE",
                    "IFCNORMALISEDRATIOMEASURE",
                    "IFCREAL",
                    "IFCINTEGER",
                    "IFCNUMERICMEASURE",
                    "IFCCOUNTMEASURE",
                ]
                .iter()
                .any(|name| type_name.eq_ignore_ascii_case(name))
        }
        _ => false,
    };
    // A length or a reference is no cost, and no factor without its unit.
    plain.then_some(Worth {
        amount: value.amount()?,
        is_money,
        per: None,
    })
}

/// The unit basis: how many SI units, of which dimensions.
fn basis(model: &Model, value: &CostValue<'_>) -> Result<Option<(f64, [i32; 7])>, CostingError> {
    let Some(basis) = value.unit_basis(model) else {
        return Ok(None);
    };
    let undefined = |reason| CostingError::Undefined {
        entity: basis.id,
        reason,
    };
    let count = basis
        .value
        .filter(|value| value.is_finite() && *value > 0.0)
        .ok_or_else(|| undefined("a unit basis is a positive number"))?;
    let Some(Value::Typed { type_name, .. }) = value.unit_basis_component(model) else {
        return Err(undefined("the unit basis states no measure"));
    };
    let pieces = ["IFCCOUNTMEASURE", "IFCNUMERICMEASURE", "IFCRATIOMEASURE"];
    if pieces
        .iter()
        .any(|name| type_name.eq_ignore_ascii_case(name))
    {
        return Ok(Some((count, [0; 7])));
    }
    let unit = exact_unit(model, type_name, basis.unit).map_err(|error| CostingError::Unit {
        entity: basis.id,
        error,
    })?;
    Ok(Some((count * unit.scale, unit.dimensions)))
}

/// Apply `operator` to `parts`, at least one.
fn combine(operator: ArithmeticOperator, parts: &[Worth]) -> Result<Worth, &'static str> {
    let alike = |a: &Worth, b: &Worth| a.is_money == b.is_money && a.per == b.per;
    let first = parts[0];
    let two = || match parts {
        [a, b] => Ok((*a, *b)),
        _ => Err("SUBTRACT, DIVIDE and MODULO are defined for two components"),
    };
    let checked = |worth: Worth| {
        if worth.amount.is_finite() {
            Ok(worth)
        } else {
            Err("the formula has no finite result")
        }
    };
    match operator {
        ArithmeticOperator::Add => {
            if !parts.iter().all(|part| alike(part, &first)) {
                return Err("money, plain numbers and rates of different things have no sum");
            }
            checked(Worth {
                amount: parts.iter().map(|part| part.amount).sum(),
                ..first
            })
        }
        ArithmeticOperator::Subtract => {
            let (a, b) = two()?;
            if !alike(&a, &b) {
                return Err(
                    "money, plain numbers and rates of different things have no difference",
                );
            }
            checked(Worth {
                amount: a.amount - b.amount,
                ..a
            })
        }
        ArithmeticOperator::Multiply => {
            if parts.iter().filter(|part| part.is_money).count() > 1 {
                return Err("money times money is no cost");
            }
            let mut rates = parts.iter().filter_map(|part| part.per);
            let per = rates.next();
            if rates.next().is_some() {
                return Err("the product of two rates is no cost");
            }
            checked(Worth {
                amount: parts.iter().map(|part| part.amount).product(),
                is_money: parts.iter().any(|part| part.is_money),
                per,
            })
        }
        ArithmeticOperator::Divide => {
            let (a, b) = two()?;
            let per = match (a.per, b.per) {
                (per, None) => per,
                (a, b) if a == b => None,
                _ => return Err("the quotient of these rates is no cost"),
            };
            if b.is_money && !a.is_money {
                return Err("a number divided by money is no cost");
            }
            checked(Worth {
                amount: a.amount / b.amount,
                is_money: a.is_money && !b.is_money,
                per,
            })
        }
        ArithmeticOperator::Modulo => {
            let (a, b) = two()?;
            let whole = |part: &Worth| {
                !part.is_money
                    && part.per.is_none()
                    && part.amount > 0.0
                    && part.amount.fract() == 0.0
            };
            if !(whole(&a) && whole(&b)) {
                return Err("MODULO is defined for two positive integers");
            }
            checked(Worth {
                amount: a.amount % b.amount,
                ..a
            })
        }
        _ => Err("the operator is not known"),
    }
}
