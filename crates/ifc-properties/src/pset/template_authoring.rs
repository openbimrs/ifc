//! Authoring for property templates and type-driven definition.
//!
//! Split from the parent module, which stages property instances.
//! These entities sit one level up: a template declares what a set
//! should contain before any instance exists, and
//! `IfcRelDefinesByType` carries a type's properties to its
//! occurrences -- the route `IfcRelDefinesByProperties` refuses.
//!
//! The template writers take no model and write `OwnerHistory` as `$`.
//! That is valid in IFC4 and IFC4X3, the only releases that declare
//! templates; IFC2X3 declares none of these entities. Their
//! `*_with_owner_history` variants take the model and refuse an IFC2X3
//! one with [`EntityNotInSchema`](crate::PropertyError::EntityNotInSchema)
//! (#202).

use ifc_model::{EntityId, Model, Transaction, Value};

use super::authoring::{optional_text, require_name};
use super::owned::{stage_ifc4, stage_owned, Rooted};
use super::predefined::{invalid, require_guid, token};
use crate::error::PropertyResult;

/// `IfcRelDefinesByType` slots.
pub mod defines_by_type_slot {
    /// `GlobalId`. Required.
    pub const GLOBAL_ID: usize = 0;
    /// `RelatedObjects`. Required.
    pub const RELATED_OBJECTS: usize = 4;
    /// `RelatingType`. Required.
    pub const RELATING_TYPE: usize = 5;
}

/// Attach a type object to its occurrences with `IfcRelDefinesByType`.
///
/// The counterpart of [`super::authoring::attach_property_set`]:
/// properties carried by a
/// type reach its occurrences through this relationship, which is why
/// `IfcRelDefinesByProperties` refuses a type object outright.
///
/// # Release
///
/// Bound to the model's declared release like
/// [`super::authoring::attach_property_set`]: laid out by attribute name,
/// type checks against that release's inheritance, and an IFC2X3 model
/// refused with [`AuthoringRequired`](crate::PropertyError::AuthoringRequired) because its
/// `OwnerHistory` would be `$`. Use
/// [`attach_type_with_owner_history`](crate::attach_type_with_owner_history)
/// there.
///
/// # Errors
///
/// Refuses a malformed GUID, an empty occurrence list (`SET [1:?]`),
/// a relating type that is not an `IfcTypeObject` subtype, and any
/// occurrence that is itself a type object; a model that binds no single
/// known release, and an IFC2X3 model. Nothing is staged on an error.
pub fn attach_type(
    tx: &mut Transaction,
    model: &Model,
    global_id: &str,
    objects: &[EntityId],
    relating_type: EntityId,
) -> PropertyResult<EntityId> {
    super::root_authoring::attach_type_record(tx, model, global_id, objects, relating_type, None)
}

/// `IfcPropertySetTemplate` slots.
pub mod pset_template_slot {
    /// `GlobalId`. Required.
    pub const GLOBAL_ID: usize = 0;
    /// `Name`.
    pub const NAME: usize = 2;
    /// `Description`.
    pub const DESCRIPTION: usize = 3;
    /// `TemplateType`.
    pub const TEMPLATE_TYPE: usize = 4;
    /// `ApplicableEntity`.
    pub const APPLICABLE_ENTITY: usize = 5;
    /// `HasPropertyTemplates`. Required.
    pub const HAS_PROPERTY_TEMPLATES: usize = 6;
}

/// `IfcRelDefinesByTemplate` slots.
pub mod defines_by_template_slot {
    /// `GlobalId`. Required.
    pub const GLOBAL_ID: usize = 0;
    /// `RelatedPropertySets`. Required.
    pub const RELATED_PROPERTY_SETS: usize = 4;
    /// `RelatingTemplate`. Required.
    pub const RELATING_TEMPLATE: usize = 5;
}

/// Stage an `IfcPropertySetTemplate`.
///
/// Declares what a property set should contain before any instance
/// exists: which properties, of what measure, on which entities.
///
/// Takes no model, so it cannot refuse an IFC2X3 model, which declares no
/// templates. Use [`add_property_set_template_with_owner_history`] to
/// write against the model's declared release.
///
/// # Errors
///
/// Refuses a malformed GUID and an empty template list, which the
/// schema types as `SET [1:?]`.
pub fn add_property_set_template(
    tx: &mut Transaction,
    global_id: &str,
    name: &str,
    applicable_entity: Option<&str>,
    templates: &[EntityId],
) -> PropertyResult<EntityId> {
    stage_ifc4(
        tx,
        set_template(global_id, name, applicable_entity, templates)?,
    )
}

/// [`add_property_set_template`] in the model's declared release, with a
/// caller-supplied `IfcOwnerHistory` (#202).
///
/// # Errors
///
/// Those of [`add_property_set_template`];
/// [`EntityNotInSchema`](crate::PropertyError::EntityNotInSchema) in an
/// IFC2X3 model, which declares no property templates; and the release and
/// owner-history refusals of
/// [`add_door_lining_properties_with_owner_history`](crate::add_door_lining_properties_with_owner_history).
/// Nothing is staged on an error.
pub fn add_property_set_template_with_owner_history(
    tx: &mut Transaction,
    model: &Model,
    global_id: &str,
    name: &str,
    applicable_entity: Option<&str>,
    templates: &[EntityId],
    owner_history: EntityId,
) -> PropertyResult<EntityId> {
    let rooted = set_template(global_id, name, applicable_entity, templates)?;
    stage_owned(tx, model, rooted, owner_history)
}

fn set_template<'a>(
    global_id: &'a str,
    name: &'a str,
    applicable_entity: Option<&str>,
    templates: &[EntityId],
) -> PropertyResult<Rooted<'a>> {
    const ENTITY: &str = "IFCPROPERTYSETTEMPLATE";
    require_guid(ENTITY, global_id)?;
    require_name(ENTITY, name)?;
    if templates.is_empty() {
        return Err(invalid(ENTITY, "HasPropertyTemplates", "empty"));
    }
    let values = vec![
        ("ApplicableEntity", optional_text(applicable_entity)),
        (
            "HasPropertyTemplates",
            Value::List(templates.iter().copied().map(Value::Ref).collect()),
        ),
    ];
    Ok(Rooted {
        entity: ENTITY,
        global_id,
        name: Some(name),
        description: None,
        values,
    })
}

/// Stage an `IfcRelDefinesByTemplate`.
///
/// Binds authored property sets to the template they follow, which is
/// how a checker knows an instance was meant to conform.
///
/// Takes no model, so it cannot refuse an IFC2X3 model, which declares no
/// templates. Use [`attach_template_with_owner_history`] to write against
/// the model's declared release.
///
/// # Errors
///
/// Refuses a malformed GUID and an empty property-set list
/// (`SET [1:?]`).
pub fn attach_template(
    tx: &mut Transaction,
    global_id: &str,
    property_sets: &[EntityId],
    template: EntityId,
) -> PropertyResult<EntityId> {
    stage_ifc4(tx, defines_by_template(global_id, property_sets, template)?)
}

/// [`attach_template`] in the model's declared release, with a
/// caller-supplied `IfcOwnerHistory` (#202).
///
/// # Errors
///
/// Those of [`attach_template`], and those of
/// [`add_property_set_template_with_owner_history`]. Nothing is staged on
/// an error.
pub fn attach_template_with_owner_history(
    tx: &mut Transaction,
    model: &Model,
    global_id: &str,
    property_sets: &[EntityId],
    template: EntityId,
    owner_history: EntityId,
) -> PropertyResult<EntityId> {
    let rooted = defines_by_template(global_id, property_sets, template)?;
    stage_owned(tx, model, rooted, owner_history)
}

fn defines_by_template<'a>(
    global_id: &'a str,
    property_sets: &[EntityId],
    template: EntityId,
) -> PropertyResult<Rooted<'a>> {
    const ENTITY: &str = "IFCRELDEFINESBYTEMPLATE";
    require_guid(ENTITY, global_id)?;
    if property_sets.is_empty() {
        return Err(invalid(ENTITY, "RelatedPropertySets", "empty"));
    }
    let values = vec![
        (
            "RelatedPropertySets",
            Value::List(property_sets.iter().copied().map(Value::Ref).collect()),
        ),
        ("RelatingTemplate", Value::Ref(template)),
    ];
    Ok(Rooted {
        entity: ENTITY,
        global_id,
        name: None,
        description: None,
        values,
    })
}

const COMPLEX_TEMPLATE_TYPE: &[&str] = &["P_COMPLEX", "Q_COMPLEX"];

/// Stage an `IfcComplexPropertyTemplate`.
///
/// Takes no model, so it cannot refuse an IFC2X3 model, which declares no
/// templates. Use [`add_complex_property_template_with_owner_history`] to
/// write against the model's declared release.
///
/// # Errors
///
/// Refuses a malformed GlobalId, an empty template set (the attribute
/// is `SET [1:?]` when present), a duplicate template reference, and a
/// `TemplateType` outside its enumeration.
///
/// `NoSelfReference` needs no check: [`Transaction::create`] allocates
/// the id as it stages the entity, so a caller cannot hold that id in
/// order to pass it as one of its own children.
///
/// `UniquePropertyNames` is stated over the templates' names, which a
/// staged entity cannot be read back to supply. Callers pass
/// `(name, id)` pairs, matching `add_property_set`.
pub fn add_complex_property_template(
    tx: &mut Transaction,
    global_id: &str,
    name: Option<&str>,
    usage: (Option<&str>, Option<&str>),
    templates: &[(&str, EntityId)],
) -> PropertyResult<EntityId> {
    stage_ifc4(tx, complex_template(global_id, name, usage, templates)?)
}

/// [`add_complex_property_template`] in the model's declared release,
/// with a caller-supplied `IfcOwnerHistory` (#202).
///
/// # Errors
///
/// Those of [`add_complex_property_template`], and those of
/// [`add_property_set_template_with_owner_history`]. Nothing is staged on
/// an error.
pub fn add_complex_property_template_with_owner_history(
    tx: &mut Transaction,
    model: &Model,
    global_id: &str,
    name: Option<&str>,
    usage: (Option<&str>, Option<&str>),
    templates: &[(&str, EntityId)],
    owner_history: EntityId,
) -> PropertyResult<EntityId> {
    let rooted = complex_template(global_id, name, usage, templates)?;
    stage_owned(tx, model, rooted, owner_history)
}

fn complex_template<'a>(
    global_id: &'a str,
    name: Option<&'a str>,
    (usage_name, template_type): (Option<&str>, Option<&str>),
    templates: &[(&str, EntityId)],
) -> PropertyResult<Rooted<'a>> {
    const ENTITY: &str = "IFCCOMPLEXPROPERTYTEMPLATE";
    require_guid(ENTITY, global_id)?;
    let mut values = vec![("UsageName", optional_text(usage_name))];
    if let Some(kind) = template_type {
        values.push((
            "TemplateType",
            token(ENTITY, "TemplateType", kind, COMPLEX_TEMPLATE_TYPE)?,
        ));
    }
    if !templates.is_empty() {
        for (index, (child, _)) in templates.iter().enumerate() {
            if templates[..index].iter().any(|(seen, _)| seen == child) {
                return Err(invalid(ENTITY, "HasPropertyTemplates", (*child).to_owned()));
            }
        }
        let children = templates.iter().map(|(_, id)| Value::Ref(*id));
        values.push(("HasPropertyTemplates", Value::List(children.collect())));
    }
    Ok(Rooted {
        entity: ENTITY,
        global_id,
        name,
        description: None,
        values,
    })
}

/// `IfcSimplePropertyTemplateTypeEnum`.
const SIMPLE_TEMPLATE_TYPE: &[&str] = &[
    "P_SINGLEVALUE",
    "P_ENUMERATEDVALUE",
    "P_BOUNDEDVALUE",
    "P_LISTVALUE",
    "P_TABLEVALUE",
    "P_REFERENCEVALUE",
    "Q_LENGTH",
    "Q_AREA",
    "Q_VOLUME",
    "Q_COUNT",
    "Q_WEIGHT",
    "Q_TIME",
];

/// `IfcStateEnum`.
const STATE: &[&str] = &[
    "READWRITE",
    "READONLY",
    "LOCKED",
    "READWRITELOCKED",
    "READONLYLOCKED",
];

/// Authored fields of an `IfcSimplePropertyTemplate` (#486).
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct SimpleTemplateDraft<'a> {
    /// `IfcRoot.GlobalId`.
    pub global_id: &'a str,
    /// The name of the property or quantity it describes.
    pub name: &'a str,
    /// `IfcRoot.Description`.
    pub description: Option<&'a str>,
    /// `IfcSimplePropertyTemplateTypeEnum`, such as `P_SINGLEVALUE` or
    /// `Q_AREA`.
    pub template_type: Option<&'a str>,
    /// The measure of its value, such as `IfcThermalTransmittanceMeasure`; for
    /// a `P_REFERENCEVALUE` the entity it refers to.
    pub primary_measure_type: Option<&'a str>,
    /// The second measure: of a `P_BOUNDEDVALUE` its upper bound's, of a
    /// `P_TABLEVALUE` its defined values', and for a `P_ENUMERATEDVALUE` the
    /// comma-delimited enumerators.
    pub secondary_measure_type: Option<&'a str>,
    /// The `IfcPropertyEnumeration` a `P_ENUMERATEDVALUE` chooses from.
    pub enumerators: Option<EntityId>,
    /// The unit of the first measure.
    pub primary_unit: Option<EntityId>,
    /// The unit of the defined values of a `P_TABLEVALUE`.
    pub secondary_unit: Option<EntityId>,
    /// The formula of a quantity, or how a table's defined values follow from
    /// its defining ones.
    pub expression: Option<&'a str>,
    /// `IfcStateEnum`, such as `READONLY`.
    pub access_state: Option<&'a str>,
}

impl<'a> SimpleTemplateDraft<'a> {
    /// A template of the property `name`, nothing else stated.
    #[must_use]
    pub const fn new(global_id: &'a str, name: &'a str) -> Self {
        Self {
            global_id,
            name,
            description: None,
            template_type: None,
            primary_measure_type: None,
            secondary_measure_type: None,
            enumerators: None,
            primary_unit: None,
            secondary_unit: None,
            expression: None,
            access_state: None,
        }
    }

    /// Sets [`Self::description`].
    #[must_use]
    pub const fn description(mut self, value: &'a str) -> Self {
        self.description = Some(value);
        self
    }

    /// Sets [`Self::template_type`].
    #[must_use]
    pub const fn template_type(mut self, value: &'a str) -> Self {
        self.template_type = Some(value);
        self
    }

    /// Sets [`Self::primary_measure_type`].
    #[must_use]
    pub const fn primary_measure_type(mut self, value: &'a str) -> Self {
        self.primary_measure_type = Some(value);
        self
    }

    /// Sets [`Self::secondary_measure_type`].
    #[must_use]
    pub const fn secondary_measure_type(mut self, value: &'a str) -> Self {
        self.secondary_measure_type = Some(value);
        self
    }

    /// Sets [`Self::enumerators`].
    #[must_use]
    pub const fn enumerators(mut self, value: EntityId) -> Self {
        self.enumerators = Some(value);
        self
    }

    /// Sets [`Self::primary_unit`].
    #[must_use]
    pub const fn primary_unit(mut self, value: EntityId) -> Self {
        self.primary_unit = Some(value);
        self
    }

    /// Sets [`Self::secondary_unit`].
    #[must_use]
    pub const fn secondary_unit(mut self, value: EntityId) -> Self {
        self.secondary_unit = Some(value);
        self
    }

    /// Sets [`Self::expression`].
    #[must_use]
    pub const fn expression(mut self, value: &'a str) -> Self {
        self.expression = Some(value);
        self
    }

    /// Sets [`Self::access_state`].
    #[must_use]
    pub const fn access_state(mut self, value: &'a str) -> Self {
        self.access_state = Some(value);
        self
    }
}

/// Stage an `IfcSimplePropertyTemplate` (#486): one property or quantity a set
/// template holds.
///
/// Takes no model, so it cannot refuse an IFC2X3 model, which declares no
/// templates. Use [`add_simple_property_template_with_owner_history`] to write
/// against the model's declared release.
///
/// # Errors
///
/// Refuses a malformed GlobalId, an empty name, a `TemplateType` or
/// `AccessState` outside its enumeration, `Enumerators` on anything but a
/// `P_ENUMERATEDVALUE`, and an `Expression` on anything but a `P_TABLEVALUE` or
/// a quantity: the two attributes the standard allows nowhere else. Nothing is
/// staged on an error.
pub fn add_simple_property_template(
    tx: &mut Transaction,
    draft: SimpleTemplateDraft<'_>,
) -> PropertyResult<EntityId> {
    stage_ifc4(tx, simple_template(draft)?)
}

/// [`add_simple_property_template`] in the model's declared release, with a
/// caller-supplied `IfcOwnerHistory`.
///
/// # Errors
///
/// Those of [`add_simple_property_template`], and those of
/// [`add_property_set_template_with_owner_history`]. Nothing is staged on an
/// error.
pub fn add_simple_property_template_with_owner_history(
    tx: &mut Transaction,
    model: &Model,
    draft: SimpleTemplateDraft<'_>,
    owner_history: EntityId,
) -> PropertyResult<EntityId> {
    stage_owned(tx, model, simple_template(draft)?, owner_history)
}

fn simple_template(draft: SimpleTemplateDraft<'_>) -> PropertyResult<Rooted<'_>> {
    const ENTITY: &str = "IFCSIMPLEPROPERTYTEMPLATE";
    require_guid(ENTITY, draft.global_id)?;
    require_name(ENTITY, draft.name)?;
    let is = |kind: &str| {
        draft
            .template_type
            .is_some_and(|stated| stated.eq_ignore_ascii_case(kind))
    };
    let kind = || draft.template_type.unwrap_or("no TemplateType").to_owned();
    if draft.enumerators.is_some() && !is("P_ENUMERATEDVALUE") {
        return Err(invalid(ENTITY, "Enumerators", kind()));
    }
    let quantity = draft.template_type.is_some_and(|stated| {
        stated
            .get(..2)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("Q_"))
    });
    if draft.expression.is_some() && !(quantity || is("P_TABLEVALUE")) {
        return Err(invalid(ENTITY, "Expression", kind()));
    }
    let mut values = vec![
        (
            "PrimaryMeasureType",
            optional_text(draft.primary_measure_type),
        ),
        (
            "SecondaryMeasureType",
            optional_text(draft.secondary_measure_type),
        ),
        ("Expression", optional_text(draft.expression)),
    ];
    for (attribute, id) in [
        ("Enumerators", draft.enumerators),
        ("PrimaryUnit", draft.primary_unit),
        ("SecondaryUnit", draft.secondary_unit),
    ] {
        values.extend(id.map(|id| (attribute, Value::Ref(id))));
    }
    for (attribute, stated, tokens) in [
        ("TemplateType", draft.template_type, SIMPLE_TEMPLATE_TYPE),
        ("AccessState", draft.access_state, STATE),
    ] {
        if let Some(stated) = stated {
            values.push((attribute, token(ENTITY, attribute, stated, tokens)?));
        }
    }
    Ok(Rooted {
        entity: ENTITY,
        global_id: draft.global_id,
        name: Some(draft.name),
        description: draft.description,
        values,
    })
}
