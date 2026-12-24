//! One recursive lowering session over one shared graph builder.
//!
//! # Why a session exists
//!
//! Recursive lowering appends to a single session-owned builder, and family
//! lowerers return [`NodeId`] instead of freezing isolated child graphs
//! (`tests/lower_session.rs` pins this). That is not a style preference: a [`NodeId`]
//! is owned by the graph that minted it, so handles from two independently
//! finished graphs are mutually foreign. Every composite IFC family needs two
//! children in one graph:
//!
//! - `IfcBooleanResult` references two operands,
//! - `IfcMappedItem` reuses one source under many transforms,
//! - a B-rep face set shares one surface across many faces,
//! - `IfcCsgSolid` nests operations arbitrarily deep.
//!
//! The session also carries the model and resolved unit scale that every
//! lowerer needs. Approximation policy is deliberately absent: lowering emits
//! exact neutral geometry, while execution providers own tessellation tolerance.
//!
//! # What it guarantees
//!
//! - **One graph.** All nodes land in one builder, so any two lowered results
//!   are composable.
//! - **Memoization.** A shared IFC entity lowered under the same frame yields
//!   the same node instead of a duplicate subtree.
//! - **Bounded recursion.** Cyclic and over-deep chains produce typed errors
//!   rather than a stack overflow.
//! - **Located failures.** Graph construction faults are translated into
//!   [`GeometryError`] values that name the offending IFC entity.

use std::collections::{BTreeMap, BTreeSet};

use axiolid_model::{GeometryGraphBuilder, GeometryNode, GraphError, NodeId};
use ifc_model::{EntityId, Model};

#[cfg(feature = "compile")]
use crate::constraint::placement::CachedPositionPolicy;
use crate::constraint::placement::LinearResolution;
use crate::error::{GeometryError, GeometryResult};
use crate::input::context::frame_of;
use crate::input::context_selector::ContextSelector;
use crate::input::representation::{
    select_product_representation, select_representation_in_contexts, RepresentationPurpose,
};
use crate::lower::{LoweredGeometry, ProvenanceMap};
use crate::slots::Slots;
use crate::transform::Transform;
use crate::units::UnitScale;

/// Recursion budget for chained IFC references.
///
/// IFC places no normative limit on placement or mapped-item nesting, so a
/// budget is the only way to terminate on malformed input that is deep rather
/// than strictly cyclic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionLimits {
    /// Maximum simultaneously active entities in one chain.
    pub max_depth: usize,
    /// Maximum elements one file-declared aggregate may materialize.
    pub max_aggregate_elements: usize,
}

impl SessionLimits {
    /// Depth budget used when a caller states no preference.
    ///
    /// Real exporter output nests placements a few levels deep; 64 is far
    /// above observed depth while still terminating quickly on bad input.
    pub const DEFAULT_MAX_DEPTH: usize = 64;

    /// Aggregate-element budget used when a caller states no preference.
    ///
    /// Sized against the largest thing a legitimate file plausibly declares:
    /// a dense triangulated face set of ~5.5M triangles expands to 16M
    /// indices, and the largest observed knot vectors are four orders of
    /// magnitude smaller. 16M `f64` is ~128 MiB, which bounds a single
    /// aggregate to something a workstation survives while still refusing the
    /// billion-element declarations that motivate this budget.
    ///
    /// This is a refusal threshold, never a truncation point: an aggregate
    /// over the limit produces [`crate::GeometryError::AggregateTooLarge`]
    /// naming the entity, and no geometry is emitted for it.
    pub const DEFAULT_MAX_AGGREGATE_ELEMENTS: usize = 16_777_216;
}

impl Default for SessionLimits {
    fn default() -> Self {
        Self {
            max_depth: Self::DEFAULT_MAX_DEPTH,
            max_aggregate_elements: Self::DEFAULT_MAX_AGGREGATE_ELEMENTS,
        }
    }
}

/// What lowering does with an `IfcPolyLoop` face bound that collapses (#46).
///
/// A poly loop "collapses" when fewer than three of its implied edges join
/// two different points, e.g. `(A, A, B, B)`: it encloses no area, so it
/// cannot bound a face. Authoring tools emit such sliver faces routinely.
///
/// The test is exactly the one the refusal applies, so
/// [`DropAndReport`](Self::DropAndReport) drops precisely the faces that
/// [`Refuse`](Self::Refuse) would have refused over, and nothing else.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum DegenerateFacePolicy {
    /// Refuse the whole representation item with
    /// [`GeometryError::Degenerate`] naming
    /// the loop. The default: a file that says a face exists is not silently
    /// contradicted.
    #[default]
    Refuse,
    /// Leave the face out and record it in
    /// [`ProvenanceMap::dropped_faces`](crate::lower::ProvenanceMap::dropped_faces).
    ///
    /// Only a face whose OUTER bound (or only bound) collapses is dropped:
    /// that face covers no area, so omitting it removes no surface. A
    /// collapsed inner bound of a face that still has a valid outer bound is
    /// still refused, because dropping the face there would remove real area.
    ///
    /// Dropping a face can leave a shell open; the backend's own closure
    /// check still decides whether the result is a solid.
    DropAndReport,
}

/// Identity of one lowering result, used to deduplicate shared entities.
///
/// The frame is part of the key. Two `IfcMappedItem`s reusing one source under
/// different transforms are different results, and collapsing them would place
/// geometry at one location only. Floats are keyed by bit pattern so the key is
/// totally ordered without imposing a tolerance policy: memoization must be an
/// exact-identity optimization, never a geometric approximation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct MemoKey {
    entity: u64,
    family: &'static str,
    basis: [[u64; 3]; 3],
    origin: [u64; 3],
}

impl MemoKey {
    fn new(entity: EntityId, family: &'static str, frame: Transform) -> Self {
        Self {
            entity: entity.0,
            family,
            basis: frame.basis.map(|axis| axis.map(f64::to_bits)),
            origin: frame.origin.map(f64::to_bits),
        }
    }
}

/// A single recursive lowering pass over one shared graph builder.
///
/// Family lowerers take `&mut LoweringSession` and return [`NodeId`]. Only the
/// public entry point calls [`LoweringSession::finish`].
#[derive(Debug)]
pub struct LoweringSession<'a> {
    model: &'a Model,
    units: &'a UnitScale,
    limits: SessionLimits,
    builder: GeometryGraphBuilder,
    nodes: usize,
    memo: BTreeMap<MemoKey, NodeId>,
    active: Vec<EntityId>,
    provenance: ProvenanceMap,
    /// `MappedTo` face set -> its `IfcIndexedTriangleTextureMap`s, built on
    /// first use. Maps point at face sets, not the other way round, so
    /// finding a face set's map means a scan; doing it once per session
    /// keeps lowering linear in the file.
    texture_maps: Option<BTreeMap<EntityId, Vec<EntityId>>>,
    /// What each appended node is, structurally, for net lowering (#44).
    ///
    /// A boolean operand must be a solid, and the graph validator rejects a
    /// `Collection` (or an `Instance` of one) there. Net lowering therefore
    /// has to split a multi-item body into its solid parts, which needs to
    /// see node kinds before the graph is frozen. Recording them at push time
    /// costs one small entry per node and avoids re-walking the builder.
    shapes: BTreeMap<NodeId, NodeShape>,
    /// Every atomic curve appended, kept for station lowering (#307).
    ///
    /// A station names a distance along its basis, and IFC gives a station
    /// on a tangent discontinuity the PREVIOUS segment's tangent while the
    /// neutral evaluators read the next one. Seeing where the basis's seams
    /// are, and its stated length, needs the curve's stored data, which the
    /// append-only builder does not hand back.
    curves: BTreeMap<NodeId, AtomicCurve>,
    /// Every curve relation and node placed at a station appended, kept
    /// for station lowering along a relation basis (#346): the seams of a
    /// composite are its joints, at running sums of its pieces' lengths,
    /// which only the stored relation states.
    relations: BTreeMap<NodeId, GeometryNode>,
    /// What to do with a collapsed poly-loop face (#46).
    face_policy: DegenerateFacePolicy,
    /// The contexts to take representations from (#457); `None` for the
    /// default choice.
    contexts: Option<&'a ContextSelector>,
    /// The openings of a net lowering, which fall back on the default choice.
    openings: BTreeSet<EntityId>,
    /// How a product's `IfcLinearPlacement` is resolved (#353).
    linear: LinearResolution<'a>,
    /// What to do with a cached `CartesianPosition` once an evaluator is
    /// supplied (#354).
    #[cfg(feature = "compile")]
    cached_positions: CachedPositionPolicy,
}

/// The structural kind of a node, as net lowering needs it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum NodeShape {
    /// Merges its members; not itself a boolean operand.
    Collection(Vec<NodeId>),
    /// Reuses `source` under `transform`.
    Instance {
        /// The reused node.
        source: NodeId,
        /// Local-to-parent transform.
        transform: axiolid_core::Transform3,
    },
    /// A family the graph validator admits as a boolean operand.
    Solid,
    /// A curve, a curve relation or an open profile: compiled to a
    /// polyline, never to a mesh (#458).
    Curve,
    /// Anything else: surfaces, closed profiles, points.
    Other,
}

/// An appended atomic curve, 2D or 3D, as stored.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum AtomicCurve {
    /// A `GeometryNode::Curve2`.
    Two(axiolid_curve::Curve2),
    /// A `GeometryNode::Curve3`.
    Three(axiolid_curve::Curve3),
}

impl AtomicCurve {
    fn of(node: &GeometryNode) -> Option<Self> {
        match node {
            GeometryNode::Curve2(curve) => Some(Self::Two(curve.clone())),
            GeometryNode::Curve3(curve) => Some(Self::Three(curve.clone())),
            _ => None,
        }
    }
}

/// A copy of `node` when it is a curve relation or a node placed at a
/// station, the relations a station basis is flattened through (#346).
fn relation_of(node: &GeometryNode) -> Option<GeometryNode> {
    matches!(
        node,
        GeometryNode::CurveRelation(_) | GeometryNode::InstanceAtStation(_)
    )
    .then(|| node.clone())
}

impl NodeShape {
    fn of(node: &GeometryNode) -> Self {
        match node {
            GeometryNode::Collection(members) => Self::Collection(members.clone()),
            GeometryNode::Instance(instance) => Self::Instance {
                source: instance.source,
                transform: instance.transform,
            },
            // Mirrors axiolid-model's `ExpectedReference::Solid`.
            GeometryNode::Primitive(_)
            | GeometryNode::HalfSpace(_)
            | GeometryNode::SolidOperation(_)
            | GeometryNode::BRep(_)
            | GeometryNode::PolygonMesh(_)
            | GeometryNode::TriMesh(_) => Self::Solid,
            GeometryNode::Curve2(_)
            | GeometryNode::Curve3(_)
            | GeometryNode::CurveRelation(_)
            | GeometryNode::OpenProfile(_) => Self::Curve,
            _ => Self::Other,
        }
    }
}

impl<'a> LoweringSession<'a> {
    /// Open a session with the default recursion budget.
    pub fn new(model: &'a Model, units: &'a UnitScale) -> Self {
        Self::with_limits(model, units, SessionLimits::default())
    }

    /// Open a session with an explicit recursion budget.
    pub fn with_limits(model: &'a Model, units: &'a UnitScale, limits: SessionLimits) -> Self {
        Self {
            model,
            units,
            limits,
            builder: GeometryGraphBuilder::new(),
            nodes: 0,
            memo: BTreeMap::new(),
            active: Vec::new(),
            provenance: ProvenanceMap::default(),
            texture_maps: None,
            contexts: None,
            openings: BTreeSet::new(),
            shapes: BTreeMap::new(),
            curves: BTreeMap::new(),
            relations: BTreeMap::new(),
            face_policy: DegenerateFacePolicy::default(),
            linear: LinearResolution::cache_only(),
            #[cfg(feature = "compile")]
            cached_positions: CachedPositionPolicy::default(),
        }
    }

    /// Derive an uncached `IfcLinearPlacement` through `evaluator` (#353).
    ///
    /// Builder-style, like [`Self::with_face_policy`], so every product
    /// entry point that takes the session -- `lower_product_items`,
    /// `lower_product_representation`, `lower_product_net` and its openings'
    /// own placements -- places products along an alignment the same way.
    /// Without it, a session reads only the cached `CartesianPosition` and
    /// refuses a placement without one, as before. The evaluator is the
    /// caller's: this crate links no implementation (ADR 0004, ADR 0012).
    ///
    /// A cached position is then checked against the derived one unless
    /// [`Self::with_cached_position_policy`] says to trust it (#354).
    #[cfg(feature = "compile")]
    #[must_use]
    pub fn with_curve_evaluator(
        mut self,
        evaluator: &'a dyn axiolid_curve_evaluate_contract::CurveEvaluator,
    ) -> Self {
        self.linear = LinearResolution::derive(evaluator, self.cached_positions);
        self
    }

    /// Set what an evaluator-taking session does with a cached
    /// `CartesianPosition` (#354). Without an evaluator it has no effect.
    #[cfg(feature = "compile")]
    #[must_use]
    pub fn with_cached_position_policy(mut self, policy: CachedPositionPolicy) -> Self {
        self.cached_positions = policy;
        if let Some(derivation) = &mut self.linear.derivation {
            derivation.cached = policy;
        }
        self
    }

    /// Whether this session derives linear placements through an evaluator.
    pub fn derives_linear_placements(&self) -> bool {
        #[cfg(feature = "compile")]
        return self.linear.derivation.is_some();
        #[cfg(not(feature = "compile"))]
        false
    }

    /// Take every product's representation from the contexts `contexts` asks
    /// for (#457) instead of the first of its purpose. A product without one
    /// there has none.
    ///
    /// An opening subtracted from a host is the exception: its Body is taken
    /// from those contexts when it has one there, and by the default choice
    /// otherwise, since a file seldom repeats its openings in each context of
    /// their hosts.
    #[must_use]
    pub fn with_contexts(mut self, contexts: &'a ContextSelector) -> Self {
        self.contexts = Some(contexts);
        self
    }

    /// Let the Body of `opening` come from any context.
    pub(crate) fn subtracts(&mut self, opening: EntityId) {
        self.openings.insert(opening);
    }

    /// The representation of `product` this session lowers for `purpose`.
    pub(crate) fn select(
        &self,
        product: EntityId,
        purpose: RepresentationPurpose,
    ) -> GeometryResult<Option<EntityId>> {
        if let Some(contexts) = self.contexts {
            let found = select_representation_in_contexts(self.model, product, purpose, contexts)?;
            if found.is_some() || !self.openings.contains(&product) {
                return Ok(found);
            }
        }
        select_product_representation(self.model, product, purpose)
    }

    /// The world frame of that representation, in metres.
    pub(crate) fn frame(
        &self,
        product: EntityId,
        purpose: RepresentationPurpose,
    ) -> GeometryResult<Option<Transform>> {
        self.select(product, purpose)?
            .map(|representation| {
                frame_of(self.model, self.units, product, representation, self.linear)
            })
            .transpose()
    }

    /// Set what lowering does with a collapsed poly-loop face (#46).
    ///
    /// Builder-style so the default constructors stay unchanged:
    /// `LoweringSession::new(model, units).with_face_policy(policy)`.
    #[must_use]
    pub fn with_face_policy(mut self, policy: DegenerateFacePolicy) -> Self {
        self.face_policy = policy;
        self
    }

    /// The degenerate-face policy in force.
    pub fn face_policy(&self) -> DegenerateFacePolicy {
        self.face_policy
    }

    /// Record a face left out under [`DegenerateFacePolicy::DropAndReport`].
    pub(crate) fn report_dropped_face(&mut self, face: EntityId) {
        self.provenance.record_dropped_face(face);
    }

    /// Record a station lowered with the kernel's seam-snapping window
    /// (#423): its `IfcPointByDistanceExpression` or
    /// `IfcAxis2PlacementLinear`.
    pub(crate) fn record_seam_window(&mut self, station: EntityId) {
        self.provenance.record_seam_window(station);
    }

    /// Record that the run `run`'s stations carry the kernel's
    /// seam-snapping window (#429) or stand at a basis end it measures
    /// (#433).
    pub(crate) fn record_seam_window_run(&mut self, run: EntityId) {
        self.provenance.record_seam_window_run(run);
    }

    /// The `IfcIndexedTriangleTextureMap`s whose `MappedTo` is `face_set`, in
    /// file order. Empty for an untextured face set.
    pub(crate) fn triangle_texture_maps(&mut self, face_set: EntityId) -> &[EntityId] {
        let model = self.model;
        let index = self.texture_maps.get_or_insert_with(|| {
            let mut index: BTreeMap<EntityId, Vec<EntityId>> = BTreeMap::new();
            // `ids_of_type` yields file order, so each list stays in it.
            for &map in model.ids_of_type("IFCINDEXEDTRIANGLETEXTUREMAP") {
                // `MappedTo` is slot 1 in IFC4 and IFC4X3 alike.
                let target = model
                    .get(map)
                    .and_then(|entity| entity.attributes.get(1))
                    .and_then(ifc_model::Value::as_ref_id);
                if let Some(target) = target {
                    index.entry(target).or_default().push(map);
                }
            }
            index
        });
        index.get(&face_set).map_or(&[], Vec::as_slice)
    }

    /// The model being lowered.
    pub fn model(&self) -> &'a Model {
        self.model
    }

    /// The resolved unit scale for this model.
    pub fn units(&self) -> &'a UnitScale {
        self.units
    }

    /// Number of nodes appended so far.
    ///
    /// Exposed so tests can assert that a memoized hit appends nothing.
    pub fn node_count(&self) -> usize {
        self.nodes
    }

    /// Append one node, attributing any graph fault to the current entity.
    pub fn node(&mut self, node: GeometryNode) -> GeometryResult<NodeId> {
        let source = self.active.last().copied();
        let shape = NodeShape::of(&node);
        let curve = AtomicCurve::of(&node);
        let relation = relation_of(&node);
        let id = self
            .builder
            .push(node)
            .map_err(|error| graph_error(source.unwrap_or(EntityId(0)), error))?;
        self.nodes += 1;
        self.shapes.insert(id, shape);
        if let Some(curve) = curve {
            self.curves.insert(id, curve);
        }
        if let Some(relation) = relation {
            self.relations.insert(id, relation);
        }
        if let Some(source) = source {
            self.provenance.record(id, source);
        }
        Ok(id)
    }

    /// Append one node, attributing any graph fault to `entity`.
    pub fn node_for(&mut self, entity: EntityId, node: GeometryNode) -> GeometryResult<NodeId> {
        let shape = NodeShape::of(&node);
        let curve = AtomicCurve::of(&node);
        let relation = relation_of(&node);
        let id = self
            .builder
            .push(node)
            .map_err(|error| graph_error(entity, error))?;
        self.nodes += 1;
        self.shapes.insert(id, shape);
        if let Some(curve) = curve {
            self.curves.insert(id, curve);
        }
        if let Some(relation) = relation {
            self.relations.insert(id, relation);
        }
        self.provenance.record(id, entity);
        Ok(id)
    }

    /// The structural kind of an appended node; `None` for a foreign id.
    pub(crate) fn shape(&self, node: NodeId) -> Option<&NodeShape> {
        self.shapes.get(&node)
    }

    /// The stored data of an appended atomic curve; `None` for any other
    /// node, a curve relation included.
    pub(crate) fn atomic_curve(&self, node: NodeId) -> Option<&AtomicCurve> {
        self.curves.get(&node)
    }

    /// The stored data of an appended curve relation or node placed at a
    /// station; `None` for any other node.
    pub(crate) fn relation(&self, node: NodeId) -> Option<&GeometryNode> {
        self.relations.get(&node)
    }

    /// Source attribution accumulated so far.
    pub fn provenance(&self) -> &ProvenanceMap {
        &self.provenance
    }

    /// Resolve an entity or report the dangling reference against `referrer`.
    pub fn entity(
        &self,
        referrer: EntityId,
        id: EntityId,
    ) -> GeometryResult<&'a ifc_model::Entity> {
        self.model.get(id).ok_or(GeometryError::MissingEntity {
            referrer,
            missing: id,
        })
    }

    /// Look up a previously lowered result for `entity` under `frame`.
    pub fn memoized(
        &self,
        entity: EntityId,
        family: &'static str,
        frame: Transform,
    ) -> Option<NodeId> {
        self.memo.get(&MemoKey::new(entity, family, frame)).copied()
    }

    /// Record the lowered result for `entity` under `frame`.
    pub fn memoize(
        &mut self,
        entity: EntityId,
        family: &'static str,
        frame: Transform,
        node: NodeId,
    ) {
        self.memo.insert(MemoKey::new(entity, family, frame), node);
    }

    /// Mark `entity` as active in the current chain.
    ///
    /// Returns [`GeometryError::CyclicChain`] if the entity is already active
    /// and [`GeometryError::ChainTooDeep`] once the depth budget is exhausted.
    /// Every successful call must be paired with [`LoweringSession::exit`].
    pub fn enter(&mut self, entity: EntityId, kind: &'static str) -> GeometryResult<()> {
        if self.active.contains(&entity) {
            return Err(GeometryError::CyclicChain { entity, kind });
        }
        if self.active.len() >= self.limits.max_depth {
            return Err(GeometryError::ChainTooDeep {
                entity,
                kind,
                limit: self.limits.max_depth,
            });
        }
        self.active.push(entity);
        Ok(())
    }

    /// Release `entity` from the active chain.
    ///
    /// Sharing is not recursion: once a subtree is complete the entity must be
    /// reachable again from a sibling branch.
    pub fn exit(&mut self, entity: EntityId) {
        if self.active.last() == Some(&entity) {
            self.active.pop();
            return;
        }
        debug_assert!(false, "lowering scopes must exit in LIFO order");
        if let Some(index) = self.active.iter().rposition(|&active| active == entity) {
            self.active.remove(index);
        }
    }

    /// Borrowed attribute view for `entity`.
    pub fn slots(&self, entity: EntityId) -> GeometryResult<Slots<'a>> {
        let resolved = self.entity(entity, entity)?;
        Ok(Slots::new(entity, resolved))
    }

    /// Upper-cased IFC type name for `entity`.
    ///
    /// Dispatch compares against canonical upper-case names because STEP files
    /// are case-insensitive in practice and exporters disagree.
    pub fn type_name(&self, entity: EntityId) -> GeometryResult<String> {
        Ok(self.entity(entity, entity)?.type_name.to_ascii_uppercase())
    }

    /// Build a typed `Unsupported` error naming the offending entity.
    pub fn unsupported(
        &self,
        entity: EntityId,
        type_name: &str,
        detail: &'static str,
    ) -> GeometryError {
        GeometryError::Unsupported {
            entity,
            type_name: type_name.to_string(),
            detail,
        }
    }

    /// Build a typed `Degenerate` error naming the offending entity.
    ///
    /// Structurally impossible geometry is distinct from an unimplemented
    /// family: the file is understood and the shape does not exist.
    pub fn degenerate(
        &self,
        entity: EntityId,
        type_name: &str,
        detail: impl Into<String>,
    ) -> GeometryError {
        GeometryError::Degenerate {
            entity,
            type_name: type_name.to_string(),
            detail: detail.into(),
        }
    }

    /// Check a file-declared aggregate size against the element budget.
    ///
    /// Takes `u128` so an overflowing product (`triangles * 3`) can be
    /// computed in a wider type and reported honestly instead of wrapping to a
    /// small number that passes the check. Returns the size as `usize` only
    /// once it is known to fit.
    ///
    /// Call this *before* reserving, not after: the point is to refuse the
    /// declaration, not to survive the allocation.
    pub fn check_aggregate(
        &self,
        entity: EntityId,
        type_name: &str,
        what: &'static str,
        requested: u128,
    ) -> GeometryResult<usize> {
        let limit = self.limits.max_aggregate_elements;
        if requested > limit as u128 {
            return Err(GeometryError::AggregateTooLarge {
                entity,
                type_name: type_name.to_string(),
                what,
                requested,
                limit,
            });
        }
        Ok(requested as usize)
    }

    /// Lower a nested operand through the total dispatcher.
    ///
    /// Kept on the session so recursive families do not each re-import the
    /// dispatcher and risk diverging on cycle/limit handling.
    pub fn lower_operand(&mut self, entity: EntityId, frame: Transform) -> GeometryResult<NodeId> {
        crate::lower::dispatch::lower_representation_item(self, entity, frame)
    }

    /// Freeze the graph with `root` as its single output root.
    pub fn finish(self, root: NodeId) -> GeometryResult<LoweredGeometry> {
        self.finish_roots(vec![root])
    }

    /// Freeze the graph with `roots` as its output roots, in that order, so
    /// that each stays addressable in the graph and in its encodings: the
    /// steps of a net lowering, say (#712). [`LoweredGeometry::root`] is the
    /// last one.
    ///
    /// # Errors
    ///
    /// `Degenerate` for no roots, and for whatever the graph refuses.
    pub fn finish_roots(self, roots: Vec<NodeId>) -> GeometryResult<LoweredGeometry> {
        let entity = self.current_entity();
        let Some(&root) = roots.last() else {
            return Err(GeometryError::Degenerate {
                entity,
                type_name: "geometry graph".to_string(),
                detail: "a graph needs at least one root".to_string(),
            });
        };
        let graph = self
            .builder
            .finish(roots)
            .map_err(|error| graph_error(entity, error))?;
        Ok(LoweredGeometry {
            graph,
            root,
            provenance: self.provenance,
        })
    }

    /// Best-effort attribution target for graph faults raised outside a family.
    fn current_entity(&self) -> EntityId {
        self.active.last().copied().unwrap_or(EntityId(0))
    }
}

/// Translate a graph construction fault into a located IFC error.
///
/// A bare [`GraphError`] names a `NodeId`, which is meaningless when debugging
/// a 500k-entity file; the IFC entity is the addressable unit.
pub(crate) fn graph_error(entity: EntityId, error: GraphError) -> GeometryError {
    GeometryError::Degenerate {
        entity,
        type_name: "geometry graph".to_string(),
        detail: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_memo_key_separates_entity_family_and_frame() {
        let frame = Transform::identity();
        let mut moved = Transform::identity();
        moved.origin = [1.0, 0.0, 0.0];

        let base = MemoKey::new(EntityId(1), "solid", frame);
        assert_eq!(base, MemoKey::new(EntityId(1), "solid", frame));
        assert_ne!(base, MemoKey::new(EntityId(2), "solid", frame));
        assert_ne!(base, MemoKey::new(EntityId(1), "profile", frame));
        assert_ne!(base, MemoKey::new(EntityId(1), "solid", moved));
    }

    #[test]
    fn signed_zero_does_not_alias_positive_zero_in_the_key() {
        // -0.0 == 0.0 numerically but has a distinct bit pattern. Keying on
        // bits keeps memoization an exact-identity optimization.
        let mut negative = Transform::identity();
        negative.origin = [-0.0, 0.0, 0.0];
        assert_ne!(
            MemoKey::new(EntityId(1), "solid", Transform::identity()),
            MemoKey::new(EntityId(1), "solid", negative)
        );
    }

    #[test]
    fn the_default_aggregate_budget_is_documented() {
        assert_eq!(
            SessionLimits::default().max_aggregate_elements,
            SessionLimits::DEFAULT_MAX_AGGREGATE_ELEMENTS
        );
        assert_eq!(SessionLimits::DEFAULT_MAX_AGGREGATE_ELEMENTS, 16_777_216);
    }

    #[test]
    fn the_default_depth_budget_is_documented() {
        assert_eq!(
            SessionLimits::default().max_depth,
            SessionLimits::DEFAULT_MAX_DEPTH
        );
    }
}
