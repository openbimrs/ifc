# Changelog -- openbim-ifc-wasm

All notable changes to the `openbim-ifc-wasm` crate are documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this crate follows Semantic Versioning independently of its siblings:
a release here does not imply a release of any other crate in the family.

## [Unreleased]

## [0.18.0] - 2026-12-25

### Added (#818)

- `IfcModel.productSections`: Bodies cut by a plane, for floor plans and cross-sections, as closed outlines with holes per representation item. With the `mesh` feature.

Semver: minor (additive).

### Changed (#743)

- A removal report lists the first 32 users of a kept entity instead of all, and counts them all: `KeptEntity.userCount`.

Semver: minor (breaking for code that read the users as complete).

## [0.17.1] - 2026-12-25

### Fixed (#812)

- Product meshes and measures: a body with an outline thinner than 1 mm, such as sheet metal, was refused or had a wrong shape without an error.

Semver: patch.

## [0.17.0] - 2026-12-25

### Added (#801)

- `exportTable` and `importTable` with `format: "xlsx"` in the `@openbim/ifc/mesh` entry.

### Fixed (#801)

- A build with `sheet-xlsx` crashed when it wrote a workbook.

Semver: minor (additive).

### Added (#801)

- `IfcModel.runTool` and `runToolWith`, in the `@openbim/ifc/mesh` entry: tools that take a whole model by name. They move, extract, merge, split and migrate it, find what is wrong with it, work out costs, and exchange cost tables, work schedules and COBie sheets.

Semver: minor (additive).

### Added (#491)

- `IfcModel.open(path, options?)` reads a file on Node. The browser and bundler builds read no files and throw `unsupported`.

Semver: minor (additive).

### Added (#491)

- `IfcModel.entityInfo`, `typeInfo` and `referencedEntities`: what the declared release says about an entity or type by name, and every entity one references, directly or through others

Semver: minor (additive).

### Added (#491)

- `IfcModel.alignments`, feature `alignments`, on by default: alignments with their horizontal, vertical and cant segments and their stationing, in metres and radians

Semver: minor (additive).

### Added (#491)

- `IfcModel.styles`, feature `styles`, on by default: presentation layers, styled items and surface, curve, fill and text styles as stated, colours as numbers

Semver: minor (additive).

### Added (#491)

- `IfcModel.structuralAnalysis`, feature `structural`, on by default: analysis models, load and result groups, members, supports and joints, and actions and reactions with their loads

Semver: minor (additive).

### Added (#491)

- `IfcModel.resources` and `inventories`, feature `resources`, on by default: every construction resource with its nesting, usage and what it is assigned to, and every inventory with what it lists

Semver: minor (additive).

### Added (#491)

- `IfcModel.approvals`, `constraints` and `controls`, feature `governance`, on by default: every approval, metric and objective, permit, project order, action request and performance history, with the objects it applies to.

Semver: minor (additive).

### Added (#491)

- `IfcModel.schedule`, `workingDays`, `offsetWorkingDays` and `criticalPath`, feature `schedule`, on by default: work plans and schedules, tasks, sequences, calendars and events, the working days of a calendar, and early and late dates with float and the critical path.

- `author` operations `removeProducts`, `nest`, `reorderNesting`, `addMembers`, `surveyPoint` and `placeProduct`.

- `IfcModel.patchFrom` and `applyPatch`: the change between two copies of a model as bytes, applied to another copy (#708). New code `patch-mismatch` for a copy that is another version.

Semver: minor (additive).

### Added (#700)

- `IfcModel.productLayerMeshes`: one mesh per material layer of a wall, slab or plate, gross or net of openings, as ranges ready for draw groups. In `@openbim/ifc/mesh`.

Semver: minor (additive).

### Changed (#535)

- Validation checks INVERSE cardinality by default, not only with an EXPRESS schema.

Semver: minor (more findings).

### Added (#457)

- `productMeshes` takes `contexts`, the representation contexts to mesh from.

### Added (#470)

- `productMeasures(ids?, net?)` in `@openbim/ifc/mesh`: volume, surface area, footprint area and world bounds per product. It adds 1.2 MB (0.43 MB gzip) to that entry; the default entry is unchanged.

### Changed (breaking) (#574)

- The package requires Node 20: the seed fresh `GlobalId`s derive from is drawn from `crypto.getRandomValues`, not `Math.random`.

### Added (#637, #639, #721)

- `author` operations `reassignClass` and `removeRelationship`.
- `setProperties(edits, { si: true })` and `setProperty(..., setType, { si: true })` read numbers in SI.

Semver: minor (0.x breaking).

## [0.16.0] - 2026-11-09

### Changed (wire format 1.5)

- The geometry graph payload (#367) may be Axiolid's wire format 1.5, written only when a graph holds a ruled surface (axiolid/kernel#402); every other graph keeps its version. The newest version the build advertises (`GEOMETRY_FORMAT_VERSION`) is `"1.5"`. A reader on `axiolid-model` 0.3.17 or older refuses `1.5`.

### Added (#603)

- `SurfaceColour.source` can be `"materialSet"`: `sourceEntity` is the set (`IfcMaterialLayerSet`, `IfcMaterialProfileSet`, `IfcMaterialConstituentSet` or `IfcMaterialList`, or a usage of one (`IfcMaterialLayerSetUsage`, `IfcMaterialProfileSetUsage` and its `Tapering`)) whose materials all state the colour, and the new `sourceMaterials` lists the materials of the set that colour the item: every one, or the constituents its shape aspects name (ascending id, distinct); empty for other sources.

Semver: minor (pre-1.0 breaking: a record field is added).

### Changed (#651)

- `representation` accepts `"Reference"`, the void geometry of an IFC4 Reference View opening.

Semver: patch (additive).

### Changed (#614)

- A diagnostic string with a position reads "warning at line L, column C
  (bytes a..b): ...".

Semver: patch (Display text changes)

### Fixed (#617)

- The first id handed out after a read is above every declared and
  referenced id, so a new entity never takes the id of a dangling reference
  or a skipped record.

Semver: patch

## [0.15.0] - 2026-10-28

### Changed (#585)

- A model without a declared, readable length unit now refuses each
  product's placement or geometry with `invalid-model` instead of placing it
  in metres.

Semver: patch (behaviour fix; no signature changes).

## [0.14.2] - 2026-10-28

### Changed

- Copyright holder in NOTICE and licence texts is rheonda.

## [0.14.1] - 2026-10-28

### Changed

- Licence: `(AGPL-3.0-or-later OR LicenseRef-Commercial) AND CC-BY-ND-4.0` (was `AGPL-3.0-or-later`; the embedded or shipped catalog stays `CC-BY-ND-4.0`); a commercial licence is available from the copyright holder. See LICENSING.md.

Semver: patch.

## [0.14.0] - 2026-10-27

### Added (#465)

- `IfcModel.setHistoryLimit`, `history`, `undo`, `redo` and `clearHistory`,
  with the `HistoryState` and `HistoryChange` types and the error codes
  `history-empty` and `history-stale`. History is off until a limit is set;
  then every mutating method is one undo entry. `setHistoryLimit` refuses a
  value that is not a whole number of at least 0 with `invalid-value`.

Semver: additive: minor.

### Fixed (#559)

- `setProperties`, `setProperty`, `removeProperty`, `setValue` and
  `importTable` draw their `GlobalId` seed from `Math.random`, as `author`,
  `copyProduct` and `append` do.

Semver: patch (signatures unchanged).

### Fixed (#548)

- `IfcModel.copyProduct` and `IfcModel.append` draw their `GlobalId` seed
  from `Math.random`, as `author` does. The `GlobalId`s a batch derives now
  depend on the seed alone, and the library's own seed has no entropy on
  `wasm32-unknown-unknown` (a counter from 0 per page load), so without this
  the n-th copy of every page load would collide.

### Added (#538, EXPRESS rules)

- `IfcModel.validateExpress(express, maxFindings?)` validates with the
  EXPRESS rules of the declared release from the `.exp` text the caller
  supplies, behind the new `validate-express` cargo feature (default, so
  the npm package carries it). `IfcErrorCode` gains `express-mismatch` and
  `invalid-express`.
- `ValidationReport.indeterminate`; findings gain the severity
  `indeterminate`.

Semver: additive: minor.

### Changed (#537)

- `validate` also reports the `property.undeclared_member` and
  `property.member_type` warnings for the members of a catalog set, when
  the build carries the property catalog.

Semver: no code change; patch when released.

## [0.13.0] - 2026-10-20

### Added (#479, copy and append)

- `IfcModel.copyProduct(id, options?)` and `IfcModel.append(source, ids,
  options?)`, returning a `CopyReport`; the `copyProduct` and `copyEntity`
  batch operations. TypeScript: `CopyProductOptions`, `AppendOptions`,
  `CopyReport`, `CopiedEntity`.

Semver: additive: minor.

### Added (#469, unit conversion)

- `IfcModel.convertUnit(value, from, to)` between units named as text (SI
  with prefix, IFC4 Table 673 names with exact factors), and
  `IfcModel.formatLength(value, unit, { style?, places?, displayUnit?,
  suppressZeroInches? })` (decimal, feet-inches, inches with fractions).
- `model.convertUnitValue(value, from, to)` between two unit entities of the
  model.
- `model.convertLengthUnit(target, { areaAndVolume?, removeReplacedUnits?,
  dryRun? })`: rescales every length, area and volume value to a new
  project length unit as one checked transaction, returning a
  `LengthUnitReport` (`ConvertedValues`, `KeptValues`; `LengthUnitOptions`,
  `LengthFormatOptions` in the declarations). Refusals use the existing
  codes.

### Added (#474, tables)

- `model.exportTable(query, columns, { format, key, null })` returns the
  selected entities as a CSV or TSV `Uint8Array`, one column per value
  path; `model.importTable(bytes, { format, key, null, dryRun })` applies
  a table back by key as one checked transaction and returns a
  `TableImport` (`applied`, `changes`, `refusals`); TypeScript types
  `TableOptions`, `TableImportOptions`, `TableChange`, `TableRefusal`,
  `TableImport`. XLSX throws `feature-disabled` in the npm package; the
  crate's opt-in feature `sheet-xlsx` carries it.

Semver: additive, a minor release while 0.x.

### Changed (#512)

- `productCurves` gives the curves of a representation that also holds text or a
  fill area: a dimension `IfcAnnotation` (its lines as `IfcPolyline`s,
  its value as an `IfcTextLiteralWithExtent`) was an `unsupported`
  refusal and now returns its lines. `ProductCurves.skipped` (`bigint[]`), the record's new last
  field, lists each `IfcTextLiteral`, `IfcTextLiteralWithExtent` and
  `IfcAnnotationFillArea` of the representation by entity id: not drawn,
  not a refusal.

Semver: minor.

## [0.12.1] - 2026-10-18

### Changed (#506, #509)

- `productCurves` returns polylines for trimmed, composite, offset and intrinsic
  curves (an `IfcTrimmedCurve` axis, an `IfcCompositeCurve` footprint, an
  IFC4X3 clothoid), which were `unsupported` refusals. A curve the
  reference compiler has no certified polyline for (an implicit curve, an
  offset of an offset) is still `unsupported`, its refusal now naming the
  product rather than the curve. Advanced B-reps whose edges cover part of
  their line, circle or ellipse mesh (#509). No API change.

Semver: patch.

## [0.12.0] - 2026-10-16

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
  `GeometryGraphEnvelope.version` documents the rule.

Semver: minor, as ADR 0021 states for a minor version of the wire format.

## [0.11.0] - 2026-10-14

### Added (#458, curves and surfaces as output primitives)

Semver: minor (additive).

- `model.productCurves(ids?, representation?)` (mesh entry): a
  `ProductCurves` per product, its `positions` one `Float32Array`
  relative to its transform and a `ProductPolyline` per curve
  (`firstVertex`, `vertexCount`, `closed`, `curve`, `chordBound`,
  `chordRequested`). `representation` (`RepresentationName`) is `"Plan"`
  by default, or `"Axis"`, `"FootPrint"`, `"Annotation"`, `"Body"`,
  `"Surface"`; another throws `invalid-value`. A trimmed, composite,
  offset or intrinsic curve is an `unsupported` refusal (#506).
- `model.productMeshes(ids?, representation?)` meshes another
  representation on request, and `ProductMesh.closure` is `"solid"`,
  `"surface"` or `"unknown"`.


## [0.10.0] - 2026-10-14

### Added (#462, INVERSE attributes by name)

- `model.attributeByName(id, "IsDefinedBy")` and every other `INVERSE`
  name, resolved against the file's release: a `list` of `ref`s for a
  `SET` or `BAG` (`SET [0:1]` included), a `ref` or `null` for a
  single-valued inverse.
- `model.inverseAttributeNames(id)` (`InverseAttributeInfo[]`),
  `model.inverseReferences(id)` (`InverseReference[]`, `{ id, index }`)
  and `model.totalInverses(id)`.
- Error code `inverse-attribute` (`IfcErrorCode`) for a write to an
  `INVERSE` name. Reading one no longer throws `unknown-attribute`.

### Added (#481, shape representations)

- `author` operations `shapeRepresentation` (`context`, `items`,
  `identifier?`, `representationType?`), `assignRepresentation`
  (`representation`, `to`), `unassignRepresentation` (`representation`,
  `from`), `copyRepresentation` and `removeRepresentation`
  (`representation`), in the `AuthorOp` declaration.
- `model.removeRepresentation(id, { dryRun })`, returning a
  `RemovalReport`; `RemoveRepresentationOptions`.

### Changed (#481)

- The reporting removals (`removeProduct`, `purge`, `removeRepresentation`)
  live in their own source module; the JavaScript API is unchanged.

### Added (#464, selectors and values by path)

- `model.select(query, base?)`, `model.getValue(id, path)` (an
  `IfcSelectedValue`: a tagged value, a list, or a property set as
  `{ kind: "properties", entries }`) and `model.setValue(id, path,
  value)`; `IfcModel.canonicalSelector(query)` and
  `IfcModel.selectorGrammarVersion()`.
- The code `invalid-selector`, with `error.span`, the byte range an
  invalid selector refuses. The pattern engine (`regex-lite`) is in every
  build.

Semver: additive, a minor release while 0.x.

### Added (#480, type propagation on assignment)

- The `assignType` operation takes `mapRepresentations`,
  `mappingTarget`, `materialUsage`, `layerSetDirection`,
  `predefinedType` and `replace`; `contain` and `aggregate` take
  `replace` (declared in `AuthorOp`). Every new field is optional and off
  by default.

Semver: additive, a minor release while 0.x.

## [0.9.0] - 2026-10-13

### Added (#478, cascading delete and purge)

- `model.removeProduct(id, { rebasePlacements?, untypeOccurrences?,
  dryRun? })` and `model.purge({ classes?, includeRoots?,
  includeOwnerHistory?, dryRun? })`, returning a `RemovalReport`
  (`RemovedEntity`, `KeptEntity`; `RemoveProductOptions`, `PurgeOptions`
  in the declarations).

### Deprecated (#478)

- `model.remove(id)`, which leaves references dangling (`@deprecated` in
  the declarations); use `removeWithRelationships` or `removeProduct`. It
  keeps working.

Semver: additive, a minor release while 0.x.

### Added (#450)

- `model.writeIfcZip(inner?, profile?)`, and ifcZIP input to
  `IfcModel.parse`, recognized by the ZIP signature and read within a
  decompression budget (`parse`, `unsupported` or `budget-exceeded`
  otherwise). The `zip` cargo feature, on by default, carries it.

Semver: minor (additive).

### Added (#449)

- `ProductMesh.colour` (`SurfaceColour`: `red`, `green`, `blue`,
  `transparency`, `source` `"item" | "layer" | "material"`,
  `sourceEntity`, `surfaceStyle`) and `ProductMesh.colourRefusal`
  (`ColourRefusal`, code `"ambiguous"` or a geometry code) in the
  `@openbim/ifc/mesh` entry: the colour of the Body's item style, else its
  presentation layer's, else its material's styled representation.
  TypeScript declarations included.

### Added (#463, GlobalIds, types and openings)

- `model.byGuid(globalId)` (`bigint | undefined`), through an index built on
  the first lookup; a `GlobalId` several entities carry throws
  `invalid-model`, and `model.duplicateGlobalIds()` lists them
  (`DuplicateGlobalId`).
- `model.typeObject(id)`, `occurrencesOf`, `openingsOf`, `fillingsOf` and
  `voidedElementOf`, in IFC2X3, IFC4 and IFC4X3.
- `IfcModel.newGuid()`, drawn from the host's `crypto.getRandomValues`
  (browsers, Node 19 and later; `unsupported` on Node 18), and
  `IfcModel.nameBasedGuid(parts)`. The module now links getrandom's
  JavaScript backend.

Semver: additive, a minor release while 0.x.

### Changed

- `IfcModel.georeferencing()` reads IFC2X3 files through their `ePSet_MapConversion` and
  `ePSet_ProjectedCRS` property sets instead of refusing them as
  `unsupported-schema` (#451); such a record's source kind is
  `property-set`. Through `openbim-ifc-binding-core`.

Semver: minor (ADR 0021).

## [0.8.0] - 2026-10-13

### Changed (#433, wire format 1.3)

- The geometry graph payload (#367) may be Axiolid's wire format 1.3
  (`axiolid-model` 0.3.12), a minor version of the format (ADR 0021,
  amended): an `IfcOffsetCurveByDistances` along an offset whose length is
  a quadrature now lowers, continued to the basis's ends the kernel
  measures. An envelope carries the lowest version its content needs, so
  every other payload is unchanged: 1.0, 1.1 or 1.2. A reader on
  `axiolid-model` 0.3.11 or older refuses 1.3.
  `GeometryGraphEnvelope.version` documents the rule.

Semver: minor, as ADR 0021 states for a minor version of the wire format.

## [0.7.0] - 2026-10-12

### Changed (#429, wire format 1.2)

- The geometry graph payload (#367) may be Axiolid's wire format 1.2
  (`axiolid-model` 0.3.11), a minor version of the format (ADR 0021,
  amended): a sectioned solid or surface along an offset whose length is a
  quadrature now lowers, its sections carrying seam-snapping windows.
  An envelope carries the lowest version its content needs, so every other
  payload is unchanged: 1.0, or 1.1 when a station carries a window. A
  reader on `axiolid-model` 0.3.10 or older refuses 1.2. `GeometryGraphEnvelope.version` documents the rule.

Semver: minor, as ADR 0021 states for a minor version of the wire format.

## [0.6.1] - 2026-10-12

### Fixed (axiolid/kernel#297)

- Window-free payloads are labelled 1.0 again, readable by `axiolid-model`
  0.3.8: built with `axiolid-model` 0.3.10, the geometry graph payload's
  envelope carries the lowest wire format version its content needs, 1.0
  unless a station carries a seam-snapping window, then 1.1. `GeometryGraphEnvelope.version` documents the rule.

Semver: patch.

## [0.6.0] - 2026-10-10

### Changed (#423, wire format 1.1)

- The geometry graph payload (#367) is Axiolid's wire format 1.1
  (`axiolid-model` 0.3.9), a minor version of the format (ADR 0021,
  amended): a station on an offset whose length is a quadrature now lowers
  with a seam-snapping window. An envelope carries the lowest wire version
  its content needs: 1.0, or 1.1 when a station carries a seam-snapping
  window; `axiolid-model` 0.3.9 labels every payload 1.1
  (axiolid/kernel#297), and a reader on `axiolid-model` 0.3.8 or older
  refuses 1.1. `GeometryGraphEnvelope.version` documents both.

Semver: minor, as ADR 0021 states for a minor version of the wire format.

## [0.5.0] - 2026-10-10

### Added (#367, geometry Level 2, ADR 0021)

- `IfcModel.productGeometry(ids?, encoding?)` -> `ProductGeometry[]`, each
  product's Body as Axiolid's geometry graph in its wire format 1.0:
  `payload` the JSON text (`"json"`, the default), the parsed
  `GeometryGraphEnvelope` (`"object"`) or the CBOR bytes as a `Uint8Array`
  (`"cbor"`); a typed `refusal` per product. TypeScript types
  `ProductGeometry`, `GeometryGraphEnvelope`, `GeometryGraphNode`,
  `GeometryPayloadEncoding`. Cargo feature `graph`, opt-in: +1.06 MB
  (+341 KB gzip) on the default module, +286 KB (+88 KB gzip) beside
  `mesh`.
- The npm package's mesh entry (`@openbim/ifc/mesh`) is built with
  `mesh,graph` and carries `productGeometry`; the default entry throws
  `feature-disabled` for it.

Semver: additive, a minor release while 0.x (the npm package gains an
API).

## [0.4.3] - 2026-10-08

### Added (#358, #342)

- `IfcModel.propertySetsMany(ids?)`: one `ObjectPropertySets` (object,
  sets, refusal) per id, or per object definition, in one pass; each
  exactly what `propertySets` answers.
- `setAttributeByName` also takes a plain value (`IfcPlainValue`: a
  string, number, bigint, boolean, `null` or array), coerced against the
  attribute's declared type; an `IfcValue` is written exactly as before.
  `IfcErrorCode` gains `type-mismatch` and `ambiguous-value`.

Semver: additive (a plain value used to be refused with `invalid-value`),
a patch release.

## [0.4.2] - 2026-10-08

### Added (#369, the npm mesh entry)

- `@openbim/ifc/mesh`: a second entry of the npm package, the default
  features plus `mesh`, so `productMeshes` works from npm. It mirrors the
  default entry's conditional exports: `@openbim/ifc/mesh` (Node's
  CommonJS build under the `node` condition, the bundler build otherwise),
  `@openbim/ifc/mesh/bundler` and `@openbim/ifc/mesh/web`, in `mesh/`,
  `mesh/bundler/` and `mesh/web/`. It shares the package's PSD/QTO catalog
  files and loader. The default entry is unchanged and still throws
  `feature-disabled` for `productMeshes`.
- `scripts/build-npm-pkg.sh` builds and binds both modules, so the release
  workflow publishes both entries from the same tag in one `npm publish`.
  `tools/check-package.mjs` checks the mesh entry from the packed tarball
  in Node (`require`, `import`, `web`), a webpack bundle and headless
  Chrome, with a `productMeshes` call returning a wall's positions and
  indices, and prints the tarball's sizes.
- `examples/viewer/` imports `@openbim/ifc/mesh/web` through an import map,
  which points at its `build.sh` output in this repository or at an
  installed package.

### Removed

- `scripts/check-mesh.sh`: the mesh entry's Node suite now runs in
  `scripts/build-npm-pkg.sh`.

The mesh module is 5,101,651 bytes (1,753,297 under `gzip -9`) against the
default's 2,940,278; the tarball grows from 3.9 MB to 9.2 MB (11.5 MB to
27.1 MB unpacked). An application that does not import the entry loads
none of it. Semver: additive (a new export path; no existing path, file or
API changes), a patch release.

### Added (#328, geometry, ADR 0021)

- `IfcModel.productPlacements(ids?)` (feature `placements`, default, so in
  the npm package): `ProductPlacement` objects with `transform` (a
  column-major 4x4 in metres, `Matrix4.fromArray`-ready), the selected
  Body `representation` and a typed `refusal` per product. `ids` is a
  `bigint[]` or `BigUint64Array`.
- `IfcModel.productMeshes(ids?)` (feature `mesh`, opt-in; in the npm
  package only from the mesh entry of #369, the default entry throws
  `feature-disabled`): `ProductMesh` objects with
  `positions` (`Float32Array`, relative to `transform`) and `indices`
  (`Uint32Array`). TypeScript declarations for both.
- `examples/viewer/`: a WebGL2 page that draws a file's meshes with no
  build step beyond the module (`build.sh --serve`);
  `tests/js/geometry.mjs` runs against the mesh module.

Placements add 42 KB to the default module (15 KB gzip). Semver:
additive, a patch release.

## [0.4.1] - 2026-10-04

### Added (#330, schema-checked entity creation)

- `IfcModel.author(ops)`: `AuthorOp` objects (`{ op: "product", type,
  container, placement, typeObject, attributes, ... }`) applied as one
  checked transaction, returning `AuthoringResult` (`ids` per operation,
  `created`, `removed`); `IfcModel.handle(index)` names the entity an
  earlier operation produced. `createEntity(typeName, attributes)` and
  `removeWithRelationships(id)` are one-operation batches. Fresh
  `GlobalId`s derive from a seed drawn from `Math.random`. Feature
  `author` (default). `IfcErrorCode` gains `missing-attribute` and
  `still-referenced`. Additive: a patch release.

## [0.4.0] - 2026-10-04

### Added (#326, attributes by name)

- `IfcModel.attributeNames(id)` (`AttributeInfo[]` in slot order),
  `attributeByName(id, name)` and `setAttributeByName(id, name, value)`,
  resolved against the release the header declares; names match
  case-insensitively. `IfcErrorCode` gains `unknown-attribute` and
  `derived-attribute`. Additive; this release is breaking for #318
  anyway.

### Changed (breaking, #318: the catalog is loaded lazily)

- The module no longer embeds the PSD/QTO catalog: default feature
  `property-catalog-runtime` replaces `property-catalog`. The default
  module is 2,648,193 bytes after `wasm-bindgen` (894,392 under
  `gzip -9`), was 6,282,871 (1,855,125).
- The package ships the catalog as `catalog/ifc2x3-tc1.bin` (325,739
  bytes), `catalog/ifc4-add2-tc1.bin` (1,015,315) and
  `catalog/ifc4x3-add2.bin` (1,086,526), with the loader `catalog.mjs`.
- `await IfcModel.loadCatalog(release?, { bytes?, baseUrl? })` loads one
  release's edition (all three without a release): Node reads it from the
  package, a browser or bundle fetches it relative to the module. Each is
  checked against its pinned SHA-256 and kept for the module instance.
  `IfcModel.catalogFile`, `catalogLoaded` and `loadCatalogBytes` are the
  synchronous parts.
- Until a release's catalog is loaded, a write to a `Pset_`/`Qto_` set
  throws the new code `catalog-not-loaded`, never unchecked. A build with
  `property-catalog` embeds the catalog (1.4 MB) and `loadCatalog` is a
  no-op.
- A write to a `Pset_`/`Qto_` set that 0.3.0 checked without a load now
  needs `loadCatalog` first: a breaking change, a minor release under 0.x
  (0.4.0).
- TypeScript: `IfcModel.loadCatalog` (a namespace merged with the class),
  `CatalogLoadOptions`; `IfcErrorCode` gains `template-violation`,
  `missing-property` and `catalog-not-loaded`.

## [0.3.0] - 2026-10-03

### Added (#123, property sets: write side)

- `IfcModel.setProperties(edits)`, `setProperty(object, set, name, value,
  setType?)` and `removeProperty(object, set, name)`, with the TypeScript
  types `PropertyEdit` and `PropertyEditResult`; error codes
  `template-violation` and `missing-property`.
- Default features `properties-write` and `property-catalog`. The default
  module grows from 2,343,181 to 6,282,871 bytes after `wasm-bindgen`
  (796,234 to 1,855,125 under `gzip -9`): the writer about 205 KB, the
  catalog 3.7 MB. A build without the catalog refuses a write to a
  `Pset_`/`Qto_` set with `feature-disabled`.
- Additive: a patch release.

### Changed (#306)

- A build that names fewer releases now carries only their schema
  tables whichever capabilities and domains it enables. IFC4 with every
  capability and domain is 1,750,572 bytes after `wasm-bindgen` (was
  2,342,546, the size of the five-release default); IFC4 with validation
  929,080 (was 1,521,685), with property sets 926,986 (was 1,519,870).
  The default package is unchanged in content: 2,343,181 bytes (+635),
  796,234 under `gzip -9` (-611), 516,930 under brotli (-1,541).

### Added (#303)

- `scripts/bench-opt-level.sh` and `tools/bench-parse.mjs`: build the
  module at `opt-level` 3, `"s"` and `"z"` and time `IfcModel.parse` in
  Node, interleaved, with median and interquartile range. `"z"` cut the
  brotli download by 14.5% but slowed parsing by 85-112%, so the release
  profile stays at 3; the JavaScript guide records the run.

### Added (#123, domain views: read side)

- `model.propertySets(id)`, `model.resolveUnit(measureType, unit?)`,
  `model.spatialTree()`, `model.classifications(id)`, `model.material(id)`,
  `model.systems()`, `model.cost()` and `model.georeferencing()`: snapshot
  objects keyed by `bigint` ids, IFC values in the tagged encoding.
- TypeScript interfaces for every record (`PropertySet`, `Property`,
  `SpatialTree`, `Classification`, `MaterialAssignment`, `Systems`, `Cost`,
  `MapConversion`, ...); `IfcErrorCode` gains `invalid-model`,
  `missing-reference`, `budget-exceeded`, `unsupported` and
  `wrong-entity-type`.
- Default features `properties`, `spatial`, `classification`, `material`,
  `systems`, `cost` and `georef`: the npm package carries every capability.
  A browser build can leave each out; its methods then throw
  `feature-disabled`. Measured after `wasm-bindgen` over a build with every
  release and capability (1,894,584 bytes): properties +155,575, spatial
  +15,512, classification +57,311, material +83,494, systems +56,078, cost
  +36,800, georef +210,702 (properties included); all seven 2,340,188
  bytes (+445,604; +142,672 under `gzip -9`). An IFC4-only build grows
  from 759,820 to 1,517,512 bytes with properties, because the property
  resolver links every release's schema table.
- Additive: a patch release.

## [0.2.1] - 2026-10-03

### Added (#244)

- `IfcModel.parseWithOptions(bytes, options)`: lenient reads
  (`onMalformed: "skip"`, `checkReferences`, `acceptRealWithoutPoint`).
- `model.header()` and `model.setHeader(header)`.
- `model.validate(maxFindings?)`: a `ValidationReport` with sorted
  findings.
- `IfcModel.parseIfcXml(bytes, profile?)` and `model.writeIfcXml(profile?)`.
- `model.unreachableProducts()`.
- TypeScript types `ParseOptions`, `IfcHeader`, `ValidationReport`,
  `ValidationFinding`, `UnreachableProduct`; `IfcErrorCode` gains `io`
  (already thrown, previously missing from the type), `unsupported-profile`
  and `feature-disabled`.
- Default features `ifcxml`, `validate` and `unreachable`; a browser build
  can leave each out, and its methods then throw `feature-disabled`. Their
  cost after `wasm-bindgen`: the default package grows from 1,337,025 to
  1,891,591 bytes; ifcXML adds 314,659, validation 161,630 and the
  reachability lint 65,809. With all three left out the package is
  1,349,493 bytes (744,356 -> 756,824 for an IFC4-only build).
- Additive: a patch release.

### Added

- Browser and bundler builds in the npm package (#40). `@openbim/ifc`
  resolves to the CommonJS build under Node, as before, and to a
  `wasm-bindgen --target bundler` ES module in a bundler;
  `@openbim/ifc/web` is the `--target web` build for a browser without a
  bundler (`await init()` first). Every existing import path still resolves.
- `scripts/build-npm-pkg.sh` (was `build-node-pkg.sh`) builds all three
  targets and checks the packed tarball from Node, a webpack 5 bundle, and
  both browser builds in headless Chrome.

### Changed

- `wasm-opt -Oz` was measured, not applied, because it increases the gzip
  and brotli size. With binaryen 132 on the default build the module went
  from 1,337,025 to 1,295,241 bytes raw (-3.1%), but from 459,437 to
  461,953 bytes under `gzip -9` and from 276,835 to 278,749 under brotli.
  The bundled schema data, which wasm-opt cannot shrink, is 908,687 of the
  1,337,025 bytes.
- The tarball carries one copy of the module per target, so it grows from
  about 0.5 MB to 1.4 MB packed; a consumer loads only one.

## [0.2.0] - 2026-09-29

### Added

- Release features `ifc2x3`, `ifc4`, `ifc4x1`, `ifc4x2`, `ifc4x3` (all
  default, so the npm package is unchanged). A browser build with one
  release, `--no-default-features --features ifc4`, is 699,687 bytes after
  `wasm-bindgen` instead of 1,236,036 (#112).

## [0.1.1] - 2026-09-26

The first npm release built and published by the release workflow, with npm
provenance. The JavaScript API is unchanged.

### Changed

- Reading STEP is faster: the model is now built straight from
  `openbim-step` 0.7.0's borrowed events instead of copying every value
  twice. Real files read with 22-40% fewer instructions, and the parsed
  model is identical (checked on 2,273 files).
- Built against `openbim-ifc` 0.5.0.
- The crate is not published to crates.io (`publish = false`). The package
  ships on npm as `@openbim/ifc` only.

## [0.1.0] - 2026-09-24

Published to npm by hand, before the release workflow existed.

### Added

- The model operations, value encoding and error codes now come from
  `openbim-ifc-binding-core`, shared with the C and Python bindings. The
  JavaScript API is unchanged.

- WebAssembly bindings for the `openbim-ifc` facade (#34, ADR 0013).
  `IfcModel` parses and writes IFC STEP, lists entities, queries by exact
  type or including subtypes (per the file's declared IFC2X3, IFC4 or
  IFC4X3 schema), reads and edits attributes, adds and removes entities,
  and reports dangling references.
- A lossless tagged value encoding with TypeScript declarations
  (`IfcValue`): `$` and `*`, `.U.` and `.F.`, integers and reals, typed
  wrappers, and 64-bit integers as `bigint` all stay distinct.
- Every failure throws an `IfcError` with a stable `code`; a refused edit
  leaves the model unchanged.
- `scripts/build-node-pkg.sh` builds a Node package with the pinned
  `wasm-bindgen` CLI and runs the Node smoke and corpus suites.

[Unreleased]: https://github.com/openbimrs/ifc/compare/openbim-ifc-wasm-v0.18.0...HEAD
[0.18.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.18.0
[0.17.1]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.17.1
[0.17.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.17.0
[0.16.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.16.0
[0.15.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.15.0
[0.14.2]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.14.2
[0.14.1]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.14.1
[0.14.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.14.0
[0.13.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.13.0
[0.12.1]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.12.1
[0.12.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.12.0
[0.11.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.11.0
[0.10.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.10.0
[0.9.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.9.0
[0.8.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.8.0
[0.7.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.7.0
[0.6.1]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.6.1
[0.6.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.6.0
[0.5.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.5.0
[0.4.3]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.4.3
[0.4.2]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.4.2
[0.4.1]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.4.1
[0.4.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.4.0
[0.3.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.3.0
[0.2.1]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.2.1
[0.2.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.2.0
[0.1.1]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-wasm-v0.1.1
[0.1.0]: https://www.npmjs.com/package/@openbim/ifc/v/0.1.0
