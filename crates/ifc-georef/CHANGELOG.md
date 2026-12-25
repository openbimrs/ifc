# Changelog -- ifc-georef

All notable changes to the `ifc-georef` crate are documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this crate follows Semantic Versioning independently of its siblings:
a release here does not imply a release of any other crate in the family.

Changes up to and including 0.2.0 are recorded family-wide in the
[repository changelog](../../CHANGELOG.md); that file is the archive for
everything released before per-crate changelogs began.

## [Unreleased]

## [0.8.4] - 2026-12-25

### Added (#724)

- `reproject::SpatialReprojector`: points with heights between geocentric coordinates (EPSG:4978), ellipsoidal heights and a national height system, by a GTX geoid grid the caller passes as bytes (`GeoidGrid`). Each answer lists its methods and the sum of their stated accuracies. No grid is shipped.

Semver: minor (additive).

### Added (#723)

- `reproject::Reprojector`: points between ETRS89 / UTM 32N and 33N (EPSG:25832, 25833) and DHDN Gauß-Krüger zones 2 to 5 (EPSG:31466 to 31469). Between the datums by an NTv2 grid the caller passes as bytes (`Ntv2Grid`) or, asked for explicitly, a seven-parameter `Helmert` shift. Each answer states its method and accuracy. No grid is shipped.

Semver: minor (additive).

### Added (#722)

- `ProjectToMap::project_point` carries a map point back into project metres: the inverse of `map_point`, with the rotation, `Scale`, unit factors and the IFC4X3 per-axis factors undone. Refused with `GeorefError::NonFiniteCoordinate` and `GeorefError::SingularOperation`.

Semver: patch (additive on `#[non_exhaustive]` types).

## [0.8.3] - 2026-11-09

### Added (#690)

- `GeorefError::RecordDamaged`, the refusal for a CRS, coordinate-operation
  or IFC2X3 property-set record the reader reported. `UnitRecordDamaged`
  stays for unit records; `RecordsIncomplete` covers diagnostics that may
  hide any record georeferencing reads, units included.

### Fixed (#690)

- `resolve_project_to_map`, `resolve_project_to_map_in`,
  `resolve_geographic_offset_in` and `resolve_property_set_georeferencing`
  check, against `ifc_model::RecordDamage`, every record they read besides
  units, and refuse a reported one with `RecordDamaged` naming it. Each
  record is checked before it is read or filtered on, so a damaged copy
  cannot steer the choice: the operation (before its type and coordinates),
  its source, every operation scanned for `HasCoordinateOperation`, the CRS,
  every `IfcWellKnownText` scanned, and in IFC2X3 every
  `IfcRelDefinesByProperties` scanned, its property set, each related host
  and each `IfcPropertySingleValue`. One `Damage` is built per entry point.
- A skip naming a held id elsewhere is refused as `RecordsIncomplete`, and
  so is an empty IFC2X3 host list when a record was skipped and an
  `ePSet_MapConversion` or `ePSet_ProjectedCRS` set is present.
- The facade's presence gate before the property-set entry point is #695.
  Semver: patch.

### Added (#686)

- `GeorefError::UnitRecordDamaged` and `GeorefError::RecordsIncomplete`, the
  refusals for a unit record the reader reported and for diagnostics that
  may hide a record georeferencing reads.

### Fixed (#686)

- The CRS unit resolver reads `Model::diagnostics()` through
  `ifc_model::RecordDamage`, so the public entry points that resolve a CRS
  unit refuse a damaged lenient model instead of using whichever unit record
  the reader kept: `resolve_project_to_map(_in)`, the projected and
  geographic CRS readers (including their angle and height units) and
  `resolve_property_set_georeferencing`. A reported unit record (a duplicate
  id, or a skip with that id) is refused by name; an unclassified
  diagnostic, a skip or duplicate without an id, or a skip naming a held id
  is refused as incomplete. The CRS, operation and property-set records
  themselves are covered by #690. Semver: patch.

## [0.8.2] - 2026-10-28

### Changed

- Copyright holder in NOTICE and licence texts is rheonda.

## [0.8.1] - 2026-10-28

### Changed

- Licence: `AGPL-3.0-or-later OR LicenseRef-Commercial` (was `AGPL-3.0-or-later`); a commercial licence is available from the copyright holder. See LICENSING.md.

Semver: patch.

## [0.8.0] - 2026-10-27

## [0.7.0] - 2026-10-13

### Added

- IFC2X3 georeferencing through the `ePSet_MapConversion` and
  `ePSet_ProjectedCRS` property sets (#451):
  `resolve_property_set_georeferencing` resolves them into the same
  `ProjectToMap` as IFC4's `IfcMapConversion` and `IfcProjectedCRS`, with
  the project and map length units resolved, and
  `has_property_set_georeferencing` tests for them cheaply. The source is
  the buildingSMART Australasia "User Guide for Geo-referencing in IFC"
  v2.0 (2020), §5.1 Tables 2 to 4: the property names and measure types,
  and the sets on `IfcProject`. Where the guide is silent the reader
  follows established practice, documented as such: set names match
  ignoring case (`ePSet_`, `ePset_`, `EPset_`), `IfcSite` is a legacy host
  read only when the project carries no set, and an optional `MapUnit`
  text names an SI length unit. Precedence: the declared release decides,
  IFC2X3 through the sets and IFC4/IFC4X3 through the entities, never
  merged.
- `OperationSource::PropertySet` (the host object), and the
  `MAP_CONVERSION_PSET` and `PROJECTED_CRS_PSET` names.
- Typed refusals for a malformed or incomplete set:
  `GeorefError::IncompletePropertySets` (one set of the pair, never joined
  across hosts), `AmbiguousPropertySets` (two sets of one name on a host),
  `MissingProperty` (a required property without a value) and
  `InvalidProperty` (not a single value of the guide's type, not finite,
  or a length whose own unit is not the map unit). A repeated property
  name is `RuleViolation` `WR32`.
- Fixtures `test/fixtures/synthetic-georef/` from
  `tools/gen_georef_fixtures.py`: an IFC2X3 file checked against its IFC4
  twin, the site fallback, and refusal cases.

Semver: minor. Additions only; the new enum variants are on
`#[non_exhaustive]` enums.

## [0.6.0] - 2026-10-03

### Changed (breaking)

- Release features `ifc2x3`, `ifc4`, `ifc4x1`, `ifc4x2` and `ifc4x3`, all
  default, forward to `ifc-schema`, which this crate now depends on without
  its default features (#306). Each links one release's table, so a
  single-release build carries only that table: an IFC4-only browser
  module with georeferencing (and the property sets it needs) shrinks from 1,583,507 to 990,688 bytes. The default
  build links every release, as before.
- `GeorefView::for_model` refuses an IFC4 or IFC4X3 file whose table the
  build leaves out with `GeorefError::UnsupportedSchema`. The semantic
  column (`--no-default-features`) therefore names its releases too, e.g.
  `--no-default-features --features ifc4,ifc4x3`.

Under 0.x, a minor release.

## [0.5.1] - 2026-10-03

### Added

- `ProjectToMap::declared_map_unit()`: the target `IfcProjectedCRS.MapUnit`
  exactly as authored, `None` when the file leaves it unset, next to the
  resolved `ProjectToMap::map_unit`, which keeps the project length unit
  as the default for an omitted `MapUnit` and is what the transform uses.
  A CRS stating the project's unit is now distinguishable from one stating
  none, under IFC4 and IFC4X3, with or without the `transform` feature
  (#296).

### Changed

- Documented that `ProjectedCrs::map_unit` is the declared `MapUnit`
  (`None` when unset), never filled in with the project default (#296).

## [0.5.0] - 2026-10-02

### Added

- `site_reference` reads `IfcSite.RefLatitude`, `RefLongitude` and
  `RefElevation` (metres, through the project length scale) under IFC2X3,
  IFC4 and IFC4X3 into `SiteReference`; compound angles are validated
  against the declared release's own WHERE rules and the WGS84 range, and
  convert to decimal degrees via `CompoundPlaneAngle` (#242).
- `relate_site_elevation` compares `RefElevation` with the map height of
  the site origin (`OrthogonalHeight` plus the scaled site-origin height)
  and returns `SiteElevationCheck`: a disagreement beyond the tolerance
  (`SITE_ELEVATION_TOLERANCE_M`, 1 cm suggested) is a reported finding
  carrying both values and the target CRS's `VerticalDatum`, never a
  silent pick (#242).
- `GeorefError::InvalidCompoundAngle` and `GeorefError::InvalidParameter`
  (#242).
- IFC4X3 `IfcRigidOperation` with `IfcLengthMeasure` coordinates resolves
  to a translation through `resolve_project_to_map(_in)`: the offsets and
  `Height` are in the target `MapUnit`, and the linear part is the identity
  in metres (#241). `WHERE SameCoordinateType` is checked; an untyped REAL,
  mixed or non-length/non-angle coordinates are refused with
  `GeorefError::RuleViolation { rule: "SameCoordinateType" }`, and a
  length operation onto a non-projected target with `WrongType`.
- `resolve_geographic_offset_in` and `GeographicOffset`: an IFC4X3
  plane-angle `IfcRigidOperation` read as authored onto its
  `IfcGeographicCRS` (#241). The project-to-map resolver refuses that form
  with the new `GeorefError::CoordinateMeasureMismatch`, since no metre
  transform expresses a latitude/longitude offset.
- `GeographicCrs` and `AngleUnit`: IFC4X3 `IfcGeographicCRS` with
  `PrimeMeridian`, `AngleUnit` (`PLANEANGLEUNIT`) and `HeightUnit`
  (`LENGTHUNIT`); an absent unit stays `None` (#241).
- `create_angular_rigid_operation`, writing `IFCPLANEANGLEMEASURE(..)`
  coordinates (#241).
- `OperationSource`, `resolve_operation_source` and
  `coordinate_operation_for`: the operation's `SourceCRS` validated as an
  `IfcCoordinateReferenceSystemSelect` member of the pinned release, and
  the `HasCoordinateOperation` inverse read from a context or CRS (#101).
- `ProjectToMap.source`, `.operation` and `.kind` (`OperationKind`).
- A default `transform` feature carrying the `axiolid-core` dependency
  (#268). With `default-features = false` the crate links no geometry
  crate and still resolves CRS metadata and units, every map-conversion
  and rigid-operation parameter, true and grid north, operation sources
  and the site reference. `tests/kernel_free_build.rs` asserts the
  resolved dependency graph, and the gate builds, tests, lints and
  documents the column.
- `ProjectToMap.eastings`, `.northings` and `.orthogonal_height`, as
  authored in `map_unit` (a rigid operation's `FirstCoordinate`,
  `SecondCoordinate` and `Height`, `0.0` when unstated), and the
  plain-number operation: `ProjectToMap::map_point` (project metres to map
  metres, bit-identical to `transform.transform_point3`),
  `ProjectToMap::linear_part` and `ProjectToMap::translation` (#268).

### Changed

- `ProjectToMap.transform` and `compose_project_frame` exist only with the
  `transform` feature, which is on by default, so a default build is
  source-compatible (#268). `relate_site_elevation` computes through
  `ProjectToMap::map_point` and is available in both columns, with the
  same results.
- `IfcMapConversionScaled` resolves instead of being refused with
  `UnsupportedOperation`: `FactorX/Y/Z` scale the source axes before the
  rotation, and a non-positive factor is refused with `InvalidAttribute`
  (#241). `grid_north_direction` accounts for unequal `FactorX`/`FactorY`.
- `create_rigid_operation` writes its coordinates as
  `IFCLENGTHMEASURE(..)` instead of bare REALs, which cannot satisfy
  `SameCoordinateType` (#241).
- Every resolved operation now validates its `SourceCRS` (#101): a
  dangling reference is `MissingEntity`, a wrong type `WrongType`, a
  sub-context `RuleViolation { rule: "NoCoordOperation" }`, and a source
  named by more than one operation `RuleViolation` on the
  `HasCoordinateOperation : SET [0:1]` inverse. Files that resolved with
  such a source before are now refused.
- `resolve_project_to_map` pins the header's release when it names IFC4 or
  IFC4X3, so IFC4X3-only entities in an IFC4 file are refused as
  undeclared by both entry points. A non-coordinate-operation id is
  `WrongType { expected: "IFCCOORDINATEOPERATION" }` (was
  `"IFCMAPCONVERSION"`).
- `create_map_conversion` and `create_map_conversion_scaled` refuse a
  negative `Scale`, and `create_map_conversion_scaled` a negative
  `FactorX`/`FactorY`/`FactorZ`, with `AuthoringInvalid` naming the
  attribute and nothing staged (#254). Zero and non-finite values were
  already refused. The reader refuses all of these (`InvalidScale`,
  `InvalidAttribute`), so a caller that passed one got a record this
  crate could not read back; such calls now fail at authoring time.

## [0.4.0] - 2026-09-29

### Added

- `ProjectedCrs.well_known_text`: the OGC WKT literal of the one IFC4X3
  `IfcWellKnownText` defining the CRS, verbatim (#142).
- `GeorefError::RuleViolation { entity, rule }` for a schema WHERE rule or
  inverse cardinality a record breaks.

### Changed (breaking)

- `ProjectedCrs.name` is `Option<String>` (#142). IFC4X3 declares
  `IfcCoordinateReferenceSystem.Name : OPTIONAL IfcLabel` with
  `WHERE NameOrWKT : (HIINDEX(WellKnownText) = 1) OR EXISTS(Name)`: under an
  IFC4X3 header an unnamed CRS defined by exactly one `IfcWellKnownText` now
  reads, one with neither is refused with the new
  `GeorefError::RuleViolation { rule: "NameOrWKT" }`, and two definitions
  for one CRS (the inverse is `SET [0:1]`) are refused too. IFC4, or a
  missing or ambiguous header, keeps requiring the name
  (`MissingAttribute`), so `name` is always `Some` there. Migrate with
  `crs.name.as_deref()`.
- The authoring drafts `ProjectedCrsDraft`, `GeographicCrsDraft` and
  `MapConversionDraft` are `#[non_exhaustive]`: build them with
  `ProjectedCrsDraft::new(name)`, `GeographicCrsDraft::new()` or
  `MapConversionDraft::new(source_crs, target_crs, eastings, northings,
  orthogonal_height)` and a setter named after each optional field
  (`.map_unit(unit)`, `.x_axis((abscissa, ordinate))`, `.scale(s)`). Fields
  stay public.
- The read-side `ProjectToMap` and `ProjectedCrs` are `#[non_exhaustive]`;
  they can no longer be built with a struct literal outside the crate.

### Changed

- Depends on `ifc-schema` with its default features named explicitly
  (every bundled release), now that the workspace dependency turns them
  off for the facade's per-release features (#112).
- A model whose header declares `IFC4X1` or `IFC4X2` is refused with the
  existing unsupported-schema error. `ifc-schema` now bundles both
  releases, but no layout here is verified against them, so they are
  never read as IFC4 or IFC4X3.

## [0.3.0] - 2026-09-23

### Changed

- **Breaking:** requires Axiolid 0.3. `ProjectToMap::transform` is an
  `axiolid_core::Transform3`, so the major Axiolid version is part of this
  crate's public API. No code change.

## [0.2.0] - 2026-09-22

First release under per-crate versioning. See the
[repository changelog](../../CHANGELOG.md) for the family-wide history
that produced this version.

[Unreleased]: https://github.com/openbimrs/ifc/compare/ifc-georef-v0.8.4...HEAD
[0.8.4]: https://github.com/openbimrs/ifc/releases/tag/ifc-georef-v0.8.4
[0.8.3]: https://github.com/openbimrs/ifc/releases/tag/ifc-georef-v0.8.3
[0.8.2]: https://github.com/openbimrs/ifc/releases/tag/ifc-georef-v0.8.2
[0.8.1]: https://github.com/openbimrs/ifc/releases/tag/ifc-georef-v0.8.1
[0.8.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-georef-v0.8.0
[0.7.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-georef-v0.7.0
[0.6.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-georef-v0.6.0
[0.5.1]: https://github.com/openbimrs/ifc/releases/tag/ifc-georef-v0.5.1
[0.5.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-georef-v0.5.0
[0.4.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-georef-v0.4.0
[0.3.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-georef-v0.3.0
[0.2.0]: https://github.com/openbimrs/ifc/releases/tag/v0.2.0
