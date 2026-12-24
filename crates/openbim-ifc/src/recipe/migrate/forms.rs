//! A value in the form the target declares.

use dates::{date_record, date_text};
use ifc_model::{EntityId, Value};
use ifc_schema::{Attribute, Schema, TypeKind};

use super::{is_select, Migration};

/// The constants of an enumeration type, through aliases.
pub(super) fn constants<'s>(schema: &'s Schema, declared: &str) -> Option<&'s [String]> {
    let mut current = declared.to_owned();
    for _ in 0..16 {
        match &schema.type_def(&current)?.kind {
            TypeKind::Enumeration(constants) => return Some(constants),
            TypeKind::Defined(alias) => current = alias.trim().to_owned(),
            _ => return None,
        }
    }
    None
}

impl Migration<'_> {
    /// `value` of source attribute `had` as target attribute `has` takes it,
    /// or why it cannot.
    pub(super) fn value(
        &mut self,
        value: &Value,
        had: &Attribute,
        has: &Attribute,
    ) -> Result<Value, String> {
        if has.type_name == "IfcPresentationStyleAssignment" {
            return Ok(self.assigned_styles(value));
        }
        let single = !matches!(value, Value::List(_));
        if has.aggregate && single {
            return Ok(Value::List(vec![self.scalar(value, had, has)?]));
        }
        // A compound angle is a list by its type, not by its attribute.
        let base = self.into.resolve_defined(&has.type_name);
        if !has.aggregate && !single && !base.starts_with("LIST") {
            let Value::List(items) = value else {
                return Err("it is no list".to_owned());
            };
            return match &items[..] {
                [only] => self.scalar(only, had, has),
                _ => Err("the target holds one value, and there are several".to_owned()),
            };
        }
        self.scalar(value, had, has)
    }

    fn scalar(&mut self, value: &Value, had: &Attribute, has: &Attribute) -> Result<Value, String> {
        let into = self.into;
        match value {
            Value::List(items) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    if let Some(styles) = self.styles_in(item) {
                        out.extend(styles);
                    } else {
                        out.push(self.scalar(item, had, has)?);
                    }
                }
                Ok(Value::List(out))
            }
            Value::Ref(id) => {
                let wants_text = into
                    .type_def(&has.type_name)
                    .is_some_and(|_| into.resolve_defined(&has.type_name).starts_with("STRING"));
                if wants_text {
                    return date_text(self.source, *id, &has.type_name)
                        .map(|text| Value::Text(text.as_str().into()))
                        .ok_or_else(|| "it cannot be written as text".to_owned());
                }
                Ok(Value::Ref(*id))
            }
            Value::Enum(token) => {
                let Some(known) = constants(into, &has.type_name) else {
                    return Err(format!("{} is no enumeration", has.type_name));
                };
                let has = |token: &str| known.iter().any(|known| known.eq_ignore_ascii_case(token));
                if has(token) {
                    return Ok(value.clone());
                }
                // The word itself is kept as the object type.
                ["USERDEFINED", "NOTDEFINED"]
                    .into_iter()
                    .find(|token| has(token))
                    .map(|token| Value::Enum(token.into()))
                    .ok_or_else(|| format!("the target has no constant .{token}."))
            }
            Value::Typed {
                type_name,
                value: inner,
            } => {
                if is_select(into, &has.type_name) {
                    if self.admits(&has.type_name, type_name) {
                        let integer = into.resolve_defined(type_name) == "INTEGER";
                        if let (true, Value::Real(number)) = (integer, &**inner) {
                            let number = whole(*number)
                                .ok_or_else(|| format!("{type_name} is an integer there"))?;
                            return Ok(Value::Typed {
                                type_name: type_name.clone(),
                                value: Box::new(number),
                            });
                        }
                        return Ok(value.clone());
                    }
                    return Err(format!("the target has no {type_name} there"));
                }
                let base = |name: &str| into.resolve_defined(name);
                if base(type_name) != base(&has.type_name) {
                    return Err(format!("the target has no {type_name} there"));
                }
                Ok((**inner).clone())
            }
            Value::Real(number) if into.resolve_defined(&has.type_name) == "INTEGER" => {
                whole(*number).ok_or_else(|| "the target holds integers there".to_owned())
            }
            _ if is_select(into, &has.type_name) => {
                // A number whose measure the attribute used to say.
                if self.admits(&has.type_name, &had.type_name) {
                    Ok(Value::Typed {
                        type_name: had.type_name.to_ascii_uppercase().as_str().into(),
                        value: Box::new(value.clone()),
                    })
                } else if let Some(record) = self.record(value) {
                    Ok(Value::Ref(record))
                } else {
                    Err(format!("the target has no {} there", had.type_name))
                }
            }
            _ if into.entity(&has.type_name).is_some() => self
                .record(value)
                .map(Value::Ref)
                .ok_or_else(|| format!("the target has an {} there", has.type_name)),
            _ => Ok(value.clone()),
        }
    }

    /// Styles named directly, in the assignment IFC2X3 wants around them.
    fn assigned_styles(&mut self, value: &Value) -> Value {
        let (mut assignments, mut styles) = (Vec::new(), Vec::new());
        value.for_each_ref(&mut |id| {
            let is_assignment = self
                .source
                .get(id)
                .is_some_and(|entity| entity.is_type("IFCPRESENTATIONSTYLEASSIGNMENT"));
            if is_assignment {
                assignments.push(Value::Ref(id));
            } else {
                styles.push(Value::Ref(id));
            }
        });
        if !styles.is_empty() {
            let list = vec![Value::List(styles)];
            let made = self.create("IfcPresentationStyleAssignment", list);
            assignments.push(Value::Ref(made));
        }
        Value::List(assignments)
    }

    /// An ISO date or time as the records of IFC2X3.
    fn record(&mut self, value: &Value) -> Option<EntityId> {
        date_record(value.as_text()?, |name, attributes| {
            self.create(name, attributes)
        })
    }

    /// The styles of a style assignment the target does not have.
    fn styles_in(&self, value: &Value) -> Option<Vec<Value>> {
        let id = value.as_ref_id()?;
        let entity = self.source.get(id)?;
        if !entity.is_type("IFCPRESENTATIONSTYLEASSIGNMENT")
            || self.into.entity("IfcPresentationStyleAssignment").is_some()
        {
            return None;
        }
        match entity.attributes.first()? {
            Value::List(styles) => Some(styles.clone()),
            _ => Some(Vec::new()),
        }
    }
}

/// A number without a fraction, as an integer.
fn whole(number: f64) -> Option<Value> {
    #[allow(clippy::cast_possible_truncation)]
    (number.fract() == 0.0 && number.abs() < 9e15).then_some(Value::Integer(number as i64))
}

mod dates {
    //! Dates as IFC2X3 records and as the text of later releases.

    use ifc_model::{EntityId, Model, Value};

    fn number(model: &Model, id: EntityId, slot: usize) -> Option<i64> {
        match model.get(id)?.attributes.get(slot)? {
            Value::Integer(number) => Some(*number),
            _ => None,
        }
    }

    /// Record `id` as `IfcDate`, `IfcDateTime` or `IfcTime` text.
    pub(super) fn date_text(model: &Model, id: EntityId, declared: &str) -> Option<String> {
        let entity = model.get(id)?;
        let (day, time) = match &*entity.type_name {
            "IFCCALENDARDATE" => {
                let part = |slot| number(model, id, slot);
                let day = format!("{:04}-{:02}-{:02}", part(2)?, part(1)?, part(0)?);
                (Some(day), None)
            }
            "IFCLOCALTIME" => {
                let part = |slot| number(model, id, slot).unwrap_or(0);
                let seconds = entity
                    .attributes
                    .get(2)
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                #[allow(clippy::cast_possible_truncation)]
                let seconds = seconds as i64;
                (
                    None,
                    Some(format!("{:02}:{:02}:{seconds:02}", part(0), part(1))),
                )
            }
            "IFCDATEANDTIME" => {
                let part = |slot: usize, declared| {
                    date_text(model, entity.attributes.get(slot)?.as_ref_id()?, declared)
                };
                (part(0, "IfcDate"), part(1, "IfcTime"))
            }
            _ => return None,
        };
        match declared {
            "IfcDate" => day,
            "IfcTime" => time,
            "IfcDateTime" => {
                let time = time.unwrap_or_else(|| "00:00:00".to_owned());
                Some(format!("{}T{time}", day?))
            }
            _ => None,
        }
    }

    /// Text as an `IfcCalendarDate`, `IfcDateAndTime` or `IfcLocalTime`.
    pub(super) fn date_record(
        text: &str,
        mut create: impl FnMut(&str, Vec<Value>) -> EntityId,
    ) -> Option<EntityId> {
        let (day, time) = match text.split_once('T') {
            Some((day, time)) => (Some(day), Some(time)),
            None if text.contains(':') => (None, Some(text)),
            None => (Some(text), None),
        };
        let numbers = |text: &str, by: char| -> Option<Vec<i64>> {
            text.split(by).map(|part| part.parse().ok()).collect()
        };
        let day = day
            .map(|day| numbers(day, '-'))
            .map_or(Some(None), |found| found.map(Some))?;
        // A zone or a fraction of a second has another record; it is cut.
        let clock = time.and_then(|time| time.get(..8));
        let clock = clock
            .map(|time| numbers(time, ':'))
            .map_or(Some(None), |found| found.map(Some))?;
        let mut date = None;
        if let Some([year, month, day]) = day.as_deref() {
            let parts = [*day, *month, *year].map(Value::Integer);
            date = Some(create("IfcCalendarDate", parts.to_vec()));
        }
        let mut local = None;
        if let Some([hour, minute, second]) = clock.as_deref() {
            #[allow(clippy::cast_precision_loss)]
            let parts = vec![
                Value::Integer(*hour),
                Value::Integer(*minute),
                Value::Real(*second as f64),
                Value::Null,
                Value::Null,
            ];
            local = Some(create("IfcLocalTime", parts));
        }
        match (date, local) {
            (Some(date), Some(local)) => {
                let parts = vec![Value::Ref(date), Value::Ref(local)];
                Some(create("IfcDateAndTime", parts))
            }
            (date, local) => date.or(local),
        }
    }
}
