# Changelog -- ifc-material

All notable changes to the `ifc-material` crate are documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this crate follows Semantic Versioning independently of its siblings:
a release here does not imply a release of any other crate in the family.

Changes up to and including 0.2.0 are recorded family-wide in the
[repository changelog](../../CHANGELOG.md); that file is the archive for
everything released before per-crate changelogs began.

## [Unreleased]

## [0.6.5] - 2026-12-24

### Added (#618)

- `create_material_styles` with `MaterialStylesDraft`: a material's fill area styles for sections and elevations and its surface style, as the styled representations of one `IfcMaterialDefinitionRepresentation`, each in the sub-context of its `TargetView`. The Plan and Model contexts and their sub-contexts are found, staged ones included, and created only when missing. IFC2X3 is written through `IfcPresentationStyleAssignment`.

Semver: minor (additive).

## [0.6.4] - 2026-10-30

### Added (#609)

- `MaterialIndex`: the material of many objects in one pass.
  `MaterialIndex::new(view)` reads the `IfcRelAssociatesMaterial` and
  `IfcRelDefinesByType` records once (through the model's reverse index when
  something built it, else an index over those records only, never left on the
  model) and checks each one's `RelatedObjects` once. `assigned_material` and
  `assignments_for` then cost the relationships that name the object, not the
  model or the length of a shared `RelatedObjects`. Every answer, refusals
  included, equals `MaterialView`'s. Measured (provisional: loaded machine; see `benchmarks/baseline.md`): every
  wall of a 100,000-wall model resolves in 149 ms (1.5 microseconds per wall,
  1.4 times the cost per wall at 1,000 walls), where
  `MaterialView::assigned_material` costs 3.1 ms per wall without a model
  reverse index at that size.

### Changed (#609)

- `assigned_material` counts the distinct `RelatingMaterial`s (by entity id) of
  an object's `IfcRelAssociatesMaterial`s, at the occurrence and at its type:
  several relationships naming the same material resolve, and
  `ResolvedAssignment::assignment` is the lowest-id one.
  `AmbiguousAssignment::count` is the number of distinct materials (was
  relationships); the message reads "object #N is assigned K distinct
  materials". Every relationship's `RelatingMaterial` is read first, so one
  that is missing or not a reference refuses with its own error instead of
  `AmbiguousAssignment`. Two `IfcRelDefinesByType` on one object remain
  `AmbiguousType` even when they name one type: no release allows it (IFC2X3
  `IfcObject` WR1; IFC4 and IFC4X3 `IsTypedBy SET [0:1]`).

## [0.6.3] - 2026-10-29

### Changed (#608)

- `assignments_for` and `assigned_material` read only the relationships
  whose `RelatedObjects` reference the object, through the model's reverse
  index when built, else one pass over the relationship type. A malformed
  relationship that does not name the object no longer refuses it. Several
  relationships are read in ascending id. `assigned_material` on a model
  with no single bound release returns `Ok(None)` for an object no
  relationship references (it was `UnsupportedSchema` or `MultipleSchemas`
  whenever any relationship existed).

## [0.6.2] - 2026-10-28

### Changed

- Copyright holder in NOTICE and licence texts is rheonda.

## [0.6.1] - 2026-10-28

### Changed

- Licence: `AGPL-3.0-or-later OR LicenseRef-Commercial` (was `AGPL-3.0-or-later`); a commercial licence is available from the copyright holder. See LICENSING.md.

Semver: patch.

## [0.6.0] - 2026-10-27

## [0.5.0] - 2026-10-03

### Changed (breaking)

- Release features `ifc2x3`, `ifc4`, `ifc4x1`, `ifc4x2` and `ifc4x3`, all
  default, forward to `ifc-schema`, which this crate now depends on without
  its default features (#306). Each links one release's table, so a
  single-release build carries only that table: an IFC4-only browser
  module with materials shrinks from 1,445,151 to 852,448 bytes. The default
  build links every release, as before.
- A release the build leaves out is refused with `UnsupportedSchema`
  instead of panicking; so is the IFC4 baseline of a model with no
  header in a build without IFC4. A build without default features
  therefore has to name the releases it reads.

Under 0.x, a minor release.

## [0.4.0] - 2026-09-29

### Changed (breaking)

- `MaterialView::profile_set_usages()` also yields
  `IfcMaterialProfileSetUsageTapering`, the schema subtype of
  `IfcMaterialProfileSetUsage` in IFC4 and IFC4X3, in entity-id order, and
  `MaterialProfileSetUsage::try_new` / `try_from_view` accept it (#136). A
  caller that iterated both `profile_set_usages()` and
  `tapering_profile_set_usages()` sees each tapering usage twice; iterate
  `profile_set_usages()` alone and branch on the new
  `MaterialProfileSetUsage::tapering()`, which returns the tapering
  projection (`end_profile_set_id`, `cardinal_end_point`) or `None`.
- The authoring drafts `MaterialDraft`, `LayerDraft`, `LayerSetDraft`,
  `MaterialAssignmentDraft`, `ConstituentDraft` and `ProfileDraft` are
  `#[non_exhaustive]`: build them with `MaterialDraft::new(name)`,
  `LayerDraft::new(thickness)`, `LayerSetDraft::new(layers)`,
  `MaterialAssignmentDraft::new(global_id, related_objects,
  relating_material)`, `ConstituentDraft::new(material)` or
  `ProfileDraft::new(profile)` and a setter named after each optional field
  (`LayerDraft::new(0.2).material(brick).priority(80)`). Fields stay public.
- `ResolvedAssignment` is `#[non_exhaustive]`.

### Changed

- Depends on `ifc-schema` with its default features named explicitly
  (every bundled release), now that the workspace dependency turns them
  off for the facade's per-release features (#112).
- `UnsupportedSchema` reads "a release this crate has no verified layout
  for" instead of "no bundled schema table".
- A model whose header declares `IFC4X1` or `IFC4X2` is refused with the
  existing unsupported-schema error. `ifc-schema` now bundles both
  releases, but no layout here is verified against them, so they are
  never read as IFC4 or IFC4X3.

## [0.3.0] - 2026-09-27

### Changed (breaking)

- Views and authoring bind to the release the model's header declares
  (#77). Every slot position comes from that release's bundled
  `ifc-schema` table (IFC2X3 TC1, IFC4 ADD2 TC1 or IFC4X3 ADD2) instead of
  IFC4 constants, so an IFC2X3 model is no longer read with IFC4 slots.
  Behaviour for an IFC4 model, and for an in-memory model whose header
  declares no schema (bound to IFC4 as before), is unchanged, except where
  listed below. Breaking, because the same call now answers differently for
  IFC2X3 and IFC4X3 models:
  - an accessor for an attribute the release does not declare returns
    `MaterialError::NotInSchema` instead of `Ok(None)`. For IFC2X3:
    `Material::{description, category}`,
    `MaterialLayer::{name, description, category, priority}`,
    `MaterialLayerSet::description` and
    `MaterialLayerSetUsage::reference_extent`. A typed absence rather than
    `None`, because `None` claims the file left the value unset;
  - a record the release cannot instantiate -- an
    `IfcMaterialConstituent(Set)`, `IfcMaterialProfile*`,
    `IfcMaterialLayerWithOffsets` or `IfcMaterialRelationship` in an IFC2X3
    model, or IFC2X3's abstract `IfcMaterialProperties` -- is refused with
    `MaterialError::EntityNotInSchema` by its accessors,
    `resolve_material_select` and `assigned_material`;
  - an IFC2X3 `IfcMaterialLayer.LayerThickness` of zero is invalid
    (`IfcPositiveLengthMeasure`; IFC4 relaxed it to
    `IfcNonNegativeLengthMeasure`);
  - the `IfcRelDefinesByType` fallback admits the concrete `IfcTypeObject`
    subtypes of the model's release, so IFC4X3 no longer accepts the
    `IfcDoorStyle`/`IfcWindowStyle` it removed. The generated IFC4 list is
    gone;
  - a header declaring several schemas fails every read and write with
    `MaterialError::MultipleSchemas`, and one declaring an unknown schema
    with `MaterialError::UnsupportedSchema`.
- `create_material` takes the `&Model` it writes into and returns
  `MaterialResult<EntityId>`, like every other authoring function: without
  the model it cannot know the release, and IFC2X3 `IfcMaterial` has no
  `Description` or `Category` slot to write.
- Authoring writes the release's layout: IFC2X3 gets the short
  `IfcMaterial`, `IfcMaterialLayer`, `IfcMaterialLayerSet` and
  `IfcMaterialLayerSetUsage` records. A draft value the release cannot hold
  (an IFC2X3 layer name, category or priority, a layer set description, a
  usage reference extent, a material description or category) is refused
  with `MaterialError::AuthoringNotInSchema` rather than dropped; an entity it
  lacks is refused with `MaterialError::EntityNotInSchema`; and a required
  attribute left unset -- the IFC2X3 `IfcRelAssociatesMaterial.OwnerHistory`
  -- with `MaterialError::AuthoringRequired`, so `associate_material` refuses
  an IFC2X3 model. Nothing is staged on refusal.
- IFC4X3 is read against its own table. Its material entities keep the IFC4
  layouts; the one rename, `IfcMaterialRelationship.Expression` to
  `MaterialExpression` at the same position, is resolved by name.
- `ifc-schema` is now a production dependency.

### Fixed

- `associate_material`, `create_material_properties` and layer-set members
  accept exactly what the release's schema accepts: `RelatingMaterial` any
  instantiable `IfcMaterialSelect` member (an `IfcMaterialLayer` too; IFC2X3
  has no constituent or profile sets), `Material` any
  `IfcMaterialDefinition`, and no `IfcMaterialLayerWithOffsets` in an IFC2X3
  set.

### Added

- `material_schema(model)`, `MaterialView::schema()` and a `schema()`
  accessor on every projection report the bound release; `SchemaVersion` is
  re-exported.
- `try_from_view(view, id)` on every projection looks a record up and binds
  it to the model's release. `try_new` has no header and keeps reading IFC4.
- `associate_material_with_owner_history` takes a caller-supplied
  `IfcOwnerHistory`, which IFC2X3 requires; none is ever invented.
- `MaterialError::{MultipleSchemas, UnsupportedSchema, NotInSchema,
  EntityNotInSchema, AuthoringNotInSchema, AuthoringRequired}`.

- `MaterialView::constituent_fraction_diagnostic`: an opt-in policy check
  that an `IfcMaterialConstituentSet`'s fractions describe one whole
  (#103). It returns a `ConstituentFractionDiagnostic` when every
  constituent states a fraction but the sum is further from 1 than the
  caller's tolerance (`SumNotOne`), or when stated and missing fractions
  are mixed (`PartiallyStated`). IFC4 declares no WHERE rule on the sum,
  so this is never a decode error and never normalises: the accessors
  keep returning the authored fractions.

## [0.2.0] - 2026-09-22

First release under per-crate versioning. See the
[repository changelog](../../CHANGELOG.md) for the family-wide history
that produced this version.

[Unreleased]: https://github.com/openbimrs/ifc/compare/ifc-material-v0.6.5...HEAD
[0.6.5]: https://github.com/openbimrs/ifc/releases/tag/ifc-material-v0.6.5
[0.6.4]: https://github.com/openbimrs/ifc/releases/tag/ifc-material-v0.6.4
[0.6.3]: https://github.com/openbimrs/ifc/releases/tag/ifc-material-v0.6.3
[0.6.2]: https://github.com/openbimrs/ifc/releases/tag/ifc-material-v0.6.2
[0.6.1]: https://github.com/openbimrs/ifc/releases/tag/ifc-material-v0.6.1
[0.6.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-material-v0.6.0
[0.5.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-material-v0.5.0
[0.4.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-material-v0.4.0
[0.3.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-material-v0.3.0
[0.2.0]: https://github.com/openbimrs/ifc/releases/tag/v0.2.0
