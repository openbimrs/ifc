//! Which representation contexts a consumer wants, best first (#457).
//!
//! A product may author several Bodies, each in its own sub-context: a coarse
//! and a fine one, one for the model view and one for a sketch. Without a
//! selector the first Body in authored order is taken, whatever its context
//! ([`select_product_representation`](super::representation::select_product_representation)).
//! A [`ContextSelector`] is an ordered list of [`ContextFilter`]s: the first
//! filter whose contexts hold a representation of the purpose asked for
//! decides, and the usual rules choose among the representations in them.
//!
//! A product with a representation in none of the contexts has none; that is
//! an answer, not a refusal. End the list with [`ContextFilter::any`] to take
//! whatever is there instead.

use std::fmt;
use std::str::FromStr;

use ifc_model::{EntityId, Model};

use super::context::RepresentationContext;

/// What a context must be; every field that is set must match.
///
/// Texts are compared without regard to ASCII case, as exporters write both
/// `Model` and `MODEL`. As text, for a command line or a binding: `#12`, or
/// `ContextType/ContextIdentifier/TargetView` with any part left empty or
/// left off (`Model/Body`, `/Body`, `Model/Body/SKETCH_VIEW`), or `*` for any.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ContextFilter {
    /// This context or sub-context itself.
    pub id: Option<EntityId>,
    /// `ContextType`, a sub-context's being its parent's.
    pub context_type: Option<String>,
    /// `ContextIdentifier`.
    pub identifier: Option<String>,
    /// `TargetView` as IFC writes it, such as `MODEL_VIEW`; a user-defined
    /// one by its `UserDefinedTargetView`.
    pub target_view: Option<String>,
}

impl ContextFilter {
    /// Any context, and a representation without one.
    #[must_use]
    pub fn any() -> Self {
        Self::default()
    }

    /// The context `id`.
    #[must_use]
    pub fn id(id: EntityId) -> Self {
        Self {
            id: Some(id),
            ..Self::default()
        }
    }

    /// Contexts of this `ContextType`.
    #[must_use]
    pub fn of_type(context_type: &str) -> Self {
        Self {
            context_type: Some(context_type.to_owned()),
            ..Self::default()
        }
    }

    /// Contexts of this `ContextIdentifier`.
    #[must_use]
    pub fn identified(identifier: &str) -> Self {
        Self {
            identifier: Some(identifier.to_owned()),
            ..Self::default()
        }
    }

    /// Sets [`Self::context_type`].
    #[must_use]
    pub fn with_type(mut self, context_type: &str) -> Self {
        self.context_type = Some(context_type.to_owned());
        self
    }

    /// Sets [`Self::target_view`].
    #[must_use]
    pub fn with_target_view(mut self, target_view: &str) -> Self {
        self.target_view = Some(target_view.to_owned());
        self
    }

    /// Whether `context`, `None` for a representation without one, matches.
    #[must_use]
    pub fn matches(&self, model: &Model, context: Option<&RepresentationContext<'_>>) -> bool {
        if *self == Self::any() {
            return true;
        }
        let Some(context) = context else {
            return false;
        };
        let same = |wanted: &Option<String>, found: &dyn Fn() -> Option<String>| {
            wanted.as_ref().is_none_or(|wanted| {
                found().is_some_and(|found| found.eq_ignore_ascii_case(wanted))
            })
        };
        self.id.is_none_or(|id| id == context.id())
            && same(&self.context_type, &|| context.resolved_type(model))
            && same(&self.identifier, &|| context.identifier())
            && same(&self.target_view, &|| {
                context.target_view().map(|view| view.name().to_owned())
            })
    }
}

/// Text that is no [`ContextFilter`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ContextFilterError {
    /// The text.
    pub text: String,
}

impl fmt::Display for ContextFilterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:?} is no context filter: `#id`, `ContextType/ContextIdentifier/TargetView` with \
             parts left empty, or `*`",
            self.text
        )
    }
}

impl std::error::Error for ContextFilterError {}

impl FromStr for ContextFilter {
    type Err = ContextFilterError;

    fn from_str(text: &str) -> Result<Self, ContextFilterError> {
        let error = || ContextFilterError {
            text: text.to_owned(),
        };
        let trimmed = text.trim();
        if trimmed == "*" {
            return Ok(Self::any());
        }
        if let Some(id) = trimmed.strip_prefix('#') {
            return id
                .parse()
                .map(|id| Self::id(EntityId(id)))
                .map_err(|_| error());
        }
        let mut parts = trimmed.split('/').map(|part| {
            let part = part.trim();
            (!part.is_empty()).then(|| part.to_owned())
        });
        let filter = Self {
            id: None,
            context_type: parts.next().flatten(),
            identifier: parts.next().flatten(),
            target_view: parts.next().flatten(),
        };
        // Nothing asked for, or a fourth part: a slip, not a wish for any.
        if filter == Self::any() || parts.next().is_some() {
            return Err(error());
        }
        Ok(filter)
    }
}

/// The contexts a consumer wants, best first. See the module docs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextSelector {
    filters: Vec<ContextFilter>,
}

impl ContextSelector {
    /// Only the contexts `first` matches.
    #[must_use]
    pub fn new(first: ContextFilter) -> Self {
        Self {
            filters: vec![first],
        }
    }

    /// Else those `next` matches.
    #[must_use]
    pub fn or(mut self, next: ContextFilter) -> Self {
        self.filters.push(next);
        self
    }

    /// The filters written in `texts`, best first; `None` for an empty list,
    /// which asks for the default choice.
    ///
    /// # Errors
    ///
    /// [`ContextFilterError`] for the first text that is no filter.
    pub fn parse<T: AsRef<str>>(
        texts: impl IntoIterator<Item = T>,
    ) -> Result<Option<Self>, ContextFilterError> {
        let filters = texts
            .into_iter()
            .map(|text| text.as_ref().parse())
            .collect::<Result<Vec<_>, _>>()?;
        Ok((!filters.is_empty()).then_some(Self { filters }))
    }

    /// The filters, best first.
    #[must_use]
    pub fn filters(&self) -> &[ContextFilter] {
        &self.filters
    }
}
