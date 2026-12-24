//! Product Bodies as instances of shared meshes (#643).
//!
//! For a viewer that draws a type placed many times as one mesh with many
//! transforms. [`compile_instanced_bodies_with`] does the work; this module
//! re-expresses it as [`product_meshes`](super::product_meshes) does for one
//! mesh per product: `f32` positions, here in the shared representation's own
//! coordinates, an `f64` transform per occurrence, a colour per product and
//! one refusal per product or shared mesh.

#![cfg(feature = "mesh")]

pub use ifc_geometry::compile::BodyInstance;
use ifc_geometry::compile::{
    compile_instanced_bodies_with, default_backend, MeshClosure, Tolerance,
};
use ifc_geometry::{geometric_products, GeometryResult};
use ifc_model::{EntityId, Model};

use super::colour::{ColourError, ColourResolver, SurfaceColour};

/// Product Bodies over shared meshes.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ProductInstances {
    /// Each mapped representation the products use, meshed once;
    /// [`BodyInstance::source`] is an index into it.
    pub sources: Vec<SharedMesh>,
    /// Each product, or the typed reason its placement or mapping cannot be
    /// resolved.
    pub products: Vec<(EntityId, GeometryResult<InstancedProduct>)>,
}

/// One mapped representation, meshed once in its own coordinates.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct SharedMesh {
    /// The `IfcShapeRepresentation` the maps name.
    pub representation: EntityId,
    /// Its triangles, or the refusal every product that uses it shares.
    pub mesh: GeometryResult<SharedTriangles>,
}

/// The triangles of a [`SharedMesh`].
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct SharedTriangles {
    /// Vertex positions, `x, y, z` per vertex, in metres in the
    /// representation's own coordinates; [`BodyInstance::transform`] places
    /// them in the world.
    pub positions: Vec<f32>,
    /// Triangle corners, three indices into the vertices per triangle.
    pub indices: Vec<u32>,
    /// Whether the mesh bounds a solid. A transform that mirrors turns its
    /// triangles inside out.
    pub closure: MeshClosure,
}

/// One product's Body as instances. No entry of any kind means no Body.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct InstancedProduct {
    /// One per `IfcMappedItem` of the Body, in authored order.
    pub instances: Vec<BodyInstance>,
    /// The Body's items that are not mapped: they are in the product's own
    /// mesh only.
    pub own_items: Vec<EntityId>,
    /// The openings that void the product, in ascending id: its net Body is
    /// cut and no longer the shared one.
    pub openings: Vec<EntityId>,
    /// As [`ProductMesh::colour`](super::ProductMesh::colour).
    pub colour: Result<Option<SurfaceColour>, ColourError>,
}

impl InstancedProduct {
    /// Whether the instances alone are the product's Body, net and gross.
    /// Otherwise mesh the product by itself
    /// ([`product_meshes_with`](super::product_meshes_with)).
    #[must_use]
    pub fn is_shared(&self) -> bool {
        !self.instances.is_empty() && self.own_items.is_empty() && self.openings.is_empty()
    }
}

/// The Bodies of `products`, or, with `None`, of every product that has a
/// shape, as instances of shared meshes (#643).
///
/// Each mapped representation is compiled once, whatever the number of
/// products that use it. Nothing is compiled for a product that maps nothing.
///
/// ```no_run
/// # use ifc_model::Model;
/// # fn draw(_: &openbim_ifc::SharedTriangles, _: &openbim_ifc::geometry::Transform) {}
/// # fn demo(model: &Model) {
/// let bodies = openbim_ifc::product_instances(model, None);
/// for (product, body) in &bodies.products {
///     match body {
///         Ok(body) if body.is_shared() => {
///             for instance in &body.instances {
///                 if let Ok(mesh) = &bodies.sources[instance.source].mesh {
///                     draw(mesh, &instance.transform);
///                 }
///             }
///         }
///         // Its own items or openings: one mesh of its own.
///         _ => drop(openbim_ifc::product_meshes(model, Some(&[*product]))),
///     }
/// }
/// # }
/// ```
pub fn product_instances(model: &Model, products: Option<&[EntityId]>) -> ProductInstances {
    let products = products.map_or_else(|| geometric_products(model), <[EntityId]>::to_vec);
    let bodies = match compile_instanced_bodies_with(
        &default_backend(),
        model,
        &products,
        Tolerance::MILLIMETRE,
    ) {
        Ok(bodies) => bodies,
        Err(error) => {
            return ProductInstances {
                sources: Vec::new(),
                products: products
                    .into_iter()
                    .map(|product| (product, Err(error.clone())))
                    .collect(),
            }
        }
    };
    let resolver = ColourResolver::new(model);
    let colour = |product| match &resolver {
        Ok(resolver) => resolver.product_colour(product),
        Err(error) => Err(error.clone()),
    };
    ProductInstances {
        sources: bodies
            .sources
            .into_iter()
            .map(|source| SharedMesh {
                representation: source.representation,
                mesh: source.mesh.map(|compiled| SharedTriangles {
                    // Narrowed on purpose, as every mesh of the facade is.
                    positions: compiled
                        .mesh
                        .positions
                        .iter()
                        .flat_map(|p| p.to_array())
                        .map(|coordinate| coordinate as f32)
                        .collect(),
                    indices: compiled.mesh.indices,
                    closure: compiled.closure,
                }),
            })
            .collect(),
        products: bodies
            .products
            .into_iter()
            .map(|(product, body)| {
                let body = body.map(|body| {
                    let (instances, own_items, openings) = body.map_or_else(
                        || (Vec::new(), Vec::new(), Vec::new()),
                        |body| (body.instances, body.own_items, body.openings),
                    );
                    InstancedProduct {
                        instances,
                        own_items,
                        openings,
                        colour: colour(product),
                    }
                });
                (product, body)
            })
            .collect(),
    }
}
