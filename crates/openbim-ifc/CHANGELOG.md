# Changelog -- openbim-ifc

All notable changes to the `openbim-ifc` crate are documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this crate follows Semantic Versioning independently of its siblings:
a release here does not imply a release of any other crate in the family.

Changes up to and including 0.2.0 are recorded family-wide in the
[repository changelog](../../CHANGELOG.md); that file is the archive for
everything released before per-crate changelogs began.

## [Unreleased]

### Fixed (#827)

- Meshes, bounds and measures of products with an `IfcFixedReferenceSweptAreaSolid` or `IfcDirectrixDerivedReferenceSweptAreaSolid` away from the origin: the shape was placed twice and stood beside its product.

Semver: patch.

## [0.45.0] - 2026-12-25

### Fixed (#824)

- `doctor` leaves out objects placed on the origin of a storey, building or site: exporters that write positions into the shapes place every object there. Such a model was measured as one point and was said to lie apart from the others, with a fix that moved it. `Survey::unplaced` names them.

Semver: minor.

### Changed (#590)

- Geometry and properties read units with one implementation, the new crate `ifc-units`. Door and window operations and georeferencing no longer refuse a file for a broken unit that is neither a length nor an angle.

Semver: minor.

### Added (#513)

- Feature `section`: `product_sections` cuts Bodies by a plane, for floor plans and cross-sections. The outlines are closed, have holes, name their representation item and are in the plane's own coordinates; curved surfaces are cut within a millimetre.

Semver: minor (additive).

### Changed (#743)

- `KeptEntity::users` lists the first 32 users by id (`KeptEntity::MAX_USERS`) instead of all; the new `user_count` counts them all. A batch that removes products sharing a resource no longer costs every user per product: 10,000 of 100,000 walls in one storey take seconds instead of more than ten minutes.

Semver: minor (breaking for code that read `users` as complete).

### Changed (#657)

- `product_measures` of a gross Body with a boolean or a clip is many times faster when the product is turned or far from the origin.

Semver: patch.

## [0.44.1] - 2026-12-25

### Fixed (#812)

- `product_meshes` and its variants, `product_measures` and the other compiled geometry refused a body with an outline thinner than 1 mm, such as the sheet metal of a duct, or gave it a wrong shape without an error: an angle of 0.6 mm sheet had half its volume.

Semver: patch.

## [0.44.0] - 2026-12-25

### Fixed (#801)

- `sheet-xlsx` on `wasm32-unknown-unknown`: writing a workbook panicked for want of a clock. It now links `rust_xlsxwriter`'s `wasm` feature there, which needs a JavaScript host.

Semver: patch.

### Added (#490)

- Feature `alignment-design`: `alignment_design::create_alignment` writes an alignment from its points of intersection, `read_design` and `update_alignment` change one, and `represent_alignment` derives the geometry of any layouts.

Semver: minor (additive).

### Added (#482)

- Feature `generate`: `generate::wall`, `slab`, `door`, `window` and `railing` give an element the shape its parameters describe, with the layer set usage of walls and slabs. Running one again replaces the shape.

Semver: minor (additive).

### Added (#471)

- `recipe::reset_absolute_coordinates`: shapes written in far-off coordinates get near ones, and a placement that keeps them where they are.

### Added (#477)

- Feature `cobie`: `cobie::export` writes a model as the 15 sheets of COBie 2.4 from `Contact` to `Attribute`, and `Cobie::check` names what they lack by the rules of the format's own checker, for a design or a construction handover. What the model does not state is `n/a`, never a default.
- `sheet::write_workbook`: several named sheets as one XLSX workbook.

Semver: minor (additive).

### Added (#466)

- `recipe::migrate` writes a model in IFC2X3, IFC4 or IFC4X3. Every loss, retyped entity and assumed value is a `MigrationFinding`.

Semver: minor (additive).

### Added (#475)

- Feature `plan-exchange`, module `plan_exchange`: a `Plan` read from and written to Microsoft Project XML and Primavera P6 XML, and into and out of an `IfcWorkSchedule`. What does not carry over is counted by name.

Semver: minor (additive).

### Added (#476)

- Feature `cost-sheet`, module `cost_sheet`: `import` builds an `IfcCostSchedule` from a CSV, TSV or XLSX table, with nested items, costs by category and quantities linked to the elements a selector selects, and `export` writes one worked out. Both report what does not carry over.

Semver: minor (additive).

### Added (#489)

- Feature `costing`, module `costing`: `cost_of` works out a cost item from its quantities, or those of the elements it is assigned to, and the formulas, unit bases, dates and categories of its values. `work_of` computes a resource's work from its productivity.

Semver: minor (additive).

### Added (#734)

- Feature `doctor`, module `doctor`: what is wrong with a valid model, on its own or beside a reference model. `Survey::of` measures a model from placements and stated values, `examine` and `compare` give `Diagnosis` values with a stable code, typed measurements and the `Fix`es that fit, and `Fix::apply` runs one as a recipe.

Semver: minor (additive).

### Fixed (#471)

- `apply_append` shares a material layer, profile or constituent with the target only together with its set. An equal layer in a set that was not equal became part of two sets, which IFC forbids.

Semver: patch.

### Added (#471)

- `recipe::extract` keeps chosen elements with what they need, `recipe::split_by_storey` gives a model for each storey, and `recipe::merge` joins a model under the project of another. A merge takes objects of one `GlobalId` for one object, or keeps all apart; it converts lengths and refuses other differing units and different places on the map. Feature `recipe` now implies `authoring`.

Semver: minor (additive).

### Added (#471)

- Feature `recipe`, module `recipe`: changes to a whole model as one checked step each. `regenerate_global_ids` replaces the unusable `GlobalId`s or all of them. `move_model` moves the building, or the origin it is measured from with its map conversion and true north kept in step. `reset_context_origin` clears the contexts' `WorldCoordinateSystem`.

Semver: minor (additive).

### Changed (#491)

- `alignment` links the release tables the build names, as the other domains do, not always all five. It reads IFC4X3 only, so a build that names its releases needs `ifc4x3`.

Semver: minor (breaking for a build with it and without `ifc4x3`).

### Changed (#491)

- `structural` links the release tables the build names, as the other domains do, not always all five.

Semver: minor (breaking for a build with it and no release feature).

### Changed (#491)

- `resource` links the release tables the build names, as the other domains do, not always all five.

Semver: minor (breaking for a build with it and no release feature).

### Changed (#491)

- `approval`, `constraint` and `control` link the release tables the build names, as the other domains do, not always all five.

Semver: minor (breaking for a build with one of them and no release feature).

### Changed (#491)

- `schedule` links the release tables the build names (`ifc4`, or `schema` for all), as the other domains do, not always all five.

Semver: minor (breaking for a build with `schedule` and no release feature).

### Fixed (#763)

- `product_measures` gives the volume of a closed face set that holds triangles without area, as exporters leave along a split edge. It reported none.

Semver: patch.

### Added (#700)

- `product_layer_meshes`: `material_layer_meshes` for many products, each refusal its own.

Semver: minor (additive).

### Added (#708)

- `ModelPatch`, `Model::apply_patch`, `write_patch` and `read_patch`: carry a change to another copy of a model.

### Changed (#535)

- `validate` checks INVERSE cardinality by default, as `ifc-validate` does.
- `AuthorOp::RemoveProduct` and `RemoveProducts` also remove a group whose last member they remove in IFC2X3, which has no group without members. The report lists it. IFC4 and IFC4X3 keep the empty group.
- Both also remove the projections and IFC4X3 surface features on a removed element, which stayed behind without one.

Semver: minor (behaviour).

### Added (#486)

- `AuthorOp::Nest` and `AuthorOp::ReorderNesting`: a generic `IfcRelNests`, its parts in order, appended to an existing one when named.
- `AuthorOp::AddMembers`: more units, layered items or objects in an existing `IfcUnitAssignment`, `IfcPresentationLayerAssignment` or `IfcRelAssigns`, checked by the rules of each.
- `AuthorOp::SurveyPoint`: a survey point as a placed `IfcAnnotation`, `SURVEY` in IFC4X3.

Semver: minor (additive).

### Added (#754)

- `SelectorIndex::plan_text_edits_with` and `TextEditOptions`, and `SheetOptions::si`: numbers of a path edit or an imported sheet read as SI values and converted into the unit that applies to each attribute, property or quantity, in one transaction. `SelectorError::UnitConversion` names a number no unit applies to.

Semver: minor (additive).

### Added (#473)

- `AuthorOp::RemoveProducts`: `RemoveProduct` for many products as one step. It costs the products and what they own; as many single removals copy the storey's containment each time (removing 2,000 of 4,000 products through the CLI: 22 s before, 0.16 s now). A type object may go together with all its occurrences.

Semver: minor (additive).

### Added (#457)

- `product_meshes_in_contexts`, `product_measures_in_contexts` and `ColourResolver::with_contexts`: meshes, measures and colours of the Body in the representation contexts a `ContextSelector` asks for.

Semver: minor (additive).

### Added (#470)

- Feature `measure` (in `full`): `product_measures`, the volume, surface area, footprint area and bounds of each product's Body, gross or net, one typed answer per product.

Semver: minor (additive).

### Added (#485)

- `AuthoringOptions::owner` (`with_owner`): who makes the changes of a batch, with what and when. Every `IfcRoot` it creates without an `OwnerHistory` gets one `ADDED` history for the batch, every one it changes a `MODIFIED` one with the user, the application and the time, keeping its owner and creation date; histories other roots still use are not touched. IFC2X3, which requires an `OwnerHistory`, needs none stated per operation then. Off by default.

### Changed (breaking)

- `AuthoringOptions` is no longer `Copy`: it holds the owner.

Semver: minor (0.x breaking).

### Added (#484)

- `AuthorOp::PlaceProduct`: a product put where a 4x4 matrix says, relative to the world or to its parent placement, written as an orthonormal `IfcAxis2Placement3D` in the project's units (metres in an SI batch). What hangs from its placement follows, or keeps its place in the world with `PlacementChildren::Stay`; openings and other feature elements always follow. A shared placement is left to the products that share it. A matrix that scales, shears or mirrors is `InvalidPlacement`.

### Added (#618, #619)

- `library::contents`: each `IfcProjectLibrary` with its `IfcLibraryInformation`, the definitions it declares, the materials tied to a reference into it and the presentation styles those are drawn with, layer, profile and constituent sets included. A library declared twice, a definition two libraries declare, a reference into another or no library and dangling links are `LibraryAnomaly`s beside the result.
- `material::create_material_styles` (from `ifc-material`): a material's section, elevation and shading styles in the contexts of their views.

Semver: minor (additive).

### Changed (breaking) (#567)

- Property edits create a `Pset_` or `Qto_` set only when the release's catalog holds one of that name (exactly spelled) and it applies to the object: its entity or a supertype, a type object standing for its occurrences, narrowed to the `PredefinedType` the object or its type states. Otherwise the edit is `PropertyEditFailure::Template`, naming what the set applies to. Sets the object or its type already states stay editable, and a set the catalog lists without any entity is not checked. A set of your own needs a name without the reserved prefix.

Semver: minor (0.x breaking).

### Added (#452)

- Bodies whose profile is bounded by a circle, an ellipse, a B-spline or a trimmed curve, or by a composite with ellipse or B-spline pieces, mesh instead of being refused.

Semver: minor (additive).

### Added (#643)

- `product_instances`: product Bodies as instances of shared meshes, for a viewer that draws a type placed many times once. `sources` are the shared meshes (`f32` positions in the representation's coordinates), `products` their occurrences with an `f64` transform, the colour, the items a product has of its own and its openings.

Semver: minor (additive).

### Performance (#707)

- `material_layer_meshes` of a wall or slab that is one extrusion takes 0.07 ms instead of 0.9 ms; volumes and closure are the same, the triangulation may differ.

### Fixed (#747)

- L, U, C and trapezium sections mesh where the file puts them, centred on the bounding box, no longer half their size away; Z sections have the width the file states. Meshes, net meshes, graphs, layer meshes and curves change for products with these profiles.

### Fixed

- An IFC2X3 `IfcRectangularPyramid` meshes where the file puts it, no longer half its base away.

### Added (#641)

- `CsgOperand` and `CsgPrimitive`, the CSG tree of `BodyItem::csg` in `body_description`.

Semver: minor (additive).

### Added (#569)

- `RemoveProductOptions::material_definitions`: a removed product takes the material definitions only it uses with it, down to the materials, with their profiles, representations and properties. One that anything else names, a library reference included, is kept as `KeepReason::Shared`. Off by default.

Semver: minor (additive).

### Added (#710, #642, #459)

- `ProductCurves::fill_areas`: each `IfcAnnotationFillArea` as `ProductFillArea { item, outer, inner }`, polylines in the product's frame. A refused boundary refuses the product.
- `product_meshes_for` meshes an `IfcAnnotationFillArea` as a planar surface instead of refusing the product, and the IFC2X3 crane rail section `IfcCraneRailAShapeProfileDef` meshes.

Semver: minor (additive).

### Added (#711)

- `product_meshes_with(model, products, ProductMeshOptions)`: the meshes of `product_meshes` with the representation (`purpose`) and `body: LayerBody` chosen. `LayerBody::Net` subtracts each product's openings; the frame, the `f32` narrowing and the colour are those of the gross mesh. `ProductMesh` gains `openings` and `taken_as_applied`. `LayerBody` is available with `mesh` alone.

### Added (#712)

- With `geometry-wire`: `product_net_graphs(model, products, NetOptions)`, the net Body as a neutral geometry graph whose roots are the gross Body and the Body after each opening, in order.

### Added (#665, #722)

- Through `ifc-geometry` and `ifc-georef`: net meshes per Body item, and `ProjectToMap::project_point`.

Semver: minor (additive).

### Changed (#598, #599, #600, #602)

- Edits of large models cost less. An append finds the entities it may reuse by hash instead of comparing every one of a type (1,000 materials into 100,000: 41 ms instead of 16.5 s), and looks a `GlobalId` that does not parse up in one scan per batch. Property edits use the reverse and `GlobalId` indexes the model keeps. Which entity is reused or refused is unchanged.

Semver: patch.

### Changed (#671)

- `AuthorOp::Remove` refuses with `AuthoringFailure::RelationshipRequired` when a relationship removed with the entity was the last to fill another entity's mandatory inverse, instead of committing an invalid model: a voided wall while its opening stays (`VoidsElements`), or from IFC4 on a wall while its own material layer set usage stays (`AssociatedTo`). Remove the other entity first, or use `RemoveProduct`, which takes both along. `AuthorOp::RemoveRelationship` refuses the same way.

### Fixed (#674)

- SI property edits convert the published properties that state a temperature difference by the unit's factor alone, without the Celsius offset: `CoolingTemperatureDelta` and `HeatingTemperatureDelta` of `Pset_AirSideSystemInformation`, and the accuracy of the fire, heat and temperature sensor sets.

### Changed (#571, #653, #685, #694)

- Through `ifc-author`, `ifc-geometry` and `ifc-properties`: owner-history change actions are checked against the release; `product_bounds` ignores unreferenced points; parameters on indexed poly-curves and B-splines are not scaled as lengths; an undeclared unit in a damaged model may be reported as incomplete.

Semver: minor (a removal that committed an invalid model is refused).

### Changed (kernel floors, #714)

- Geometry through `ifc-geometry`'s raised kernel floors (`axiolid-mesh-compile` 0.3.54): advanced faces on revolved and linearly extruded surfaces and through a sphere pole now mesh.

Semver: follows `ifc-geometry`.

### Added (#721)

- `AuthorOp::RemoveRelationship` removes an `IfcRelationship` with the resources only it uses, by the cascade rules of `RemoveProduct`: a space boundary goes with its `ConnectionGeometry`, a property set with its last relationship. Shared resources, related objects and definitions stay and are reported in the `RemovalReport`; nothing else unreferenced is touched. Another relationship's optional reference to it (`ParentBoundary`, `CorrespondingBoundary`) is unset and that relationship reported as detached.

Semver: minor (additive).

## [0.43.0] - 2026-12-23

### Added (#625)

- `door_operation_with` and `DoorOperationOptions::derive_without_panels`: opt in to deriving the leaves of a door that carries no `IfcDoorPanelProperties` from its operation type. `SINGLE_SWING_LEFT`/`_RIGHT` gives one leaf of the full width; `DOUBLE_DOOR_SINGLE_SWING` and `DOUBLE_DOOR_DOUBLE_SWING` give two equal leaves at LEFT and RIGHT. Every other operation still refuses with `NoPanelProperties`, and refused operations and a missing `OverallWidth` stay refused. `door_operation` is unchanged and refuses as before.

### Changed (#625)

- Breaking: `DoorOperation::panel_source` is now `PanelSource` instead of `ExactSource`: `PanelSource::Stated { source }` carries the former value, and `PanelSource::OperationType` marks derived leaves (the operation type's origin stays in `operation_source`). `Leaf::panel_set` is now `Option<EntityId>`: `Some` for every stated leaf, `None` for a derived one. Migrate `op.panel_source` to `PanelSource::Stated { source } => source` and `leaf.panel_set` to `leaf.panel_set.expect(..)` or a match.

Semver: minor (pre-1.0 breaking).

### Changed (#546)

- `ifc::properties` (from `ifc-properties`): a property set and a quantity set of one name on one object no longer refuse every exact lookup; the set that holds the requested property answers, and both holding it is still refused. `ExactSetKind` on `ExactProperty` and `ExactPropertySetEntry`, and `*_of_kind` lookups that read one kind only.

Semver: minor (follows `ifc-properties`).

## [0.42.0] - 2026-11-09

### Fixed (#610)

- `product_meshes` triangle order is deterministic: `axiolid-mesh-compile` 0.3.44 flips Delaunay edges deterministically (axiolid/kernel#425), so a product's mesh no longer differs from call to call or between a subset and the whole model. Floor raised to 0.3.44.

### Changed (#705)

- `material_layer_bounds` and `material_layer_meshes` accept a layered Body of several coaxial extrusions, such as a wall interrupted at a crossing (see `ifc-geometry`).

### Changed (#706)

- Breaking: `MaterialLayerMeshes` positions are now in the object frame `bounds` is stated in, whatever the representation context's `WorldCoordinateSystem`, and `MaterialLayerMeshes::world` is the Body's full frame (the context frame above the product's placement), so `world` applied to a position is still its world position. Results for an identity context frame are unchanged; with another one, positions no longer carry the context frame and `world` includes it.

### Added (#709)

- `History::rollback` (re-exported from `ifc-model`): undoes the newest entry
  and drops it, leaving nothing to redo.

Semver: minor (additive).

### Changed (#603)

- Breaking: `ColourResolver` reports the colour that all materials of a layer, profile or constituent set state as `ColourSource::MaterialSet { definition, materials }` naming the set (`IfcMaterialLayerSet`, `IfcMaterialProfileSet`, `IfcMaterialConstituentSet` or `IfcMaterialList`, or a usage of one (`IfcMaterialLayerSetUsage`, `IfcMaterialProfileSetUsage` and its `Tapering`)) and the materials of the set that colour the item: every one, or the constituents its shape aspects name (ascending id, distinct), instead of `Material` of the first. A set of one material keeps `Material`; differing styles stay `ColourError::AmbiguousMaterial`. `ColourSource` and `SurfaceColour` are no longer `Copy` (`ifc-style`).

Semver: minor (pre-1.0 breaking).

### Fixed (#695)

- `georeferencing` no longer answers an empty list when the reader's damage may have hidden what its presence gate scans. After a lenient read, a skipped record or a diagnostic the reader's classification cannot place refuses with `GeorefError::RecordsIncomplete` behind either gate (the IFC2X3 property-set test and the IFC4 operation scan), and a reported duplicate of a property set the IFC2X3 gate reads refuses with `GeorefError::RecordDamaged`. Clean models and damage elsewhere still resolve to an empty list.

### Added (#636)

- `AuthorOp::ReassignClass` reassigns type objects (`IfcTypeObject` to `IfcTypeObject`). `ReassignClassOptions::move_pairs`: where the new class's type rule does not accept the other end of a type assignment, that end is reassigned too (an occurrence's type to the class its rule names, a type's unsatisfied occurrences to the class that type pairs with), each in `ReassignReport::paired`. Classes pair by rule owner (`IfcWall.CorrectTypeAssigned` with `IfcWallType`), checked against the normative EXPRESS. `AuthoringFailure::TypeNotAccepted`, `PairNotReassigned`. IFC2X3 declares no type rules; nothing is paired there.

### Changed (#636)

- `TypeRuleChanged` is raised only when the new class's type rule differs from the old class's and the type object's class is not the type class the new rule requires.
- `RemovedRelationship::object` names the object taken out of the relationship: the reassigned entity, or, for a type object reassigned with `remove_relationships`, the occurrence whose type assignment was detached.
- A `move_pairs` occurrence whose class the schema does not declare, or that no type class pairs with, is refused with `PairNotReassigned` (cause `UnsupportedReassignment`).

### Added (#635)

- `ReassignClassOptions::remove_relationships`: a reassignment takes the entity out of the relationships the new class cannot hold (`WrongReferenceType`, `RelationshipLost`, `TypeRuleChanged`) as `AuthorOp::Remove` detaches. `ReassignReport::removed_relationships` lists each (`RemovedRelationship`, `RelationshipConflict`). Only `IfcRelationship`s are touched; `InverseCardinality` is still refused; a removal that leaves another entity below a mandatory inverse (an opening's `VoidsElements`) is refused with `AuthoringFailure::RelationshipRequired`.

### Added (#661)

- With `geometry-select`: `BodyItem::swept_disk` and `SweptDisk`: radius, inner radius, fillet radius, directrix and authored `StartParam`/`EndParam` of `IfcSweptDiskSolid` and `IfcSweptDiskSolidPolygonal`, in the item frame.

### Changed (#661)

- With `geometry-select`: a swept disk with a non-positive radius, a bore at least its radius, a half-open range or a non-positive fillet now refuses `body_description`.

Semver: minor.

### Fixed (#670)

- `AuthorOp::ReassignClass` no longer treats `IfcEvent.CorrectTypeAssigned` as a type rule: it checks `EventTriggerType`, not the type object, so a typed object reassigned to `IfcEvent` is not refused with `TypeRuleChanged`.

Semver: patch (refusals narrowed).

## [0.41.0] - 2026-11-04

### Fixed (#677)

- `ColourResolver::product_decider` compares item styles by their
  `IfcSurfaceStyle` alone: items each with their own `IfcStyledItem` of one
  shared surface style now yield `ColourDecider::ItemStyle` (the first item's)
  instead of `DecidersDiffer`. Different surface styles of equal colour still
  differ.

### Changed (#684)

- With `geometry-select`: `product_placements`, product meshes, graphs, curves, `material_layer_bounds` and every other entry point that resolves units through `ifc::geometry::units::resolve` refuse a lenient model with a damaged or possibly incomplete unit record (`GeometryError::UnitRecordDamaged`, `UnitsIncomplete`), the verdict `ifc::properties::exact_unit` already gave. Door and window operation reads of such a model now refuse with their `Placement` error instead of `Unit`, because the placement's units are resolved first.

Semver: patch.

### Fixed (#681)

- With `sheet-xlsx`: the XLSX export is byte-stable. The workbook's created and modified time is fixed at 1980-01-01T00:00:00Z (the ZIP epoch) instead of the clock, so the same table exports to identical bytes.

Semver: patch.

### Changed (#634)

- `AuthorOp::ReassignClass` reassigns a stored entity to a class with fewer
  attributes than its record (IFC2X3 `IfcSlab` or `IfcDoor` to `IfcWall`); the
  record is shortened in the transaction with exact undo, redo and replay.
  `UnsupportedReassignment` is no longer raised for it.

Semver: patch (a refusal lifted).

### Added (#638)

- With `authoring` and `properties`: authoring batches can read their numbers in SI.
  - API: `AuthoringOptions` (`input_units`, default `InputUnits::Raw`), `stage_authoring_with` and `apply_authoring_with`. `stage_authoring` and `apply_authoring` are unchanged.
  - What `InputUnits::Si` converts: the attribute values of `Create`, `Edit`, `ReassignClass`, `Project`, `Spatial`, `Product` and `TypeObject`, a `Placement` location and a `CopyProduct` offset (`CopyPlacement::Offset`). Each goes into the unit that applies: the explicit unit of a property, quantity or `IfcMeasureWithUnit`, else the project unit. Units are resolved against the model as it was before the batch.
  - How values are read:
    - Measures are classified from the release's tables, an untyped number by its attribute's declared type.
    - An `IfcParameterValue` follows its curve's or surface's parameter space: lengths and plane angles are converted, unitless parameters kept.
    - Reviewed `REAL` attributes follow their role.
    - A temperature difference (`IfcStructuralLoadTemperature.DeltaT*`) converts by the unit's factor alone, so 10 K stays 10 in a Celsius project.
    - Monetary, logarithmic (decibel, pH) and compound plane angle measures pass unchanged, through a reviewed table. This differs from `apply_property_edits_with`, which refuses every measure without a unit mapping.
  - Refusals:
    - `AuthoringFailure::UnitConversion`: no project unit, an offset unit, a non-finite number, a measure with no unit mapping.
    - `AuthoringFailure::SiInput` with `SiInputRefusal`: a batch that changes the units it converts into (including removing or retyping a context that states them, re-pointing a property enumeration, and any `Purge`), a model with an `IfcPcurve` off a plane, a unit created in the batch, a value whose unit another record states, a parameter space it cannot carry, an ambiguous untyped select, map conversions, an unsupported release or a header that does not declare it, an `IfcProjectLibrary` with units.
  - The reviewed REAL, parameter and unit-slot tables moved from `length_unit` to a shared module; length conversion is unchanged.

Semver: patch (additive).

### Added (#455)

- With `material` and `mesh`: `material_layer_meshes(model, product, body)`: a mesh per material layer of a layered wall, slab or plate, gross or net, in the product's frame, with its layer and material (`MaterialLayerMeshes`, `MaterialLayerMesh`); the layer volumes add up to the Body. `LayerBody` is re-exported to choose gross or net.

Semver: patch (additive).

### Added (#640)

- With `geometry-select`: `BodyItem::local_sweep` and `LocalSweptSolid`/`LocalSweepPath`: a swept-area item's profile, `Position` and path in its own item frame, for every swept-area item.

### Changed (#640)

- With `geometry-select`: `body_description` no longer refuses a swept solid that an `IfcMappedItem` scales or mirrors: its `swept` is `None` and `local_sweep` describes it.

Semver: minor.

## [0.40.0] - 2026-11-03

### Changed (#615)

- `project_style_units` and the bindings' `resolve_unit` resolve project units in a lenient model whose damage does not reach the unit records. `georeferencing`, `FillResolver::new` and the material fill functions built on it, door and window operation reads and length-unit changes still refuse any diagnostic.

Semver: patch.

### Added (#651)

- With `geometry-select`: `body_description_for(model, units, product, purpose)`, `BodyItemBounds`, and the `Reference` representation purpose from ifc-geometry, so an IFC4 Reference View opening's void is described, with a tessellated item's exact bounds.

### Changed (#651)

- `body_description` now refuses a tessellated Body item that lowering refuses (index 0 or past the end, dangling or 2D coordinates), and a Body TIN with void or hole flags fails the whole description.

Semver: minor (new refusals in `body_description`; additive API).

### Added (#659)

- With `colour`: `ColourResolver::product_decider` and `ColourResolver::item_deciders` name what decides a product's or a Body item's surface colour, by the same rules as `product_colour` and `item_colours` (#596's included): `ColourDecider::ItemStyle`, `Material` (the one `IfcMaterial`, also while it states no style), `Materials` (a layer, profile, list or constituent set whose materials are all unstyled or styled alike) or `Nothing`; an ambiguous material set refuses both with the same `ColourError::AmbiguousMaterial`. `ColourError::DecidersDiffer`: Body items that agree on a colour through different deciders (compared by identity: the same style assigned the same way, the same material). `item_colours` now reads `item_deciders`; its results are unchanged.

Semver: patch (additive).

### Documentation (#656)

- `ColourResolver::item_colours` documents its index-by-index pairing with
  `ifc::geometry::compile::compile_product_item_meshes`, which a new test
  holds.

Semver: patch. No code change.

## [0.39.7] - 2026-11-03

### Added (#614, #616)

- Re-exports `Diagnostic`, `DiagnosticKind`, `SourcePosition`, the
  `diagnostic` module and, with `step`, `ReadFailure` and `SyntaxLocation`.

### Fixed (#617)

- Through ifc-step, `next_id` after a read is above every declared and
  referenced id.

Semver: patch (additive)

### Added (#455)

- With `material` and `geometry-select`: `material_layer_bounds(model, product)`: the boundary planes of each material layer of a layered wall, slab or plate in its object frame, in metres, with each layer's material; `Ok(None)` when the product's material is no `IfcMaterialLayerSetUsage`; `LayerBoundsError`.

Semver: patch (additive).

### Added (#487)

- Property edits can read their numbers in SI (#487): `InputUnits` (`Raw`, the default, writes as given; `Si` converts), `PropertyEditOptions`, `stage_property_edits_with` and `apply_property_edits_with`, and `PropertyEditFailure::UnitConversion`. A real of a measure with a verified unit is converted into the property's stated unit, else the project unit; a project that declares none is refused, as are unmapped measures, offset units and non-finite numbers. The existing functions are unchanged.
- Through `ifc-properties`: `properties::si_conversion`, `si_to_project` and `ConversionUnit::coherent_si`. (#487) Semver: patch (additive).

### Added (#483)

- `AuthorOp::ReassignClass` changes an `IfcObject`'s class in place in a checked batch, keeping its id, file position, `GlobalId` and relationships, with exact undo. Attributes move by name; a carried value the new class does not admit (a `PredefinedType` outside its enumeration) is refused; set attributes the new class lacks are refused with `AuthoringFailure::AttributesDropped` unless `ReassignClassOptions::drop_unmapped`; a relationship the new class cannot hold is refused (`WrongReferenceType`, `RelationshipLost`, `InverseCardinality`, and `TypeRuleChanged` for a typed object whose type rule would change). `ReassignReport` in `AuthoringOutcome::reassignments` and `StagedAuthoring::reassignments` names what was dropped. `WHERE` rules are not evaluated, neither the entity's nor its referrers' (a `.PHYSICAL.` `IfcRelSpaceBoundary` accepts a wall moved to `IfcVirtualElement`). A class with fewer attributes than the record is refused with `UnsupportedReassignment` (#634).

## [0.39.6] - 2026-11-03

### Added (#624)

- With `style` and `properties`: `material_fills_by_context(model, material)`, `material_fill_for_view(model, material, target_view)`, and `FillResolver`, which binds the release and resolves the project units once for many materials.

Semver: patch (additive).

## [0.39.5] - 2026-10-30

### Added (#597)

- With `style` and `properties`: `material_fill(model, material)`, a material's cut fill as hatch line families in metres and radians with the project units resolved exactly, `material_fills(model, material)` for the fills per representation context (cut and projection views), `fill_area_style(model, style)` for a bare fill area style, `project_style_units(model)` for callers resolving many materials, and `MaterialFillError`.
### Changed (#609)

- Through ifc-material 0.6.4: a product whose own or whose type's several
  `IfcRelAssociatesMaterial` name one material is coloured by it instead of
  refused with `MaterialError::AmbiguousAssignment`. `material::MaterialIndex`
  resolves the material of many products in one pass.

Semver: patch (additive).

## [0.39.4] - 2026-10-29

### Fixed (#608)

- `product_meshes` and `product_colours` of a subset cost the subset, also
  inside `Model::preview` (152 ms to under 0.1 ms at 50,000 walls). The colour
  resolver builds the model's reverse index on first use and finds style,
  material and shape-aspect records through it; the other representation
  purposes no longer build a resolver. Whole-model colours with per-object
  materials are no longer quadratic. A malformed style, material or aspect
  record elsewhere no longer refuses every product.

## [0.39.3] - 2026-10-29

### Added (#595)

- `Model::preview` (from `ifc-model` 0.4.4); the `authoring` bench measures it
  against a clone.

## [0.39.2] - 2026-10-29

### Fixed (#596)

- A layer, profile or constituent set, or an IFC2X3 `IfcMaterialList`,
  naming several materials no longer refuses the product before looking at
  them: with no styled material it has no colour, with all styled
  materials agreeing on rgb and transparency it takes that colour, and
  anything else (differing styles, or a mix of styled and unstyled
  materials) is `ColourError::AmbiguousMaterial`.

Semver: patch.

## [0.39.1] - 2026-10-28

### Changed (#587)

- Staging a checked authoring batch costs the batch, not the model: the
  planner reads the model's own reverse and GlobalId indexes (`ifc-model`),
  indexes its own records, and appends the objects of a type assignment to
  the relationship in place. The `authoring` bench measures it.

### Fixed (#587)

- A base `GlobalId` held by several `IfcRoot`s is refused while any of them
  remains in the model, naming the lowest id; before, one holder chosen by
  hash order was all the check saw.

Semver: patch.

## [0.39.0] - 2026-10-28

### Changed (#585)

- A model whose units do not resolve refuses every product of
  `product_placements`, `product_meshes`, `product_meshes_for`,
  `product_curves` and `product_graphs` with the unit error, instead of
  placing it in metres; return shapes are unchanged. The re-exported
  `geometry` module carries `ifc-geometry`'s breaking `units` change
  (`units::resolve` is fallible, `UnitScale::angle_to_radians` is an
  `Option`, `UnitScale::default()` is `UnitScale::SI`).

Semver: breaking through the re-exported `geometry` module (0.x minor).

## [0.38.2] - 2026-10-28

### Changed

- Copyright holder in NOTICE and licence texts is rheonda.

## [0.38.1] - 2026-10-28

### Changed

- Licence: `AGPL-3.0-or-later OR LicenseRef-Commercial` (was `AGPL-3.0-or-later`); a commercial licence is available from the copyright holder. See LICENSING.md.

Semver: patch.

## [0.38.0] - 2026-10-27

### Changed (breaking) (#573)

- `fresh_seed()` returns `Result<u128, GuidError>`, drawn from `new_guid`'s
  source: the operating system natively, `crypto.getRandomValues` on
  `wasm32-unknown-unknown` with `js-random`. Without `js-random` there it
  refuses with `GuidError::NoRandomSource`; a host without a generator
  (Node 18) gives `GuidError::RandomSourceFailed`.

### Fixed (#573)

- On `wasm32-unknown-unknown` `fresh_seed` was a counter from 0 per page
  load, so a model reopened in a new session drew seeds it already held and
  its first edit was refused with `SeedReused`.

Semver: breaking (minor while 0.x), released in 0.38.0 with #548 and #559.

### Added (#566)

- `release_catalog(SchemaVersion) -> Result<Catalog, ReleaseCatalogError>`
  and `release_edition(SchemaVersion) -> Option<CatalogEdition>`, behind
  `schema-api` (any release feature) and `property-catalog` or
  `property-catalog-runtime`: the PSD/QTO catalog a release reads -- IFC2X3
  TC1 as published, IFC4 ADD2 TC1 and IFC4X3 ADD2 corrected -- the policy
  property edits and `validate` now share, so an authoring check made before
  a product exists cannot disagree with them. `ReleaseCatalogError` is
  `NoCatalog`, `NotInstalled { edition }` or `Unreadable { edition, reason }`.

### Fixed (#565)

- Through the re-exported `AuthorError`: an enumeration constant that is not
  a member of the declared release's enumeration is refused with
  `NotEnumerationMember` (`ifc-author`). A cross-release append surfaces it
  as `IncompatibleRelease` (bindings: unsupported-schema); build, set and
  copy report an invalid value.

### Changed (breaking) (#465)

- Through the re-exported `Model`: `header_mut` bumps the revision, so a
  `Transaction` opened before a header edit is refused at commit with
  `Conflict::StaleRevision`; revisions are process-unique rather than
  per-model counters, so a transaction or inverse made against another model
  is refused (`ifc-model` 0.4.0).

### Added (#465)

- Re-exports `History`, `HistoryError`, `Inverse`, `InverseError` and
  `Restored` from `ifc-model`: `History::track` around `apply_authoring`
  (or any change) makes it undoable with byte-identical restoration.

### Changed (#559)

- The `GlobalId`s a property edit derives for the sets and relationships it
  creates derive from a caller seed, the object's `GlobalId`, the set name,
  the record's role and its count among the batch's records of that object,
  set and role, no longer from the model's next free id. The same edits
  under the same seed give the same `GlobalId`s after a write/read cycle
  that shifts the next id, so a journal of property edits replays to the
  same identities.
- `stage_property_edits` and `apply_property_edits` take that `seed`, and
  so does every write that may create a set: `SelectorIndex::stage_set_value`,
  `selector::set_value`, `SelectorIndex::plan_text_edits`,
  `selector::apply_text_edits`, `sheet::plan_import` and `sheet::import`
  (an attribute write ignores it).
- `fresh_seed` is available in every build, no longer only with `authoring`.

### Added (#559)

- `PropertyEditFailure::SeedReused`, raised when a derived `GlobalId` is
  held by an entity the batch leaves in the model (the seed named an
  earlier batch's records). A seed may edit other objects or sets, and may
  be used again once its records are removed.

Semver: breaking (minor while 0.x), released with #548 in 0.38.0: the
property-edit, selector-write and sheet-import entry points take a seed,
the same edit of the same file no longer gives the same `GlobalId`s, and
`SeedReused` is a new variant of the `#[non_exhaustive]` `PropertyEditFailure`.

### Changed (#548)

- The `GlobalId`s a batch derives (an `IfcRoot` created without one, every
  relationship a builder writes, copies) derive from the seed, the
  operation's position in the batch, the created entity's type and its
  count among that type in the operation, no longer from the entity id; an
  `apply_append` derives from the seed, the type and the count. The same
  seed and operations give the same `GlobalId`s after a write/read cycle
  that shifts the next id, so a journal of batches replays to the same
  identities. An `AssignType` that joins an existing relationship derives
  none.

### Added (#548)

- `AuthoringFailure::SeedReused`, raised when a derived `GlobalId` is held
  by an entity of the model (the seed named an earlier batch). A seed whose
  entities were all removed may be used again.

Semver: breaking (minor while 0.x): a fixed seed gives other `GlobalId`s than
0.37.0, and a batch that reuses a seed may now be refused; `SeedReused` is a
new variant of the `#[non_exhaustive]` `AuthoringFailure`. The hosts draw a
fresh seed per batch (the browser from `Math.random`).

### Fixed (#534)

- `AuthorOp::AssignType` on a type that already has an
  `IfcRelDefinesByType` adds the objects to that relationship's
  `RelatedObjects` instead of creating a second one, which broke
  `IfcTypeObject.Types SET [0:1]` (`ObjectTypeOf` in IFC2X3). The op
  produces the existing relationship's id, and `owner_history` applies
  only to a relationship that is created. An object typed by another type
  is still refused unless `replace`. A relationship whose `RelatedObjects`
  is not a list is refused with `InvalidRelationship`, not rewritten.

### Added (#537)

- `ReleaseCatalog` gives `ifc-validate` the member templates of the
  embedded or installed PSD/QTO catalog, so `validate` reports
  `property.undeclared_member` and `property.member_type` warnings for
  the members of a catalog set. A set kind the build does not know gives no
  template, and its members are reported as not checked.

Semver: minor; it re-exports `ifc-validate` 0.8.0 and its new findings.

### Fixed (#537)

- The property writer's template check accepts any type a declared SELECT
  (`IfcValue`) closes over, as `validate` does; it refused them before.

### Changed (#539, tests)

Semver: no release on its own. No code change.

- The #469 corpus test `length_unit_corpus.rs` sums mesh volumes about
  each body's first vertex rather than the world origin, where triple
  products at georeferenced coordinates cancelled catastrophically. The
  29 products it skipped as ill-conditioned (blamed on booleans decided
  by the last bit) were that measuring artefact: the skip list is
  removed, and all 181 meshed products are compared and agree after
  converting to feet.

## [0.37.0] - 2026-10-20

### Added (#479, copy and append)

- `AuthorOp::CopyProduct { product, options }` copies an `IfcProduct` or
  `IfcTypeObject` with what `RemoveProduct` would remove with it, by the
  #478 cascade's own reference count, and shares what it would keep. Copied,
  with new `GlobalId`s: the product; its `ObjectPlacement` (relative to the
  same parent; `CopyPlacement::Offset` moves it in the parent's frame,
  `CopyPlacement::At` replaces it); its representation by
  `CopyRepresentation`'s rules (a type's representation maps with their
  origins); the property and quantity sets only it is defined by; its
  material usage; its ports; and, by `CopyProductOptions::openings` and
  `fillings` (both on), its openings and their fillings, placed relative to
  the copied placements. Shared, the copy joining the original's
  relationship: its type assignment, shared property sets, classification,
  document and library references, groups, layers and, by `container` and
  `aggregate` (both on), its spatial container and its whole.
  Relationships that would bind another object (connections, space
  boundaries, parts, a type's occurrences) are skipped and reported.
  Entities a `UNIQUE` rule binds (`IfcPropertyEnumeration`,
  `IfcApplication`) are always shared.
- `AuthorOp::CopyEntity { entity, policy }`: a deep copy along attributes by
  an explicit `CopyPolicy` (classes always copied, always shared; other
  `IfcRoot`s and definitions shared unless asked).
- `CopyReport` (copied, reused, joined, skipped, regenerated, each original
  with its copy) in `AuthoringOutcome::copies` and `StagedAuthoring::copies`.
- `apply_append` and `stage_append` copy entities of another model with
  their closure: what they reference, their property sets, type, material,
  classification, openings, fillings and ports, and what attaches to their
  geometry; relationships to objects not copied are skipped. Equal units,
  contexts, owner history, materials and styles are reused
  (`ReuseOptions`); `GlobalIdMode` keeps, merges by identity (joining the
  target's relationships) or regenerates `GlobalId`s. Attributes move by
  name between releases.
- `AuthoringFailure::UnsupportedCopy`, `IncompatibleRelease` (a type,
  attribute or enumeration constant the target release lacks; never
  dropped) and `UnitMismatch` (differing length or plane angle units; the
  message points at unit conversion, #469).

### Changed (#479)

- The operation options moved from `authoring/op.rs` into their own module
  under the 800-line cap; every public path is unchanged.

Semver: additive (`AuthorOp`, `AuthoringFailure`, `AuthoringOutcome` and
`StagedAuthoring` are `#[non_exhaustive]`): minor.

### Added (#461, #511)

- Feature `validate-express`: `ifc::validate::express`, the EXPRESS rule
  evaluator of `ifc-validate` (every WHERE rule, type rule and global rule
  of a release, from the `.exp` text the caller supplies). In `full`.
- `ifc::validate` is a module re-exporting `ifc-validate` whole. With
  `property-catalog` or `property-catalog-runtime`, its `validate`,
  `validate_with`, `validate_declared` and `validate_with_options` check
  `Pset_`/`Qto_` set names against the declared release's catalog
  (`ReleaseCatalog`): a set the catalog does not define is a
  `property.reserved_set_name` warning. Without a catalog the names are
  reported once as unsupported.

Semver: minor.

### Added (#469)

- `convert_length_unit` and `stage_length_unit_conversion`: rescale every
  length-dimensioned value of a model to a new project length unit (an SI
  `METRE` with any prefix, or `inch`, `foot`, `yard`, `mile`, `US survey
  foot`) as one checked transaction. Which values are lengths, areas and
  volumes comes from the declared release's tables (IFC2X3, IFC4, IFC4X3),
  through every attribute, aggregate and typed `SELECT` value: geometry,
  placements, profiles, quantities and property values. Values with a unit
  of their own keep it. Every `REAL` and `IfcParameterValue` attribute of
  the three releases is reviewed (a test fails on an unreviewed one):
  `IfcGeometricRepresentationContext.Precision` rescales, light
  attenuations rescale inversely, parameter values follow their curve or
  surface (kept on lines, conics, polylines, B-splines, clothoids and
  composite curves of those; rescaled on planes and along a cylinder's
  axis). Georeferencing keeps map coordinates in a `MapUnit` and rescales
  `Scale`; IFC2X3 `ePSet_MapConversion` likewise. Areas and volumes follow
  the length unit by default (`LengthUnitOptions`). Refused, each by
  name, with nothing written (`LengthUnitError::Refused`): parameter
  values on curves whose parameter space IFC leaves undefined (other
  spirals, `IfcCurveSegment`, `IfcOffsetCurveByDistances`), p-curves on
  curved surfaces, `IfcPolynomialCurve` coefficients, texture generator
  parameters, untyped numbers in a `SELECT`, contexts with their own
  units. The `LengthUnitReport` lists what was rescaled and kept.
  Verified over the fixture corpus: a millimetre-metre round trip restores
  every value, compiled geometry agrees in metres after converting to
  feet, and validation findings are unchanged.

Semver: minor (additions).

### Added (#472, #474, values by path as text and tables)

- `ifc::selector::value_text` writes a `SelectedValue` as the text of one
  cell (`TRUE`, the shortest decimal of a real, `#12`, a null text), and
  `SelectorIndex::plan_text_edits` plans many `TextEdit`s (entity, path,
  text) as one transaction: each text read as a value of its target's
  declared type (attributes) or stated type (properties), `IFCLABEL(F90)`
  naming one where nothing states it; a value already held left alone;
  every refusal collected as an `EditRefusal` naming its edit. An
  `EditPlan` lists each `PlannedChange` (target, before, after) and
  commits as one transaction, refused if the model changed since.
  `apply_text_edits` plans and commits.
- `SelectorError::InvalidText` and `SelectorError::ConflictingWrite`
  (the enum is `#[non_exhaustive]`).
- `ifc::sheet` (feature `sheet`, implies `selector`): `export` writes
  entities by value paths as a `Sheet` keyed by `GlobalId` or `id`
  (`KeyColumn`, `SheetOptions` with a null text); `plan_import` reads a
  sheet back by key into an `ImportPlan` of `CellChange`s, or every
  `SheetRefusal` by row and column (header spans, missing, empty,
  unknown, ambiguous and repeated keys, ragged rows, per-cell write
  refusals); `import` commits it as one transaction. An unchanged sheet
  plans no change and commits nothing. `Sheet::read` and `Sheet::write`
  take CSV (RFC 4180) and TSV with escapes; XLSX with feature
  `sheet-xlsx`, through `rust_xlsxwriter` 0.100 and `calamine` 0.37 (pure
  Rust, on the `zip` 9 and `quick-xml` 0.42 already in the tree, no
  default features), every cell written as text. `full` includes
  `sheet-xlsx`.

Semver: minor (additive).

### Changed (#512)

- `product_curves` reads a representation that also holds text or a fill
  area. A dimension `IfcAnnotation` (its lines as `IfcPolyline`s, its
  value as an `IfcTextLiteralWithExtent`) was refused as a whole; its
  lines now come back as polylines, and each `IfcTextLiteral`,
  `IfcTextLiteralWithExtent` and `IfcAnnotationFillArea` of the
  representation is listed in the new `ProductCurves::skipped` (a
  `SkippedItem`: the item and its `NonCurveItem` kind), not drawn and not
  a refusal. Read those items with `ifc_style::StyleView`. Any other item
  that cannot be lowered still refuses the product.
- `SkippedItem` and `NonCurveItem` are re-exported from `ifc-geometry`.

Semver: minor. `ProductCurves` is `#[non_exhaustive]` and gains a field;
products that were refused now return their curves.

### Changed (#467)

- `validate::validate_declared` refuses a file declaring `IFC4X3_TC1` or
  `IFC4X3_ADD1` as `ValidateError::UnpublishedSchema`, as
  `ifc_validate::validate_declared` does: a release buildingSMART
  publishes no EXPRESS for, never validated as IFC4X3 ADD2.

Semver: minor, following `ifc-validate`.

## [0.36.0] - 2026-10-18

### Changed (#506, #509)

- Requires `ifc-geometry` with #506 and #509 (`axiolid-mesh-compile`
  0.3.28). `product_curves` returns certified polylines for trimmed,
  composite, offset and intrinsic curves; a curve the reference compiler
  has no certified polyline for is refused as
  `GeometryError::CompilationRefused` with its reason, naming the product.
  `product_meshes` compiles advanced B-reps whose edges cover part of
  their line, circle or ellipse, with either `SameSense`.
- `geometry::GeometryError::PolylineUnsupported` and
  `geometry::compile::UnpolylinedCurve`, re-exported from `ifc-geometry`,
  are gone.

Semver: minor, following the dependency.

## [0.35.0] - 2026-10-16

### Changed (#515, #519)

- Requires `ifc-geometry` with #515: every `IfcPolygonalBoundedHalfSpace`
  lowers to Axiolid's `BoundedHalfSpaceAlongZ`, its prism along
  `Position`'s Z (axiolid/kernel#321). Oblique clips, such as gable walls
  under sloped roofs, mesh and compile exactly, non-convex and arc
  boundaries included; `product_meshes` cuts small clips over tall
  subjects to their full depth (axiolid/kernel#325, #519).
  `product_graphs` labels a payload with such a clip wire format 1.4
  (`axiolid-model` 0.3.14); every other payload keeps its version and
  bytes.

Semver: minor, following the dependency.

## [0.34.0] - 2026-10-14

### Added (#458, curves and surfaces as output primitives)

Semver: minor (additive; `ProductMesh` is `#[non_exhaustive]`).

- `product_curves(model, products, purpose)` (feature `mesh`): each
  product's curves for a `RepresentationPurpose` as `ProductCurves`
  (world placement, one `ProductPolyline` per curve: the IFC `curve`,
  `f32` positions relative to the placement, `closed`, `chord_bound` and
  `chord_requested`). `Plan` takes the drawing curves (`Plan`, then
  `Annotation`, `FootPrint`, `Axis`), and `Axis`, `FootPrint`,
  `Annotation` one identifier. A trimmed, composite, offset or intrinsic
  curve refuses the product with `GeometryError::PolylineUnsupported`
  until the reference compiler polylines it (#506).
- `product_meshes_for(model, products, purpose)`: the surfaces and solids
  of another representation, such as `Surface`, as one mesh; its curves
  are left to `product_curves`. `product_meshes` is it with `Body`.
- `ProductMesh::closure`: `Solid`, `Surface` (an area, no volume) or
  `Unknown` for an empty mesh. Only a Body mesh resolves a colour; a mesh
  of another representation carries `Ok(None)`.
- `RepresentationPurpose` and `select_product_representation` are
  re-exported at the root.

### Changed (#458)

- A Body whose items mix curves with solids or surfaces now meshes those
  and leaves the curves to `product_curves`; before, the reference backend
  refused the whole Body. A Body with no curves meshes exactly as before.


## [0.33.0] - 2026-10-14

### Changed

- Requires `ifc-author` 0.3.2, whose builder accepts nested aggregates
  that the #481 representation ops write.

### Added (#462, INVERSE attributes by name)

- `attribute_value_by_name(&model, schema, &reverse, id, name)` reads an
  explicit attribute (`AttributeValue::Explicit`) or an `INVERSE` one
  (`AttributeValue::Inverse`): every referrer whose type is the `FOR`
  entity or a subtype in the declared release and whose `FOR` attribute
  (the slot that release gives it) holds the entity, directly or as an
  aggregate member, read from a `ReverseIndex` the caller builds once.
  `InverseValue::Aggregate(ids)` for a `SET` or `BAG`, `SET [0:1]`
  included (zero or one id, never unwrapped), in ascending id order;
  `InverseValue::Single(Option<EntityId>)` for a non-aggregate inverse
  (`VoidsElements`, IFC2X3's `IfcGroup.IsGroupedBy`), refused with
  `NamedAttributeError::InverseCardinality` naming every referrer when
  more than one references it. Both enums are `#[non_exhaustive]`.
- `inverse_slots(schema, type_name)` and `inverse_slot(..)`: every
  `INVERSE` attribute of a type, inherited first, as `InverseSlot` (name,
  `FOR` entity and attribute, aggregation with `lower()`/`upper()`,
  declaring entity); a subtype's redeclaration replaces the inherited one.
  The bundled tables' answers equal the normative EXPRESS's for every
  entity of IFC2X3, IFC4 and IFC4X3 (a spec-backed test).
- `total_inverses(&reverse, id)`: the distinct entities referencing one
  (IfcOpenShell's `get_total_inverses`). `ReverseIndex` and `Referrer`
  are re-exported at the root; `ReverseIndex::referrers` is the
  `get_inverse(.., with_attribute_indices=True)` equivalent.

### Changed (#462)

- `attribute_slot`, `attribute_by_name`, `set_attribute_by_name` and
  `attribute_type` refuse an `INVERSE` name with the new
  `NamedAttributeError::InverseAttribute` instead of `UnknownAttribute`;
  `UnknownAttribute` now reads "has no attribute".

Semver: additive (`NamedAttributeError` is `#[non_exhaustive]`), a minor
release while 0.x.

### Added (#481, shape representations)

- `AuthorOp::ShapeRepresentation { context, items, identifier,
  representation_type }` assembles an `IfcShapeRepresentation` of existing
  items in a geometric representation context. A given
  `RepresentationType` is checked against the items by the declared
  release's `IfcShapeRepresentationTypes` (`CorrectItemsForType`, IFC2X3
  `WR24`), transcribed per release family (IFC2X3; IFC4, IFC4X1, IFC4X2;
  IFC4X3), with `IfcCurve.Dim` derived as `IfcCurveDim` does; without one,
  the most specific listed type admitting every item is inferred. A label
  the release does not list is written as given (its rule returns `?`).
  The identifier defaults to the context's `ContextIdentifier` and is
  required from IFC4 on (`HasRepresentationIdentifier`); `CorrectContext`
  and `NoTopologicalItem` are checked.
- `AuthorOp::AssignRepresentation { representation, to }`: to an
  `IfcProduct`, appended to its `IfcProductDefinitionShape` (created when
  missing; produces it); to an `IfcTypeProduct`, wrapped in a new
  `IfcRepresentationMap` at the origin and appended to `RepresentationMaps`
  (produces the map). A representation already in a product shape,
  representation map or shape aspect is refused (`IfcShapeModel.WR11`).
- `AuthorOp::UnassignRepresentation { representation, from }`: off the
  product shape (an emptied one goes, with its shape aspects, and the
  product's `Representation` is unset) or the type (its map goes with its
  origin); the representation stays, unassigned. Reports what went.
- `AuthorOp::CopyRepresentation { representation }`: a copy of every
  representation item and profile definition it reaches, and of the styled
  items and colour or texture maps attached to them; the context, styles,
  presentation items, the type maps mapped items map and every other
  resource are shared. The copy joins the original's layers.
- `AuthorOp::RemoveRepresentation { representation }`: taken off its uses,
  then removed by the #478 cascade, shared items, profiles, points and
  styles kept and reported. `AuthoringOutcome::reports` and
  `StagedAuthoring::reports` carry the report of an unassignment or a
  representation removal.
- `AuthoringFailure::RepresentationTypeMismatch`, `NoRepresentationType`,
  `UndecidableRepresentationType`, `MissingRepresentationIdentifier`,
  `InvalidRepresentationItem`, `SharedProductShape` and `NotAssigned`.

Semver: additive (`AuthorOp` and `AuthoringFailure` are
`#[non_exhaustive]`): minor.

### Added (#464, selector query language)

- `ifc::selector` (feature `selector`; in `full`): a selector grammar,
  version 1.0 (`GRAMMAR_VERSION`), close to IfcOpenShell's
  `util.selector`: class facets (subtypes included) and `GlobalId` facets
  with `!` negation, explicit attribute facets, property and quantity
  facets (`Pset_WallCommon.FireRating=F90`, names or `/patterns/`),
  `type`, `material`, `classification`, `location` (alias `container`)
  and `group` keywords, `query:` value paths, comparisons `=`, `!=`, `*=`,
  `!*=`, `>`, `>=`, `<`, `<=` against text, numbers, `NULL`, `TRUE`,
  `FALSE` and patterns, `,` facet lists, `+` unions and `/* */` comments.
  `Selector::parse` and `ValuePath::parse` give a typed AST that prints
  back in canonical form; every `ParseError` carries the byte span it
  refuses.
- `SelectorIndex` evaluates a selector (`select`, `select_from`) over the
  model's type index, a `GlobalIdIndex`, the exact resolver's
  `PropertyIndex` (feature `properties`; `FeatureDisabled` without) and
  one scan per relationship kind, each built on first use. A class or
  attribute the release does not declare is refused with its span before
  any entity is read; contradictory or dangling relationships are
  refused, never skipped. Results are in ascending id order.
- Values by path (`SelectorIndex::value`, `get_value`): attributes,
  property sets and properties, `type`, `material(s)`, `container`,
  `parent`, `space`, `storey`, `building`, `site`, `occurrences`,
  `classification`, `group`, `class`, `id`, `predefined_type`, `count`
  and list indices, as `SelectedValue`s.
- Writes by path (`set_value`, `SelectorIndex::stage_set_value`,
  `set_targets`, `stage_attributes`, `property_edits`): an attribute of
  every entity the path reaches, checked against its declared type in the
  release, or a property through the checked property edit, staged on one
  transaction; `SelectorError` names every refusal.
- Depends on `regex-lite` (optional, with `selector`).

Semver: minor (additive).

### Added (#480, type propagation on assignment)

- `AuthorOp::AssignType` takes `options: AssignTypeOptions`. With
  `map_representations`, each of the type's `RepresentationMaps` is mapped
  onto every object as an `IfcShapeRepresentation` (the map's context and
  `RepresentationIdentifier`, `RepresentationType` `MappedRepresentation`)
  holding one `IfcMappedItem`, whose `MappingTarget` is `mapping_target`
  or a fresh identity `IfcCartesianTransformationOperator3D` (`2D` for a
  2D `MappingOrigin`); the representations join the object's
  `IfcProductDefinitionShape`, created when it has none. With
  `material_usage`, an `IfcMaterialLayerSetUsage` (`LayerSetDirection`
  from `layer_set_direction` or the class: `AXIS2` for `IfcWall`, `AXIS3`
  for `IfcSlab` and `IfcPlate`, as the IFC4 ADD2 TC1 documentation fixes
  them; `POSITIVE`; offset 0) or an `IfcMaterialProfileSetUsage` (no
  `CardinalPoint`) is derived from the type's set, one per object in its
  own `IfcRelAssociatesMaterial`; any other material applies through the
  type. `predefined_type: PredefinedTypeMode` is `Ignore` (default),
  `Validate` (refuse an object whose own `PredefinedType` is set, not
  `NOTDEFINED` and differs from the one the type provides; `USERDEFINED`
  compares `ObjectType` with the type's `ElementType`) or `Sync` (unset
  the object's, and its `USERDEFINED` `ObjectType`, where the type
  provides one). `replace` unassigns each object's previous type: it
  leaves its `IfcRelDefinesByType` (removed when emptied), and the
  representations mapped from the previous type's maps and the usage
  derived from its set are removed with what only they use, by the #478
  cascade's ownership rules. `AssignTypeOptions::propagate()` sets the
  three propagations.
- `AuthorOp::Contain` and `AuthorOp::Aggregate` take
  `options: RelateOptions` with `replace`, which moves an object out of
  its previous container or whole instead of refusing it.
- `AssignTypeOptions`, `RelateOptions`, `PredefinedTypeMode`, `LayerAxis`.
- `AuthoringFailure::RepresentationConflict`,
  `UnsupportedRepresentationMap`, `MaterialUsageUndetermined` and
  `PredefinedTypeConflict`; a material on an object that already has one
  is `AlreadyRelated` with `IFCRELASSOCIATESMATERIAL`.

Refusing a second type, container or parent stays the default, and every
option is off by default: a batch that sets none writes what it wrote
before. Semver: minor while 0.x. The three operations gain a field, so a
struct literal of them needs `options` (`AssignTypeOptions::new()`,
`RelateOptions::new()`); new variants of `#[non_exhaustive]` enums and new
`#[non_exhaustive]` types are additive.

## [0.32.0] - 2026-10-13

### Added (#478, cascading delete and purge)

- `AuthorOp::RemoveProduct { product, options }` removes an `IfcProduct` or
  `IfcTypeObject` with everything it solely owns: its `ObjectPlacement`,
  its representation down to the items nothing else uses, the property and
  quantity sets only it is defined by with their properties, its material
  usage (not the material definitions), its openings (each with the same
  cascade) and its ports (nested, or connected in IFC2X3), and every
  relationship left without an end. "Solely owned" is a reference count
  over the batch's view (the base model's `ReverseIndex`, corrected for
  the batch's own changes), taken to a fixed point; a relationship that
  only loses a list member and a presentation layer assignment do not
  count, a styled item and a shape aspect go with what they attach to.
  Shared data is kept: a property set another object uses, a type's
  representation maps, a style or point used elsewhere; so are related
  objects (the type, the container, the fillings of a removed opening) and
  definitions (material definitions, classification references, units,
  contexts, the owner history).
- `RemoveProductOptions` (`#[non_exhaustive]`): `rebase_placements`
  re-bases placements relative to a removed placement onto its nearest
  kept ancestor with the composed `IfcAxis2Placement3D` transform, so
  nothing moves; `untype_occurrences` lets a type object with occurrences
  go, removing its `IfcRelDefinesByType`.
- `AuthorOp::Purge(PurgeOptions)`: without classes, every resource entity
  no `IfcRoot` reaches, nor annotates something reached (styled items,
  layer assignments, shape aspects, resource relationships, coordinate
  operations); with classes, the unreferenced entities of those classes.
  `IfcRoot`s (`include_roots`; `IfcProject` only when named), the owner
  history with its actors (`include_owner_history`) and, by default,
  representation contexts are kept unless asked.
- `RemovalReport` (`removed`, `kept` with a `KeepReason` and the `users`
  of a shared entity, `detached`, `rebased`), `RemovedEntity`,
  `KeptEntity`, `KeepReason` (`Shared`, `RelatedObject`, `Definition`,
  `Protected`): `AuthoringOutcome::reports` and `StagedAuthoring::reports`
  carry one per operation, so staging a batch is the dry run.
- `AuthoringFailure::PlacementHasDependents`, `TypeHasOccurrences` and
  `UnsupportedRebase`.

### Changed (#478)

- The authoring batch reads who references an entity from the base
  model's `ReverseIndex`, built once per batch on the first removal,
  instead of scanning the model per lookup.

Semver: additive (new variants of `#[non_exhaustive]` enums, new fields of
`#[non_exhaustive]` structs), a minor release while 0.x.

### Added (#450)

- ifcZIP, behind the new `zip` feature (on in `full`): `ifc::ifczip`
  reads an archive holding one STEP or ifcXML model at its root
  (buildingSMART implementation agreement CV-2x3-154), the inner format
  and the ifcXML layout detected from the content, through the existing
  codecs (`read`, `extract`, `read_entry`), and writes one Deflate entry
  (`write`, `pack`), reproducibly. Refusals are typed
  (`IfcZipError`): `Malformed`, `NoModel`, `SeveralModels`,
  `UnknownInnerFormat`, `Encrypted`, `UnsupportedCompression` (anything
  but Stored and Deflate), `BudgetExceeded` and `CodecNotCompiled`.
  Decompression is bounded by a `Budget`, absolute (4 GiB) and as a ratio
  to the compressed size (200, above 1 MiB), checked against the declared
  size and again while inflating.
- `ifczip::IfcZipCodec` puts ifcZIP behind the `Codec` interface: `codecs()` lists
  it and `read_path` reads `.ifczip` (an archive is recognized by its ZIP
  signature; without the feature it is refused as `WrongFormat` naming
  the feature).
- `xml_layout::declared_xml_layout` and `DeclaredXmlLayout` (feature
  `ifcxml`): the
  ifcXML layout a document's root declares, and whether its attributes
  are named by position, for readers handed a document without its
  layout.
- Dependencies: `zip` 9 with every default off and Deflate alone, through
  `flate2`'s pure-Rust miniz_oxide backend; only with `zip`.

Semver: minor (additive; new feature and items).

### Added (#449)

- Feature `colour` (`geometry-select`, `style`, `material`):
  `product_colours(model, products)` and `ColourResolver`
  (`product_colour`, `item_colours`) resolve the surface colour of each
  product's Body. Each item takes its own `IfcStyledItem`, then its styled
  presentation layer (a boolean result its `FirstOperand`'s, a mapped item
  its enclosing `IfcMappedItem`'s), then the
  `IfcMaterialDefinitionRepresentation` of the material the product, or
  its type, is made of. An `IfcMaterial`, a layer or profile and its
  material, layer and profile sets and their usages naming one material,
  IFC2X3's `IfcMaterialList` of one material, and constituent sets by
  item (the constituent whose `IfcShapeAspect` names the item) resolve. A
  set of several materials is `ColourError::AmbiguousMaterial`, never its
  first member; Body items that differ are `ColourError::ItemsDiffer`. The
  colour carries its source (`ColourSource`: styled item, layer,
  material).
- `ProductMesh::colour` (`mesh` now implies `colour`): each mesh's colour,
  or its typed `ColourError`, which never refuses the mesh. Positions and
  indices are unchanged.

Semver: additive (`ProductMesh` is `#[non_exhaustive]`), a minor release
while 0.x.

### Added (#463, GlobalIds, types and openings)

- `GlobalIdIndex::build(&model, schema)`: every `IfcRoot` by `GlobalId`,
  read once (O(n), only `IfcRoot`s decoded; the slot looked up by name in
  the release's table). `get(&Guid)` is `Ok(Some(id))`, `Ok(None)`, or
  `Err(DuplicateGlobalId { global_id, entities })` naming every holder in
  file order: a duplicated `GlobalId` is never answered with one of them.
  `duplicates()` lists them all and `invalid()` the `IfcRoot`s whose
  `GlobalId` is unset or malformed. `by_guid(&model, schema, &guid)` answers
  one lookup by a single scan. Behind `schema-api`.
- `type_of(model, schema, occurrence)`, `occurrences_of(.., type_object)`,
  `openings_of(.., element)`, `fillings_of(.., opening)` and
  `voided_element_of(.., opening)`, read forward from
  `IfcRelDefinesByType` (in IFC2X3 too, whose `IsDefinedBy` mixes it with
  property sets), `IfcRelVoidsElement` and `IfcRelFillsElement`, slots by
  attribute name. Each refuses with `ObjectRelationError`
  (`#[non_exhaustive]`): `MissingEntity`, `WrongEntityType`, `Malformed`,
  `MissingReference`, and `Ambiguous` for two types of one object or two
  hosts of one opening, where the schema allows one. Behind `schema-api`.
- `new_guid()`: a random RFC 9562 version-4 `GlobalId` from the operating
  system (`getrandom` 0.3, already linked natively through `ahash`), or
  `GuidError` (`#[non_exhaustive]`). On `wasm32-unknown-unknown` the new
  `js-random` feature links getrandom's JavaScript backend
  (`crypto.getRandomValues`, no `RUSTFLAGS` needed); without it there the
  call refuses with `GuidError::NoRandomSource`. `name_based_guid(parts)`,
  the version-8 name-based `GlobalId` the property edit and authoring
  already derived theirs with, is public; its output is unchanged and
  pinned by a test. `Guid` is re-exported at the root.

Semver: additive, a minor release while 0.x.

### Changed

- `georeferencing` reads IFC2X3 (#451): the `ePSet_MapConversion` and
  `ePSet_ProjectedCRS` property sets of the project (or else of each site)
  resolve with the project length unit to the same `ProjectToMap` as
  IFC4's entities. An IFC2X3 file used to be refused with
  `UnsupportedSchema`; without the sets it now has an empty list, and a
  malformed or incomplete set is refused with the new `GeorefError`
  variants. Property sets of those names in an IFC4 or IFC4X3 file are not
  read. Requires `ifc-georef` with #451.

Semver: minor. A release that was refused now resolves.

## [0.31.0] - 2026-10-13

### Changed

- Requires `ifc-geometry` 0.25: stations on IfcOffsetCurveByDistances
  bases that lower to OffsetsAtStations lower with seam windows, and an
  offset of an offset is refused by its own name (#443, part). Semver:
  minor, following the dependency.

## [0.30.0] - 2026-10-13

### Changed (#433)

- Requires `ifc-geometry` with #433: an `IfcOffsetCurveByDistances` along a
  bounded basis whose length is a quadrature lowers, continued to the
  basis's ends the kernel measures, and `product_graphs` labels such a
  payload wire format 1.3 (`axiolid-model` 0.3.12, axiolid/kernel#303).
  Every other payload keeps its version and bytes.

Semver: minor, following the dependency.

## [0.29.0] - 2026-10-12

### Changed (#429)

- Requires `ifc-geometry` with #429: sectioned solids and surfaces along
  offsets whose length is a quadrature lower with seam-snapping windows on
  their sections, and `product_graphs` labels those payloads wire format
  1.2 (`axiolid-model` 0.3.11, axiolid/kernel#301). Every other payload
  keeps its version and bytes: 1.0, or 1.1 when a station carries a window.

### Changed (#427)

- Requires `ifc-geometry` with #427: with an evaluator, a linear placement
  on an offset whose length is a quadrature (a kerb beside an alignment, an
  offset beside a clothoid) derives, reading a joint within the model's
  precision from the incoming piece.

Semver: minor, following the dependency.

## [0.28.1] - 2026-10-12

### Fixed (axiolid/kernel#297)

- Requires `axiolid-model` 0.3.10 (through `ifc-geometry`'s `wire`
  feature): `product_graphs` payloads carry the lowest wire format version
  their content needs, 1.0 unless a station carries a seam-snapping
  window, then 1.1. Window-free payloads are labelled 1.0 again, readable
  by `axiolid-model` 0.3.8.

Semver: patch.

## [0.28.0] - 2026-10-10

### Changed

- Requires `ifc-geometry` 0.22: stations on offsets whose length is a
  quadrature lower with Axiolid's seam-snapping window (#423), and
  `product_graphs` encodes with `axiolid-model` 0.3.9, wire format 1.1
  (`ifc::geometry::wire::FORMAT_VERSION`). An envelope carries the lowest
  wire version its content needs: 1.0, or 1.1 when a station carries a
  seam-snapping window; `axiolid-model` 0.3.9 labels every payload 1.1
  (axiolid/kernel#297), and a reader on `axiolid-model` 0.3.8 or older
  refuses 1.1.

Semver: minor, following the dependency.

## [0.27.0] - 2026-10-10

### Added (#367, geometry Level 2, ADR 0021)

- Feature `geometry-wire` (`geometry` plus `ifc-geometry/wire`, in `full`):
  `product_graphs(model, ids)` -> `(EntityId, GeometryResult<ProductGraph>)`
  per product, `ProductGraph { world, graph }`: each product's Body lowered
  into Axiolid's neutral `GeometryGraph` exactly as `product_meshes` lowers
  it, in world coordinates (metres), with its world placement alongside
  and `None` for a product with no Body. Encode a graph in Axiolid's wire
  format 1.0 with `GeometryGraph::to_json` / `to_cbor`
  (`ifc::geometry::wire`). `compiled_features()` reports `geometry-wire`.

Semver: additive (a new opt-in feature), a minor release while 0.x, since
the `ifc-geometry` floor rises.

## [0.26.0] - 2026-10-10

### Changed

- Requires `ifc-geometry` 0.20: linear placements on curve-relation bases
  derive through curve paths (#418), and stations lower on offset-curve
  bases (#414), on Axiolid's wave-3 line. Semver: minor, following the
  dependency.

## [0.25.0] - 2026-10-09

### Changed

- Requires `ifc-alignment` 0.8 and `ifc-geometry` 0.19: a Viennese cant
  bend about a held rail lowers to the banked curve (#364), and derived
  linear placements on a seam take the incoming tangent (#409), on
  Axiolid's wave-2 line. Semver: minor, following the dependencies.

## [0.24.0] - 2026-10-09

### Changed

- Requires `ifc-geometry` 0.18: stations on composite, trimmed and
  station-placed curve bases lower with the seam rule at joints (#346),
  and curve segments placed by IfcAxis2PlacementLinear lower to stations
  (#311, part). Semver: minor, following the dependency.

## [0.23.0] - 2026-10-09

### Changed

- Requires `ifc-geometry` 0.17: polygonal half-space boundaries with
  circular-arc segments lower exactly (#398), on Axiolid's 0.3.16 line.
  Semver: minor, following the dependency.

## [0.22.0] - 2026-10-09

### Changed

- Requires `ifc-geometry` 0.16: stations on seams lower with the incoming
  tangent and runs mitre across seams (#346, part 1), on Axiolid's
  0.3.15 line; the backend comparison example (#31). Semver: minor,
  following the dependency.

## [0.21.0] - 2026-10-09

### Changed

- Requires `ifc-geometry` 0.15: collinear `IfcArcIndex` segments lower as
  straight segments everywhere (#396), and geometry where-rules follow the
  declared release, with IFC2X3 `WRnn` names and the release-only rules
  (#397, #400, #402). Semver: minor, following the dependency.

## [0.20.0] - 2026-10-09

### Changed

- Requires `ifc-geometry` 0.14: `IfcPolygonalBoundedHalfSpace` boundaries
  given as `IfcCompositeCurve` or `IfcIndexedPolyCurve` with straight edges
  lower (#393). Semver: minor, following the dependency.

## [0.19.0] - 2026-10-09

### Changed

- Requires `ifc-geometry` 0.13: net bodies (`lower_product_net_with`) are
  subtracted in the host's frame under one world `Instance`, so flush
  openings in georeferenced models mesh (#388). Semver: minor, because the
  re-exported neutral graph changes shape.

## [0.18.0] - 2026-10-08

### Added (#342, declared attribute types)

- Behind `schema-api`: `declared_type(schema, type_text)` resolves an
  EXPRESS type token against a release's tables to a `DeclaredType`:
  `Simple` (`SimpleType`: `INTEGER`, `REAL`, `NUMBER`, `STRING`,
  `BOOLEAN`, `LOGICAL`, `BINARY`, widths dropped), `Entity`,
  `Enumeration` (with its items), `Defined` (with what it aliases, an
  aggregate included: `IfcCompoundPlaneAngleMeasure`), `Select` (every
  member resolved, nested SELECTs included), `Aggregate`, or `Unresolved`
  for a token the tables do not declare; bounded, so a cyclic alias ends
  `Unresolved`. `attribute_type(schema, entity, name)` gives an
  attribute's slot and declared type with its own aggregation levels
  outermost.

Semver: additive, a patch release.

## [0.17.0] - 2026-10-08

### Added (#328, geometry in the bindings, ADR 0021)

- Behind `geometry-select`: `product_placements(model, ids)` -- per product
  with a shape (or per id given), its world placement
  (`products_world_transforms`, metres) and the Body representation
  `select_shape_representation` chooses, as `ProductPlacement { product,
  world, body }`, each half its own `GeometryResult` -- with
  `SelectedRepresentation` (identifier, type, context) and
  `SelectedContext` (context type, derived from the parent for a
  sub-context; identifier; target view literal). `column_major(&Transform)`
  gives the 4x4 column-major matrix graphics APIs read.
- Feature `mesh` (`geometry` plus `ifc-geometry`'s
  `compile-reference-backend`; never default, ADR 0004):
  `product_meshes(model, ids)`, one result per product: `ProductMesh {
  world, positions, indices }`, `f32` positions relative to the world
  placement (mapped back through its inverse in `f64`), `u32` indices,
  compiled with one reference backend at a one-millimetre tolerance; a
  product without a Body has empty arrays, a refused one its
  `GeometryError`. `compiled_features()` reports `mesh`.

### Changed

- `full` now includes `mesh`, and so links the reference compile backend.

Semver of #328: additive; `mesh` needs the `compile` re-exports of the
next `ifc-geometry` (0.11.0).

## [0.16.0] - 2026-10-04

### Changed

- `spatial_properties` and the property-edit planner (`apply_property_edits`,
  `stage_property_edits`) resolve through one `ifc_properties::PropertyIndex`
  of the model instead of calling the exact resolver per element or per
  edited object, so listing every element's properties, or a batch editing
  many objects, is linear in the model (#352). Answers and refusals are
  unchanged. `ifc::properties::PropertyIndex` is reachable through the
  `properties` feature.
- Behind `geometry`, the re-exported `ifc_geometry` gains, under
  `geometry::lower`, `lower_product_net_with` and `NetOptions` (#351): a
  Reference View opening with only a `Reference` representation can be
  taken as already applied to its host's Body, listed in
  `NetLowering::taken_as_applied`. With `ifc-geometry`'s `compile` feature
  it also gains the evaluator-taking linear placement (#353,
  `LoweringSession::with_curve_evaluator`,
  `product_world_transform_with_evaluator`) and the cached-position check
  (#354, `CachedPositionPolicy`), and the derived frame follows IFC4.3
  (#355). When `ifc-geometry` 0.10 is released, the re-export moves to it,
  which makes the next release here a minor one.

Semver of #352 alone: no public signature changes, a patch release.

## [0.15.0] - 2026-10-04

### Changed (breaking)

- Behind `geometry`, the re-exported `ifc_geometry` is 0.9 (was 0.8): IFC4X3
  stations, linear placements, offset curves by distances and sectioned
  solids/surfaces lower exactly (#307), and an `IfcParameterValue`
  distance on an alignment centreline is refused instead of being read as
  plan distance (#347).

### Added (#330, checked authoring)

- Feature `authoring`: `ifc-author` without choosing a release (`author`
  now means `authoring` plus `schema`, as before), and the checked
  authoring batch. `apply_authoring(model, schema, ops, seed)` runs
  `AuthorOp`s in order against the model as the operations before them
  leave it and commits them as one transaction, or refuses with
  `AuthoringError` (the operation's position and an `AuthoringFailure`)
  and changes nothing; `stage_authoring` plans without committing.
- `AuthorOp` (`#[non_exhaustive]`): `Create` an entity by type and named
  attributes, `Edit` named attributes, `Remove` an entity with the
  relationships that reference it, and the builders `Project`, `Spatial`
  (aggregated under its parent), `Product` (placed, contained and typed),
  `TypeObject`, `AssignType`, `Contain`, `Aggregate`, `Placement` (an
  `IfcLocalPlacement` over an `IfcAxis2Placement3D`) and `OwnerHistory`
  (through `ifc-author`'s writers). Every record is built by name through
  `ifc-author`'s `EntityBuilder` against the declared release, then its
  references are resolved (type checked with `Schema::accepts_type`) and
  its aggregates held to their declared bounds; a supplied `GlobalId`
  another entity holds is refused; an object is contained, aggregated or
  typed once, and a model holds one `IfcProject`.
- An `IfcRoot` created without a `GlobalId` gets a name-based one over a
  seed (`fresh_seed()`, from the OS on native targets) and its id; a fixed
  seed reproduces a file. `OwnerHistory` is never invented.
- `authoring_handle(i)` / `HANDLE_BASE` (2^62): an operation names the
  entity an earlier one produced; `AuthoringOutcome::ids` reports the ids.
- Additive: a patch release. The property edit's name-based `GlobalId`
  moved into a shared module unchanged (a test pins its output).

## [0.14.0] - 2026-10-04

### Changed (breaking)

- Behind `property-catalog`, the re-exported `property_catalog` is
  `ifc-template-catalog` 0.4 (was 0.3): one compact snapshot container
  replaces the per-edition bincode files, with new `snapshot` and `runtime`
  modules (#317). The new `property-catalog-runtime` feature checks
  property writes against a catalog supplied at run time (#318).

### Added (#326, attributes by name)

- `attribute_slots(schema, type_name)` and `attribute_slot(schema,
  type_name, name)` (feature `schema-api`): an entity type's explicit
  attribute slots in Part 21 order, inherited first, as `AttributeSlot`
  (index, name, declared type, `optional`, `aggregate`, `derived`,
  `declared_by`). `INVERSE` and new `DERIVE` attributes hold no slot and
  are not listed; an inherited attribute a subtype redeclares as derived
  is marked `derived`. Names match ASCII case-insensitively, as EXPRESS
  identifiers do; answers use the schema's spelling.
- `attribute_by_name(model, schema, id, name)` and
  `set_attribute_by_name(model, schema, id, name, value)`: read and write
  by name against the schema the caller passes. The write refuses a
  derived slot and checks everything before its one write.
  `NamedAttributeError` (`#[non_exhaustive]`): `MissingEntity`,
  `UnknownEntity`, `UnknownAttribute`, `DerivedAttribute`.
- Additive: a patch release.

### Added (#318, runtime PSD/QTO catalog)

- Feature `property-catalog-runtime`: property edits check `Pset_`/`Qto_`
  sets against a catalog the host installs at runtime
  (`property_catalog::runtime::install`) instead of the embedded one; until
  the release's edition is installed such an edit is refused with the new
  `PropertyEditFailure::CatalogNotLoaded { set, edition }` and nothing is
  written. With `property-catalog` too, the embedded catalog is used.
  `property-catalog` now enables `ifc-template-catalog/embedded`
  explicitly. The embedded catalog shrinks from 3.7 MB to 1.4 MB with the
  catalog's compact format (#317).
- Additive (`PropertyEditFailure` is `#[non_exhaustive]`): a patch
  release on its own.

## [0.13.0] - 2026-10-03

### Added (#123, property sets: write side)

- `apply_property_edits` and `stage_property_edits` (feature
  `properties`): a batch of `PropertyEdit`s (set or remove a value,
  addressed by object, set name and property name) planned against the
  model and staged on one `Transaction`, committed all or nothing. An
  inherited value is overridden on the occurrence, never on the type's
  shared set; a shared set or property entity is copied before it
  changes; an emptied set is removed with its relationship. Values are
  checked against the declared release (IFC2X3, IFC4, IFC4X3) and, with
  `property-catalog`, a `Pset_`/`Qto_` set against the release's PSD/QTO
  catalog; without it such a set is refused
  (`PropertyEditFailure::CatalogUnavailable`). New sets and relationships
  take the object's owner history and a name-based `GlobalId`. Types
  `PropertyEdit`, `SetType`, `PropertyEditOutcome`,
  `StagedPropertyEdits`, `PropertyEditError`, `PropertyEditFailure`.
- Additive: on its own a patch release; this release is a minor one for
  #306 anyway.

### Changed (breaking)

- `validate`, `spatial`, `geometry-select`, `properties`,
  `classification`, `material`, `systems`, `cost` and `georef` link only
  the releases the build names (#306): each release feature (`ifc2x3` ...
  `ifc4x3`, and `schema` for all five) now forwards to their crates, which
  no longer pull every release's table in through `ifc-schema`'s
  defaults. An IFC4-only build with all of them carries the IFC4 table
  alone. A build that enabled one of these features without a release
  feature must now add one (or `schema`): `spatial` and `properties` fail
  to compile without one, and the others refuse every file with their
  unsupported- or unbundled-schema error. `full` and `domains` (which
  implies `schema` through `author`) are unchanged. Under 0.x, a minor
  release.

### Added

- `root_identity(model, schema, id)` and `RootIdentity` (behind
  `schema-api`): the `GlobalId` and `Name` of an entity the given schema
  declares an `IfcRoot`, read by attribute name, never guessed from a
  slot (#123).
- `georeferencing(model)` and `GeoreferencingError` (behind
  `georef` + `properties`): every `IfcCoordinateOperation` resolved with
  the project length unit, which `ifc-properties` resolves exactly; the
  join the language bindings carry (#123).
- Re-exports `Budget` from `ifc-model`, which bounded domain traversals
  (a classification hierarchy) take.

## [0.12.0] - 2026-10-03

### Changed (breaking)

- Behind `geometry`, the re-exported `ifc_geometry` is 0.7 (was 0.6). Its
  `select::subtype` carries the IFC4X3 ADD2 supertype chains (#293), so
  `is_a`, select membership and `BodyKind::classify` now answer for
  IFC4X3-only entity names that previously classified as nothing; the new
  `is_a_in`/`supertypes_of_in` answer for one named release.

## [0.11.0] - 2026-10-03

### Changed (breaking)

- Behind `step`, the re-exported `ParseOptions` and `OnMalformed` are
  `openbim-step` 0.11's (were 0.8's), through `ifc-step` (#288). 0.11 adds
  `ParseOptions::accept_real_without_point`, included in
  `ParseOptions::lenient()`: a lenient read keeps a REAL written without
  its decimal point (`1E-05`) with a diagnostic instead of skipping its
  record. Strict reads still refuse it.

## [0.10.0] - 2026-10-02

### Changed (breaking)

- Behind `ifcxml`, the re-exported `XmlCodec` reads strictly by default when
  it has a schema: values are typed from the schema and undeclared names
  are refused (`ifc-xml` #266; see its changelog).
  `.with_reading(SchemaReading::Lenient)` restores the previous read.

### Added

- Behind `ifcxml`, re-exports `SchemaReading` and `XmlLayout` beside
  `XmlCodec` and `XmlProfile`, and with them the buildingSMART XSD layout
  reader `XmlCodec::xsd` (`ifc-xml` #265).

## [0.9.0] - 2026-09-29

### Added

- `tests/stationing_template.rs`: a referent's `Pset_Stationing` authored
  by `alignment` and read by `properties` checks clean against the
  `property-catalog` IFC4X3 ADD2 corrected profile (#216).

### Changed (breaking)

- `PanelPosition` and `Unreachable` are `#[non_exhaustive]`: a match needs a
  wildcard arm.
- `Sector` and `ContainerElements` are `#[non_exhaustive]`; they can no
  longer be built with a struct literal outside the crate.

- Code previously behind `schema` is behind `schema-api`, which `schema`
  and every release feature imply; `schema::for_version` returns a
  `Result` (see `ifc-schema`).

### Changed

- The georeferencing and alignment conformance test gives its placeholder
  `IfcPolyline` two points (`Points` is `LIST [2:?]`, checked since #111).
- Door and window operation reads name the type-object entity per
  verified release (IFC2X3, IFC4, IFC4X3) and refuse any other with
  `ExactPropertyError::UnsupportedSchema`, instead of treating every
  non-IFC2X3 release as IFC4.

### Added

- Per-release schema features (#112): `ifc2x3`, `ifc4`, `ifc4x1`, `ifc4x2`,
  `ifc4x3`, each providing the schema API with that one bundled table, and
  `schema-api` (the API with no table). `schema` keeps its meaning: the API
  with every release. A single-release build refuses the others through
  `schema::for_version` with `schema::NotBundled`. Domain features link the
  releases their crates read, so enabling one brings every release it
  reads.
- `compiled_features()` reports `schema-api` and each release feature.
- `tests/intermediate_releases.rs`: IFC4X1 and IFC4X2 files resolve to
  their own `SchemaVersion`, release id and bundled table (#33).

## [0.8.1] - 2026-09-28

### Changed

- Requires the patch releases published with it: `ifc-properties` 0.5.1
  (bare quantity values, IFC2X3 `*_with_owner_history` authoring, type
  objects in the exact API), `ifc-cost` 0.2.2, `ifc-classification` 0.2.2
  (IFC4X3 binding) and `ifc-systems` 0.2.2.
- `door_operation` and `window_operation` given a type object (an
  `IfcDoorType`, IFC2X3 `IfcDoorStyle`, ...) refuse it with `NotADoor` or
  `NotAWindow`, where they returned `Property(InvalidQueryObject)`: the
  exact property reader now accepts type objects (ifc-properties #193).
  Results and refusals for doors and windows are unchanged.

## [0.8.0] - 2026-09-28

### Changed (breaking)

- `properties` re-exports `ifc-properties` 0.5.0, whose breaking changes
  pass through (see that crate's changelog):
  - `Quantity` and `QuantityKind` are `#[non_exhaustive]`, and gain
    `Quantity::Unresolved` for a quantity without a readable value (#138)
    and `QuantityKind::Number` for IFC4X3 `IfcQuantityNumber`;
  - `create_quantity` / `create_quantity_with` take the `&Model` they write
    into and write its release's layout;
  - `PropertyTemplate` gains fields and is `#[non_exhaustive]` (#108).
- Requires `ifc-spatial` 0.2.3 (`referenced_elements`, release-bound
  container classification) and `ifc-geometry` 0.4.3
  (`BodyItem::item_world`, #185).

### Added

- `spatial_properties(model)` (features `spatial` and `properties`): every
  spatial container in tree order, depth first from the roots, with the
  elements it holds, each with its `exact_properties` list, in IFC2X3, IFC4
  and IFC4X3 (#121). An element is listed as `Contained`
  (`IfcRelContainedInSpatialStructure`), `Referenced`
  (`IfcRelReferencedInSpatialStructure`, so an element spanning several
  storeys appears under each) or `Part` (an `IfcRelAggregates` part, at any
  depth, of a contained element, which the Element Composition concept
  places by its composite's containment), ordered by element id. A nested
  space is its own container, not folded into its storey. A model-level
  refusal (diagnostics, missing or unsupported schema) is the function's
  error; any other `ExactPropertyError` is reported on the element it
  concerns and the other elements are still returned. Properties resolve
  lazily as `ContainerElements::elements` (or `elements_where`, with
  `exact_properties_where` selectors) is iterated. New types:
  `SpatialProperties`, `ContainerElements`, `SpatialContainer`,
  `ContainerName`, `ElementMember`, `ElementProperties` and
  `SpatialMembership`. Needs the next `ifc-spatial` release, which adds
  `SpatialTree::referenced_elements`.

### Changed

- The `spatial` feature classifies spatial containers from the file's
  declared release (#121, via the next `ifc-spatial` release, which now
  links `ifc-schema`): IFC4X3 facilities and facility parts such as
  `IfcRoad`, `IfcRoadPart`, `IfcBridge` and `IfcBridgePart`, and
  `IfcExternalSpatialElement`, are containers, so `SpatialTree`,
  `spatial_properties` and `unreachable_products` see the elements placed
  in them. Containment or reference into a non-container is reported as a
  `SpatialAnomaly`. `unreachable_products` skips containers by the tree's
  classification instead of a name test.

## [0.7.3] - 2026-09-27

### Changed

- The crate README, which is the crates.io page, is rewritten. The published
  one told readers to depend on a Git revision and said the crates were not
  on crates.io. The code is unchanged since 0.7.2.

## [0.7.2] - 2026-09-27

### Added

- `window_operation(model, window)` (features `geometry-select` and
  `properties`), the window counterpart of `door_operation`: each panel of
  a window as a world frame, width, height, hinge side, swing `Sector` for
  a side hinge and tilt `Sector` for a top or bottom hinge, from its
  placement, `OverallWidth`/`OverallHeight`, partitioning
  (`IfcWindowType.PartitioningType`, IFC2X3 `IfcWindowStyle.OperationType`,
  or the occurrence's), `IfcWindowPanelProperties` and the mullion and
  transom offsets of `IfcWindowLiningProperties`, in IFC2X3, IFC4 and
  IFC4X3 (#170). Single, double and triple partitionings with side-hung,
  tilt-and-turn, top- and bottom-hung, sliding, removable and fixed panels
  are derived; `NOTDEFINED` and `USERDEFINED` partitionings, pivot,
  `OTHEROPERATION` and `NOTDEFINED` panels, a window without panel
  properties or overall size, panels that contradict the partitioning, and
  a split without a valid lining offset are refused as
  `WindowOperationError`, never defaulted. Panels tile the placement's XZ
  plane; lining, mullion and transom thicknesses are not applied.
  `Sector` and `Side` are shared with `door_operation`, unchanged.

## [0.7.1] - 2026-09-27

### Added

- `profile_outline` and `ProfileOutline` are re-exported at the root under
  `geometry-select` (#166), beside `describe_profile`: the straight-edged
  outline of an arbitrary closed profile, without the geometry kernel.

### Changed

- Requires `ifc-geometry` 0.4.1, which carries `profile_outline`,
  `product_representation_frame` and the curve-bounded plane fix (#163).

## [0.7.0] - 2026-09-27

### Changed (breaking)

- Re-exports three crates whose breaking releases pass through:
  `validate` is `ifc-validate` 0.3.0 (`Severity::EvaluationError`, renamed
  rule ids, `Budget::max_depth` removed), `material` is `ifc-material` 0.3.0
  (views and authoring bound to the declared release; `create_material`
  takes the model), and `geometry` is `ifc-geometry` 0.4.0 (typed reference
  errors, `IfcBlock` meshes no longer offset by half their extents). See
  each crate's changelog.
- Requires the releases published with it: `ifc-properties` 0.4.1,
  `ifc-spatial` 0.2.2, `ifc-xml` 0.2.1, `ifc-alignment` 0.3.1,
  `ifc-author` 0.2.1, `ifc-control` 0.2.1, `ifc-cost` 0.2.1,
  `ifc-tabular` 0.2.1 and `ifc-template-catalog` 0.2.1.

### Added

- `body_description`, `describe_profile` and their types (`BodyDescription`,
  `BodyItem`, `BodyKind`, `SweptSolid`, `SweepPath`, `ProfileDescription`,
  `ProfileParameters`) are re-exported at the root under `geometry-select`
  (#147), so a rule check reads a body's kind and swept-solid profile
  parameters without linking the geometry kernel.
- `door_operation(model, door)` (features `geometry-select` and
  `properties`): each leaf of a door as a world frame, width, hinge side and
  swing `Sector`, from its placement, `OperationType` and
  `IfcDoorPanelProperties`, in IFC2X3, IFC4 and IFC4X3 (#148). Single and
  double swing, double-acting, sliding, rolling-up and swing-fixed doors are
  derived; `NOTDEFINED`, `USERDEFINED`, revolving, folding, lifting and the
  `DOUBLE_DOOR_SINGLE_SWING_OPPOSITE_*` operations, a door without panel
  properties or `OverallWidth`, and panels that contradict the operation are
  refused as `DoorOperationError`, never defaulted. The leaves lie on the
  placement's x axis; lining offsets across the wall depth are not applied.

### Changed

- The `properties` feature also names `ifc-schema`, which `ifc-properties`
  already links, so the door join reads attributes by name from the bound
  release's table. No crate is added to a build.

## [0.6.0] - 2026-09-26

### Changed (breaking)

- `properties` re-exports `ifc-properties` 0.4.0, whose breaking changes
  (`PropertyAnomaly` is `#[non_exhaustive]`; `template_of_set` returns every
  template of a set) pass through. It also resolves quantity sets in
  `exact_property` instead of reporting them absent (#66).

### Changed

- STEP models load lazily: `from_step_bytes`, `read_path` and every strict
  read validate the whole file but decode each entity on first access
  (ADR 0015, see `ifc-step`). `read_path` hands its buffer to the codec
  instead of letting it copy the file once more.

### Added

- `StepReader`, `ParseOptions` and `OnMalformed` are re-exported, so the
  eager and memory-mapped reads (`StepReader::eager`,
  `StepReader::read_path_mapped`) are reachable through the facade.

### Added

- `Transaction`, `Applied` and `Conflict` are re-exported. `EntityEditor` and
  the domain writers stage into a `Transaction`, which facade users could not
  name, so an editor could be built but never applied.

## [0.5.0] - 2026-09-26

### Added

- `ifc::properties::exact_unit` (ifc-properties 0.3): a measure's effective
  unit resolved exactly to SI, or refused (#53).
- `ifc::spatial::SpatialTree::anomalies` (ifc-spatial 0.2.1): double
  containment and double aggregation are reported (#54).

### Changed

- **Breaking:** re-exports ifc-properties 0.3, whose
  `UnitKind::Si::prefix_exponent` is now `Option<i32>` and whose
  `UnitKind::Conversion` gains an `offset` field.

## [0.4.0] - 2026-09-23

### Added

- Textured tessellated geometry: `ifc::geometry` (ifc-geometry 0.3) lowers
  `IfcIndexedTriangleTextureMap` as a per-corner `uv` channel that survives
  compilation, including multi-item bodies and mirrored `IfcMappedItem`s
  (#30, axiolid/kernel#115).

### Changed

- **Breaking:** re-exports ifc-geometry 0.3, ifc-georef 0.3 and
  ifc-alignment 0.3, which all require Axiolid 0.3.

## [0.3.1] - 2026-09-23

### Added

- `ifc::schema` re-exports `ifc-schema` (feature `schema`), so the bundled
  schemas `ids_of_type_including_subtypes` needs, such as
  `ifc::schema::ifc4()`, are reachable without a direct `ifc-schema`
  dependency. Found by building a crates.io-only consumer of 0.3.0.

## [0.3.0] - 2026-09-23

### Added

- `ids_of_type_including_subtypes` (feature `schema`): every entity of a type
  or any of its subtypes, in file order. `Model::ids_of_type("IfcElement")`
  returns nothing because no instance is declared as the abstract supertype;
  this answers the question that call looks like it should. The caller passes
  the `Schema`, because the tree differs by version (#32).

### Changed

- **Breaking:** requires `ifc-style` 0.3.0, re-exported as `ifc::style`.
  `IndexedTextureMap::maps` there now returns `Vec<EntityId>`.

## [0.2.0] - 2026-09-22

First release under per-crate versioning. See the
[repository changelog](../../CHANGELOG.md) for the family-wide history
that produced this version.

[Unreleased]: https://github.com/openbimrs/ifc/compare/openbim-ifc-v0.45.0...HEAD
[0.45.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.45.0
[0.44.1]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.44.1
[0.44.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.44.0
[0.43.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.43.0
[0.42.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.42.0
[0.41.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.41.0
[0.40.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.40.0
[0.39.7]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.39.7
[0.39.6]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.39.6
[0.39.5]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.39.5
[0.39.4]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.39.4
[0.39.3]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.39.3
[0.39.2]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.39.2
[0.39.1]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.39.1
[0.39.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.39.0
[0.38.2]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.38.2
[0.38.1]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.38.1
[0.38.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.38.0
[0.37.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.37.0
[0.36.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.36.0
[0.35.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.35.0
[0.34.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.34.0
[0.33.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.33.0
[0.32.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.32.0
[0.31.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.31.0
[0.30.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.30.0
[0.29.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.29.0
[0.28.1]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.28.1
[0.28.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.28.0
[0.27.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.27.0
[0.26.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.26.0
[0.25.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.25.0
[0.24.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.24.0
[0.23.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.23.0
[0.22.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.22.0
[0.21.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.21.0
[0.20.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.20.0
[0.19.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.19.0
[0.18.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.18.0
[0.17.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.17.0
[0.16.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.16.0
[0.15.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.15.0
[0.14.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.14.0
[0.13.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.13.0
[0.12.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.12.0
[0.11.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.11.0
[0.10.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.10.0
[0.9.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.9.0
[0.8.1]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.8.1
[0.8.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.8.0
[0.7.3]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.7.3
[0.7.2]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.7.2
[0.7.1]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.7.1
[0.7.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.7.0
[0.6.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.6.0
[0.5.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.5.0
[0.4.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.4.0
[0.3.1]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.3.1
[0.3.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-v0.3.0
[0.2.0]: https://github.com/openbimrs/ifc/releases/tag/v0.2.0
