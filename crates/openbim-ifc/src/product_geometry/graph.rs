//! The neutral representation per product, as a value (#367).
//!
//! The level between placements and meshes the language bindings carry
//! (ADR 0021): each product's Body lowered into Axiolid's format-neutral
//! [`GeometryGraph`], exact (extrusions, sweeps, B-splines, unevaluated
//! booleans), for a host to evaluate with its own kernel. It computes
//! nothing: the graph is the one [`product_meshes`](crate::product_meshes)
//! hands the reference backend, and the encodings are Axiolid's versioned
//! wire format (axiolid/kernel#267, Axiolid ADR 0085), reached as
//! [`ifc_geometry::wire`] and `GeometryGraph::to_json` / `to_cbor`. A
//! payload's envelope carries the lowest version its content needs: 1.0
//! unless a station carries a seam-snapping window (#423), then 1.1, or a
//! run's sections do (#429), then 1.2, or an offset run continues to a
//! basis end the kernel measures (#433), then 1.3, or a polygonal bounded
//! half-space clips (#515), then 1.4 (axiolid/kernel#297, #301, #303,
//! #321). A window-free payload is readable by `axiolid-model` 0.3.8;
//! readers on 0.3.8 or older refuse 1.1, readers on 0.3.10 or older refuse
//! 1.2, readers on 0.3.11 or older refuse 1.3, readers on 0.3.13 or older
//! refuse 1.4.
//!
//! - **The graph is in world coordinates, metres.** Lowering composes the
//!   product's placement chain into the graph (its `Instance` transforms),
//!   exactly as the compiled meshes are in world coordinates before the
//!   mesh level re-expresses them. The [`ProductGraph::world`] placement
//!   rides along, the same answer
//!   [`product_placements`](crate::product_placements) gives, for a host
//!   that wants the product's own frame; it is never to be applied again.
//!   The wire format carries `f64` bit-exactly, so a georeferenced site
//!   loses nothing.
//! - **One refusal per product.** A product whose placement or lowering is
//!   refused keeps its typed [`GeometryError`]; the others still lower.
//!
//! [`product_net_graphs`] is the same for the net Body, with every step of
//! the subtraction as a root of its own (#712).

#![cfg(feature = "geometry-wire")]

use ifc_geometry::lower::{
    lower_product_net_with, lower_product_representation, LoweringSession, NetOptions,
    RepresentationPurpose,
};
use ifc_geometry::{
    geometric_products, products_world_transforms, units, GeometryError, GeometryGraph,
    GeometryResult, Transform,
};
use ifc_model::{EntityId, Model};

/// One product's Body as Axiolid's neutral geometry graph.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ProductGraph {
    /// The product's world placement in metres. The graph already has it
    /// applied.
    pub world: Transform,
    /// The lowered Body with one root, in world coordinates in metres;
    /// `None` when the product has no Body representation (an axis or a
    /// footprint only).
    pub graph: Option<GeometryGraph>,
}

/// The Body graph of each of `products`, or, with `None`, of every product
/// that has a shape, in id order.
///
/// A product with no Body representation is not a failure: its graph is
/// `None`, and it is still placed. A product whose placement or lowering is
/// refused carries the error. Encode a graph with `GeometryGraph::to_json`
/// or `to_cbor` (feature `geometry-wire`); a graph holding a non-finite
/// number is refused there, as
/// [`WireError::NonFinite`](ifc_geometry::wire::WireError::NonFinite).
pub fn product_graphs(
    model: &Model,
    products: Option<&[EntityId]>,
) -> Vec<(EntityId, GeometryResult<ProductGraph>)> {
    per_product(model, products, |scale, product, world| {
        Ok(ProductGraph {
            world,
            graph: lower_body(model, scale, product)?,
        })
    })
}

/// One product's net Body as a neutral geometry graph, step by step (#712).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ProductNetGraph {
    /// The product's world placement in metres. The graph already has it
    /// applied.
    pub world: Transform,
    /// The lowered Body in world coordinates in metres; `None` when the
    /// product has no Body representation. Its roots
    /// ([`GeometryGraph::roots`]) are the gross Body, then the Body after each
    /// of `openings` in that order, so the last is the net Body. One root when
    /// nothing is subtracted.
    pub graph: Option<GeometryGraph>,
    /// The openings subtracted, in ascending id: root `k + 1` has the first
    /// `k + 1` of them removed.
    pub openings: Vec<EntityId>,
    /// The openings the Body already carries, in ascending id, when `options`
    /// take them as applied.
    pub taken_as_applied: Vec<EntityId>,
}

/// The net Body graph of each of `products` with its subtraction steps, or,
/// with `None`, of every product that has a shape, in id order.
///
/// The volume an opening removes is the difference between two roots, which a
/// host measures with its own exact kernel. The encodings keep the roots in
/// order. As [`product_graphs`] otherwise.
///
/// A product whose opening cannot be lowered carries
/// [`GeometryError::OpeningNotSubtracted`] naming it.
pub fn product_net_graphs(
    model: &Model,
    products: Option<&[EntityId]>,
    options: NetOptions,
) -> Vec<(EntityId, GeometryResult<ProductNetGraph>)> {
    per_product(model, products, |scale, product, world| {
        let mut session = LoweringSession::new(model, scale);
        let Some(net) = lower_product_net_with(&mut session, product, options)? else {
            return Ok(ProductNetGraph {
                world,
                graph: None,
                openings: Vec::new(),
                taken_as_applied: Vec::new(),
            });
        };
        let mut roots = vec![net.gross];
        roots.extend(net.subtractions.iter().map(|step| step.result));
        Ok(ProductNetGraph {
            world,
            graph: Some(session.finish_roots(roots)?.graph),
            openings: net.openings(),
            taken_as_applied: net.taken_as_applied.iter().map(|a| a.opening).collect(),
        })
    })
}

/// `lower` for each product that is placed, with the project's units.
fn per_product<T>(
    model: &Model,
    products: Option<&[EntityId]>,
    lower: impl Fn(&ifc_geometry::UnitScale, EntityId, Transform) -> GeometryResult<T>,
) -> Vec<(EntityId, GeometryResult<T>)> {
    let products = products.map_or_else(|| geometric_products(model), <[EntityId]>::to_vec);
    let scale = match units::resolve(model) {
        Ok(scale) => scale,
        Err(error) => {
            return products
                .into_iter()
                .map(|product| (product, Err(error.clone())))
                .collect();
        }
    };
    products_world_transforms(model, &scale, products)
        .into_iter()
        .map(|(product, world)| {
            let result = world.and_then(|world| lower(&scale, product, world));
            (product, result)
        })
        .collect()
}

/// The product's Body lowered into a fresh graph, as the mesh compiler
/// lowers it.
fn lower_body(
    model: &Model,
    scale: &ifc_geometry::UnitScale,
    product: EntityId,
) -> Result<Option<GeometryGraph>, GeometryError> {
    let mut session = LoweringSession::new(model, scale);
    let Some(root) =
        lower_product_representation(&mut session, product, RepresentationPurpose::Body)?
    else {
        return Ok(None);
    };
    Ok(Some(session.finish(root)?.graph))
}
