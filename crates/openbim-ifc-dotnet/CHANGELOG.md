# Changelog -- openbim-ifc-dotnet

All notable changes to the `openbim-ifc-dotnet` crate, which ships as the
`OpenBim.Ifc` NuGet package, are documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this crate follows Semantic Versioning independently of its siblings:
a release here does not imply a release of any other crate in the family.

## [Unreleased]

## [0.15.0] - 2026-12-25

### Added (#818)

- `IfcModel.ProductSections` with `SectionPlane`: Bodies cut by a plane, for floor plans and cross-sections, as closed outlines with holes per representation item. With the `mesh` feature.

Semver: minor (additive).

### Changed (#743)

- A removal report lists the first 32 users of a kept entity instead of all, and counts them all: `KeptEntity.UserCount`.

Semver: minor (breaking for code that read the users as complete).

## [0.14.1] - 2026-12-25

### Fixed (#812)

- Product meshes and measures: a body with an outline thinner than 1 mm, such as sheet metal, was refused or had a wrong shape without an error.

Semver: patch.

## [0.14.0] - 2026-12-25

### Added (#801)

- `IfcModel.RunTool`: tools that take a whole model by name. They move, extract, merge, split and migrate it, find what is wrong with it, work out costs, and exchange cost tables, work schedules and COBie sheets.

Semver: minor (additive).

### Added (#491)

- `IfcModel.EntityInfo`, `TypeInfo` and `ReferencedEntities`: what the declared release says about an entity or type by name, and every entity one references, directly or through others

Semver: minor (additive).

### Added (#491)

- `IfcModel.Alignments`: alignments with their horizontal, vertical and cant segments and their stationing, in metres and radians

Semver: minor (additive).

### Added (#491)

- `IfcModel.Styles`: presentation layers, styled items and surface, curve, fill and text styles as stated, colours as numbers

Semver: minor (additive).

### Added (#491)

- `IfcModel.StructuralAnalysis`: analysis models, load and result groups, members, supports and joints, and actions and reactions with their loads

Semver: minor (additive).

### Added (#491)

- `IfcModel.Resources` and `Inventories`: every construction resource with its nesting, usage and what it is assigned to, and every inventory with what it lists

Semver: minor (additive).

### Added (#491)

- `IfcModel.Approvals`, `Constraints` and `Controls`: every approval, metric and objective, permit, project order, action request and performance history, with the objects it applies to.

Semver: minor (additive).

### Added (#491)

- `IfcModel.Schedule`, `WorkingDays`, `OffsetWorkingDays` and `CriticalPath`: work plans and schedules, tasks, sequences, calendars and events, the working days of a calendar, and early and late dates with float and the critical path.

- `AuthorOp.RemoveProducts`, `Nest`, `ReorderNesting`, `AddMembers`, `SurveyPoint` and `PlaceProduct`.

- `IfcModel.PatchFrom` and `ApplyPatch`: the change between two copies of a model as bytes, applied to another copy (#708). New code `patch-mismatch` for a copy that is another version.

Semver: minor (additive).

### Added (#700)

- `IfcModel.ProductLayerMeshes`: one mesh per material layer of a wall, slab or plate, gross or net of openings, as ranges of one `LayeredProduct` mesh. Needs a native library built with `mesh`.

Semver: minor (additive).

### Changed (#535)

- Validation checks INVERSE cardinality by default, not only with an EXPRESS schema.

Semver: minor (more findings).

### Added (#457)

- `ProductMeshes(ids, representation, contexts)`: meshes from named representation contexts.

### Added (#470)

- `IfcModel.ProductMeasures(ids, net)` with a native library built with `mesh`: volume, surface area, footprint area and world bounds per product.

### Added (#637, #639, #721)

- `AuthorOp.ReassignClass` and `AuthorOp.RemoveRelationship`.
- `IfcModel.SetProperties(edits, si)`: an overload that reads numbers in SI.

Semver: minor (additive).

## [0.13.0] - 2026-11-09

### Changed (wire format 1.5)

- The geometry graph payload (#367) may be Axiolid's wire format 1.5, written only when a graph holds a ruled surface (axiolid/kernel#402); every other graph keeps its version. The newest version the build advertises (`GEOMETRY_FORMAT_VERSION`) is `"1.5"`. A reader on `axiolid-model` 0.3.17 or older refuses `1.5`.

### Added (#603)

- `SurfaceColour.Source` can be `materialSet`, `SourceEntity` then the set (`IfcMaterialLayerSet`, `IfcMaterialProfileSet`, `IfcMaterialConstituentSet` or `IfcMaterialList`, or a usage of one (`IfcMaterialLayerSetUsage`, `IfcMaterialProfileSetUsage` and its `Tapering`)), and the new last parameter `SourceMaterials` lists the materials of the set that colour the item: every one, or the constituents its shape aspects name (ascending id, distinct); empty for other sources.
- Needs the C library of ABI 0.1.24.

Semver: minor (pre-1.0 breaking: a record parameter is added).

### Changed (#651)

- `representation` accepts `Reference`, the void geometry of an IFC4 Reference View opening.

Semver: patch (additive).

## [0.12.0] - 2026-10-28

### Changed (#585)

- A model without a declared, readable length unit now refuses each
  product's placement or geometry with `invalid-model` instead of placing it
  in metres.

Semver: patch (behaviour fix; no signature changes).

## [0.11.2] - 2026-10-28

### Changed

- Copyright holder in NOTICE and licence texts is rheonda.

## [0.11.1] - 2026-10-28

### Changed

- Licence: `(AGPL-3.0-or-later OR LicenseRef-Commercial) AND CC-BY-ND-4.0` (was `AGPL-3.0-or-later`; the embedded or shipped catalog stays `CC-BY-ND-4.0`); a commercial licence is available from the copyright holder. See LICENSING.md.

Semver: patch.

## [0.11.0] - 2026-10-27

### Added (#465)

- `IfcModel.SetHistoryLimit`, `History`, `Undo`, `Redo` and `ClearHistory`,
  with the records `HistoryState` and `HistoryChange` and the statuses
  `HistoryEmpty` and `HistoryStale` (`history-empty`, `history-stale`).
  History is off until a limit is set; then every mutating method is one
  undo entry.
- Needs the C library of ABI 0.1.23.

Semver: additive: minor.

### Changed (#559)

- `SetProperties`, `SetProperty`, `RemoveProperty`, `SetValue`, `ImportTable`: draw a seed per call for the `GlobalId`s of the sets and
  relationships they create; one the model already holds is refused with
  `invalid-value`.

Semver: patch (signatures unchanged).

### Added (#538, EXPRESS rules)

- `IfcModel.ValidateExpress(express, maxFindings)` validates with the
  EXPRESS rules of the declared release from the `.exp` text the caller
  supplies. `IfcStatus.ExpressMismatch` (36) and `IfcStatus.InvalidExpress`
  (37), codes `express-mismatch` and `invalid-express`.
- `ValidationReport.Indeterminate`: EXPRESS rules that evaluated to UNKNOWN
  (0 from `Validate`).
- `IfcStatus.InverseAttribute` (35) is now recorded as the model's last
  error like the other shared binding errors.
- Needs the C library of ABI 0.1.22.

Semver: additive: minor.

## [0.10.0] - 2026-10-20

### Added (#479, copy and append)

- `IfcModel.CopyProduct(id, offset, placement, openings, fillings,
  container, aggregate, dryRun)` and `IfcModel.Append(source, ids,
  globalIds, reuse, dryRun)`, returning a `CopyReport` (`CopiedEntity`
  records); `GlobalIdMode`, `ReuseKinds`; `AuthorOp.CopyProduct` and
  `AuthorOp.CopyEntity`. Needs the C library with ABI 0.1.21.

Semver: additive: minor.

### Added (#469)

- `Units.Convert(value, from, to)` converts between units named as text
  (an SI unit with its prefix, or a named IFC4 Table 673 unit with exact
  factors); `Units.FormatLength` writes a length as decimal text or feet
  and inches with fractions (`LengthStyle`); `IfcModel.ConvertUnitValue`
  converts between two unit entities of a model.
- `IfcModel.ConvertLengthUnit(target, areaAndVolume, removeReplacedUnits,
  dryRun)` rescales every length, area and volume value to a new project
  length unit as one checked transaction and returns a `LengthUnitReport`
  (`ConvertedValues`, `KeptValues`). Values it cannot carry, and offset
  units (#110), throw `unsupported`. Needs the native library with C ABI
  0.1.18.

Semver: minor.

### Added (#474, tables)

- `IfcModel.ExportTable(query, columns, format, key, null)` returns the
  selected entities as CSV, TSV or XLSX bytes; `IfcModel.ImportTable(data,
  format, key, null, dryRun)` applies a table back by key as one checked
  transaction and returns a `TableImport` record (`Applied`,
  `TableChange`s, `TableRefusal`s). Needs the C library with ABI 0.1.18.

Semver: additive, a minor release while 0.x.

### Changed (#512)

- `ProductCurves` gives the curves of a representation that also holds text or a
  fill area: a dimension `IfcAnnotation` (its lines as `IfcPolyline`s,
  its value as an `IfcTextLiteralWithExtent`) was an `unsupported`
  refusal and now returns its lines. `ProductCurves.Skipped` (`EquatableList<ulong>`), the record's new last
  field, lists each `IfcTextLiteral`, `IfcTextLiteralWithExtent` and
  `IfcAnnotationFillArea` of the representation by entity id: not drawn,
  not a refusal.
  The positional `ProductCurves` record gains that parameter. Needs the C
  library with ABI 0.1.20.

Semver: minor.

## [0.9.1] - 2026-10-18

### Changed (#506, #509)

- `ProductCurves` returns polylines for trimmed, composite, offset and intrinsic
  curves (an `IfcTrimmedCurve` axis, an `IfcCompositeCurve` footprint, an
  IFC4X3 clothoid), which were `unsupported` refusals. A curve the
  reference compiler has no certified polyline for (an implicit curve, an
  offset of an offset) is still `unsupported`, its refusal now naming the
  product rather than the curve. Advanced B-reps whose edges cover part of
  their line, circle or ellipse mesh (#509). No API change.

Semver: patch.

## [0.9.0] - 2026-10-16

### Changed (#515, wire format 1.4)

- The geometry graph payload (#367) may be Axiolid's wire format 1.4
  (`axiolid-model` 0.3.14), a minor version of the format (ADR 0021,
  amended): every `IfcPolygonalBoundedHalfSpace` now lowers to
  `BoundedHalfSpaceAlongZ`, the half space bounded along its `Position`'s
  Z (axiolid/kernel#321), so an oblique clip such as a gable wall's under
  a sloped roof is carried as authored. An envelope carries the lowest
  version its content needs: a payload with such a clip is 1.4 (it was
  1.0), every other is unchanged. A reader on `axiolid-model` 0.3.13 or
  older refuses 1.4.
  `ProductGraph.FormatVersion` is `"1.4"`, the newest version the package
  writes.

Semver: minor, as ADR 0021 states for a minor version of the wire format.

## [0.8.0] - 2026-10-14

### Added (#458, curves and surfaces as output primitives)

Semver: minor (additive).

- `model.ProductCurves(ids, representation = "Plan")`: a `CurvedProduct`
  per product, its `ProductCurves` record (with a `ProductPolyline` per
  curve: `Curve`, `FirstVertex`, `VertexCount`, `Closed`, `ChordBound`,
  `ChordRequested`) and `float[] Positions`. A trimmed, composite, offset
  or intrinsic curve is an `unsupported` refusal (#506).
- `model.ProductMeshes(ids, representation)` meshes a named
  representation, such as `"Surface"`; `ProductMesh.Closure` is `solid`,
  `surface` or `unknown`.
- Requires the C ABI 0.1.17 (`openbim-ifc-capi` with #458).


## [0.7.0] - 2026-10-14

### Added (#462, INVERSE attributes by name)

- `model.AttributeByName(id, "IsDefinedBy")` and every other `INVERSE`
  name: a `Value.List` of `Value.Ref` for a `SET` or `BAG` (`SET [0:1]`
  included), a `Value.Ref` or `Value.Null` for a single-valued inverse.
- `model.InverseAttributeNames(id)` (`InverseAttributeInfo`),
  `model.InverseReferences(id)` (`InverseReference(Id, Index)`) and
  `model.TotalInverses(id)`.
- `IfcStatus.InverseAttribute` (35, `inverse-attribute`) for a write to
  an `INVERSE` name.
- Requires the C ABI 0.1.16 (`openbim-ifc-capi` with #462).

### Added (#481, shape representations)

- `AuthorOp.ShapeRepresentation(context, items, identifier, representationType)`,
  `AuthorOp.AssignRepresentation(representation, to)`,
  `AuthorOp.UnassignRepresentation(representation, from)`,
  `AuthorOp.CopyRepresentation(representation)` and
  `AuthorOp.RemoveRepresentation(representation)` for `IfcModel.Author`.
- `IfcModel.RemoveRepresentation(id, dryRun)`, returning a
  `RemovalReport`.
- Requires the C ABI 0.1.15 (`openbim-ifc-capi` with #481).

### Added (#464, selectors and values by path)

- `model.Select(query)`, `model.Select(query, baseIds)`,
  `model.GetValue(id, path)` (a property set as a `Value.List` of name and
  value pairs) and `model.SetValue(id, path, value)`;
  `IfcModel.SelectorGrammarVersion`.
- `IfcStatus.InvalidSelector` and the code `invalid-selector`, with
  `IfcException.Span`, the byte range an invalid selector refuses.
- Requires the C ABI 0.1.14 (`openbim-ifc-capi` with #464).

Semver: additive, a minor release while 0.x.

### Added (#480, type propagation on assignment)

- `AuthorOp.AssignType(typeObject, objects, ownerHistory,
  mapRepresentations, mappingTarget, materialUsage, layerSetDirection,
  predefinedType, replace)` with the enums `PredefinedTypeMode` and
  `LayerAxis`, and a `replace` parameter on `AuthorOp.Contain` and
  `AuthorOp.Aggregate`. Every new parameter is optional and off by
  default.
- Requires the C ABI 0.1.13 (`openbim-ifc-capi` with #480).

Semver: additive (new optional parameters; source-compatible), a minor
release while 0.x.

## [0.6.0] - 2026-10-13

### Added (#478, cascading delete and purge)

- `model.RemoveProduct(id, rebasePlacements, untypeOccurrences, dryRun)`
  and `model.Purge(classes, includeRoots, includeOwnerHistory, dryRun)`,
  returning a `RemovalReport` (`RemovedEntity`, `KeptEntity`).
- Requires the C ABI 0.1.12 (`openbim-ifc-capi` with #478).

### Deprecated (#478)

- `model.Remove(id)` is `[Obsolete]`: it leaves references dangling. Use
  `RemoveWithRelationships` or `RemoveProduct`. It keeps working; a caller
  building with warnings as errors sees CS0618.

Semver: additive, a minor release while 0.x.

### Added (#450)

- `IfcModel.WriteIfcZip(inner = "step", xsdProfile = null)`, and ifcZIP
  input to `IfcModel.Parse`, recognized by the ZIP signature and read
  within a decompression budget (`parse`, `unsupported` or
  `budget-exceeded` otherwise).

Semver: minor (additive).

### Added (#449)

- `ProductMesh` gains `Colour` (`SurfaceColour`: `Red`, `Green`, `Blue`,
  `Transparency`, `Source` `item`/`layer`/`material`, `SourceEntity`,
  `SurfaceStyle`) and `ColourRefusal` (a `GeometryRefusal`, code
  `ambiguous` or a geometry code) as its last positional parameters, in a
  native library built with `mesh`: the colour of the Body's item style,
  else its presentation layer's, else its material's styled
  representation.

Semver: additive, a minor release while 0.x (a caller that constructs
`ProductMesh` itself passes the two new parameters).

### Added (#463, GlobalIds, types and openings)

- `model.ByGuid(globalId)` (`ulong?`), through an index built on the first
  lookup; a `GlobalId` several entities carry throws `invalid-model`, and
  `model.DuplicateGlobalIds()` lists them (`DuplicateGlobalId`).
- `model.TypeObject(id)`, `OccurrencesOf`, `OpeningsOf`, `FillingsOf` and
  `VoidedElementOf`, in IFC2X3, IFC4 and IFC4X3.
- `IfcModel.NewGuid()` and `IfcModel.NameBasedGuid(params string[])`.
- Requires the C ABI 0.1.10 (`openbim-ifc-capi` with #463).

Semver: additive, a minor release while 0.x.

### Changed

- `IfcModel.Georeferencing()` reads IFC2X3 files through their `ePSet_MapConversion` and
  `ePSet_ProjectedCRS` property sets instead of refusing them as
  `unsupported-schema` (#451); such a record's source kind is
  `property-set`. Through `openbim-ifc-binding-core`.

Semver: minor (ADR 0021).

## [0.5.0] - 2026-10-13

### Changed (#433, wire format 1.3)

- The geometry graph payload (#367) may be Axiolid's wire format 1.3
  (`axiolid-model` 0.3.12), a minor version of the format (ADR 0021,
  amended): an `IfcOffsetCurveByDistances` along an offset whose length is
  a quadrature now lowers, continued to the basis's ends the kernel
  measures. An envelope carries the lowest version its content needs, so
  every other payload is unchanged: 1.0, 1.1 or 1.2. A reader on
  `axiolid-model` 0.3.11 or older refuses 1.3.
  `ProductGraph.FormatVersion` is `"1.3"`, the newest version the package
  writes.

Semver: minor, as ADR 0021 states for a minor version of the wire format.

## [0.4.0] - 2026-10-12

### Changed (#429, wire format 1.2)

- The geometry graph payload (#367) may be Axiolid's wire format 1.2
  (`axiolid-model` 0.3.11), a minor version of the format (ADR 0021,
  amended): a sectioned solid or surface along an offset whose length is a
  quadrature now lowers, its sections carrying seam-snapping windows.
  An envelope carries the lowest version its content needs, so every other
  payload is unchanged: 1.0, or 1.1 when a station carries a window. A
  reader on `axiolid-model` 0.3.10 or older refuses 1.2. `ProductGraph.FormatVersion` is `"1.2"`, the newest version the package writes.

Semver: minor, as ADR 0021 states for a minor version of the wire format.

## [0.3.1] - 2026-10-12

### Fixed (axiolid/kernel#297)

- Window-free payloads are labelled 1.0 again, readable by `axiolid-model`
  0.3.8: built with `axiolid-model` 0.3.10, the geometry graph payload's
  envelope carries the lowest wire format version its content needs, 1.0
  unless a station carries a seam-snapping window, then 1.1. `ProductGraph.FormatVersion` stays `"1.1"`, the newest version the package writes.

Semver: patch.

## [0.3.0] - 2026-10-10

### Changed (#423, wire format 1.1)

- The geometry graph payload (#367) is Axiolid's wire format 1.1
  (`axiolid-model` 0.3.9), a minor version of the format (ADR 0021,
  amended): a station on an offset whose length is a quadrature now lowers
  with a seam-snapping window. An envelope carries the lowest wire version
  its content needs: 1.0, or 1.1 when a station carries a seam-snapping
  window; `axiolid-model` 0.3.9 labels every payload 1.1
  (axiolid/kernel#297), and a reader on `axiolid-model` 0.3.8 or older
  refuses 1.1. `ProductGraph.FormatVersion` is `"1.1"`, the newest version
  the package writes.

Semver: minor, as ADR 0021 states for a minor version of the wire format.

## [0.2.0] - 2026-10-10

### Added (#367, geometry Level 2, ADR 0021)

- `IfcModel.ProductGeometry(ids, encoding)` -> `ProductGraph` per product:
  its `ProductGeometry` record (transform, encoding, payload size,
  refusal) and `byte[] Payload`, Axiolid's geometry graph in its wire
  format 1.0 as UTF-8 JSON (`GeometryEncoding.Json`, also `string Json`)
  or CBOR (`GeometryEncoding.Cbor`); `ProductGraph.Format` and
  `FormatVersion`. Needs a native library built with the C ABI's `graph`
  feature (ABI 0.1.9); the packaged one throws `IfcException` with code
  `feature-disabled`.

Semver: additive, a minor release while 0.x.

## [0.1.3] - 2026-10-08

### Added (#358, #342)

- `IfcModel.PropertySetsMany(ids)`: `ObjectPropertySets` (object, sets,
  `PropertyRefusal`) per id, or per object definition when null, resolved
  in one pass; each exactly what `PropertySets` answers.
- `IfcModel.SetAttributeByNamePlain(id, name, value)`: a plain .NET value
  (`string`, integers, `double`, `bool`, a sequence, `EntityHandle`,
  `null`, or a `Value` written exactly) coerced against the attribute's
  declared type; `IfcStatus.TypeMismatch` (32) and `AmbiguousValue` (33).
  Needs the C ABI 0.1.8.

Semver: additive, a patch release.

## [0.1.2] - 2026-10-08

### Added (#328, geometry, ADR 0021)

- `IfcModel.ProductPlacements(ids)`: `ProductPlacement` records with the
  column-major `Transform`, the selected Body `Representation`
  (`SelectedRepresentation`) and a typed `Refusal` (`GeometryRefusal`)
  per product.
- `IfcModel.ProductMeshes(ids)`: a `MeshedProduct` per product, its
  `ProductMesh` record with `float[] Positions` and `uint[] Indices`;
  needs a native library built with the C ABI's `mesh` feature, and the
  packaged one throws `feature-disabled`. Declarations for the C ABI
  0.1.7 exports.

Semver: additive, a patch release.

## [0.1.1] - 2026-10-04

### Added (#330, schema-checked entity creation)

- `IfcModel.Author(ops)`: `AuthorOp`s built with `AuthorOp.Create`,
  `Edit`, `Remove`, `Project`, `Spatial`, `Product`, `TypeObject`,
  `AssignType`, `Contain`, `Aggregate`, `Placement` and `OwnerHistory`,
  applied as one checked transaction; returns per operation the id it
  produced (null for a removal). `IfcModel.Handle(index)` /
  `HandleBase` name the entity an earlier operation produced.
  `CreateEntity(type, attributes)` and `RemoveWithRelationships(id)` are
  one-operation batches. `IfcStatus.MissingAttribute` (30) and
  `StillReferenced` (31). Needs the C ABI 0.1.6. Additive: a patch
  release.

## [0.1.0] - 2026-10-04

### Added (#327)

- The `OpenBim.Ifc` NuGet package: C# over the versioned C ABI of
  `openbim-ifc-capi` (`openbim_ifc_v0_1_*`, ABI 0.1.5 or later), for
  `net8.0` and `netstandard2.0` (.NET Framework 4.6.2 and later), with the
  native library for `win-x64`, `win-arm64`, `linux-x64`, `linux-arm64`,
  `osx-x64` and `osx-arm64`. Build targets copy the Windows libraries into
  a .NET Framework project's output, and the assembly loads them from next
  to itself.
- `IfcModel`, an `IDisposable` over a `SafeHandle`: `Parse`, `Open`
  (owned or memory-mapped), `ParseIfcXml`, `Write`, `WriteIfcXml`,
  `Count`, `Schema`, `Diagnostics`, `Ids`, `IdsOfType`,
  `IdsOfTypeIncludingSubtypes`, `TypeOf`, `Attributes`, `Attribute`,
  `SetAttribute`, `Add`, `Remove` and `DanglingReferences`.
- Attributes by name (#326): `AttributeNames` (`AttributeInfo` records),
  `AttributeByName` and `SetAttributeByName`, with the codes
  `unknown-attribute` and `derived-attribute`.
- The #244 surface: `ParseOptions` (`Lenient`), the `Header` record, read
  and replaced; `Validate` with a `ValidationReport`; ifcXML in the native
  and XSD layouts; `UnreachableProducts`.
- The #123 domain views as C# records: `PropertySets`, `ResolveUnit`,
  `SpatialTree`, `Classifications`, `Material`, `Systems`, `Cost` and
  `Georeferencing`; and writing property sets as one checked transaction
  (`SetProperties` with `PropertyEdit`s, `SetProperty`, `RemoveProperty`),
  checked against the PSD/QTO catalog the native library embeds.
- `Value`, a closed record hierarchy keeping `$` and `*`, `.U.` and
  `.F.`, integer and real, and typed wrappers distinct; `EquatableList<T>`
  so records compare by value.
- `IfcException`, carrying the stable error `Code` every binding shares and
  the C ABI's `IfcStatus`.
- `IfcLibrary.Version` and `IfcLibrary.LiveModels`.
