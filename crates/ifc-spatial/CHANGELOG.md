# Changelog -- ifc-spatial

All notable changes to the `ifc-spatial` crate are documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this crate follows Semantic Versioning independently of its siblings:
a release here does not imply a release of any other crate in the family.

Changes up to and including 0.2.0 are recorded family-wide in the
[repository changelog](../../CHANGELOG.md); that file is the archive for
everything released before per-crate changelogs began.

## [Unreleased]

## [0.6.3] - 2026-12-25

### Changed (#600)

- `RelationshipIndex::build` uses the reverse index the model keeps, building it on the first call only.

Semver: patch.

## [0.6.2] - 2026-10-28

### Changed

- Copyright holder in NOTICE and licence texts is rheonda.

## [0.6.1] - 2026-10-28

### Changed

- Licence: `AGPL-3.0-or-later OR LicenseRef-Commercial` (was `AGPL-3.0-or-later`); a commercial licence is available from the copyright holder. See LICENSING.md.

Semver: patch.

## [0.6.0] - 2026-10-27

## [0.5.1] - 2026-10-13

### Documentation

- `contain`, `contain_with_owner_history`, `serve_buildings` and
  `serve_buildings_with_owner_history` are documented as the canonical
  writers; the `ifc-systems` duplicates are deprecated (#492).

Semver: patch. Documentation only.

## [0.5.0] - 2026-10-03

### Changed (breaking)

- Release features `ifc2x3`, `ifc4`, `ifc4x1`, `ifc4x2` and `ifc4x3`, all
  default, forward to `ifc-schema`, which this crate now depends on without
  its default features (#306). Each links one release's table, so a
  single-release build carries only that table. The default build links
  every release, as before. Container classification needs IFC2X3, IFC4 or
  IFC4X3: a build naming none of them would classify nothing as a
  container, so it fails to compile with a message naming the features.
  A build without default features therefore has to name a release; under
  0.x, a minor release.
- A file declaring a verified release the build leaves out binds none
  (`SpatialTree::release` is `None`) and is classified against every
  release the build bundles, as an IFC4X1 or IFC4X2 file already was,
  rather than against an empty table that would make every entity an
  element.

### Changed

- The relationship attribute names authoring writes are constants instead
  of IFC4X3 table lookups, so authoring links no table; the unit test pins
  all 29 against the IFC4 and IFC4X3 tables.

## [0.4.0] - 2026-10-03

### Changed (breaking)

- `serve_buildings` takes the `&Model`, binds its declared release and
  checks its targets (#286), as `ifc_systems::serve_buildings` does (#277).
  It accepted any targets: per the EXPRESS sources `RelatingSystem` must be
  an `IfcSystem` and `RelatedBuildings` a `SET [1:?] OF
  IfcSpatialStructureElement` (IFC2X3 TC1) or `OF IfcSpatialElement` (IFC4
  ADD2 TC1, IFC4X3 ADD2). Without the model it could not see either end.
  Like the other release-bound plain writers it refuses IFC2X3, which
  requires `OwnerHistory`, with `AuthoringRequired`; use
  `serve_buildings_with_owner_history` there. IFC4 and IFC4X3 records are
  unchanged, slot for slot.
- **Behaviour change:** `serve_buildings` and
  `serve_buildings_with_owner_history` now refuse, staging nothing, input
  they used to write: a system that is missing (`MissingReference`) or not
  an `IfcSystem` (`WrongReferenceType`), a building that is missing or not
  admitted by the declared release's `RelatedBuildings`
  (`WrongReferenceType`; an `IfcSpatialZone` is admitted in IFC4 and IFC4X3,
  not in IFC2X3), a repeated building (`Invalid`, the attribute is a
  `SET`), and a second relationship for a system that already services
  buildings in the model or on the transaction (`Invalid`;
  `IfcSystem.ServicesBuildings` is `SET [0:1]`). The writers moved to
  `authoring::services`; the public paths are unchanged.

## [0.3.0] - 2026-09-29

### Added

- `SpatialDraft::interior_or_exterior`: the IFC2X3 `IfcSpace.
  InteriorOrExteriorSpace` (`IfcInternalOrExternalEnum`), which that
  release requires, so `create_spatial_element_with_owner_history` can
  author an IFC2X3 space (#214). IFC4 and IFC4X3 do not declare the
  attribute: a value there, or on a container other than a space, is
  refused with `AuthoringNotInSchema`, a token outside IFC2X3's enumeration
  with `AuthoringValueType`, and the plain IFC4/IFC4X3 `create_spatial_element`
  refuses it with `AuthoringNotInSchema` instead of dropping it.
- `create_project_with_owner_history` takes the project's representation
  contexts, so an IFC2X3 `IfcProject`, which requires
  `RepresentationContexts` (and `UnitsInContext`), can be authored (#214).
  Each context must resolve in the model or on the transaction
  (`MissingReference`), be an `IfcRepresentationContext`
  (`WrongReferenceType`), not be an `IfcGeometricRepresentationSubContext`
  (IFC2X3 `WR32`, IFC4 and IFC4X3 `CorrectContext`), and not repeat
  (`Invalid`); an empty slice leaves the attribute `$`, which IFC2X3 refuses
  with `AuthoringRequired`.
- A constructor and builder setters on every draft: `SpatialDraft::new()`,
  `FacilityDraft::new()`, `ExternalSpatialDraft::new()` and
  `ProjectLibraryDraft::new()` start empty; `BoundaryDraft::new(space,
  element, physical_or_virtual, internal_or_external)` takes the four
  attributes the schema requires. Each optional field has a setter of the
  same name taking the unwrapped value (`SpatialDraft::new().name("L1")
  .composition("ELEMENT")`), following `ifc-resource`'s drafts.

### Fixed

- A model whose declared release has no bundled table is refused with
  `UnsupportedSchema` by the release-bound writers instead of panicking.

### Changed (breaking)

- `assign_to_actor`, `assign_to_process`, `connect_with_realizing_elements`
  and `interfere_elements` take the `&Model` and bind its declared release
  (#213). They wrote records with the wrong number of attributes: seven of
  `IfcRelAssignsToActor`'s and `IfcRelAssignsToProcess`'s eight, eight of
  `IfcRelConnectsWithRealizingElements`'s nine, and ten for
  `IfcRelInterferesElements` where IFC4 declares nine. Each record is now
  laid out by attribute name with the release's own arity (the interference
  has ten attributes in IFC4X3). IFC4 records gain a trailing `$` for the
  first three (`ActingRole`, `QuantityInProcess`, `ConnectionType`) and the
  IFC4 interference loses its trailing `$`; IFC4X3 records of the first
  three gain the same trailing `$`, and its interference is unchanged. An
  IFC2X3 model, which requires `OwnerHistory` (and declares no
  `IfcRelInterferesElements`), and a header binding no single verified
  release are refused; use the `*_with_owner_history` variants in IFC2X3.
- `SpatialDraft`, `FacilityDraft`, `BoundaryDraft`, `ExternalSpatialDraft`
  and `ProjectLibraryDraft` are `#[non_exhaustive]`: struct literals and
  `..Default::default()` updates no longer compile outside the crate; build
  them with `new` and the setters. Fields stay public for reading and
  assignment.
- `SpatialDraft` has a new field, `interior_or_exterior`.
- `create_project_with_owner_history(tx, model, global_id, name, units,
  representation_contexts, owner_history)`: the new `representation_contexts:
  &[EntityId]` parameter sits before `owner_history`. Pass `&[]` for the
  previous IFC4/IFC4X3 record.
- `#[non_exhaustive]` on the public read-side and catalogue types a later
  IFC release could extend: `SpaceBoundary`, `BoundaryPhysicality`,
  `BoundaryExposure`, `Relationship`, `RelationshipKind`, `SpatialKind`,
  `SpatialNode`, `BoundaryLevel` and `Facility`. Matches on the enums need
  a wildcard arm outside the crate, and the structs can no longer be built
  by literal there.

### Changed

- Depends on `ifc-schema` with its default features named explicitly
  (every bundled release), now that the workspace dependency turns them
  off for the facade's per-release features (#112).
- The spatial classifier binds no release for an `IFC4X1` or `IFC4X2`
  header (`release()` is `None`) and answers from the verified tables.
- A model whose header declares `IFC4X1` or `IFC4X2` is refused with the
  existing unsupported-schema error. `ifc-schema` now bundles both
  releases, but no layout here is verified against them, so they are
  never read as IFC4 or IFC4X3.

## [0.2.4] - 2026-09-28

### Added

- A `*_with_owner_history` variant of every `IfcRoot` writer (#202):
  `create_spatial_element`, `create_project`, `aggregate`, `contain`,
  `create_external_spatial_element`, `create_project_library`,
  `create_space_boundary`, `connect_path_elements`, `create_facility`, and
  in `authoring` `cover_elements`, `cover_spaces`, `declare`,
  `define_by_object`, `serve_buildings`, `control_flow_element`,
  `assign_to_actor`, `assign_to_product`, `assign_to_process`,
  `assign_to_group_by_factor`, `assign_to_resource`, `connect_elements`,
  `connect_with_realizing_elements`, `interfere_elements`, `void_element`,
  `fill_element`, `project_element`, `adhere_to_element`,
  `position_products` and `associate_profile_def`. Each takes the model
  and a caller-supplied `IfcOwnerHistory` id, which IFC2X3 requires on
  every `IfcRoot`; the id must be in the model or staged on the
  transaction and be an `IfcOwnerHistory`, and none is ever invented. Each
  binds the model's declared release as `ifc-material` (#77),
  `ifc-properties` (#191) and `ifc-classification` (#194) do (no
  `FILE_SCHEMA` binds IFC4) and lays the record out by attribute name
  from that release's table: IFC2X3 `IfcRelCoversSpaces.RelatingSpace` is
  written as `RelatedSpace`, IFC4's name for the same attribute. What the
  release cannot hold is refused: entities it does not declare
  (`IfcRelDeclares`, `IfcRelDefinesByObject`,
  `IfcRelAssignsToGroupByFactor`, `IfcRelInterferesElements`,
  `IfcExternalSpatialElement`, `IfcProjectLibrary` and the 1st- and
  2nd-level space boundaries in IFC2X3; `IfcRelAdheresToElement`,
  `IfcRelPositions`, `IfcRelAssociatesProfileDef` and the facilities
  outside IFC4X3), enumeration tokens outside its table, and attributes it
  requires but the call cannot supply (IFC2X3 `CompositionType`,
  `IfcSpace.InteriorOrExteriorSpace`, `IfcProject.RepresentationContexts`).
  In IFC4 and IFC4X3 each variant writes the plain writer's record with
  the reference in slot 1.
- `SpatialAuthoringError::MultipleSchemas`, `UnsupportedSchema`,
  `EntityNotInSchema`, `AuthoringNotInSchema`, `AuthoringValueType`,
  `AuthoringRequired`, `MissingReference` and `WrongReferenceType`, and
  `FacilityError::Authoring` wrapping them (#202). Both enums are
  `#[non_exhaustive]`, so this is not breaking.

### Changed

- `create_space_boundary` binds the model's declared release and lays its
  record out by attribute name (#202). It wrote the IFC4 layout with
  `OwnerHistory` `$` into every model, and IFC2X3 requires the owner
  history. **Behaviour change for IFC2X3 callers:** it now refuses an
  IFC2X3 model with `SpatialAuthoringError::AuthoringRequired { attribute:
  "OwnerHistory", .. }` and stages nothing; use
  `create_space_boundary_with_owner_history`. It also refuses a header
  declaring several schemas (`MultipleSchemas`) or one without a bundled
  table (`UnsupportedSchema`), an IFC2X3 1st- or 2nd-level boundary
  (`EntityNotInSchema`) and a token the release does not declare, such as
  IFC2X3 `EXTERNAL_EARTH` (`AuthoringValueType`). IFC4 and IFC4X3 records
  are unchanged, slot for slot.

### Documented

- The writers that take no model cannot see the release: they write the
  IFC4/IFC4X3 layout with `OwnerHistory` `$` and are documented as
  IFC4/IFC4X3 only, pointing to their `*_with_owner_history` variant.
  Their output is unchanged. Four of them disagree with the release's
  arity, which the tests pin and the variants do not repeat:
  `assign_to_actor` and `assign_to_process` write seven of eight
  attributes, `connect_with_realizing_elements` eight of nine, and
  `interfere_elements` ten where IFC4 declares nine.

## [0.2.3] - 2026-09-28

### Added

- `SpatialTree::referenced_elements(container)` and
  `SpatialTree::referencing_structures(element)` (#121): the elements an
  `IfcRelReferencedInSpatialStructure` references in a container, and the
  containers referencing an element, in file order and each once, in
  IFC2X3, IFC4 and IFC4X3. They are kept apart from containment:
  `elements_of` and `container_of` are unchanged, and a referenced element
  is never a second home or a `ContainedTwice` anomaly. A reference naming
  an absent entity is reported by `dangling()`.
- `SpatialAnomaly::ContainedInNonContainer` and
  `SpatialAnomaly::ReferencedInNonContainer` (#121): an
  `IfcRelContainedInSpatialStructure` or `IfcRelReferencedInSpatialStructure`
  whose `RelatingStructure` is not a spatial container of the release is
  reported with the relationship and the structure, where containment used
  to drop it silently.
- `SpatialKind::classify_in(type_name, release)`, `SpatialTree::release()`
  and a re-export of `ifc_schema::SchemaVersion`.

### Changed

- Spatial containers are classified from the release the file's
  `FILE_SCHEMA` declares (#121): an entity is a container when that
  release's bundled table makes it an `IfcSpatialElement` (IFC2X3:
  `IfcSpatialStructureElement`), or it is the `IfcProject`. `ifc-schema` is
  therefore a normal dependency. The IFC4X3 facilities and facility parts
  (`IfcFacility`, `IfcBridge`, `IfcRoad`, `IfcRailway`,
  `IfcMarineFacility`, `IfcBridgePart`, `IfcRoadPart`, `IfcRailwayPart`,
  `IfcMarinePart`, `IfcFacilityPartCommon`) and `IfcExternalSpatialElement`
  were classified as elements by the old name patterns, so containment into
  them was dropped; they are now `OtherContainer`, as that variant's
  documentation promised. `SpatialKind` gains no variant, so this stays
  additive. A file with no single bundled release is classified as any
  bundled release would, and `release()` returns `None`.
- `SpatialKind::classify` answers from the bundled tables instead of name
  patterns: a name no release declares as a spatial element (such as a
  vendor `IFCSPATIALFOO`) is an `Element`.

### Fixed

- Only `IfcRelAggregates` and `IfcRelContainedInSpatialStructure` build the
  tree (#121). Another relationship family whose relating end is a
  container placed its targets as contained elements: an `IfcRelDeclares`
  put the project's declared types into the project, and an
  `IfcRelCoversSpaces` put a space's coverings into the space. Their absent
  targets are still reported by `dangling()`.

## [0.2.2] - 2026-09-27

### Added

- `SpaceBoundary::connection_geometry(&Model)` and
  `ConnectionGeometryAnomaly` (#156). The accessor returns the
  `ConnectionGeometry` reference (slot 6) of `IfcRelSpaceBoundary`,
  `IfcRelSpaceBoundary1stLevel` and `IfcRelSpaceBoundary2ndLevel`, in
  IFC2x3, IFC4 and IFC4X3. Its coordinates are in the relating space's
  object placement. `$` or a missing slot is `Ok(None)`. A dangling
  reference, a reference to something that is not a concrete
  `IfcConnectionGeometry` subtype, a value that is not a reference, and a
  boundary absent from the model are each an `Err` naming the boundary
  and, where there is one, the target. The accessor is a method rather
  than a new field so that `SpaceBoundary`, which has only public fields,
  keeps its struct-literal construction and this change stays additive.

## [0.2.1] - 2026-09-26

### Added

- `SpatialTree::anomalies()` and `SpatialAnomaly` (#54). An element placed
  by two `IfcRelContainedInSpatialStructure`s is reported as
  `ContainedTwice`, and a container aggregated by two parents as
  `AggregatedTwice`. Each names the element or child, the kept and rejected
  parent, and the rejected relationship. The first relationship applied
  still wins. Restating the same parent is not reported.

### Changed

- For invalid files only: the rejected container no longer lists a doubly
  contained element in `SpatialNode::elements` / `elements_of`. Before, the
  element appeared in both containers while `container_of` returned only the
  first, so the two views disagreed. Valid files are unaffected.

## [0.2.0] - 2026-09-22

First release under per-crate versioning. See the
[repository changelog](../../CHANGELOG.md) for the family-wide history
that produced this version.

[Unreleased]: https://github.com/openbimrs/ifc/compare/ifc-spatial-v0.6.3...HEAD
[0.6.3]: https://github.com/openbimrs/ifc/releases/tag/ifc-spatial-v0.6.3
[0.6.2]: https://github.com/openbimrs/ifc/releases/tag/ifc-spatial-v0.6.2
[0.6.1]: https://github.com/openbimrs/ifc/releases/tag/ifc-spatial-v0.6.1
[0.6.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-spatial-v0.6.0
[0.5.1]: https://github.com/openbimrs/ifc/releases/tag/ifc-spatial-v0.5.1
[0.5.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-spatial-v0.5.0
[0.4.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-spatial-v0.4.0
[0.3.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-spatial-v0.3.0
[0.2.4]: https://github.com/openbimrs/ifc/releases/tag/ifc-spatial-v0.2.4
[0.2.3]: https://github.com/openbimrs/ifc/releases/tag/ifc-spatial-v0.2.3
[0.2.2]: https://github.com/openbimrs/ifc/releases/tag/ifc-spatial-v0.2.2
[0.2.1]: https://github.com/openbimrs/ifc/releases/tag/ifc-spatial-v0.2.1
[0.2.0]: https://github.com/openbimrs/ifc/releases/tag/v0.2.0
