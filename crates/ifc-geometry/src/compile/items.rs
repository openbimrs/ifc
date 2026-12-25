//! Per-item meshes: one mesh for each leaf item of a Body, gross (#656) or
//! with the host's openings subtracted (#665).

use axiolid_contracts::ExecutionOptions;
use axiolid_mesh_compile_contract::MeshCompiler;
use axiolid_model::{GeometryNode, NodeId};
use ifc_model::{EntityId, Model};

use super::finest::Finest;
use super::output::holds_curve;
use super::{refused, MeshClosure, Tolerance, TriMesh};
use crate::error::{GeometryError, GeometryResult};
use crate::lower::items::lower_product_leaves;
use crate::lower::net::items::lower_product_net_leaves;
use crate::lower::{LoweringSession, NetOptions};
use crate::units;

/// One leaf item of a product's Body, meshed on its own (#656).
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct ItemMesh {
    /// The representation item; never an `IfcMappedItem`.
    pub item: EntityId,
    /// The `IfcMappedItem`s it was reached through, outermost first; empty
    /// when it is authored directly in the Body.
    pub mapped_by: Vec<EntityId>,
    /// World-space triangles in metres, this occurrence's placement applied.
    pub mesh: TriMesh,
    /// As [`CompiledMesh::closure`](super::CompiledMesh::closure).
    pub closure: MeshClosure,
}

/// Mesh each leaf item of a product's Body on its own, gross (#656).
///
/// Uses [`default_backend`](super::default_backend);
/// [`compile_product_item_meshes_with`] takes your own.
///
/// # Errors
///
/// As [`compile_product_item_meshes_with`].
#[cfg(feature = "compile-reference-backend")]
pub fn compile_product_item_meshes(
    model: &Model,
    product: EntityId,
    tolerance: Tolerance,
) -> GeometryResult<Option<Vec<ItemMesh>>> {
    compile_product_item_meshes_with(&super::default_backend(), model, product, tolerance)
}

/// Mesh each leaf item of a product's Body with a caller-supplied backend.
///
/// A viewer that colours per item needs one mesh per styled item, in the
/// order its colours come: index `i` here and index `i` of
/// `ColourResolver::item_colours` name the same `item`.
///
/// # Return values
///
/// * `Ok(None)`: the product has no Body representation, in the cases where
///   [`compile_product_mesh_with`](super::compile_product_mesh_with) returns
///   `None`.
/// * `Ok(Some(vec![]))`: the Body's items expand to no leaves. Unlike this,
///   `compile_product_mesh_with` returns `Ok(None)` for an empty `Items`.
///
/// # Order
///
/// One entry per leaf, in authored `Items` order, depth first, every
/// `IfcMappedItem` expanded through `MappingSource.MappedRepresentation`.
/// Every other item is a leaf, including booleans, CSG and geometric sets.
/// The representation is the one `select_product_representation` picks for
/// the Body. Two occurrences of one map give two entries with the same
/// `item` and different `mapped_by`.
///
/// # Geometry
///
/// Each leaf compiles the nodes and transforms the whole Body does, so for a
/// single-item Body without maps the mesh equals
/// [`compile_product_mesh_with`](super::compile_product_mesh_with)'s bit for
/// bit. For several items the triangle counts sum to the product mesh's and
/// the bounds join to its bounds. The meshes are gross: openings are not
/// subtracted (ADR 0014). A curve leaf is compiled as the backend treats a
/// one-item Body of that curve.
///
/// # Errors
///
/// All or nothing; no partial list is returned. Any lowering error of any
/// leaf is returned unchanged (`MissingEntity`, `Unsupported`, `CyclicChain`
/// or `ChainTooDeep` of kind `"mapped item"`, units errors), as
/// `compile_product_mesh_with` raises them. A backend refusal of any leaf is
/// [`GeometryError::CompilationRefused`](crate::error::GeometryError::CompilationRefused)
/// naming `product`, or its seam-window variants.
///
/// # Cost
///
/// One lowering per product and one compilation per leaf. A map's source is
/// lowered once per product and instanced.
pub fn compile_product_item_meshes_with<B: MeshCompiler>(
    backend: &B,
    model: &Model,
    product: EntityId,
    tolerance: Tolerance,
) -> GeometryResult<Option<Vec<ItemMesh>>> {
    gross_items(backend, model, product, Curves::Refuse, tolerance)
}

/// What to do with a leaf that is a curve and has no mesh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Curves {
    /// Refuse the product, as the stated functions do.
    Refuse,
    /// Leave it out: a caller that wants areas or volumes has no use for it.
    #[cfg(feature = "section")]
    LeaveOut,
}

impl Curves {
    fn keeps(self, session: &LoweringSession<'_>, leaf: NodeId) -> bool {
        self == Self::Refuse || !holds_curve(session, leaf, 0)
    }
}

pub(super) fn gross_items<B: MeshCompiler>(
    backend: &B,
    model: &Model,
    product: EntityId,
    curves: Curves,
    tolerance: Tolerance,
) -> GeometryResult<Option<Vec<ItemMesh>>> {
    let scale = units::resolve(model)?;
    let mut session = LoweringSession::new(model, &scale);
    let Some(mut leaves) = lower_product_leaves(&mut session, product)? else {
        return Ok(None);
    };
    leaves.retain(|leaf| curves.keeps(&session, leaf.root));
    if leaves.is_empty() {
        return Ok(Some(Vec::new()));
    }
    // `finish` needs one root; the leaves are compiled from their own.
    let root = if let [only] = leaves.as_slice() {
        only.root
    } else {
        let mut distinct: Vec<_> = leaves.iter().map(|leaf| leaf.root).collect();
        distinct.sort();
        distinct.dedup();
        session.node_for(product, GeometryNode::Collection(distinct))?
    };
    let lowered = session.finish(root)?;

    let backend = &Finest(backend);
    let options = ExecutionOptions::new(tolerance);
    leaves
        .into_iter()
        .map(|leaf| {
            backend
                .compile_mesh_reported(&lowered.graph, leaf.root, &options)
                .map(|outcome| ItemMesh {
                    item: leaf.item,
                    mapped_by: leaf.mapped_by,
                    mesh: outcome.mesh,
                    closure: outcome.closure,
                })
                .map_err(|error| refused(product, error, &lowered.provenance))
        })
        .collect::<GeometryResult<Vec<_>>>()
        .map(Some)
}

fn type_name(model: &Model, id: EntityId) -> String {
    model
        .get(id)
        .map_or_else(String::new, |entity| entity.type_name.to_string())
}

/// The leaf items of a product's Body with its openings subtracted (#665).
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct ItemNetMeshes {
    /// One mesh per leaf, in the order [`compile_product_item_meshes_with`]
    /// gives; one the openings leave nothing of is an empty mesh.
    pub items: Vec<ItemMesh>,
    /// The openings subtracted, in ascending id: each from every item. Empty
    /// when none void the product.
    pub openings: Vec<EntityId>,
    /// The openings the Body already carries, in ascending id, when `options`
    /// take them as applied.
    pub taken_as_applied: Vec<EntityId>,
}

/// Mesh each leaf item of a product's net Body on its own (#665).
///
/// Uses [`default_backend`](super::default_backend);
/// [`compile_product_item_meshes_net_with`] takes your own.
///
/// # Errors
///
/// As [`compile_product_item_meshes_net_with`].
#[cfg(feature = "compile-reference-backend")]
pub fn compile_product_item_meshes_net(
    model: &Model,
    product: EntityId,
    options: NetOptions,
    tolerance: Tolerance,
) -> GeometryResult<Option<ItemNetMeshes>> {
    compile_product_item_meshes_net_with(
        &super::default_backend(),
        model,
        product,
        options,
        tolerance,
    )
}

/// Mesh each leaf item of a product's Body, every voiding opening subtracted
/// from each, with a caller-supplied backend.
///
/// The leaves, their order and `Ok(None)` are those of
/// [`compile_product_item_meshes_with`]; without openings so are the meshes.
/// The openings, their order and the frame they are cut in are those of
/// [`compile_product_mesh_net_with`](super::compile_product_mesh_net_with),
/// so for disjoint items the volumes sum to the net mesh's.
///
/// # Errors
///
/// All or nothing, as [`compile_product_item_meshes_with`]. An opening that
/// cannot be lowered or cut is [`GeometryError::OpeningNotSubtracted`] naming
/// it. A leaf that bounds no volume is refused naming the item once there is
/// an opening to cut: `Degenerate` for a curve or point, `Unsupported` for a
/// surface. A leaf the backend refuses gross is refused as the gross path
/// refuses it.
pub fn compile_product_item_meshes_net_with<B: MeshCompiler>(
    backend: &B,
    model: &Model,
    product: EntityId,
    options: NetOptions,
    tolerance: Tolerance,
) -> GeometryResult<Option<ItemNetMeshes>> {
    net_items(backend, model, product, options, Curves::Refuse, tolerance)
}

pub(super) fn net_items<B: MeshCompiler>(
    backend: &B,
    model: &Model,
    product: EntityId,
    options: NetOptions,
    curves: Curves,
    tolerance: Tolerance,
) -> GeometryResult<Option<ItemNetMeshes>> {
    let scale = units::resolve(model)?;
    let mut session = LoweringSession::new(model, &scale);
    let Some(mut net) = lower_product_net_leaves(&mut session, product, options)? else {
        return Ok(None);
    };
    net.leaves
        .retain(|leaf| curves.keeps(&session, leaf.root()));
    let mut items = Vec::with_capacity(net.leaves.len());
    if !net.leaves.is_empty() {
        let mut roots: Vec<_> = net.leaves.iter().map(|leaf| leaf.root()).collect();
        roots.sort();
        roots.dedup();
        let lowered = session.finish_roots(roots)?;
        let (graph, provenance) = (&lowered.graph, &lowered.provenance);
        let backend = &Finest(backend);
        let compile = ExecutionOptions::new(tolerance);
        for leaf in net.leaves {
            let outcome = backend
                .compile_mesh_reported(graph, leaf.root(), &compile)
                .map_err(|error| {
                    // The leaf alone first, then the first cut that fails.
                    match backend.compile_mesh_reported(graph, leaf.gross.root, &compile) {
                        Err(error) => return refused(product, error, provenance),
                        Ok(gross) if gross.closure == MeshClosure::Surface => {
                            return GeometryError::Unsupported {
                                entity: leaf.gross.item,
                                type_name: type_name(model, leaf.gross.item),
                                detail:
                                    "an opening is subtracted from a solid, and this item is a \
                                         surface",
                            }
                        }
                        Ok(_) => {}
                    }
                    for (opening, step) in net.openings.iter().zip(&leaf.steps) {
                        if let Err(error) = backend.compile_mesh(graph, *step, &compile) {
                            return GeometryError::OpeningNotSubtracted {
                                host: product,
                                opening: *opening,
                                cause: Box::new(refused(*opening, error, provenance)),
                            };
                        }
                    }
                    refused(product, error, provenance)
                })?;
            items.push(ItemMesh {
                item: leaf.gross.item,
                mapped_by: leaf.gross.mapped_by,
                mesh: outcome.mesh,
                closure: outcome.closure,
            });
        }
    }
    Ok(Some(ItemNetMeshes {
        items,
        openings: net.openings,
        taken_as_applied: net.taken_as_applied,
    }))
}
