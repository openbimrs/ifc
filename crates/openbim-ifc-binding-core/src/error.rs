//! Errors raised by every binding.
//!
//! Each error carries a stable machine-readable [`BindingError::code`] and a
//! human message. The codes are shared by all hosts (ADR 0013), so a
//! JavaScript `err.code`, a Python `err.code` and a C status all name the same
//! failure the same way.
//!
//! Every code is therefore part of the public contract of all three
//! bindings: a code may be added, never renamed or reused for a different
//! failure. The `tests` module below pins the released set.

use std::fmt;

/// Why a binding call failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindingError {
    /// The STEP input could not be parsed.
    Parse(String),
    /// The model could not be serialized.
    Write(String),
    /// No entity has the given id.
    MissingEntity(u64),
    /// A host value did not follow the tagged value encoding.
    InvalidValue(String),
    /// An id or index was outside the range the model can represent.
    OutOfRange(String),
    /// The file's header names no schema this crate bundles, or (from a
    /// domain view, #123) a release the view is not verified for, such as
    /// IFC4X1 for property sets or georeferencing.
    UnsupportedSchema(String),
    /// A file could not be opened or read.
    Io(String),
    /// No ifcXML XSD profile is named by the given token (only `IFC4` and
    /// `IFC4X3_ADD2` have one).
    UnsupportedProfile(String),
    /// The operation needs a binding feature this build left out, e.g.
    /// `validate` in a size-trimmed browser package.
    FeatureDisabled(&'static str),
    /// A domain view (#123) refused the file's data: it contradicts the
    /// schema, is ambiguous where the schema allows one answer, or cannot
    /// prove an exact answer (a lenient read's skipped records). Or an
    /// authoring batch (#330) would leave the model contradicting the
    /// schema: a second `IfcProject`, or an object contained, aggregated or
    /// typed twice.
    InvalidModel(String),
    /// A domain view (#123) followed a reference to an entity the file does
    /// not contain.
    MissingReference(String),
    /// A domain view (#123) stopped at its traversal budget: a cycle, or
    /// nesting deeper than it follows.
    BudgetExceeded(String),
    /// A domain view (#123) met a construct it does not interpret, such as
    /// a coordinate operation with no project-to-map form; refused rather
    /// than approximated.
    Unsupported(String),
    /// A domain query (#123) named an entity of a type the query does not
    /// accept, such as the property sets of a cartesian point; or a property
    /// edit named a set type the set does not have.
    WrongEntityType(String),
    /// A property edit (#123) wrote a value its template refuses: the
    /// release's PSD/QTO catalog entry for the set (data type, enumeration,
    /// form, quantity kind, a property it does not declare), or the
    /// property's own `IfcPropertyEnumeration`.
    TemplateViolation(String),
    /// A property edit (#123) removed a property the object does not state,
    /// including one it only inherits from its type object.
    MissingProperty(String),
    /// A property edit wrote to a `Pset_`/`Qto_` set before the release's
    /// PSD/QTO catalog was loaded, in a build that loads it at runtime
    /// (`property-catalog-runtime`, #318). Load it and retry.
    CatalogNotLoaded(String),
    /// A by-name attribute access (#326) named no attribute of the
    /// entity's type in the declared release: neither an explicit one nor,
    /// for a read, an `INVERSE` one (#462).
    UnknownAttribute(String),
    /// A by-name attribute write (#326) named a slot the entity's type
    /// derives: the file writes it `*` and it holds no value to set.
    DerivedAttribute(String),
    /// An authoring batch (#330) left a required attribute of the declared
    /// release unset, such as IFC2X3's `OwnerHistory`.
    MissingAttribute(String),
    /// An authoring batch (#330) removed an entity that an entity other
    /// than a relationship still references; remove or edit that first.
    StillReferenced(String),
    /// A plain host value written by name (#342) does not fit the
    /// attribute's declared type in the declared release: a string for an
    /// integer, a name no enumeration item has, a reference to an entity
    /// of a type the attribute does not accept.
    TypeMismatch(String),
    /// A plain host value written by name (#342) fits more than one member
    /// of the attribute's SELECT, such as a string for `IfcValue`; the
    /// detail names the candidates. Wrap the value explicitly instead.
    AmbiguousValue(String),
    /// A selector or value path (#464) does not follow the grammar, or
    /// names a class or attribute the declared release does not declare.
    InvalidSelector {
        /// What is wrong.
        detail: String,
        /// The byte range of the offending text in the UTF-8 query.
        span: (usize, usize),
    },
    /// A by-name attribute write (#462) named an `INVERSE` attribute of the
    /// entity's type: it holds no slot; write the referencing attribute.
    InverseAttribute(String),
    /// EXPRESS rule text (#538) that does not fit the model's declared
    /// release: it declares another schema, or disagrees with the release's
    /// tables about an entity's attributes.
    ExpressMismatch(String),
    /// EXPRESS rule text (#538) that does not parse, or whose rules use a
    /// name that binds to nothing.
    InvalidExpress(String),
    /// An undo or redo (#465) with nothing to step through: history is off
    /// (limit `0`), or that stack is empty.
    HistoryEmpty(String),
    /// An undo or redo (#465) after the model changed outside the history;
    /// the held entries no longer describe it, so nothing was changed.
    HistoryStale(String),
    /// A patch (#708) was made from another version than the model it is
    /// applied to; the receiver needs the whole file, or the patches between.
    PatchMismatch(String),
}

impl BindingError {
    /// Stable code for programmatic handling.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Parse(_) => "parse",
            Self::Write(_) => "write",
            Self::MissingEntity(_) => "missing-entity",
            Self::InvalidValue(_) => "invalid-value",
            Self::OutOfRange(_) => "out-of-range",
            Self::UnsupportedSchema(_) => "unsupported-schema",
            Self::Io(_) => "io",
            Self::UnsupportedProfile(_) => "unsupported-profile",
            Self::FeatureDisabled(_) => "feature-disabled",
            Self::InvalidModel(_) => "invalid-model",
            Self::MissingReference(_) => "missing-reference",
            Self::BudgetExceeded(_) => "budget-exceeded",
            Self::Unsupported(_) => "unsupported",
            Self::WrongEntityType(_) => "wrong-entity-type",
            Self::TemplateViolation(_) => "template-violation",
            Self::MissingProperty(_) => "missing-property",
            Self::CatalogNotLoaded(_) => "catalog-not-loaded",
            Self::UnknownAttribute(_) => "unknown-attribute",
            Self::DerivedAttribute(_) => "derived-attribute",
            Self::MissingAttribute(_) => "missing-attribute",
            Self::StillReferenced(_) => "still-referenced",
            Self::TypeMismatch(_) => "type-mismatch",
            Self::AmbiguousValue(_) => "ambiguous-value",
            Self::InverseAttribute(_) => "inverse-attribute",
            Self::InvalidSelector { .. } => "invalid-selector",
            Self::ExpressMismatch(_) => "express-mismatch",
            Self::InvalidExpress(_) => "invalid-express",
            Self::HistoryEmpty(_) => "history-empty",
            Self::HistoryStale(_) => "history-stale",
            Self::PatchMismatch(_) => "patch-mismatch",
        }
    }

    /// The byte range in the query an `invalid-selector` refusal names.
    pub const fn span(&self) -> Option<(usize, usize)> {
        match self {
            Self::InvalidSelector { span, .. } => Some(*span),
            _ => None,
        }
    }
}

impl fmt::Display for BindingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // The detail names its format: `STEP: ...` or `ifcXML: ...`.
            Self::Parse(detail) => write!(f, "cannot parse {detail}"),
            Self::Write(detail) => write!(f, "cannot write {detail}"),
            Self::MissingEntity(id) => write!(f, "no entity #{id}"),
            Self::InvalidValue(detail) => write!(f, "invalid IFC value: {detail}"),
            Self::OutOfRange(detail) => write!(f, "out of range: {detail}"),
            // The detail is the header token, or names why it is refused:
            // not bundled in this build, or not read by a domain view.
            Self::UnsupportedSchema(detail) => write!(f, "unsupported schema: {detail:?}"),
            Self::Io(detail) => write!(f, "cannot read file: {detail}"),
            Self::UnsupportedProfile(token) => write!(
                f,
                "no ifcXML XSD profile for {token:?} (IFC4 or IFC4X3_ADD2)"
            ),
            Self::FeatureDisabled(feature) => {
                write!(f, "this build leaves out the `{feature}` feature")
            }
            Self::InvalidModel(detail) => write!(f, "invalid model: {detail}"),
            Self::MissingReference(detail) => write!(f, "missing reference: {detail}"),
            Self::BudgetExceeded(detail) => write!(f, "budget exceeded: {detail}"),
            Self::Unsupported(detail) => write!(f, "unsupported: {detail}"),
            Self::WrongEntityType(detail) => write!(f, "wrong entity type: {detail}"),
            Self::TemplateViolation(detail) => write!(f, "template violation: {detail}"),
            Self::MissingProperty(detail) => write!(f, "missing property: {detail}"),
            Self::CatalogNotLoaded(detail) => write!(
                f,
                "catalog not loaded: {detail}; load the release's catalog first \
                 (JavaScript: `await IfcModel.loadCatalog(release)`)"
            ),
            Self::UnknownAttribute(detail) => write!(f, "unknown attribute: {detail}"),
            Self::DerivedAttribute(detail) => write!(f, "derived attribute: {detail}"),
            Self::MissingAttribute(detail) => write!(f, "missing attribute: {detail}"),
            Self::StillReferenced(detail) => write!(f, "still referenced: {detail}"),
            Self::TypeMismatch(detail) => write!(f, "type mismatch: {detail}"),
            Self::AmbiguousValue(detail) => write!(
                f,
                "ambiguous value: {detail}; pass an explicit typed value instead"
            ),
            Self::InvalidSelector { detail, span } => write!(
                f,
                "invalid selector: {detail} at bytes {}..{}",
                span.0, span.1
            ),
            Self::InverseAttribute(detail) => write!(f, "inverse attribute: {detail}"),
            Self::ExpressMismatch(detail) => write!(f, "EXPRESS mismatch: {detail}"),
            Self::InvalidExpress(detail) => write!(f, "invalid EXPRESS: {detail}"),
            Self::HistoryEmpty(detail) => write!(f, "history empty: {detail}"),
            Self::HistoryStale(detail) => write!(f, "history stale: {detail}"),
            Self::PatchMismatch(detail) => write!(f, "patch mismatch: {detail}"),
        }
    }
}

impl std::error::Error for BindingError {}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::BindingError;

    /// Released codes in declaration order. Append a new code; never edit or
    /// remove one, because hosts match on these strings.
    const RELEASED_CODES: &[&str] = &[
        "parse",
        "write",
        "missing-entity",
        "invalid-value",
        "out-of-range",
        "unsupported-schema",
        "io",
        "unsupported-profile",
        "feature-disabled",
        "invalid-model",
        "missing-reference",
        "budget-exceeded",
        "unsupported",
        "wrong-entity-type",
        "template-violation",
        "missing-property",
        "catalog-not-loaded",
        "unknown-attribute",
        "derived-attribute",
        "missing-attribute",
        "still-referenced",
        "type-mismatch",
        "ambiguous-value",
        "invalid-selector",
        "inverse-attribute",
        "express-mismatch",
        "invalid-express",
        "history-empty",
        "history-stale",
        "patch-mismatch",
    ];

    /// One value of every variant, in declaration order.
    fn one_of_each() -> Vec<BindingError> {
        let all = vec![
            BindingError::Parse(String::new()),
            BindingError::Write(String::new()),
            BindingError::MissingEntity(0),
            BindingError::InvalidValue(String::new()),
            BindingError::OutOfRange(String::new()),
            BindingError::UnsupportedSchema(String::new()),
            BindingError::Io(String::new()),
            BindingError::UnsupportedProfile(String::new()),
            BindingError::FeatureDisabled(""),
            BindingError::InvalidModel(String::new()),
            BindingError::MissingReference(String::new()),
            BindingError::BudgetExceeded(String::new()),
            BindingError::Unsupported(String::new()),
            BindingError::WrongEntityType(String::new()),
            BindingError::TemplateViolation(String::new()),
            BindingError::MissingProperty(String::new()),
            BindingError::CatalogNotLoaded(String::new()),
            BindingError::UnknownAttribute(String::new()),
            BindingError::DerivedAttribute(String::new()),
            BindingError::MissingAttribute(String::new()),
            BindingError::StillReferenced(String::new()),
            BindingError::TypeMismatch(String::new()),
            BindingError::AmbiguousValue(String::new()),
            BindingError::InvalidSelector {
                detail: String::new(),
                span: (0, 0),
            },
            BindingError::InverseAttribute(String::new()),
            BindingError::ExpressMismatch(String::new()),
            BindingError::InvalidExpress(String::new()),
            BindingError::HistoryEmpty(String::new()),
            BindingError::HistoryStale(String::new()),
            BindingError::PatchMismatch(String::new()),
        ];
        // Exhaustive on purpose: a new variant does not compile until it is
        // listed above, so its code cannot escape the snapshot.
        for error in &all {
            match error {
                BindingError::Parse(_)
                | BindingError::Write(_)
                | BindingError::MissingEntity(_)
                | BindingError::InvalidValue(_)
                | BindingError::OutOfRange(_)
                | BindingError::UnsupportedSchema(_)
                | BindingError::Io(_)
                | BindingError::UnsupportedProfile(_)
                | BindingError::FeatureDisabled(_)
                | BindingError::InvalidModel(_)
                | BindingError::MissingReference(_)
                | BindingError::BudgetExceeded(_)
                | BindingError::Unsupported(_)
                | BindingError::WrongEntityType(_)
                | BindingError::TemplateViolation(_)
                | BindingError::MissingProperty(_)
                | BindingError::CatalogNotLoaded(_)
                | BindingError::UnknownAttribute(_)
                | BindingError::DerivedAttribute(_)
                | BindingError::MissingAttribute(_)
                | BindingError::StillReferenced(_)
                | BindingError::TypeMismatch(_)
                | BindingError::AmbiguousValue(_)
                | BindingError::InvalidSelector { .. }
                | BindingError::InverseAttribute(_)
                | BindingError::ExpressMismatch(_)
                | BindingError::InvalidExpress(_)
                | BindingError::HistoryEmpty(_)
                | BindingError::HistoryStale(_)
                | BindingError::PatchMismatch(_) => {}
            }
        }
        all
    }

    #[test]
    fn released_codes_are_never_renamed_or_reused() {
        let codes: Vec<&str> = one_of_each().iter().map(BindingError::code).collect();
        assert!(
            codes.len() >= RELEASED_CODES.len(),
            "a BindingError variant was removed: {codes:?}"
        );
        assert_eq!(
            &codes[..RELEASED_CODES.len()],
            RELEASED_CODES,
            "a released BindingError code changed; add a new code instead"
        );
        let unique: BTreeSet<&str> = codes.iter().copied().collect();
        assert_eq!(
            unique.len(),
            codes.len(),
            "two variants share a code: {codes:?}"
        );
    }
}
