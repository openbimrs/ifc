# Changelog -- ifc-properties

All notable changes to the `ifc-properties` crate are documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this crate follows Semantic Versioning independently of its siblings:
a release here does not imply a release of any other crate in the family.

Changes up to and including 0.2.0 are recorded family-wide in the
[repository changelog](../../CHANGELOG.md); that file is the archive for
everything released before per-crate changelogs began.

## [Unreleased]

## [0.11.2] - 2026-12-25

### Added (#590)

- `project_length_scale`: metres per project length unit, refused only for what makes that factor doubtful.

### Changed (#590)

- The unit resolver moved to the new crate `ifc-units`, which `ifc-geometry` uses too. `exact_unit` and the others answer as before.

Semver: minor (additive).

## [0.11.1] - 2026-12-25

### Added (#486)

- `add_simple_property_template` and `add_simple_property_template_with_owner_history` with `SimpleTemplateDraft`: an `IfcSimplePropertyTemplate`, refusing `Enumerators` and `Expression` on the template types the standard does not allow them for.

Semver: minor (additive).

### Added (#594)

- `ConversionUnit::symbol`: the symbol to show with a value (`mm`, `m²`, `kPa`, `°C`, `W/(m²·K)`, `ft`), for an `IfcSIUnit`, a named conversion-based unit and an `IfcDerivedUnit` by its elements. `None` where there is no agreed one (gallon, ton) and where a unit's name contradicts its dimensions or its factor (`minute` as a plane angle).

Semver: minor (additive).

### Changed (#685)

- After a lenient read, a unit the project does not declare is refused as `IncompleteModel` instead of `NoProjectUnit` when a skipped record names an id a kept record holds: the skip may have swallowed the record that declares it.

Semver: patch (a stricter verdict on damaged models).

## [0.11.0] - 2026-12-23

### Added (#546)

- `ExactSetKind` (`PropertySet`, `QuantitySet`, `Predefined`, `MaterialProperties`) on `ExactProperty::set_kind` and `ExactPropertySetEntry::kind`, so a caller can tell an `IfcPropertySet` from an `IfcElementQuantity` of the same name.
- `exact_property_of_kind`, `exact_properties_of_kind_where` and `exact_property_sets_of_kind_where`, and the same methods on `PropertyIndex`: read only the sets of one kind, so a same-named set of another kind can neither answer nor make the answer ambiguous.

### Changed (#546)

- A property set and a quantity set of one name on one source are no longer refused as `DuplicateMatchingSets` before their members are read. `exact_property` answers from the one set that holds the requested property, and still refuses `DuplicateMatchingSets` when both hold it; the enumerations list both sets, each with its kind, and refuse only a selected member both hold. Two sets of one kind and one name on one source are refused as before.

Semver: minor (pre-1.0: additive API on `#[non_exhaustive]` types; a refusal becomes an answer).

## [0.10.7] - 2026-11-09

### Fixed (#630)

- The permissive property and quantity views read an IFC4+ `IfcRelDefinesByProperties.RelatingPropertyDefinition` that is an `IfcPropertySetDefinitionSet` member by member, each as if attached individually, instead of skipping the list. A member absent from the model gives `PropertyAnomaly::MissingDefinition`, and an empty list, a member or a value that is no reference gives `PropertyAnomaly::MalformedAttribute`. The exact API already read the list.

Semver: patch.

### Fixed (#632)

- The permissive property and quantity views report an id in `IfcTypeObject.HasPropertySets` that is absent from the model as the new `PropertyAnomaly::MissingTypeSet { type_object, definition }` instead of skipping it silently. The variant is additive (the enum is `#[non_exhaustive]`). A `HasPropertySets` that is not a list, or whose list is empty or holds a non-reference, gives `PropertyAnomaly::MalformedAttribute`.

Semver: patch.

### Fixed (#631)

- The permissive property and quantity views decide which entities are type objects with the declared release's table instead of IFC4's, so a type object only a later release defines (an IFC4X3 `IfcBearingType`) has its `HasPropertySets` read. A header naming no bundled release still reads through the baseline table.

Semver: patch.

## [0.10.6] - 2026-11-04

### Changed (#684)

- Unit resolution takes its reader-diagnostic classification from `ifc_model::RecordDamage`, shared with `ifc-geometry`; refusals are unchanged.

Semver: patch.

### Changed (#627)

- With ifc-step 0.6.4, which names the id the reader read for a skipped record, unit resolution in a lenient model refuses a skipped record that names a held unit record with `ExactUnitError::DamagedRecord` naming that record, instead of `IncompleteModel` for the whole model. Any other skip naming an id a kept record holds still refuses with `IncompleteModel` when resolution does not read that id, because the skip may have swallowed later records. A skipped record whose id was not read still gives `IncompleteModel`; a skip that swallowed several records names only the first (#668).

Semver: patch.

## [0.10.5] - 2026-11-03

### Changed (#615)

- Unit resolution (`exact_unit`, `exact_project_unit`, `resolve_unit`, `convert_between`, `si_conversion`, `si_to_project`) no longer refuses a model for any reader diagnostic; it refuses only damage it reaches. A record it reads that the reader skipped is `MissingReference`; one the reader reported by id (a duplicate id, or a skipped record while another record holds its id) is the new `ExactUnitError::DamagedRecord`; no `IfcProject` after skipped records is `IncompleteModel`, not `NoProject`. `IncompleteModel` also remains for a diagnostic of a kind it does not classify, a duplicate id the reader could not attribute, and a skipped record without an id (it may have been a damaged duplicate of a unit record). A REAL read without its decimal point and a dangling reference elsewhere no longer refuse. One surviving `IfcProject` is trusted, since every release requires one (`IfcSingleProjectInstance`: IFC2X3_TC1.exp:9563, IFC4.exp:12392, IFC4X3_ADD2.exp:13977); a skipped second project is not detected (#627). Property resolution and `exact_schema` still refuse any diagnostic: a skipped record may have been a relationship.

### Added (#615)

- `ExactUnitError::DamagedRecord { entity, diagnostic }`.

Semver: patch.

## [0.10.4] - 2026-11-03

### Added (#487)

- `si_conversion` and `si_to_project` take an SI value (the coherent unit of the measure's dimensions) into the unit that applies: the explicit unit, else the project unit of the measure's unit type. A project that declares no unit of the type is refused, since IFC states no SI default; `DEGREE_CELSIUS` converts affinely, offset units are refused (#110), and nothing is rounded beyond `UnitConversion::apply`. `ConversionUnit::coherent_si` is the source unit. (#487)

Semver: patch (additive).

## [0.10.3] - 2026-11-03

### Added

- Quantity sets resolved per object, as property sets already were (#578):
  `quantity_sets_by_object` with `AttachedQuantitySets` (both attachment
  routes, each set tagged `Attachment::Occurrence` or `Attachment::Type`),
  and `resolved_quantities`, `quantities_of`, `quantity_value` with
  `ResolvedQuantitySet` and `ResolvedQuantities`. An occurrence inherits the
  quantity sets of its type; a same-named occurrence set wins as a whole and
  the type set is kept as `shadowed`. Property sets and quantity sets are
  separate namespaces. Units are not resolved by the view: combine a
  quantity's stated unit with `exact_unit`. Two quantities of one name in a
  set are reported as `DuplicatePropertyName`, and two same-named quantity
  sets on one owner as `DuplicateSetName`. `MissingDefinition`, `TypedTwice`
  and the `IfcRelDefinesByType` anomalies appear in the lists of both the
  property and the quantity view.


### Changed

- `property_sets_by_object` and `quantity_sets_by_object` follow the two
  attachment routes through one traversal, and
  `resolved_properties`/`resolved_quantities` share one precedence rule;
  property answers and anomaly order are unchanged.

## [0.10.2] - 2026-10-28

### Changed

- Copyright holder in NOTICE and licence texts is rheonda.

## [0.10.1] - 2026-10-28

### Changed

- Licence: `AGPL-3.0-or-later OR LicenseRef-Commercial` (was `AGPL-3.0-or-later`); a commercial licence is available from the copyright holder. See LICENSING.md.

Semver: patch.

## [0.10.0] - 2026-10-27

## [0.9.0] - 2026-10-20

### Added (#469)

- Conversion between units. `ConversionUnit` is a unit reduced to its SI
  dimensional exponents and its factor into SI base units, kept as a
  mantissa and a power of ten: from an SI name and prefix
  (`ConversionUnit::si`), a named conversion-based unit
  (`ConversionUnit::named`: the IFC4 Table 673 designations `inch`,
  `foot`, `yard`, `mile`, `square foot`, `acre`, `cubic foot`, `litre`,
  `gallon US`, `pound`, `degree`, `psi`, ... with their exact legal
  factors where the table rounds, and `US survey foot`; listed by
  `named_units`), text (`ConversionUnit::parse`: `MILLIMETRE`, `MILLI
  METRE`, `SQUARE_MILLIMETRE`, `foot`), or a model's unit entity
  (`resolve_unit`: `IfcSIUnit` prefixes, `IfcConversionBasedUnit` factor
  chains and `IfcDerivedUnit` exponents through the exact resolver).
  `unit_conversion` checks the dimensions agree and gives a
  `UnitConversion`; prefixed SI units convert by an exact power of ten
  (millimetres to metres divides by 1000). `convert_value` and
  `convert_between` (two unit entities of a model) convert one value.
- Refused with `UnitConversionError`: units of different dimensions,
  `IfcMonetaryUnit`, `IfcContextDependentUnit`, and
  `IfcConversionBasedUnitWithOffset` or degree Fahrenheit by name, whose
  offset is not applied until #110 is settled. The SI `DEGREE_CELSIUS`
  converts affinely.
- `format_length`: a length as decimal text in any length unit, or as
  feet and inches (`5' - 6 1/2"`) or inches rounded to a fraction of an
  inch (`LengthFormat`).
- `measure_unit_type`: the unit type a measure takes in a release, as the
  exact resolver derives it (`IfcNonNegativeLengthMeasure` takes a
  `LENGTHUNIT`); `exact_project_unit`: the project's unit of a type.

### Changed (#469)

- The exact unit resolver also tracks each unit's factor as a mantissa
  and a power of ten. `ExactUnit` and every answer are unchanged.

Semver: minor (additions).

## [0.8.1] - 2026-10-04

### Added

- `PropertyIndex`: the exact resolver's view of one model, built once by
  `PropertyIndex::build(&model)` and asked per object (#352). It validates
  every `IfcRelDefinesByProperties` and `IfcRelDefinesByType` once and
  records each object's assignments, so resolving every object is linear
  in objects plus relationships instead of their product. Its
  `exact_property`, `exact_properties`, `exact_properties_where`,
  `exact_property_sets_where` and `exact_predefined_sets` answer exactly
  what the free functions of the same name answer, refusals included, in
  the same precedence. It borrows the model (ADR 0003), so the model
  cannot be edited while an index exists; rebuild it after a commit.
  Measured on a generated IFC4 model (`benches/properties`,
  `benchmarks/baseline.md`): one property for every one of 100,000 walls
  takes 2.0 s instead of about 31 hours (extrapolated; 10,000 walls:
  195 ms instead of 814 s), scaling ten-fold per ten-fold more walls.

### Changed

- The free functions scan the relationships for the one queried object
  through the same code, so their answers are unchanged (a dump of every
  answer over the fixture corpus and the new equivalence models is
  byte-identical before and after); with `ifc-schema`'s precomputed
  tables a single call is several times cheaper, but it still validates
  every relationship of the file, as it must.

Semver: one new public type, nothing changed or removed: a patch release.

## [0.8.0] - 2026-10-03

### Changed (breaking)

- Release features `ifc2x3`, `ifc4`, `ifc4x1`, `ifc4x2` and `ifc4x3`, all
  default, forward to `ifc-schema`, which this crate now depends on without
  its default features (#306). Each links one release's table, so a
  single-release build carries only that table: an IFC4-only browser
  module with property sets shrinks from 1,519,870 to 926,986 bytes. The default
  build links every release, as before.
- A file declaring IFC2X3, IFC4 or IFC4X3 when the build leaves that
  release out is refused by the exact reads with `UnsupportedSchema`
  instead of panicking. Permissive reads (type objects in
  `property_sets_by_object`, template reads) keep the IFC4 table as their
  baseline and fall back to the newest bundled one in a build without it.
  A build naming no release fails to compile with a message naming the
  features, so a build without default features has to name one.

Under 0.x, a minor release.

## [0.7.0] - 2026-10-02

### Added

- `create_monetary_unit(tx, model, draft)` stages an `IfcMonetaryUnit` in
  the model's declared release (#232). `Currency` is an `IfcCurrencyEnum`
  in IFC2X3 TC1 and an `IfcLabel` from IFC4 on: IFC2X3 writes the
  enumerator token (`.EUR.`, matched ignoring case) and refuses a currency
  the enumeration does not list with `PropertyError::AuthoringInvalid`;
  IFC4 and IFC4X3 write the text given. A header binding no single
  supported release is refused with `MultipleSchemas` or
  `UnsupportedSchema`, as for the other release-bound writers.

- `PropertyError::ValueForm { entity, attribute, declared, typed_required,
  found }` (#215): a value of the declared type written in the form
  ISO 10303-21 does not use for it, mirroring `ifc-author`'s
  `AuthorError::ValueForm`. `PropertyError` is `#[non_exhaustive]`, so the
  new variant is additive.

### Changed

- Behaviour change: every writer of an `IfcValue` slot refuses a bare
  literal before staging (#215). `IfcValue` is a SELECT in every release,
  whose members are all defined types, so its value is written as a typed
  parameter (`IFCLENGTHMEASURE(2.5)`, §12.1.8); a bare `2.5` was accepted
  and then reported by `ifc-validate` as `type.select.untyped`. Covered:
  `add_property_single_value` (`NominalValue`),
  `add_property_enumerated_value` and `add_property_enumeration`
  (`EnumerationValues`), `add_property_bounded_value` (each bound and the
  set point), `add_property_list_value` (`ListValues`),
  `add_property_table_value` (`DefiningValues`, `DefinedValues`) and
  `add_measure_with_unit` (`ValueComponent`). A bare number, string,
  boolean, logical or binary is `PropertyError::ValueForm` with
  `typed_required: true`; a wrapper around a wrapper is `ValueForm` with
  `typed_required: false`; a reference, aggregate, enumeration constant,
  `*`, or a wrapper around `$` is `PropertyError::AuthoringInvalid`.
  Callers passing `Value::Real(..)` and the like must wrap the value in
  the measure it is (`Value::Typed { type_name: "IFCLENGTHMEASURE", .. }`).
  Which member a wrapper names is not checked here: these writers take no
  model, and `ifc-validate` judges it against the declared release.

### Deprecated

- `add_monetary_unit`: it takes no model and always writes IFC4 text,
  which is schema-invalid in IFC2X3. Use `create_monetary_unit` (#232).

### Fixed

- `unit()` and `project_units()` read an IFC2X3 `IfcMonetaryUnit` whose
  `Currency` is an `IfcCurrencyEnum` token: `UnitKind::Monetary` now
  carries the currency instead of `None`, and the quantity unit check
  that consumes it sees the currency too (#232).

## [0.6.0] - 2026-09-29

### Changed (breaking)

- `Comparison` is `#[non_exhaustive]`: a match needs a wildcard arm.
- The read results `ExactProperty`, `ExactPropertyEntry`, `ExactTableRow`,
  `Property`, `PropertySet`, `QuantitySet`, `ResolvedSet` and
  `PropertySetTemplate` are `#[non_exhaustive]`; compare their fields
  instead of building one with a struct literal.
- Every authoring draft is `#[non_exhaustive]`, so a struct literal no
  longer compiles outside the crate. Each gains `new(required…)` and one
  builder setter per other field, named after the field and taking the
  unwrapped value: `TableValueDraft::new(name)`, `DoorLiningDraft::new()`,
  `WindowLiningDraft::new()`,
  `ReinforcementBarDraft::new(total_cross_section_area, steel_grade)`,
  `SectionReinforcementDraft::new(longitudinal_start_position,
  longitudinal_end_position, reinforcement_role, section_definition,
  cross_section_reinforcement_definitions)`,
  `SiUnitDraft::new(unit_type, name)`, `MonetaryUnitDraft::new(currency)`
  and `ConversionBasedUnitDraft::new(unit_type, name, conversion_factor,
  dimensions)`. Fields stay public.

### Changed

- Depends on `ifc-schema` with its default features named explicitly
  (every bundled release), now that the workspace dependency turns them
  off for the facade's per-release features (#112).
- The unique-member-name rule of complex properties and quantities is
  labelled per verified release only; another release is refused with
  `UnsupportedSchema` rather than given the IFC4 label.
- A model whose header declares `IFC4X1` or `IFC4X2` is refused with the
  existing unsupported-schema error. `ifc-schema` now bundles both
  releases, but no layout here is verified against them, so they are
  never read as IFC4 or IFC4X3.
- Exact value checks treat a type declaration form `ifc-schema` adds later
  as not matching; follows `ifc_schema::TypeKind` becoming
  `#[non_exhaustive]`.

## [0.5.3] - 2026-09-28

### Added

- `exact_material_property`, `exact_material_properties_where` and
  `exact_material_property_sets_where` (#218): exact readers for the
  property sets of a material definition, as `exact_property` and its
  enumerations read an object's. IFC4 and IFC4X3 `IfcMaterialProperties`
  (the inverse `HasProperties`) and IFC2X3 `IfcExtendedMaterialProperties`
  resolve their named properties; an IFC2X3 typed subtype
  (`IfcGeneralMaterialProperties`, ...) resolves its attributes as a
  predefined set does, keyed by its entity name. Results carry the new
  `ExactSource::Material`; a material without sets is a proven absence,
  and a target that is no material definition of the release is
  `InvalidQueryObject`.

## [0.5.2] - 2026-09-28

### Added

- `*_with_owner_history` variants of the predefined property-set writers
  (#202): `add_door_lining_properties_with_owner_history`,
  `add_window_lining_properties_with_owner_history`,
  `add_door_panel_properties_with_owner_history`,
  `add_window_panel_properties_with_owner_history`,
  `add_permeable_covering_properties_with_owner_history` and
  `add_reinforcement_definition_properties_with_owner_history`. Each takes
  the model and a caller-supplied `IfcOwnerHistory`, which IFC2X3 requires
  on every `IfcRoot`, validated as for #191 (`MissingEntity`,
  `AuthoringInvalid`); none is ever invented. The record is laid out by
  attribute name from the declared release's table, and each value is
  checked against the type that release declares for it. In IFC2X3 that
  refuses `LiningToPanelOffsetX/Y` (and a window's `LiningOffset`) with
  `AuthoringNotInSchema`, and a zero thickness, which IFC2X3 types as
  `IfcPositiveLengthMeasure` where IFC4 has `IfcNonNegativeLengthMeasure`,
  with `AuthoringInvalid`; a token outside the release's enumeration is
  refused too. In IFC4 and IFC4X3 the record is the old writer's with the
  owner history in its optional slot.
- `*_with_owner_history` variants of the template writers (#202):
  `add_property_set_template_with_owner_history`,
  `add_complex_property_template_with_owner_history` and
  `attach_template_with_owner_history`. They bind the model's release, so
  an IFC2X3 model, which declares no templates, is refused with
  `EntityNotInSchema`.

- `ExactValue::Complex` with `ExactComplexValue` and `ExactComplexMember`
  (#208): `exact_property` and the enumerations resolve an
  `IfcComplexProperty` or `IfcPhysicalComplexQuantity` as a present
  composite in IFC2X3, IFC4 and IFC4X3, with no value type, instead of
  refusing it with `UnsupportedProperty`. Members resolve as set members
  do, nested complexes included. New errors `ComplexCycle`,
  `ComplexTooDeep` and `ComplexBudgetExceeded` refuse a cycle, nesting
  past 16 levels and more than 10 000 nested members; a repeated member
  name is `InconsistentValues` where the release forbids it (`WR22`,
  `UniqueQuantityNames`).

### Changed

- The predefined property-set and template writers that take no model
  (`add_door_lining_properties`, ..., `add_reinforcement_definition_properties`,
  `add_property_set_template`, `add_complex_property_template`,
  `attach_template`) are unchanged: they write the IFC4 layout with
  `OwnerHistory` `$`, which is valid IFC4 and IFC4X3 (whose layouts of these
  entities are the same) and never valid IFC2X3. Without a model they
  cannot refuse IFC2X3; their documentation now says so, as #191 did for
  `add_property_set`. They now lay the IFC4 record out by attribute name
  from the IFC4 table instead of fixed slots; the output is identical. The
  lining writers moved to `pset/lining.rs` and `add_complex_property_template`
  to `pset/template_authoring.rs`; public paths are unchanged.

## [0.5.1] - 2026-09-28

### Added

- `add_property_set_with_owner_history`,
  `add_element_quantity_with_owner_history`,
  `attach_property_set_with_owner_history` and
  `attach_type_with_owner_history` (#191). Each takes the model and a
  caller-supplied `IfcOwnerHistory` id, which IFC2X3 requires on every
  `IfcRoot`. The id must be in the model or staged on the transaction and
  must be an `IfcOwnerHistory`; a missing one is refused with
  `MissingEntity`, another entity with `AuthoringInvalid`. None is ever
  invented. The record is laid out by attribute name from the declared
  release's table, and in IFC4 and IFC4X3 the reference is written into
  the optional slot. This follows `ifc-material`'s
  `associate_material_with_owner_history` (#77).
- `PropertyError::AuthoringRequired { entity, attribute, schema }`: the
  model's release requires an attribute the call leaves unset (#191).
  `PropertyError` is `#[non_exhaustive]`, so this is not breaking.

### Changed

- Type objects are no longer refused by the exact API (#193).
  `exact_property`, `exact_properties`, `exact_properties_where`,
  `exact_property_sets_where` and `exact_predefined_sets` answered an
  `IfcTypeObject` with `ExactPropertyError::InvalidQueryObject`, so a
  checker could not test an `IfcWallType` as IDS does. They now resolve
  the type object's own `HasPropertySets`: property sets, quantity sets
  and predefined sets, in IFC2X3, IFC4 and IFC4X3. Every subtype of the
  release's `IfcTypeObject` is accepted, IFC2X3 `IfcDoorStyle` and
  `IfcWindowStyle` included. The list is read and validated by the code
  that already reads an occurrence's inherited type sets. A result carries
  `ExactSource::Type(id)` with the queried object's id, which is what an
  occurrence of that type reports for the same set. `HasPropertySets = $`
  is a proven absence; `()` is refused with `MalformedAggregate`, and
  duplicate names with `DuplicateMatchingSets { source: Type(id), .. }` and
  `DuplicateMatchingProperties`, as for an inherited type. A type object
  named in `IfcRelDefinesByProperties.RelatedObjects` is still refused with
  `InvalidOccurrenceTarget`, also when it is the queried object: IFC2X3
  admits only `IfcObject` there, and IFC4 and IFC4X3 forbid it by
  `NoRelatedTypeObject` ("handled through the direct relationship
  HasPropertySets at IfcTypeObject"). Occurrence results are unchanged. No
  type or signature changes; callers that relied on the refusal now get
  answers, and `InvalidQueryObject` remains for what is neither an
  occurrence nor a type object. In `openbim-ifc`, `door_operation` and
  `window_operation` given a type object now refuse with `NotADoor` or
  `NotAWindow` instead of `Property(InvalidQueryObject)`.

### Fixed

- Quantity values are written bare (#190). `create_quantity`,
  `create_quantity_with` and `set_quantity_value` wrote
  `IFCQUANTITYAREA('A',$,$,IFCAREAMEASURE(12.5),$)`. But `<Kind>Value` is
  declared with a defined measure type (`IfcAreaMeasure`, ...), not a
  SELECT, in IFC2X3, IFC4 and IFC4X3, and ISO 10303-21 writes a typed
  parameter only in a SELECT slot. They now write `12.5` (a whole count as
  the integer `4`). `set_quantity_value` replaces a typed value it finds
  with the bare one. The readers (`quantity_set`, `exact_property`) still
  accept both forms. Code that inspects the written `Value` sees
  `Value::Real`/`Value::Integer` where it saw `Value::Typed`.
- `IfcRoot.OwnerHistory` is no longer written as `$` into an IFC2X3 model
  by `attach_property_set` and `attach_type` (#191). It is mandatory in
  IFC2X3 (`OPTIONAL` from IFC4 on), so those records were invalid.
  **Behaviour change for IFC2X3 callers:** both now refuse an IFC2X3 model
  with `PropertyError::AuthoringRequired { attribute: "OwnerHistory", .. }`
  and stage nothing; use the `*_with_owner_history` variants there.
  Both now bind the model's declared release the way quantity authoring
  does. So a model whose header declares several schemas, or one without a
  bundled table, is refused with `MultipleSchemas` or `UnsupportedSchema`
  where it used to be written in the IFC4 layout. `NoRelatedTypeObject`
  and the `IfcTypeObject` checks use the declared release's inheritance
  instead of IFC4's. IFC4 and IFC4X3 output is unchanged.
  `add_property_set` and `add_element_quantity` take no model, so they
  cannot see the release. They still write `$` and are documented as
  IFC4/IFC4X3 only. In IFC2X3, `attach_property_set_with_owner_history`
  refuses to attach a definition whose `OwnerHistory` is unset. Not
  changed: the template writers, whose entities IFC2X3 does not declare,
  and the predefined property-set writers, which write the IFC4 layout
  without a model.

## [0.5.0] - 2026-09-28

### Changed (breaking)

- `quantity_set`, `quantity_sets` and complex quantities list a simple
  quantity whose value is `$`, cut off by a truncated record, or not a
  number, as the new `Quantity::Unresolved` (#138). It sits in file order
  beside the others and carries the quantity's id, `Name`, `Description`,
  kind, stated unit and `Formula`, and a `reason`: the new
  `UnresolvedValue::Missing` or `UnresolvedValue::NotNumeric { found }`.
  It has no value field, so nothing can read it as 0. Since #107 such a
  quantity was reported but left out of `quantities`, so a caller listing a
  set could not see that it existed. `PropertyAnomaly::QuantityValueMissing`
  and `QuantityValueNotNumeric` are still reported, once each.
- `Quantity` is `#[non_exhaustive]`. Exhaustive matches need an arm for
  `Unresolved` and a wildcard arm. `UnresolvedValue` is `#[non_exhaustive]`
  too.
- `compare` returns `Comparison::NotComparable` for an unresolved quantity,
  and `stated_unit` returns its stated unit.
- A quantity without a readable value is now checked against `WR21`: a
  stated unit of the wrong kind is reported as
  `PropertyAnomaly::QuantityUnitMismatch`, as it is for a valued quantity.
- New `QuantityKind::Number` for IFC4X3 `IfcQuantityNumber` (#138), and
  `QuantityKind` is `#[non_exhaustive]`. Exhaustive matches need an arm
  for `Number` and a wildcard arm. In a model whose declared release is
  IFC4X3, the permissive readers now resolve `IfcQuantityNumber` as a
  `Simple` quantity, where they returned `Quantity::Unsupported`.
  `NumberValue` and `Formula` are located by name in that release's table.
  A `$` or non-numeric value is `Quantity::Unresolved`, and the anomalies
  are reported as for the other kinds. Its measure is `IfcNumericMeasure`.
  It has no WHERE rule, so there is no unit-kind check (`required_unit` is
  `None`) and a negative number is not a `NegativeQuantity`. `compare`
  compares it only against a computed `Number`, and `stated_unit` returns
  whatever unit it states. IFC2X3 and IFC4 do not declare the entity. In
  their models, and in a model without one known declared release, it
  stays `Quantity::Unsupported`.
- Quantity authoring binds to the model's declared release (#138).
  `create_quantity(tx, model, kind, name, value)` and
  `create_quantity_with(tx, model, kind, name, value, extras)` take the
  `&Model` they write into and return `Result<EntityId, PropertyError>`.
  They used to write the IFC4 five-attribute record into every model, so
  an IFC2X3 quantity got a `Formula` slot IFC2X3 does not declare.
  Attributes are now placed by name in the release's table: IFC2X3
  quantities have four attributes, IFC4 and IFC4X3 ones five. The binding
  is the one `ifc-material` uses. One recognised `FILE_SCHEMA` binds that
  release, and a model with no `FILE_SCHEMA` binds IFC4. Several
  declarations are refused with the new `PropertyError::MultipleSchemas`,
  and an unknown one with `UnsupportedSchema`. Also refused:
  - `QuantityKind::Number` outside IFC4X3, with `EntityNotInSchema`;
  - a `Formula` for an IFC2X3 model, with `AuthoringNotInSchema`;
  - a non-finite value, with `AuthoringInvalid`.

  A count is no longer truncated. A whole count is still written as an
  integer. A fractional one is written as a real where `IfcCountMeasure`
  is `NUMBER` (IFC2X3, IFC4), and refused where it is `INTEGER` (IFC4X3).
  `set_quantity_value` binds the same way. It writes the value slot named
  in the release, refuses a record whose attribute count is not the
  release's with `MalformedEntitySlots`, and repairs a `$` value (a
  `Quantity::Unresolved`) into a simple quantity. Nothing is staged on a
  refusal. The new `PropertyError` variants are additive, since the enum is
  `#[non_exhaustive]`; the signatures are the breaking part.
  `add_quantity_to_set`, `add_element_quantity` and
  `add_physical_complex_quantity` are unchanged, because `IfcElementQuantity`
  and `IfcPhysicalComplexQuantity` have the same attributes in all three
  releases.

The exact API is unchanged and agrees: `exact_property` refuses a `$` value
with `MissingValueSlot`, a non-numeric one with `UnsupportedValue` and a
truncated record with `MalformedEntitySlots`, in IFC2X3, IFC4 and IFC4X3.

- `PropertyTemplate` reads every attribute of both template entities by
  name from the declared release's table (#108) and gains `kind`
  (`PropertyTemplateKind::Simple` or `Complex`), `enumerators`,
  `secondary_unit`, `expression`, `access_state`, `usage_name` and
  `templates` (the nested `HasPropertyTemplates` of a complex template,
  read through the same bounded, cycle-aware traversal as complex
  properties, with `template(name)` to look one up). It is now
  `#[non_exhaustive]`, so code that builds it with a struct literal or
  destructures it exhaustively must change; later fields will not break
  callers again.

### Added

- `exact_property_sets_where(model, object, select_set)` and
  `ExactPropertySetEntry { name, set_id, source, members }`: the property
  sets and quantity sets an object carries whose names the selector picks,
  empty ones included (#186). `exact_properties_where` lists properties, so a
  matching set without any left no trace; an IDS property facet must fail
  on exactly that set. The traversal, type-over-occurrence order and
  refusals are those of `exact_properties_where`, except that a
  `HasProperties` or `Quantities` of `()` or `$` (invalid, both are
  `SET [1:?]`) is listed with `members == 0` instead of refused: the question
  is whether the set exists. A type set with an occurrence set's name is
  listed as well, since overriding works per property.

- `template_deviations(model)` compares every property set that an
  `IfcRelDefinesByTemplate` links to an `IfcPropertySetTemplate` with that
  template (#109), reading the model and its templates only, bound to the
  declared release (IFC4 or IFC4X3; IFC2X3 has no templates and is refused
  with `TemplateError::NoTemplates`). It returns a `TemplateReport` of
  `TemplateFinding`s, each naming the set, the template and the concrete
  mismatch: `MissingProperty`, `UnexpectedProperty` (matched by `Name`, as
  the IFC4 `IfcPropertySetTemplate` documentation states), `WrongForm` (the
  property's entity against the template's `TemplateType`, e.g. a single
  value where `P_ENUMERATEDVALUE` is prescribed), `WrongMeasureType`
  (`PrimaryMeasureType`, and `SecondaryMeasureType` for bounded and table
  values, against the declared type of each value or the referenced
  entity), `WrongSetKind` (a `QTO_*` template on an `IfcPropertySet`, a
  `PSET_*` one on an `IfcElementQuantity`), `WrongAttachment` (a
  `*_TYPEDRIVENONLY` set on an occurrence, an `*_OCCURRENCEDRIVEN` set on a
  type) and `OutsideApplicableEntity` (`IfcEntity[/PREDEFINEDTYPE]`
  entries, comma separated). Complex properties are compared with complex
  templates member by member. Quantity sets are checked the same way with
  `Q_*` templates. What the documentation leaves open is
  `TemplateFinding::Undecided` with an `UndecidedReason`, never guessed:
  an unknown or undocumented template type (IFC4X3 `Q_NUMBER`), an unknown
  measure type or `ApplicableEntity` entry, an object whose predefined
  type is unstated, a `[PerformanceHistory]` entry, a predefined property
  set. Malformed facts met on the way are `PropertyAnomaly`s in the same
  report. New types: `TemplateReport`, `TemplateFinding`, `MeasureRole`,
  `UndecidedReason`, `TemplateError`, all `#[non_exhaustive]`.
- `property_template_checked` and `property_set_template_checked` read a
  template bound to the declared release and report every malformed fact
  met (#108), refusing a model without a single supported release, an
  IFC2X3 model (`TemplateError::NoTemplates`), an absent entity and a
  non-template with `TemplateError`.
- `PropertyAnomaly::NotATemplate`, `PropertyAnomaly::SlotCountMismatch` and
  `PropertyAnomaly::MalformedAttribute` (#108, #109): a template member or
  `RelatingTemplate` that is no template, a record whose attribute count
  is not the release's, and an attribute value its declared type does not
  admit (including an enumeration constant the release does not define).
  `PropertyAnomaly` is `#[non_exhaustive]`, so this is not breaking.

### Fixed

- `property_template` read every template with the
  `IfcSimplePropertyTemplate` layout (#108), so an
  `IfcComplexPropertyTemplate`, including one written by
  `add_complex_property_template`, reported its `UsageName` as its
  `TemplateType` and never exposed its nested templates; and any entity at
  all read as a template. It now returns `None` for an entity that is not a
  simple or complex template in the declared release (the IFC4 table when
  the header names none it bundles, and nothing in an IFC2X3 file).
  `property_set_template`, `property_set_templates` and `template_of_set`
  read their attributes by name the same way.


## [0.4.1] - 2026-09-27

### Added

- `exact_property`, `exact_properties` and `exact_properties_where` resolve
  the attributes of predefined property sets (#149): `IfcDoorLiningProperties`,
  `IfcDoorPanelProperties`, `IfcWindowLiningProperties`,
  `IfcWindowPanelProperties` and every other `IfcPropertySetDefinition`
  that is neither a property set nor a quantity set, in IFC2X3, IFC4 and
  IFC4X3. A set's members are the attributes its entity declares below
  `IfcPropertySetDefinition`, named and typed as the declared release's
  table has them (`LiningThickness` is `IFCPOSITIVELENGTHMEASURE` in IFC2X3,
  `IFCNONNEGATIVELENGTHMEASURE` in IFC4). Values keep the provenance of a
  single value (`property_id` is the set's id) with no explicit unit, so a
  length resolves to the project unit through `exact_unit`; ratios are
  their ratio measure. New `ExactValue::Enum` carries an enumeration
  constant checked against the release's members, and `ExactValue::Entity`
  an entity reference (`ShapeAspectStyle`) checked but not followed. An
  unset optional attribute is `Present` with `ExactValue::Null` and its
  declared type; an unset required one is `MissingValueSlot`. A set that
  states no `Name` is found under its entity name
  (`IfcDoorLiningProperties`); such sets of one entity (a door's panel set
  per leaf) are ambiguous only for a member they share. New
  `exact_predefined_sets(model, object, entity)` returns every assigned set
  of that entity with all its attributes (`ExactPredefinedSet`, with
  `attribute(name)`), occurrence sets first, no override applied, for door
  operation geometry (#148); a name that is not a predefined set in the
  release is the new `ExactPropertyError::NotAPredefinedSet`. What cannot
  be read exactly is still refused with `UnsupportedDefinition`: a
  selected aggregate attribute (`ReinforcementSectionDefinitions`), and,
  as before, a set without `Name` that the set name does not select but
  that has an attribute of the requested name (#66). A predefined set's
  `Name` that is neither text nor `$` is now `MalformedName` rather than
  treated as unnamed.
- `exact_property`, `exact_properties` and `exact_properties_where` resolve
  `IfcPropertyEnumeratedValue`, `IfcPropertyListValue`,
  `IfcPropertyBoundedValue`, `IfcPropertyTableValue` and
  `IfcPropertyReferenceValue` (#150), which they refused with
  `UnsupportedProperty`. New `ExactValue` variants `Enumerated`, `List`,
  `Bounded`, `Table` and `Reference` carry them, with the new types
  `ExactTypedValue` (one `IfcValue` and its declared type),
  `ExactEnumeratedValue`/`ExactEnumeration` (selected values and the
  referenced `IfcPropertyEnumeration`), `ExactBoundedValue` (lower, upper,
  set point), `ExactTableValue`/`ExactTableRow` (rows, expression, defining
  and defined unit, interpolation), `ExactReferenceValue` and
  `ExactEntityRef` (usage name and target). `ExactProperty.value_type` is
  `None` for these; `unit_id` is the list's, the bounded value's or the
  enumeration's `Unit`. Every attribute is read by name from the declared
  release's table: IFC2X3 requires the value lists and the reference target
  and has no `SetPointValue` or `CurveInterpolation`; IFC4/IFC4X3 make them
  optional. A malformed kind is refused as a single value is, and the
  WHERE rules that decide how the values read (one type per list and
  between bounds, equal table columns, selected values drawn from the
  referenced enumeration) and `LIST OF UNIQUE` are enforced with the new
  `ExactPropertyError::InconsistentValues { entity, rule }`, where `rule` is
  the release's own label (`WR21` in IFC4, `WR1` in IFC2X3). Both enums are
  `#[non_exhaustive]`; callers that relied on the refusal now get answers.
  An `IfcComplexProperty` is still refused.
- `exact_properties(model, object)` and
  `exact_properties_where(model, object, select_set, select_property)`:
  exact enumeration of an object's properties and simple quantities (#78),
  for checks such as IDS property facets that name sets and properties by
  pattern. Each `ExactPropertyEntry` carries the member's name and the same
  `ExactProperty` (provenance, set, value type, unit, value) that
  `exact_property` reports. The traversal, model and assignment validation
  and refusals are those of `exact_property`, and for one set name and one
  property name the result equals its answer (`[x]` for `Present(x)`, empty
  for `Absent`, the same error otherwise). An inherited property is left
  out when an occurrence set of the same name selects a property of the
  same name. An empty result is a proven absence. Only selected members
  must resolve: an unselected `IfcPropertyEnumeratedValue` or complex
  quantity does not refuse the answer, but every member of a selected set
  must be well formed. Additive; nothing existing changes.
- `exact_property`, `exact_schema` and `exact_unit` resolve IFC4X3 ADD2
  models (#76), bound to the bundled IFC4X3 ADD2 table. They were refused
  with `ExactPropertyError::UnsupportedSchema`. The header tokens are those
  `ifc_schema::SchemaVersion::from_header_token` maps to that release
  (`IFC4X3_ADD2` and `IFC4X3`). Tests pin the IFC4X3 differences:
  `IfcRelDefinesByProperties.RelatedObjects` admits any non-type
  `IfcObjectDefinition` (an `IfcProject` too), `IfcPropertySetDefinitionSet`
  is traversed under its `SET [1:?]` rules, `IfcTypeObject.HasPropertySets`
  may be `$` but not empty, `IfcQuantityNumber` resolves as
  `IFCNUMERICMEASURE` only in IFC4X3, and `IfcDerivedUnit` has IFC4X3's four
  attributes. `IfcDimensionsForSIUnit`/`IfcCorrectDimensions` for IFC4X3 are
  checked against the EXPRESS source, so the farad keeps IFC4's
  dimensions. Callers that relied on IFC4X3 being refused now get answers;
  the result type is unchanged.
- `PropertyAnomaly::MemberNotReference` and `PropertyAnomaly::DuplicateMember`
  (#137). `property_set_checked`, `property_checked`, `quantity_set`,
  `quantity_sets`, `property_sets_by_object` and `resolved_properties`
  report an item of `HasProperties`, `Quantities` or `HasQuantities` that is
  not an entity reference, and a member listed twice, instead of skipping
  the one and reading the other twice. `PropertyAnomaly` is
  `#[non_exhaustive]`, so this is not breaking.

- `property_checked` and `property_set_checked`: the values of `property`
  and `property_set`, together with a `PropertyAnomaly` for every member
  they could not resolve (#107). `property_sets_by_object` and
  `resolved_properties` now include these anomalies, once per set.
- `PropertyAnomaly` variants for what nested and malformed members used
  to lose silently (#107). `PropertyAnomaly` is `#[non_exhaustive]`, so
  this is not breaking:
  - `ComplexCycle`: a complex property or complex quantity reaches itself
    again through its members, at any cycle length.
  - `ComplexTooDeep`: complex nesting deeper than 16 levels.
  - `ComplexBudgetExceeded`: one read followed more than 10,000 nested
    member references.
  - `MissingMember`: a set or complex entity lists an id absent from the
    file.
  - `QuantityValueMissing` / `QuantityValueNotNumeric`: a simple quantity
    whose value attribute is `$`, absent, or not a number.

### Fixed

- A member listed twice in a property set, quantity set, complex property
  or complex quantity was resolved twice (#137). It is now resolved once,
  at its first position, and reported as `DuplicateMember`; a property set
  therefore no longer reports such a repeat as a `DuplicatePropertyName`
  of itself.
- Complex properties and complex quantities guarded nesting only against a
  DIRECT self-member and a bare depth of 16 (#107). A longer cycle, or
  nesting past the depth, was silently truncated to an empty member list,
  and a densely cyclic file cost exponential work (a clique of 8 complex
  properties followed 7^16 paths) before the depth stopped it. Members are
  now followed along a tracked path with a depth bound and a member
  budget, and every cut is reported. A member shared by two complex
  properties (legal: `IfcProperty.PartOfComplex` is `SET [0:?]`) is still
  resolved under both and is not a cycle.
- `quantity_set` and `quantity_sets` no longer drop, without a word, a
  simple quantity with a missing or non-numeric value, or a member id
  absent from the file (#107). Such members are still left out of
  `quantities` (a `Quantity::Simple` needs a number), but each is now
  reported.
- The `property` documentation claimed over-deep nesting yields
  `PropertyValue::Unsupported`; it never did. It now states what happens.

## [0.4.0] - 2026-09-26

### Added

- `exact_unit` maps `IFCSECTIONALAREAINTEGRALMEASURE` to
  `SECTIONAREAINTEGRALUNIT`, whose name differs from the measure's.
  Before, it was refused as unmapped. The pairing follows the measure's
  definition (m^5) and the IFC4 annex E structural example.
- The permissive views report the duplicates they resolve (#58).
  `exact_property` already refuses these files; the permissive views now
  keep a documented winner and say so:
  - `PropertyAnomaly::TypedTwice`: an object with two `IfcRelDefinesByType`
    (IFC4 `IsTypedBy` is `SET [0:1]`; IFC2X3 `IfcObject` WR1).
  - `PropertyAnomaly::DuplicateSetName`: two same-named property sets on one
    occurrence or one type (IFC4 `UniquePropertySetNames`). It is reported
    once per owner, including for a type that no occurrence uses.
  - `PropertyAnomaly::DuplicatePropertyName`: two same-named properties in
    one set (IFC4 `UniquePropertyNames`, IFC2X3 `WR32`), reported by
    `property_sets_by_object`.

### Changed (breaking)

- `PropertyAnomaly` is `#[non_exhaustive]`, so future checks can add
  variants. Exhaustive matches need a wildcard arm.
- `template_of_set` returns `BTreeMap<EntityId, Vec<EntityId>>`: every
  template defining a set, ascending by id and without repeats (#60).
  `IfcPropertySetDefinition.IsDefinedBy` is `SET [0:?] OF
  IfcRelDefinesByTemplate`, so several templates are legal, but the old
  `BTreeMap<EntityId, EntityId>` kept only the last and silently dropped the
  others, on valid files. A caller that wants one template must now choose,
  and is not handed an arbitrary one.

### Fixed

- An object typed twice kept the **last** `IfcRelDefinesByType` in file
  order and said nothing. It now keeps the first by relationship id, and
  inherits only that type's sets.
- Two same-named property sets on one owner made the later one win. For
  occurrences, the earlier one was misreported as `shadowed`: shadowing
  means an occurrence set overriding a type set. The set with the lower id
  now wins within each route. An occurrence set still overrides a
  same-named type set, and that is not reported.

### Fixed

- `exact_property` no longer reports `Absent` for a quantity in a same-named
  `IfcElementQuantity` (#66). Quantity sets were skipped, so a checker
  asking for `Qto_WallBaseQuantities.Length` (IDS treats quantities as
  properties) got a confident "missing".
  - Simple quantities now resolve exactly. `value_type` is the release's
    declared measure of the value attribute (`IFCLENGTHMEASURE`), and
    `unit_id` is the quantity's `IfcNamedUnit`.
  - Complex, duplicated or malformed quantities are refused, as are a
    same-named property set and quantity set.
  - A predefined property set (`IfcDoorLiningProperties`, …) whose own
    attribute carries the requested name is refused with
    `UnsupportedDefinition` instead of being skipped into `Absent`.
  - A quantity set with no `Name` is refused (`MalformedName`), because it
    could be the set asked for.
  - Results change from `Absent` to `Present` or an error only where the
    old answer was unproven.

## [0.3.0] - 2026-09-26

### Added

- `exact_unit(model, measure_type, explicit_unit)` resolves a measure's
  effective unit to an exact SI conversion (#53). It uses the explicit unit,
  otherwise the project default, and returns
  `value_si = value * scale + offset` with the SI dimensional exponents.
  Conversion-based chains, derived units, the gram, and degrees Celsius are
  resolved. Count and ratio measures get a dimensionless answer.
- It refuses rather than guesses (`ExactUnitError`):
  - unknown prefixes, unit names or measure types
  - duplicate or missing project units
  - cyclic or over-deep conversion chains
  - a unit whose name, declared `Dimensions` or factor unit contradicts its
    type
  - an explicit unit of the wrong type
  - offset units
- It binds to the declared release like `exact_property` and reads that
  release's `IfcDimensionsForSiUnit`/`IfcCorrectDimensions`. They differ: IFC2X3
  TC1's farad fails its own capacitance check, and it is reported as such.
- `UnitKind::Conversion::offset` keeps
  `IfcConversionBasedUnitWithOffset.ConversionOffset`, which was dropped.

### Changed (breaking)

- `UnitKind::Si::prefix_exponent` is now `Option<i32>`. An unrecognised
  prefix is `None` instead of `0`, which read `.BOGUS.` as "unprefixed" and
  scaled by 1.0.
- `UnitKind::si_scale` raises the prefix to the unit's power:
  `MILLI SQUARE_METRE` is 1e-6 (was 1e-3), and `MILLI CUBIC_METRE` is 1e-9.
  It is `None` for an unknown prefix.
- `UnitKind::Conversion` gains the `offset` field, so exhaustive patterns
  must name it or use `..`.

## [0.2.1] - 2026-09-25

### Added

- `exact_property` resolves IFC2X3 models (#48). It binds to the release the
  single `FILE_SCHEMA` token declares, IFC2X3 TC1 or IFC4 ADD2 TC1, and reads
  every structural fact from that release's bundled table: slot counts,
  entity domains (IFC2X3 `RelatedObjects` is `IfcObject`, IFC4's is
  `IfcObjectDefinition`), type objects (IFC2X3 `IfcDoorStyle` and
  `IfcWindowStyle` carry inherited properties like any other type), and the
  `IfcValue`/`IfcUnit` selects. An 8-slot IFC2X3 `IfcWall` resolves under an
  IFC2X3 header and is a slot mismatch under IFC4, and the reverse.
- `exact_schema(model)` reports the release a resolution binds to, so a
  consumer can bind vocabulary per release without re-parsing the header. It
  fails exactly where `exact_property` fails at model level.
  `SchemaVersion` is re-exported.
- `ExactPropertyError::NotInSchema` names a construct the declared release
  does not define, such as an `IfcDoorType`, an `IfcPropertySetDefinitionSet`,
  or an `IFCBINARY` value in an IFC2X3 file. A file that mixes releases fails
  closed instead of being read with the wrong table.
- `ExactPropertyError::UnsupportedRelationship`: a proper subtype of
  `IfcRelDefinesByProperties` or `IfcRelDefinesByType` that relates the
  queried object, such as IFC2X3 `IfcRelOverridesProperties`, is refused.
  Before, it was skipped as if absent, and the overridden value was returned.

### Changed

- IFC4X3 headers stay `UnsupportedSchema`: the table is bundled, but exact
  semantics for it are not verified yet (#33 tracks IFC4X1/IFC4X2).
- On five real IFC2X3 models, every sampled lookup failed with
  `UnsupportedSchema` before. Now 715 of 726 sampled lookups resolve; the other
  11 are `DuplicateMatchingSets`, where a property asked for by name alone is
  carried by two sets assigned to the same object. The same refusal occurs on
  the IFC4 control models.

## [0.2.0] - 2026-09-22

First release under per-crate versioning. See the
[repository changelog](../../CHANGELOG.md) for the family-wide history
that produced this version.

[Unreleased]: https://github.com/openbimrs/ifc/compare/ifc-properties-v0.11.2...HEAD
[0.11.2]: https://github.com/openbimrs/ifc/releases/tag/ifc-properties-v0.11.2
[0.11.1]: https://github.com/openbimrs/ifc/releases/tag/ifc-properties-v0.11.1
[0.11.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-properties-v0.11.0
[0.10.7]: https://github.com/openbimrs/ifc/releases/tag/ifc-properties-v0.10.7
[0.10.6]: https://github.com/openbimrs/ifc/releases/tag/ifc-properties-v0.10.6
[0.10.5]: https://github.com/openbimrs/ifc/releases/tag/ifc-properties-v0.10.5
[0.10.4]: https://github.com/openbimrs/ifc/releases/tag/ifc-properties-v0.10.4
[0.10.3]: https://github.com/openbimrs/ifc/releases/tag/ifc-properties-v0.10.3
[0.10.2]: https://github.com/openbimrs/ifc/releases/tag/ifc-properties-v0.10.2
[0.10.1]: https://github.com/openbimrs/ifc/releases/tag/ifc-properties-v0.10.1
[0.10.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-properties-v0.10.0
[0.9.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-properties-v0.9.0
[0.8.1]: https://github.com/openbimrs/ifc/releases/tag/ifc-properties-v0.8.1
[0.8.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-properties-v0.8.0
[0.7.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-properties-v0.7.0
[0.6.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-properties-v0.6.0
[0.5.3]: https://github.com/openbimrs/ifc/releases/tag/ifc-properties-v0.5.3
[0.5.2]: https://github.com/openbimrs/ifc/releases/tag/ifc-properties-v0.5.2
[0.5.1]: https://github.com/openbimrs/ifc/releases/tag/ifc-properties-v0.5.1
[0.5.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-properties-v0.5.0
[0.4.1]: https://github.com/openbimrs/ifc/releases/tag/ifc-properties-v0.4.1
[0.4.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-properties-v0.4.0
[0.3.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-properties-v0.3.0
[0.2.1]: https://github.com/openbimrs/ifc/releases/tag/ifc-properties-v0.2.1
[0.2.0]: https://github.com/openbimrs/ifc/releases/tag/v0.2.0
