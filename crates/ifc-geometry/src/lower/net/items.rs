//! Each leaf item of a Body with the host's openings subtracted (#665).
//!
//! The leaves are those of [`lower_product_leaves_in`], lowered in the frame
//! the whole net Body is ([`NetFrame`]), and every opening is cut from each of
//! them in ascending opening id, as it is cut from each part of the Body. One
//! `Instance` with the host's world transform stands above each result.

use axiolid_core::BooleanOperator;
use axiolid_model::{GeometryNode, NodeId, SolidOperation};
use ifc_model::EntityId;

use super::boolean_body;
use super::frame::NetFrame;
use super::{opening_tools, place, solid_parts, NetOptions};
use crate::error::{GeometryError, GeometryResult};
use crate::lower::items::{
    lower_product_leaves, lower_product_leaves_in, lower_product_leaves_in_world, LeafRoot,
};
use crate::lower::session::LoweringSession;
use crate::transform::Transform;

/// One leaf item with every opening of its host cut from it.
pub(crate) struct NetLeaf {
    /// The item and its gross root, in world coordinates.
    pub(crate) gross: LeafRoot,
    /// The leaf after each of [`NetLeaves::openings`], in that order; empty
    /// when none was cut.
    pub(crate) steps: Vec<NodeId>,
}

impl NetLeaf {
    /// The leaf with every opening cut.
    pub(crate) fn root(&self) -> NodeId {
        self.steps.last().copied().unwrap_or(self.gross.root)
    }
}

/// The leaves of a net Body, and which openings were cut from each.
pub(crate) struct NetLeaves {
    pub(crate) leaves: Vec<NetLeaf>,
    /// The openings subtracted, in ascending id.
    pub(crate) openings: Vec<EntityId>,
    /// The openings the Body already carries, in ascending id.
    pub(crate) taken_as_applied: Vec<EntityId>,
}

/// Lower each leaf item of `product`'s Body with its openings subtracted.
///
/// `Ok(None)` when the product has no Body. With no opening to cut the
/// leaves are the gross ones, in the frame the whole net Body uses.
///
/// # Errors
///
/// As [`lower_product_net_with`](super::lower_product_net_with). A leaf that
/// bounds no volume is `Degenerate` naming the item once there is an opening
/// to cut: it cannot be a boolean's operand, and leaving it whole would
/// misstate the net Body.
pub(crate) fn lower_product_net_leaves(
    session: &mut LoweringSession<'_>,
    product: EntityId,
    options: NetOptions,
) -> GeometryResult<Option<NetLeaves>> {
    let voidings = options.voidings(session.model(), product)?;
    for voiding in &voidings {
        session.subtracts(voiding.opening);
    }
    let gross_only = |leaves: Vec<LeafRoot>| NetLeaves {
        leaves: leaves
            .into_iter()
            .map(|gross| NetLeaf {
                gross,
                steps: Vec::new(),
            })
            .collect(),
        openings: Vec::new(),
        taken_as_applied: Vec::new(),
    };
    if voidings.is_empty() && !boolean_body::body_holds_boolean(session, product) {
        return Ok(lower_product_leaves(session, product)?.map(gross_only));
    }
    let Some(frame) = NetFrame::for_host(session, product, &voidings)? else {
        return Ok(None);
    };
    let to_world = frame.to_world();
    let local = match &frame {
        NetFrame::Host { .. } => lower_product_leaves_in(session, product, Transform::identity())?,
        NetFrame::World => lower_product_leaves_in_world(session, product)?,
    };
    let Some(local) = local else {
        return Ok(None);
    };

    let mut cuts = Vec::with_capacity(voidings.len());
    let mut taken_as_applied = Vec::new();
    for voiding in voidings {
        match opening_tools(session, &frame, product, &voiding, options)? {
            Some((_, tools)) => cuts.push((voiding, tools)),
            None => taken_as_applied.push(voiding.opening),
        }
    }

    let mut leaves = Vec::with_capacity(local.len());
    for leaf in local {
        let mut steps = Vec::with_capacity(cuts.len());
        if !cuts.is_empty() {
            let mut heads = solid_parts(session, leaf.root, leaf.item)?;
            for (voiding, tools) in &cuts {
                let refuse = |cause: GeometryError| GeometryError::OpeningNotSubtracted {
                    host: product,
                    opening: voiding.opening,
                    cause: Box::new(cause),
                };
                for head in &mut heads {
                    for &tool in tools {
                        *head = session
                            .node_for(
                                voiding.relation,
                                GeometryNode::SolidOperation(SolidOperation::Boolean {
                                    left: *head,
                                    right: tool,
                                    operator: BooleanOperator::Difference,
                                }),
                            )
                            .map_err(refuse)?;
                    }
                }
                let result = match heads.as_slice() {
                    [single] => *single,
                    _ => session
                        .node_for(voiding.relation, GeometryNode::Collection(heads.clone()))
                        .map_err(refuse)?,
                };
                steps.push(place(session, result, to_world, voiding.relation).map_err(refuse)?);
            }
        }
        let root = place(session, leaf.root, to_world, leaf.item)?;
        leaves.push(NetLeaf {
            gross: LeafRoot { root, ..leaf },
            steps,
        });
    }
    Ok(Some(NetLeaves {
        leaves,
        openings: cuts.iter().map(|(voiding, _)| voiding.opening).collect(),
        taken_as_applied,
    }))
}
