# 0023 — Derived indexes are maintained once built

- **Status:** Accepted
- **Date:** 2026-10-28
- **Deciders:** openbimrs contributors
- **Supersedes:** —

## Context

Staging a checked authoring batch cost time that grew with the size of the
model and, for a batch, with the square of its length
([#587](https://github.com/openbimrs/ifc/issues/587)). An editor authoring
one wall into a model of 100,000 walls (1.3 million entities) waited 727 ms
for it; a batch of 10,000 walls took 48 s and its undo 2.7 s; typing 10,000
walls took 30 s. The causes were scans repeated for every operation: the
planner read every `IfcRoot` of the model to find a GlobalId, every lookup of
a relationship scanned all relationships of its type, the overlay built the
whole reverse index, a commit that removed anything built it again, and an
undo searched file order from the front. Inside a batch, every operation
walked the batch's own records again, and every object typed by one type
copied and rechecked the type's whole, growing, list.

Reading a file must not pay for any of this: a codec that parses and writes
back never asks who references whom, which is why the reverse index was built
on demand and not on insert.

## Decision

The model keeps its derived indexes once something asks for them, and keeps
them current.

- `Model::reverse_index` and `Model::global_id_candidates` build their index
  on the first call, one scan, and every primitive write (`insert`,
  `set_attribute(s)`, `remove`) and every step of an undo or redo then moves
  only the difference between the footprint of the entity before and after
  (its references by slot, and its GlobalId text). A model nobody asks never
  builds them; `insert_lazy` drops them rather than decode;
  `Model::drop_derived_indexes` frees them. A clone copies them.
- The GlobalId index is schema-free: it lists every entity whose first
  attribute is text that `Guid::parse` accepts, which is where IFC puts the
  GlobalId of every `IfcRoot`. The authoring planner filters the candidates
  by `IfcRoot` with the schema. Text that does not parse is found by a scan,
  as before.
- The authoring overlay keeps two indexes over the batch's own records (who
  references a target, which created entities have a type) and reads the
  base model's reverse index. Relationship lookups go through the referrers
  of the object. The first object a batch assigns to a type's relationship
  rechecks the whole record; later ones check themselves and are appended.
- File order and type buckets are searched from the end, which is where an
  undo removes.

Every public signature of the authoring API is unchanged.

## Alternatives considered

| Option | Why not |
| --- | --- |
| An `AuthoringIndex` the caller holds and passes in | Threads a new argument through every call, and goes stale at every undo, history walk, property edit and direct write the caller makes without telling it. |
| Build the indexes eagerly on insert | Taxes every codec read for a query most reads never make. |
| Make the GlobalId index schema-aware | `ifc-model` takes no schema; the slot-0 convention plus a filter in the facade keeps the dependency direction. |

## Consequences

**Positive**

- Staging a batch costs the batch. Measured on one machine
  ([`benchmarks/baseline.md`](https://github.com/openbimrs/ifc/blob/main/benchmarks/baseline.md#authoring-587)):
  one wall into 100,000 walls 727 ms to 0.06 ms; a batch of 10,000 walls 48 s
  to 0.76 s (100,000 walls: 9.5 s); typing 10,000 walls 30 s to 0.12 s; the
  undo of 10,000 walls 2.7 s to 0.12 s.
- A commit that removes entities no longer scans the model once it has the
  index.
- A base GlobalId held by several `IfcRoot`s is refused while any of them
  remains in the model; the check used to see one holder chosen by hash
  order.

**Negative / costs**

- Memory: 40 bytes per entity when built in one go (5 MB at 130,000
  entities, 50 MB at 1.3 million); 110 to 126 bytes per entity (14 MB and
  163 MB) once a batch has grown them insert by insert, as the tables keep
  their slack. Freed by `Model::drop_derived_indexes`.
- The first call pays the build: 57 ms at 130,000 entities, 1.1 s at 1.3
  million.
- Every write pays a footprint, but only on a model whose indexes are built.
- The undo of a batch scales a little worse than linearly at 1.3 million
  entities (0.95 microseconds a step at 130,000 entities, 1.7 at 1.3 million;
  a step is one entity the batch created), which is memory traffic, not a
  term in the batch size.

**Follow-ups / risks to watch**

- The GlobalId index relies on the IFC convention that the GlobalId is the
  first attribute; an entity outside it is a harmless extra candidate.
- A write path added to `Model` must report its footprint, or the indexes go
  stale; `tests/maintained_index.rs` and the two property tests compare the
  maintained indexes with a fresh build after every step.

## Relation to existing code

- `crates/ifc-model/src/index/maintained.rs`, the hooks in `model.rs`,
  `mutation/edit.rs`, `mutation/step.rs` and `mutation/transaction.rs`.
- `crates/openbim-ifc/src/authoring/overlay.rs`, `plan.rs`, `relate.rs`,
  `propagate.rs`, `check.rs`.

## Amendment (2026-10-29): lookups read referrers and refuse what they reach (#608)

**Problem.** Meshing one wall of 50,000 took 142 ms. About 99% was
`ifc_style::StyleIndex::new`, which walked every entity of the model to index
style records on each `ColourResolver::new`; the material lookups read every
`IfcRelAssociatesMaterial` and `IfcRelDefinesByType` per product (quadratic
over a whole model), and the resolver indexed every `IfcShapeAspect` per call.
Inside `Model::preview` nothing could be cached across calls, since every
preview changes the model.

**Decision.** A lookup finds the style, material and aspect records through
the referrers of the entity it is asked about, and reads only the records that
reference it in the attribute that names it (`IfcStyledItem.Item`,
`IfcPresentationLayerAssignment.AssignedItems`,
`IfcMaterialDefinitionRepresentation.RepresentedMaterial`, `RelatedObjects` of
`IfcRelAssociatesMaterial` and `IfcRelDefinesByType`, and the shape aspect
whose `ShapeRepresentations` lists a representation whose `Items` list the
item). `ifc-model` gains `Model::reverse_index_if_built` and
`ReverseIndex::build_from` (the references held by chosen entities in one
pass). `ifc-style` and `ifc-material` use the model's index when something
built it, else one pass over only the record types they read, and never leave
an index behind. The `openbim-ifc` facade builds the model's maintained
index on the first colour lookup (`ColourResolver::new`), so every later
resolver, also inside a preview, finds it built and current.

**Consequences.**

- A malformed record refuses only the lookups that reach it, with the error it
  gave before. `StyleIndex::new` no longer validates every assignment (it keeps
  its `Result` and never returns `Err`), and a malformed style, material or
  aspect record elsewhere no longer refuses every product.
- Several records on one item or material are read in ascending id.
- The first colour lookup on a model pays one reverse-index scan, which the
  model then keeps (ADR 0023's memory cost applies).
- Measured
  ([`benchmarks/baseline.md`](https://github.com/openbimrs/ifc/blob/main/benchmarks/baseline.md#meshing-a-subset-608)):
  one wall of 50,000, 152 ms to 0.009 ms; with a material 177 ms to 0.013 ms;
  inside `Model::preview` 144 ms to 0.07 ms.

**Rejected.**

| Option | Why not |
| --- | --- |
| A type-bucket `StyleIndex` that still validates every record | Still O(records of those types) on each resolver, and a malformed record anywhere refuses everything. |
| A per-revision cache of the style index | A preview changes the model, so every preview misses it. |

## Amendment (2026-12-24): batches cost the batch, one-shot readers stay one-shot (#598 to #602)

**Removal.** `Model::remove` searches and shifts the file order, a type bucket
and the referrer list of everything the entity names, so removing k entities of
N was `O(k * N)`: 10,000 walls of 100,000 took 83 s. `Model::remove_many`
rewrites each of those lists once, from the first entry that goes; a run of
removals in a `Transaction` uses it, and its undo and redo merge the entries
back the same way (0.36 s and 0.12 s).

**Who keeps the index.** A caller that edits or answers questions about a model
it keeps uses `Model::reverse_index`: property edits, the spatial relationship
index, the bindings' inverse lookups, the CLI. A caller that reads a model once
uses the index when there is one and otherwise builds its own and drops it:
validation, a unit conversion, a commit with removals on a model nobody has
asked. They would leave every later write of the model paying for an index its
owner never wanted.

**Append.** The entities an append may reuse are bucketed by a hash of what
equality compares, references excepted, once per type and append. The bucket
keeps the order of a scan, so the entity reused is the same.

**GlobalId text that does not parse** is scanned for once per batch.
