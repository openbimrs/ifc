//! Named arguments, each read once and none left over.
#![allow(dead_code)] // Which readers are used depends on the features.

use ifc::EntityId;

use super::ToolInput;
use crate::coerce::Plain;
use crate::BindingError;

pub(super) struct Args<'a> {
    left: Vec<(String, Plain)>,
    input: ToolInput<'a>,
}

fn wrong(name: &str, expected: &str) -> BindingError {
    BindingError::InvalidValue(format!("argument `{name}` must be {expected}"))
}

fn real(value: &Plain) -> Option<f64> {
    match value {
        Plain::Real(number) => Some(*number),
        #[allow(clippy::cast_precision_loss)] // A length or an angle.
        Plain::Integer(number) => Some(*number as f64),
        _ => None,
    }
}

impl<'a> Args<'a> {
    pub(super) fn new(arguments: Vec<(String, Plain)>, input: ToolInput<'a>) -> Self {
        // A host's `None` is an argument not given.
        let given = arguments.into_iter();
        let left = given.filter(|(_, value)| *value != Plain::Null).collect();
        Self { left, input }
    }

    fn take(&mut self, name: &str) -> Option<Plain> {
        let at = self.left.iter().position(|(own, _)| own == name)?;
        Some(self.left.remove(at).1)
    }

    pub(super) fn flag(&mut self, name: &str) -> Result<bool, BindingError> {
        match self.take(name) {
            None => Ok(false),
            Some(Plain::Bool(flag)) => Ok(flag),
            Some(_) => Err(wrong(name, "true or false")),
        }
    }

    pub(super) fn text(&mut self, name: &str) -> Result<Option<String>, BindingError> {
        match self.take(name) {
            None => Ok(None),
            Some(Plain::Text(text)) => Ok(Some(text)),
            Some(_) => Err(wrong(name, "text")),
        }
    }

    /// One of `choices`; the first when it is not given and not `required`.
    pub(super) fn choice<T: Copy>(
        &mut self,
        name: &str,
        choices: &[(&str, T)],
        required: bool,
    ) -> Result<T, BindingError> {
        let names = || {
            let names: Vec<&str> = choices.iter().map(|(name, _)| *name).collect();
            names.join(", ")
        };
        match self.text(name)? {
            None if required => Err(wrong(name, &format!("given, one of {}", names()))),
            None => Ok(choices[0].1),
            Some(text) => {
                let own = choices
                    .iter()
                    .find(|(own, _)| own.eq_ignore_ascii_case(&text));
                own.map(|(_, choice)| *choice)
                    .ok_or_else(|| wrong(name, &format!("one of {}", names())))
            }
        }
    }

    /// Texts, or one alone.
    pub(super) fn texts(&mut self, name: &str) -> Result<Vec<String>, BindingError> {
        let expected = || wrong(name, "text or a list of texts");
        match self.take(name) {
            None => Ok(Vec::new()),
            Some(Plain::Text(text)) => Ok(vec![text]),
            Some(Plain::List(items)) => items
                .into_iter()
                .map(|item| match item {
                    Plain::Text(text) => Ok(text),
                    _ => Err(expected()),
                })
                .collect(),
            Some(_) => Err(expected()),
        }
    }

    pub(super) fn number(&mut self, name: &str) -> Result<Option<f64>, BindingError> {
        let value = self.take(name);
        let number = value.map(|value| real(&value).ok_or_else(|| wrong(name, "a number")));
        number.transpose()
    }

    pub(super) fn point(&mut self, name: &str) -> Result<Option<[f64; 3]>, BindingError> {
        let expected = || wrong(name, "three numbers");
        let Some(value) = self.take(name) else {
            return Ok(None);
        };
        let Plain::List(items) = value else {
            return Err(expected());
        };
        let numbers: Option<Vec<f64>> = items.iter().map(real).collect();
        let numbers = numbers.and_then(|numbers| numbers.try_into().ok());
        numbers.map(Some).ok_or_else(expected)
    }

    pub(super) fn id(&mut self, name: &str) -> Result<Option<EntityId>, BindingError> {
        let id = match self.take(name) {
            None => return Ok(None),
            Some(Plain::Ref(id)) => Some(id),
            Some(Plain::Integer(id)) => u64::try_from(id).ok(),
            Some(_) => None,
        };
        id.map(|id| Some(EntityId(id)))
            .ok_or_else(|| wrong(name, "an entity id"))
    }

    pub(super) fn required<T>(value: Option<T>, name: &str) -> Result<T, BindingError> {
        value.ok_or_else(|| wrong(name, "given"))
    }

    pub(super) fn data(&self) -> Result<&'a [u8], BindingError> {
        let missing = || BindingError::InvalidValue("this tool reads data; none is given".into());
        self.input.data.ok_or_else(missing)
    }

    pub(super) fn other(&self) -> Option<&'a ifc::Model> {
        self.input.other.map(|other| &other.inner)
    }

    /// Refuse what the tool does not know. Every tool calls this before it
    /// does anything.
    pub(super) fn done(&self) -> Result<(), BindingError> {
        match self.left.first() {
            None => Ok(()),
            Some((name, _)) => Err(BindingError::InvalidValue(format!(
                "this tool has no argument `{name}`"
            ))),
        }
    }
}
