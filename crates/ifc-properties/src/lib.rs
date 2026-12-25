//! `ifc-properties` -- Property sets, quantities and units -- the non-geometric payload most
//!
//! consumers actually want.
//!
//! `references/ifc-spec/` ships the official property set definitions as XML:
//! 317 for IFC2x3 and 420 for IFC4. That is a machine-readable catalogue, so
//! standard Psets are data here rather than hand-written tables.
//!
//! # Module map
//!
//! | Module | Role |
//! |---|---|
//! | `pset` | `IfcPropertySet` and single/enumerated/list/table properties |
//! | `quantity` | `IfcElementQuantity`: length, area, volume, weight, count |
//! | `template` | `IfcPropertySetTemplate`, property templates, and sets checked against them |
//! | `unit` | Unit assignment, prefixes and conversion-based units |
//! | `convert` | Conversion between units, named conversion units, length formatting |
//! | `value` | `IfcValue` measure types and their interpretation |
//! | `query` | Per-object resolution of property and quantity sets with type inheritance; lookup by name |
//! | `nesting` | Bounded, cycle-aware traversal of complex properties and quantities |
//! | `error` | Why a property lookup failed |
//!
//! # Status
//!
//! Implemented: `value`, `pset`, `quantity` (including transactional quantity
//! edits), `unit`, `template`, `query` and the release-bound `exact` lookups.
//! The shipped Pset/Qto catalogue is `ifc-template-catalog`. Open work is
//! tracked in GitHub issues.
//!
//! # What this crate will not do
//!
//! It never computes a shape measurement. An `IfcQuantityArea` is what the
//! authoring tool asserted, and it may disagree with the geometry. Callers
//! that want a check compute the value with a geometry service and pass it to
//! [`compare`], which reports agreement rather than inventing it.
//!
//! # Releases
//!
//! The release features (`ifc2x3`, `ifc4`, `ifc4x1`, `ifc4x2`, `ifc4x3`, all
//! on by default) choose which schema tables are linked (#306). Release-bound
//! reads refuse a release the build leaves out with `UnsupportedSchema`.
//! Permissive reads take the IFC4 ADD2 TC1 table as their baseline, or the
//! newest release the build bundles when IFC4 is left out, so a build
//! naming no release at all is refused at compile time.

#[cfg(not(any(
    feature = "ifc2x3",
    feature = "ifc4",
    feature = "ifc4x1",
    feature = "ifc4x2",
    feature = "ifc4x3"
)))]
compile_error!(
    "ifc-properties reads through a release's schema table: enable at least \
     one of the features `ifc2x3`, `ifc4`, `ifc4x1`, `ifc4x2` or `ifc4x3` \
     (through `openbim-ifc`: `schema` or one of those release features)"
);

mod baseline;
mod convert;
mod error;
mod exact;
mod nesting;
mod pset;
mod quantity;
mod query;
mod template;
mod unit;
mod value;

pub use convert::{
    convert_value, format_length, named_units, unit_conversion, ConversionUnit, LengthFormat,
    NamedUnit, UnitConversion, UnitConversionError,
};
pub use error::{PropertyAnomaly, PropertyError, PropertyResult, TemplateError};
pub use exact::{
    convert_between, exact_project_unit, measure_unit_type, resolve_unit, si_conversion,
    si_to_project, MeasureUnitType,
};
pub use exact::{
    exact_material_properties_where, exact_material_property, exact_material_property_sets_where,
    exact_predefined_sets, exact_properties, exact_properties_of_kind_where,
    exact_properties_where, exact_property, exact_property_of_kind,
    exact_property_sets_of_kind_where, exact_property_sets_where, exact_schema, exact_unit,
    project_length_scale, ExactBoundedValue, ExactComplexMember, ExactComplexValue, ExactEntityRef,
    ExactEnumeratedValue, ExactEnumeration, ExactLogical, ExactPredefinedSet, ExactProperty,
    ExactPropertyEntry, ExactPropertyError, ExactPropertySetEntry, ExactReferenceValue,
    ExactResolution, ExactSetKind, ExactSource, ExactTableRow, ExactTableValue, ExactTypedValue,
    ExactUnit, ExactUnitError, ExactValue, PropertyIndex,
};
/// The IFC release an exact resolution binds to (re-exported from `ifc-schema`).
pub use ifc_schema::SchemaVersion;
pub use pset::{
    add_complex_property, add_complex_property_template,
    add_complex_property_template_with_owner_history, add_door_lining_properties,
    add_door_lining_properties_with_owner_history, add_door_panel_properties,
    add_door_panel_properties_with_owner_history, add_element_quantity,
    add_element_quantity_with_owner_history, add_permeable_covering_properties,
    add_permeable_covering_properties_with_owner_history, add_physical_complex_quantity,
    add_profile_properties, add_property_bounded_value, add_property_dependency_relationship,
    add_property_enumerated_value, add_property_enumeration, add_property_list_value,
    add_property_reference_value, add_property_set, add_property_set_template,
    add_property_set_template_with_owner_history, add_property_set_with_owner_history,
    add_property_single_value, add_property_table_value, add_reinforcement_bar_properties,
    add_reinforcement_definition_properties,
    add_reinforcement_definition_properties_with_owner_history, add_section_properties,
    add_section_reinforcement_properties, add_simple_property_template,
    add_simple_property_template_with_owner_history, add_window_lining_properties,
    add_window_lining_properties_with_owner_history, add_window_panel_properties,
    add_window_panel_properties_with_owner_history, attach_property_set,
    attach_property_set_with_owner_history, attach_template, attach_template_with_owner_history,
    attach_type, attach_type_with_owner_history, bounded_slot, complex_quantity_slot, complex_slot,
    defines_by_template_slot, defines_by_type_slot, defines_slot, element_quantity_slot,
    enumerated_slot, list_slot, property, property_checked, property_set, property_set_checked,
    property_sets_by_object, pset_slot, pset_template_slot, reference_slot, single_value_slot,
    table_slot, AttachedSets, Attachment, DoorLiningDraft, Property, PropertySet, PropertyValue,
    ReinforcementBarDraft, SectionReinforcementDraft, SimpleTemplateDraft, TableValueDraft,
    WindowLiningDraft,
};
pub use quantity::{
    add_quantity_to_set, compare, create_quantity, create_quantity_with, set_description, set_name,
    set_quantity_value, Comparison, ComputedQuantity, QuantityExtras, Tolerance,
};
pub use quantity::{
    quantity_set, quantity_sets, quantity_sets_by_object, stated_unit, AttachedQuantitySets,
    Quantity, QuantityKind, QuantitySet, UnresolvedValue,
};
pub use query::{
    properties_of, property_value, quantities_of, quantity_value, resolved_properties,
    resolved_quantities, ResolvedProperties, ResolvedQuantities, ResolvedQuantitySet, ResolvedSet,
    Source,
};
pub use template::{
    property_set_template, property_set_template_checked, property_set_templates,
    property_template, property_template_checked, template_deviations, template_of_set,
    MeasureRole, PropertySetTemplate, PropertyTemplate, PropertyTemplateKind, TemplateFinding,
    TemplateReport, UndecidedReason,
};
#[allow(deprecated)]
pub use unit::add_monetary_unit;
pub use unit::{
    add_context_dependent_unit, add_conversion_based_unit, add_conversion_based_unit_with_offset,
    add_derived_unit, add_derived_unit_element, add_dimensional_exponents, add_measure_with_unit,
    add_si_unit, assign_units, create_monetary_unit, prefix_exponent, project_unit_for,
    project_units, unit, unit_type, ConversionBasedUnitDraft, MonetaryUnitDraft, SiUnitDraft,
    UnitKind,
};
pub use value::{MeasureValue, Scalar};
