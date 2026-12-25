//! `ifc` — the facade. Pick your codecs and domains as cargo features.
//!
//! # The shape of the library
//!
//! ```text
//!   codecs                 model                  domain views
//!   ---------------        ---------------        ------------------
//!   ifc-step      \                        /      ifc-cost
//!   ifc-xml        >----->  ifc-model  <--<       ifc-schedule
//!   (ifc-json)    /         (entities)     \      ifc-properties, ...
//! ```
//!
//! Two separations hold this together, and both are enforced by tests rather
//! than convention:
//!
//! **1. The model knows no domain semantics.** [`Model`] stores
//! `(id, type_name, attributes)` and nothing else. It has never heard of a
//! cost item. Domain crates are *views* that borrow a `&Model` and interpret
//! it, so a build without them still reads and writes their data untouched.
//!
//! **2. The model knows no serialization.** [`Codec`] is a trait *in the model
//! crate*; `ifc-step` and `ifc-xml` implement it. IFC-JSON would be a third
//! implementation, requiring no change to the model.
//!
//! # Choosing features
//!
//! | Feature | Pulls in | For |
//! | --- | --- | --- |
//! | `step` *(default)* | `ifc-step` | Reading `.ifc` files |
//! | `ifcxml` | `ifc-xml` | Reading/writing `.ifcxml` |
//! | `schema` | `ifc-schema` | Subtype queries, conformant XML names |
//! | `material-templates` | `ifc-material` + template catalog | Material PSD applicability |
//! | `cost`, `schedule`, ... | one domain crate each | Interpreting that domain |
//! | `zip` | a ZIP reader and writer (Deflate only) | Reading/writing `.ifczip` |
//! | `codecs` | both codecs | |
//! | `domains` | every domain view | |
//! | `full` | everything | |
//!
//! A thin viewer takes `default-features = false, features = ["step"]` and
//! compiles no domain code and no geometry stack, while still round-tripping
//! every entity in the file.
//!
//! ```
//! # #[cfg(feature = "step")] {
//! use ifc::{Codec, StepCodec};
//!
//! let source = b"ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
//!                FILE_NAME('t.ifc','',( ''),(''),'','','');\n\
//!                FILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n\
//!                #1= IFCCOSTITEM('guid',$,'Excavation',$,$,$,$);\n\
//!                ENDSEC;\nEND-ISO-10303-21;\n";
//!
//! let model = StepCodec.read_bytes(source).unwrap();
//! assert_eq!(model.len(), 1);
//!
//! // The cost entity is present and re-exportable with no `cost` feature on.
//! let out = StepCodec.write_bytes(&model).unwrap();
//! assert!(String::from_utf8_lossy(&out).contains("IFCCOSTITEM"));
//! # }
//! ```
//!
//! # A file that does not read
//!
//! A refused read can hand its buffer back (`StepReader::try_read_owned`),
//! so the caller can show where the error is (`ReadFailure::location`),
//! ask whether a policy would accept the file (`StepReader::check`) and
//! read it again leniently:
//!
//! ```
//! # #[cfg(feature = "step")] {
//! use ifc::{Codec, StepCodec};
//!
//! let bytes = b"ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
//!               FILE_NAME('t.ifc','',(''),(''),'','','');\n\
//!               FILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n\
//!               #1= IFCPERSON($,$,'a',$,$,$,$,$);\n#2\nENDSEC;\n\
//!               END-ISO-10303-21;\n"
//!     .to_vec();
//!
//! let failure = StepCodec.try_read_owned(bytes).unwrap_err();
//! let at = failure.location().expect("a syntax error has a location");
//! assert_eq!((at.position().line(), at.excerpt()), (10, "ENDSEC;"));
//!
//! assert!(StepCodec::lenient().check(&failure.bytes).is_ok());
//! let model = StepCodec::lenient().read_owned(failure.bytes).unwrap();
//! assert_eq!(model.diagnostics().len(), 1);
//! assert_eq!(model.diagnostics()[0].position().unwrap().line(), 9);
//! # }
//! ```

// The model is always available: it is the common vocabulary.
pub use ifc_model::{codec, Codec, Entity, EntityId, Header, Model, ModelError, Value};
// What a recovered read dropped, and where (#614).
pub use ifc_model::{diagnostic, Diagnostic, DiagnosticKind, SourcePosition};
// `EntityEditor::stage` and the domain writers take a transaction; without
// these a facade user could build an editor but never apply it.
// `Budget` bounds the domain views' traversals (a classification hierarchy).
pub use ifc_model::{Applied, Budget, Conflict, Transaction};
// Undo and redo: record the exact inverse of a change, or keep a bounded
// history of them (`History::track` around `apply_authoring`) (#465).
/// A change carried to another copy of a model (#708), and its text form.
pub use ifc_model::{BaseCheck, Fingerprint, ModelPatch, PatchBase, PatchError, PlacedEntity};
pub use ifc_model::{History, HistoryError, Inverse, InverseError, Restored};
// Who references an entity, and through which slot: the index `INVERSE`
// attributes resolve through (#462).
pub use ifc_model::{Referrer, ReverseIndex};

/// The STEP physical file codec (`.ifc`).
#[cfg(feature = "step")]
pub use ifc_step::StepCodec;

/// A STEP reader with an explicit policy: recovery, eager decoding, or a
/// memory-mapped read ([`StepReader::read_path_mapped`]).
#[cfg(feature = "step")]
pub use ifc_step::{
    read_patch, write_patch, OnMalformed, ParseOptions, PatchTextError, ReadFailure, StepReader,
    SyntaxLocation,
};

/// The ifcXML codec (`.ifcxml`): its layouts, release profiles and how a
/// schema-aware read treats content the schema does not declare.
#[cfg(feature = "ifcxml")]
pub use ifc_xml::{SchemaReading, XmlCodec, XmlLayout, XmlProfile};

/// The IFC schema as queryable data.
#[cfg(feature = "schema-api")]
pub use ifc_schema::{Schema, SchemaVersion};

/// The whole schema crate, including the bundled schemas
/// (`schema::ifc4()`, `schema::for_version(..)`) that
/// [`ids_of_type_including_subtypes`] needs as input.
#[cfg(feature = "schema-api")]
pub use ifc_schema as schema;

// Needs the model's type index and the schema's subtype tree, which ADR 0003
// keeps in separate crates, so the join lives in this orchestration layer.
// Whether an entity is an `IfcRoot`, and where its `GlobalId` and `Name`
// sit, are the same model/schema join, for every binding and report that
// keys by GlobalId (#123), and so is the slot an attribute name occupies in
// the declared release (#326), and the declared type of that attribute,
// which the bindings coerce plain host values against (#342). The modules
// gate themselves on `schema-api` with an inner `#![cfg]`.
// Entities by `GlobalId`, an object's type, a type's occurrences and the
// openings and fillings of elements (#463) join the model with the
// schema's `IfcRoot`, `IfcObject` and relationship tables in the same way,
// as do `INVERSE` attributes by name (#462), joining the reverse index
// with the release's `FOR` clauses.
mod declared_type;
mod global_id;
mod identity;
// A project library is stated across four domains and read as one (#619).
mod inverse_attribute;
pub mod library;
mod named_attribute;
mod object_relations;
mod subtype_query;
#[cfg(feature = "schema-api")]
pub use self::{
    declared_type::{attribute_type, declared_type, DeclaredType, SimpleType},
    global_id::{by_guid, DuplicateGlobalId, GlobalIdIndex},
    identity::{root_identity, RootIdentity},
    inverse_attribute::{
        attribute_value_by_name, inverse_slot, inverse_slots, total_inverses, AttributeValue,
        InverseSlot, InverseValue,
    },
    named_attribute::{
        attribute_by_name, attribute_slot, attribute_slots, set_attribute_by_name, AttributeSlot,
        NamedAttributeError,
    },
    object_relations::{
        fillings_of, occurrences_of, openings_of, type_of, voided_element_of, ObjectRelationError,
    },
    subtype_query::ids_of_type_including_subtypes,
};

/// Cost semantics as a borrowed view.
#[cfg(feature = "cost")]
pub use ifc_cost as cost;

/// Property sets and quantities, their checked edit (`property_edit`
/// below) with the units its numbers are read in (`input_units` below), and
/// converting a model's length unit (`length_unit` below).
#[cfg(feature = "properties")]
pub use {
    ifc_properties as properties,
    input_units::{InputUnits, PropertyEditOptions},
    length_unit::{
        convert_length_unit, stage_length_unit_conversion, ConvertedAttribute, ConvertedKind,
        KeptAttribute, KeptReason, LengthUnitError, LengthUnitOptions, LengthUnitRefusal,
        LengthUnitReport, RefusalReason, StagedLengthUnitConversion,
    },
    property_edit::{
        apply_property_edits, apply_property_edits_with, stage_property_edits,
        stage_property_edits_with, PropertyEdit, PropertyEditError, PropertyEditFailure,
        PropertyEditOutcome, SetType, StagedPropertyEdits,
    },
};

/// Versioned external PSD/QTO template catalogs and correction profiles:
/// embedded (`property-catalog`), or installed at runtime from pinned
/// snapshot bytes (`property-catalog-runtime`, its `runtime` module).
#[cfg(any(feature = "property-catalog", feature = "property-catalog-runtime"))]
pub use ifc_template_catalog as property_catalog;

/// Tasks, sequencing, calendars.
#[cfg(feature = "schedule")]
pub use ifc_schedule as schedule;

/// Material layer sets, profile sets, constituents.
#[cfg(feature = "material")]
pub use ifc_material as material;
#[cfg(feature = "material-templates")]
pub mod material_templates;

/// Classification, documents, libraries, and external-reference relationships.
#[cfg(feature = "classification")]
pub use ifc_classification as classification;

/// Approval resource semantics and approval associations.
#[cfg(feature = "approval")]
pub use ifc_approval as approval;

/// Permits, project orders, action requests, and performance history.
#[cfg(feature = "control")]
pub use ifc_control as control;

/// Tables and time series: value containers indexed by position or time.
#[cfg(feature = "tabular")]
pub use ifc_tabular as tabular;

/// Metrics, objectives, and constraint relationships.
#[cfg(feature = "constraint")]
pub use ifc_constraint as constraint;

/// Element, resource, and process type definitions.
#[cfg(feature = "element-type")]
pub use ifc_element_type as element_type;

/// Built element and distribution occurrence classes.
#[cfg(feature = "occurrence")]
pub use ifc_occurrence as occurrence;

/// Structural analysis model.
#[cfg(feature = "structural")]
pub use ifc_structural as structural;

/// Construction resources: actors, labour, equipment, crew, material,
/// product, subcontract, resource types, inventory, and usage quantities.
#[cfg(feature = "resource")]
pub use ifc_resource as resource;

/// Distribution systems and ports.
#[cfg(feature = "systems")]
pub use ifc_systems as systems;

/// Presentation styles.
#[cfg(feature = "style")]
pub use ifc_style as style;

/// Schema and integrity validation: `ifc-validate`, with the PSD/QTO
/// catalog composed in when one is built in (#511).
#[cfg(feature = "validate")]
pub mod validate;

// Schema-checked construction and editing of entities: `ifc-author` as
// `author`, its builder and editor by attribute name, and the checked
// authoring batch (#330), which joins that builder with the declared
// release's table and the model's references and relationships, for the
// language bindings and any caller that builds a model from nothing. The
// module gates itself on `authoring` with an inner `#![cfg]`.
mod authoring;
#[cfg(feature = "authoring")]
pub use {
    // SI input to batches (#638): empty without `properties`.
    authoring::si_input::*,
    authoring::{
        apply_append, apply_authoring, authoring_handle, stage_append, stage_authoring,
        AppendOptions, AppendOutcome, AssignTypeOptions, AuthorOp, AuthoringError,
        AuthoringFailure, AuthoringOutcome, CopiedEntity, CopyPlacement, CopyPolicy,
        CopyProductOptions, CopyReport, GlobalIdMode, KeepReason, KeptEntity, LayerAxis,
        NamedValues, OwnerHistoryOp, PlacementChildren, PlacementFrame, PredefinedTypeMode,
        PurgeOptions, ReassignClassOptions, ReassignReport, RelateOptions, RelationshipConflict,
        RemovalReport, RemoveProductOptions, RemovedEntity, RemovedRelationship, ReuseOptions,
        StagedAppend, StagedAuthoring, HANDLE_BASE,
    },
    ifc_author as author,
    ifc_author::{EntityBuilder, EntityEditor},
};

/// Containment and objectified relationship traversal, and the
/// project/site/building/storey/element tree of a model.
#[cfg(feature = "spatial")]
pub use ifc_spatial::{self as spatial, SpatialKind, SpatialTree};

/// Representation selection and, with `geometry`, lowering to the DAG.
///
/// Available under `geometry-select` too: the module is the same, but a
/// select-only build compiles no geometry kernel and therefore exposes no
/// `lower` submodule.
#[cfg(feature = "geometry-select")]
pub use ifc_geometry as geometry;

/// Representation contexts and the selectors that choose 3D or 2D geometry.
///
/// Re-exported at the root because choosing what a drawing draws is a
/// first-class question, not an implementation detail of lowering.
#[cfg(feature = "geometry-select")]
pub use ifc_geometry::{
    all_contexts, context_of, plan_contexts, select_plan_representation,
    select_product_representation, select_shape_representation, RepresentationContext,
    RepresentationPurpose, TargetView, PLAN_IDENTIFIERS, SOLID_IDENTIFIERS,
};

/// Where a product sits in the world.
///
/// Re-exported at the root, and available without the geometry kernel,
/// because every consumer needs world coordinates and a hand-rolled
/// `IfcLocalPlacement` walk is the most commonly botched code in an IFC
/// viewer: the composition order and the unit scaling are both easy to
/// invert.
#[cfg(feature = "geometry-select")]
pub use ifc_geometry::{product_world_transform, products_world_transforms};

// Each product's world placement and selected Body representation, as one
// answer per product, and, with `mesh`, its triangles through the
// reference backend (#328, ADR 0021): the language bindings' geometry. The
// module gates itself on `geometry-select` with an inner `#![cfg]`, its
// `mesh` submodule on `mesh` (it links an execution provider, ADR 0004),
// its `colour` submodule (#449) on `colour`, and its `layers` submodule
// (#455) on `material`.
mod product_geometry;
#[cfg(feature = "geometry-select")]
pub use product_geometry::*;

/// How a product's body is modelled: its representation kind and, for swept
/// solids, the profile parameters, direction and depth in SI and world
/// coordinates.
///
/// Available without the geometry kernel, because a rule check asking "is
/// this beam an extrusion of an HEA300" reads parameters, not a mesh.
#[cfg(feature = "geometry-select")]
pub use ifc_geometry::{
    body_description, body_description_for, describe_profile, profile_outline, BodyDescription,
    BodyItem, BodyItemBounds, BodyKind, CsgOperand, CsgPrimitive, LocalSweepPath, LocalSweptSolid,
    ProfileDescription, ProfileOutline, ProfileParameters, SweepPath, SweptDisk, SweptSolid,
};

/// Map conversion and coordinate reference systems.
#[cfg(feature = "georef")]
pub use ifc_georef as georef;

/// IFC4x3 alignment and linear placement.
#[cfg(feature = "alignment")]
pub use ifc_alignment as alignment;

// Answering "will a viewer draw this" needs containment AND representation
// contexts -- two sibling domain crates that ADR 0003 forbids from depending on
// each other, so the check lives in this orchestration layer.
mod unreachable;
#[cfg(all(feature = "spatial", feature = "geometry-select"))]
pub use unreachable::{unreachable_products, Unreachable};

// A door's leaves and a window's panels need the product's placement AND its
// operation type and panel properties -- `ifc-geometry` and `ifc-properties`,
// siblings under ADR 0003 -- so the joins live in this orchestration layer
// (#148, #170). `operation` holds what the two share. Each of the three
// modules gates itself on `all(geometry-select, properties)` with an inner
// `#![cfg]`, so the declarations below compile to nothing without both.
mod door_operation;
mod operation;
mod window_operation;
#[cfg(all(feature = "geometry-select", feature = "properties"))]
pub use {
    door_operation::{
        door_operation, door_operation_with, DoorOperation, DoorOperationError,
        DoorOperationOptions, DoorOperationType, Leaf, LeafMotion, PanelPosition, PanelSource,
        RefusedOperation,
    },
    operation::{Sector, Side},
    window_operation::{
        window_operation, RefusedWindowOperation, WindowOperation, WindowOperationError,
        WindowPanel, WindowPanelMotion, WindowPanelOperation, WindowPanelPosition,
        WindowPartitioning,
    },
};

// Each spatial container's elements with their exact properties (#121) joins
// `ifc-spatial` and `ifc-properties`, siblings under ADR 0003. The module
// gates itself on `all(spatial, properties)` with an inner `#![cfg]`.
mod spatial_properties;
#[cfg(all(feature = "spatial", feature = "properties"))]
pub use spatial_properties::{
    spatial_properties, ContainerElements, ContainerName, ElementMember, ElementProperties,
    SpatialContainer, SpatialMembership, SpatialProperties,
};

// Every coordinate operation resolved to project-to-map parameters (#123)
// needs the project length unit from `ifc-properties` AND the operation
// from `ifc-georef`, siblings under ADR 0003. The module gates itself on
// `all(georef, properties)` with an inner `#![cfg]`.
mod georeference;
#[cfg(all(feature = "georef", feature = "properties"))]
pub use georeference::{georeferencing, GeoreferencingError};

// A material's cut fill in metres and radians (#597) needs the project
// units from `ifc-properties` AND the fill from `ifc-style`, siblings under
// ADR 0003. The module gates itself on `all(style, properties)` with an
// inner `#![cfg]`.
mod material_fill;
#[cfg(all(feature = "style", feature = "properties"))]
pub use material_fill::{
    fill_area_style, material_fill, material_fill_for_view, material_fills,
    material_fills_by_context, project_style_units, FillResolver, MaterialFillError,
};

// Converting a model's length unit (#469) reads every attribute against the
// release's table, resolves units through `ifc-properties`' exact resolver,
// and rescales geometry, quantities and properties alike, across domains, so
// it lives in this orchestration layer. The module gates itself on
// `properties` item by item; its exports join the property exports above.
mod length_unit;

// The release tables length conversion (#469) and SI input (#638) share:
// which declared types are measures, which attributes state a unit, and the
// parameter space of a curve or surface. An inner `#![cfg]` gates it on
// `properties`.
mod unit_rules;

// Writing property and quantity values (#123) joins the exact resolver and
// release-bound writers of `ifc-properties` with the PSD/QTO catalog of
// `ifc-template-catalog`, siblings under ADR 0003. The module gates itself
// on `properties` with an inner `#![cfg]`; the catalog checks need
// `property-catalog` or `property-catalog-runtime` too.
mod property_edit;
// The units a property edit reads its numbers in (#487); an inner `#![cfg]`
// gates the module on `properties`.
mod input_units;

// The release-to-catalog policy property edits and validation share (#566).
// Its items gate on `schema-api` and a catalog feature; empty otherwise.
mod release_catalog;
#[allow(unused_imports)]
pub use release_catalog::*;

// New `GlobalId`s (#463): random version 4 through the OS generator, and
// the name-based version 8 the property edit and authoring derive theirs
// with. Available in every build.
mod name_guid;
pub use ifc_model::guid::Guid;
pub use name_guid::{name_based_guid, new_guid, GuidError};
// The seed a batch derives its GlobalIds from (#548, #559): checked authoring and property edits. Available in every build.
mod seed;
pub use seed::fresh_seed;

mod feature_report;
mod io;

// The selector query language (#464): parse a selector into a typed query
// with spans, evaluate it over the type, GlobalId, property and
// relationship indexes, and read and write values by path. It joins the
// schema's tables with the property resolver, so it lives in this
// orchestration layer. The module gates itself on `selector` with an inner
// `#![cfg]`.
pub mod selector;

// Tables of values by path (#474): selected entities exported by value
// paths as CSV, TSV or XLSX, and a table imported back through the
// selector's checked set-by-path API as one transaction. The module gates
// itself on `sheet` with an inner `#![cfg]`.
pub mod sheet;

// Costs from quantities and work from productivity (#489); gates itself on
// `costing`.
pub mod costing;

// Schedules from and to Microsoft Project and Primavera P6 (#475); gates
// itself on `plan-exchange`.
pub mod plan_exchange;
// Cost schedules as tables (#476); gates itself on `cost-sheet`.
pub mod cost_sheet;

// Handover tables for facility management (#477); gates itself on `cobie`.
pub mod cobie;

// Changes to a whole model as one checked step each (#471). The module gates
// itself on `recipe` with an inner `#![cfg]`.
pub mod recipe;

// Shapes of walls, slabs, doors, windows and railings from parameters
// (#482); gates itself on `generate`.
pub mod generate;

// Alignments by points of intersection (#490); gates itself on
// `alignment-design`.
pub mod alignment_design;
mod shape_contexts;

// What is wrong with a valid model beside the others (#734); gates itself on
// `doctor`.
pub mod doctor;

// ifcZIP (#450): a STEP or ifcXML model in a ZIP archive, `IfcZipCodec`
// and its typed refusals. It wraps both codecs, siblings that never depend
// on each other, so it lives in this orchestration layer. The signature
// check is always compiled; the rest needs `zip`.
pub mod ifczip;

// The layout an ifcXML document declares, for readers handed a document
// without its layout (an ifcZIP entry, the command line). The module gates
// itself on `ifcxml` with an inner `#![cfg]`.
pub mod xml_layout;

pub use feature_report::compiled_features;
pub use io::{codecs, read_path};

#[cfg(feature = "step")]
pub use io::from_step_bytes;
