//! Shared bodies and where they stand: what a viewer draws as instances
//! (#643).
//!
//! A type placed many times is one `IfcRepresentationMap` that many
//! `IfcMappedItem`s name. [`compile_instanced_bodies_with`] meshes each mapped
//! representation once, in its own coordinates, and says for every product
//! which of them its Body is made of and by which transforms.
//!
//! # When instances are the whole answer
//!
//! A Body may mix mapped items with items of its own
//! ([`InstancedBody::own_items`]), and an opening cuts one product, not the
//! shared body ([`InstancedBody::openings`]). [`InstancedBody::is_shared`] is
//! `true` when neither applies; otherwise the product is meshed by itself
//! ([`compile_product_mesh`](super::compile_product_mesh),
//! [`compile_product_mesh_net`](super::compile_product_mesh_net)).
//!
//! # What is shared
//!
//! The key is the `MappedRepresentation`, so two maps of one representation
//! share it. Only the outermost mapping of a Body is an instance: a map inside
//! a map is part of the shared mesh.

use std::collections::BTreeMap;

use axiolid_contracts::ExecutionOptions;
use axiolid_mesh_compile_contract::MeshCompiler;
use ifc_model::{EntityId, Model};

use super::{refused, CompiledMesh, Tolerance};
use crate::error::{GeometryError, GeometryResult};
use crate::input::context::representation_frame_resolved;
use crate::input::openings::openings_by_host;
use crate::input::representation::{
    select_product_representation, Representation, RepresentationPurpose,
};
use crate::lower::mapped::{lower_representation, mapped_occurrence};
use crate::lower::LoweringSession;
use crate::resource::mapped::MappedItem;
use crate::transform::Transform;
use crate::units;

/// The Bodies of some products, shared representations stated once (#643).
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct InstancedBodies {
    /// Each mapped representation the products use, in order of first use.
    pub sources: Vec<InstanceSource>,
    /// Each product asked for, in the order asked; `Ok(None)` when it has no
    /// Body.
    pub products: Vec<(EntityId, GeometryResult<Option<InstancedBody>>)>,
}

/// One mapped representation, meshed once.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct InstanceSource {
    /// The `IfcShapeRepresentation` a map's `MappedRepresentation` names.
    pub representation: EntityId,
    /// Its items as one mesh in their own coordinates, metres; or why it
    /// cannot be meshed, which holds for every product that uses it.
    pub mesh: GeometryResult<CompiledMesh>,
}

/// One product's Body as instances.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct InstancedBody {
    /// One entry per `IfcMappedItem` of the Body, in authored order.
    pub instances: Vec<BodyInstance>,
    /// The Body's items that are not mapped, in authored order.
    pub own_items: Vec<EntityId>,
    /// The openings that void the product, in ascending id. The instances
    /// are gross.
    pub openings: Vec<EntityId>,
}

impl InstancedBody {
    /// Whether the instances are the product's Body, net as well as gross:
    /// every item is mapped and no opening voids it.
    #[must_use]
    pub fn is_shared(&self) -> bool {
        self.own_items.is_empty() && self.openings.is_empty() && !self.instances.is_empty()
    }
}

/// One occurrence of a shared representation in a product's Body.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct BodyInstance {
    /// The `IfcMappedItem`.
    pub item: EntityId,
    /// Its `MappingSource`, the `IfcRepresentationMap`.
    pub map: EntityId,
    /// Index into [`InstancedBodies::sources`].
    pub source: usize,
    /// From the source's coordinates to world, metres: the product's
    /// placement, `MappingTarget` and `MappingOrigin`. It may scale or
    /// mirror.
    pub transform: Transform,
}

/// The Bodies of `products` as shared meshes and transforms (#643).
///
/// Uses [`default_backend`](super::default_backend);
/// [`compile_instanced_bodies_with`] takes your own.
///
/// # Errors
///
/// As [`compile_instanced_bodies_with`].
#[cfg(feature = "compile-reference-backend")]
pub fn compile_instanced_bodies(
    model: &Model,
    products: &[EntityId],
    tolerance: Tolerance,
) -> GeometryResult<InstancedBodies> {
    compile_instanced_bodies_with(&super::default_backend(), model, products, tolerance)
}

/// The Bodies of `products` as shared meshes and transforms, with a
/// caller-supplied backend.
///
/// A source's vertices under an instance's `transform` are the vertices
/// [`compile_product_mesh_with`](super::compile_product_mesh_with) gives that
/// part of the Body, up to rounding and to the chords of a curve, whose
/// tolerance here applies before a mapping's scale.
///
/// # Errors
///
/// The model's units. Everything else is refused by itself: a product whose
/// placement or mapping cannot be resolved in
/// [`InstancedBodies::products`], a representation that cannot be meshed in
/// [`InstanceSource::mesh`].
///
/// # Cost
///
/// One compilation per shared representation, whatever the number of
/// products. Items of a product's own are named, not compiled.
pub fn compile_instanced_bodies_with<B: MeshCompiler>(
    backend: &B,
    model: &Model,
    products: &[EntityId],
    tolerance: Tolerance,
) -> GeometryResult<InstancedBodies> {
    let scale = units::resolve(model)?;
    let openings = openings_by_host(model);
    let session = LoweringSession::new(model, &scale);
    let mut index = BTreeMap::new();
    let mut representations = Vec::new();
    let products = products
        .iter()
        .map(|&product| {
            let body = instances(&session, product, &mut index, &mut representations).map(|body| {
                body.map(|(instances, own_items)| InstancedBody {
                    instances,
                    own_items,
                    openings: openings.get(&product).cloned().unwrap_or_default(),
                })
            });
            (product, body)
        })
        .collect();

    let options = ExecutionOptions::new(tolerance);
    let sources = representations
        .into_iter()
        .map(|representation| {
            let mut session = LoweringSession::new(model, &scale);
            let mesh = lower_representation(&mut session, representation)
                .and_then(|root| session.finish(root))
                .and_then(|lowered| {
                    backend
                        .compile_mesh_reported(&lowered.graph, lowered.root, &options)
                        .map(|outcome| CompiledMesh {
                            mesh: outcome.mesh,
                            closure: outcome.closure,
                        })
                        .map_err(|error| refused(representation, error, &lowered.provenance))
                });
            InstanceSource {
                representation,
                mesh,
            }
        })
        .collect();
    Ok(InstancedBodies { sources, products })
}

/// A product's mapped items and its own ones; a representation seen for the
/// first time joins `representations`.
fn instances(
    session: &LoweringSession<'_>,
    product: EntityId,
    index: &mut BTreeMap<EntityId, usize>,
    representations: &mut Vec<EntityId>,
) -> GeometryResult<Option<(Vec<BodyInstance>, Vec<EntityId>)>> {
    let model = session.model();
    let purpose = RepresentationPurpose::Body;
    let Some(representation) = select_product_representation(model, product, purpose)? else {
        return Ok(None);
    };
    let Some(frame) = representation_frame_resolved(
        model,
        session.units(),
        product,
        purpose,
        session.linear_resolution(),
    )?
    else {
        return Ok(None);
    };
    let entity = model
        .get(representation)
        .ok_or(GeometryError::MissingEntity {
            referrer: product,
            missing: representation,
        })?;
    let (mut found, mut own) = (Vec::new(), Vec::new());
    for item in Representation::new(representation, entity).items()? {
        let entity = session.entity(representation, item)?;
        if !entity.is_type("IFCMAPPEDITEM") {
            own.push(item);
            continue;
        }
        let occurrence = mapped_occurrence(session, item, frame)?;
        found.push((
            occurrence.representation,
            BodyInstance {
                item,
                map: MappedItem::new(item, entity).mapping_source()?,
                source: 0,
                transform: occurrence.placement,
            },
        ));
    }
    // Indexed once the whole product resolves, so that a refused one leaves no
    // source nobody uses.
    let instances = found
        .into_iter()
        .map(|(representation, mut instance)| {
            instance.source = *index.entry(representation).or_insert_with(|| {
                representations.push(representation);
                representations.len() - 1
            });
            instance
        })
        .collect();
    Ok(Some((instances, own)))
}
