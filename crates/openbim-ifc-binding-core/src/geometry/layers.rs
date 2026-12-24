//! One mesh per material layer of a layered wall, slab or plate for the hosts
//! (#700): the product's Body cut at the boundaries of its
//! `IfcMaterialLayerSetUsage`. The facade's `product_layer_meshes`.
//!
//! A product has one vertex and one index array, and each [`LayerMesh`] names
//! its range of both, so a host uploads two buffers and draws a range per
//! material. Layers keep the order of the set, a layer without a part (one of
//! no thickness, or one the Body does not reach) included, with an empty range.
//!
//! Feature `mesh` with `material`.

use super::{matrix, GeometryRefusal};
use crate::record::{Field, Record, ToRecord};
use crate::{BindingError, IfcModel};

/// One material layer's part of a product's Body.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerMesh {
    /// Its index in `IfcMaterialLayerSet.MaterialLayers`.
    pub index: usize,
    /// The `IfcMaterialLayer`.
    pub layer: u64,
    /// Its `IfcMaterial`; `None` for a layer without one (an air gap).
    pub material: Option<u64>,
    /// Its thickness, metres.
    pub thickness: f64,
    /// Its first vertex in the product's positions.
    pub first_vertex: usize,
    /// How many vertices it has.
    pub vertex_count: usize,
    /// Its first entry in the product's indices.
    pub first_index: usize,
    /// How many entries it has, three per triangle.
    pub index_count: usize,
    /// `solid`, `surface`, or `unknown` for a layer of no thickness.
    pub closure: String,
}

/// One product's Body, split by material layer.
#[derive(Debug, Clone, PartialEq)]
pub struct ProductLayers {
    /// The product's entity id.
    pub id: u64,
    /// Its `GlobalId`.
    pub global_id: Option<String>,
    /// Its entity type, upper-case.
    pub type_name: String,
    /// The world transform of the frame the positions, `normal` and
    /// `boundaries` are in, 4x4 column-major, metres.
    pub transform: Option<[f64; 16]>,
    /// The `IfcMaterialLayerSetUsage`.
    pub usage: Option<u64>,
    /// The `IfcMaterialLayerSet`.
    pub layer_set: Option<u64>,
    /// The unit normal of the planes between the layers.
    pub normal: Option<[f64; 3]>,
    /// One more than there are layers: the signed distances of the planes along
    /// `normal`, metres, ascending. The outermost layers extend to the Body's
    /// faces.
    pub boundaries: Vec<f64>,
    /// The layers, in the order of the set. None and no refusal is a product
    /// without a layer set usage, or without a Body.
    pub layers: Vec<LayerMesh>,
    /// The openings subtracted, ascending; empty for a gross Body.
    pub openings: Vec<u64>,
    /// The openings taken as already applied, ascending.
    pub taken_as_applied: Vec<u64>,
    /// Why there are no layers.
    pub refusal: Option<GeometryRefusal>,
    /// The index of the layer that could not be split off, when that is why.
    pub refused_layer: Option<usize>,
    /// `x, y, z` per vertex, metres, relative to `transform`.
    pub positions: Vec<f32>,
    /// Three indices into the product's vertices per triangle.
    pub indices: Vec<u32>,
}

impl IfcModel {
    /// The Body of each of `products` as one mesh per material layer (#700),
    /// or, with `None`, of every product with a layer set usage and a shape, in
    /// id order: gross, or with `net` less the openings that void it.
    ///
    /// An opening that states only a `Reference` shape refuses a net Body; with
    /// `reference_only_applied` the Body is taken to carry it already, and the
    /// opening is listed in `taken_as_applied`.
    ///
    /// Refused as a whole with `unsupported-schema`, with `invalid-value` for
    /// `reference_only_applied` without `net`, and with `feature-disabled`
    /// without the features `mesh` and `material`.
    pub fn product_layer_meshes(
        &self,
        products: Option<&[u64]>,
        net: bool,
        reference_only_applied: bool,
    ) -> Result<Vec<ProductLayers>, BindingError> {
        if reference_only_applied && !net {
            return Err(BindingError::InvalidValue(
                "reference_only_applied needs net: a gross Body has no openings".into(),
            ));
        }
        #[cfg(all(feature = "mesh", feature = "material"))]
        {
            split::layers(self, products, net, reference_only_applied)
        }
        #[cfg(not(all(feature = "mesh", feature = "material")))]
        {
            let _ = products;
            Err(BindingError::FeatureDisabled(if cfg!(feature = "mesh") {
                "material"
            } else {
                "mesh"
            }))
        }
    }
}

#[cfg(all(feature = "mesh", feature = "material"))]
mod split {
    use ifc::geometry::lower::{NetOptions, ReferenceOnlyOpenings};
    use ifc::geometry::GeometryError;
    use ifc::material::MaterialError as M;
    use ifc::{LayerBody, LayerBoundsError, MaterialLayerMeshes};

    use super::{BindingError, GeometryRefusal, IfcModel, LayerMesh, ProductLayers};
    use crate::geometry::{closure, ids, product_identity, refusal};

    pub(super) fn layers(
        model: &IfcModel,
        products: Option<&[u64]>,
        net: bool,
        reference_only_applied: bool,
    ) -> Result<Vec<ProductLayers>, BindingError> {
        let body = if net {
            LayerBody::Net(NetOptions::default().with_reference_only_openings(
                if reference_only_applied {
                    ReferenceOnlyOpenings::TakeAsApplied
                } else {
                    ReferenceOnlyOpenings::Refuse
                },
            ))
        } else {
            LayerBody::Gross
        };
        let asked = ids(products);
        let mut out = Vec::new();
        for (product, found) in ifc::product_layer_meshes(&model.inner, asked.as_deref(), body) {
            // Asked for every layered product, the others are not listed.
            if asked.is_none() && matches!(found, Ok(None)) {
                continue;
            }
            let (global_id, type_name) = product_identity(model, product.0)?;
            let mut record = ProductLayers {
                id: product.0,
                global_id,
                type_name,
                transform: None,
                usage: None,
                layer_set: None,
                normal: None,
                boundaries: Vec::new(),
                layers: Vec::new(),
                openings: Vec::new(),
                taken_as_applied: Vec::new(),
                refusal: None,
                refused_layer: None,
                positions: Vec::new(),
                indices: Vec::new(),
            };
            match found {
                Ok(Some(found)) => fill(&mut record, found)?,
                Ok(None) => {}
                Err(error) => {
                    if let LayerBoundsError::Geometry(GeometryError::LayerNotSplit {
                        layer, ..
                    }) = &error
                    {
                        record.refused_layer = Some(*layer);
                    }
                    record.refusal = Some(layer_refusal(&error));
                }
            }
            out.push(record);
        }
        Ok(out)
    }

    fn fill(record: &mut ProductLayers, found: MaterialLayerMeshes) -> Result<(), BindingError> {
        let bounds = found.bounds;
        record.transform = Some(ifc::column_major(&found.world));
        record.usage = Some(bounds.usage.0);
        record.layer_set = Some(bounds.layer_set.0);
        record.normal = Some(bounds.normal);
        record.boundaries = bounds.boundaries;
        record.openings = found.openings.iter().map(|id| id.0).collect();
        record.taken_as_applied = found.taken_as_applied.iter().map(|id| id.0).collect();
        for (bounded, mesh) in bounds.layers.iter().zip(found.layers) {
            let first_vertex = record.positions.len() / 3;
            let base = u32::try_from(first_vertex + mesh.positions.len() / 3)
                .map(|_| first_vertex as u32)
                .map_err(|_| {
                    BindingError::InvalidValue(format!(
                        "the layers of #{} have more vertices than an index can name",
                        record.id
                    ))
                })?;
            record.layers.push(LayerMesh {
                index: mesh.index,
                layer: mesh.layer.0,
                material: mesh.material.map(|id| id.0),
                thickness: bounded.thickness,
                first_vertex,
                vertex_count: mesh.positions.len() / 3,
                first_index: record.indices.len(),
                index_count: mesh.indices.len(),
                closure: closure(mesh.closure).to_owned(),
            });
            record.positions.extend(mesh.positions);
            record
                .indices
                .extend(mesh.indices.iter().map(|index| base + index));
        }
        Ok(())
    }

    fn layer_refusal(error: &LayerBoundsError) -> GeometryRefusal {
        let (code, entity) = match error {
            // The cause says what kind of refusal it is, the whole which layer.
            LayerBoundsError::Geometry(GeometryError::LayerNotSplit { cause, .. }) => {
                let cause = refusal(cause);
                (cause.code, cause.entity)
            }
            LayerBoundsError::Geometry(error) => return refusal(error),
            LayerBoundsError::LayerWithOffsets { layer, .. } => {
                ("unsupported".to_owned(), Some(layer.0))
            }
            LayerBoundsError::Material(error) => {
                let (code, entity) = match error {
                    M::AmbiguousAssignment { object, .. } | M::AmbiguousType { object, .. } => {
                        ("ambiguous", Some(object.0))
                    }
                    M::UnsupportedSchema { .. } => ("unsupported", None),
                    M::UnknownEntity { id } => ("missing-reference", Some(id.0)),
                    _ => ("invalid-model", None),
                };
                (code.to_owned(), entity)
            }
            _ => ("invalid-model".to_owned(), None),
        };
        GeometryRefusal {
            code,
            entity,
            message: error.to_string(),
        }
    }
}

impl ToRecord for LayerMesh {
    fn to_record(&self) -> Record {
        Record::new(
            "LayerMesh",
            vec![
                ("index", Field::Count(self.index)),
                ("layer", Field::Id(self.layer)),
                ("material", Field::id(self.material)),
                ("thickness", Field::Real(self.thickness)),
                ("first_vertex", Field::Count(self.first_vertex)),
                ("vertex_count", Field::Count(self.vertex_count)),
                ("first_index", Field::Count(self.first_index)),
                ("index_count", Field::Count(self.index_count)),
                ("closure", Field::Text(self.closure.clone())),
            ],
        )
    }
}

/// The metadata: the arrays cross separately, in each host's own form.
impl ToRecord for ProductLayers {
    fn to_record(&self) -> Record {
        let reals = |values: &[f64]| Field::List(values.iter().copied().map(Field::Real).collect());
        Record::new(
            "ProductLayers",
            vec![
                ("id", Field::Id(self.id)),
                ("global_id", Field::text(self.global_id.clone())),
                ("type_name", Field::Text(self.type_name.clone())),
                ("transform", matrix(self.transform.as_ref())),
                ("usage", Field::id(self.usage)),
                ("layer_set", Field::id(self.layer_set)),
                (
                    "normal",
                    Field::optional(self.normal.as_ref(), |normal| reals(normal)),
                ),
                ("boundaries", reals(&self.boundaries)),
                ("layers", Field::records(&self.layers)),
                ("openings", Field::ids(self.openings.iter().copied())),
                (
                    "taken_as_applied",
                    Field::ids(self.taken_as_applied.iter().copied()),
                ),
                ("refusal", Field::record(self.refusal.as_ref())),
                (
                    "refused_layer",
                    Field::optional(self.refused_layer, Field::Count),
                ),
            ],
        )
    }
}
