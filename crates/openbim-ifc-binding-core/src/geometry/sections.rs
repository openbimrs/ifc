//! Bodies cut by a plane for the hosts (#513, #818): floor plans and
//! cross-sections. The facade's `product_sections`.
//!
//! The outlines are in the plane's own coordinates, in metres. A product that
//! is refused carries a [`GeometryRefusal`]; one without a Body has no regions
//! and no refusal, and neither has one the plane misses.

use super::GeometryRefusal;
use crate::record::{Field, Record, ToRecord};
use crate::{BindingError, IfcModel};

/// A cutting plane in world metres. Seen against `normal`, `x_axis` points
/// right.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SectionPlane {
    /// A point of the plane, the origin of the outlines' coordinates.
    pub origin: [f64; 3],
    /// Its normal, of any length.
    pub normal: [f64; 3],
    /// The direction of the outlines' x axis; its part along the normal is
    /// taken off.
    pub x_axis: [f64; 3],
}

impl SectionPlane {
    /// The horizontal plane at `elevation`, seen from above, with the world's x
    /// and y axes.
    #[must_use]
    pub const fn horizontal(elevation: f64) -> Self {
        Self {
            origin: [0.0, 0.0, elevation],
            normal: [0.0, 0.0, 1.0],
            x_axis: [1.0, 0.0, 0.0],
        }
    }
}

/// One connected piece of a cut. A ring does not repeat its first point.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionRegion {
    /// The representation item it was cut from.
    pub item: u64,
    /// Its outline, counter-clockwise.
    pub outer: Vec<[f64; 2]>,
    /// Its holes, clockwise.
    pub holes: Vec<Vec<[f64; 2]>>,
}

/// One product's Body cut by a plane.
#[derive(Debug, Clone, PartialEq)]
pub struct ProductSection {
    /// The product's entity id.
    pub id: u64,
    /// Its `GlobalId`.
    pub global_id: Option<String>,
    /// Its entity type, upper-case.
    pub type_name: String,
    /// The pieces, item by item in authored order.
    pub regions: Vec<SectionRegion>,
    /// The openings subtracted, in ascending id; empty for a gross cut.
    pub openings: Vec<u64>,
    /// The items cut although the file does not declare them solids, because
    /// their faces close.
    pub undeclared: Vec<u64>,
    /// Why it could not be cut.
    pub refusal: Option<GeometryRefusal>,
}

impl IfcModel {
    /// Each of `products`' Bodies, or, with `None`, those of every product that
    /// has a shape, in id order, cut by `plane`: gross, or with `net` less the
    /// openings that void it.
    ///
    /// Refused as a whole with `invalid-value` for a plane without two
    /// directions, with `unsupported-schema`, and with `feature-disabled`
    /// without the `mesh` feature.
    pub fn product_sections(
        &self,
        plane: &SectionPlane,
        products: Option<&[u64]>,
        net: bool,
    ) -> Result<Vec<ProductSection>, BindingError> {
        #[cfg(feature = "mesh")]
        {
            sections(self, plane, products, net)
        }
        #[cfg(not(feature = "mesh"))]
        {
            let _ = (plane, products, net);
            Err(BindingError::FeatureDisabled("mesh"))
        }
    }
}

#[cfg(feature = "mesh")]
fn sections(
    model: &IfcModel,
    plane: &SectionPlane,
    products: Option<&[u64]>,
    net: bool,
) -> Result<Vec<ProductSection>, BindingError> {
    let plane =
        ifc::SectionPlane::new(plane.origin, plane.normal, plane.x_axis).ok_or_else(|| {
            BindingError::InvalidValue(
            "a section plane needs finite coordinates and an x axis that is not along its normal"
                .into(),
        )
        })?;
    let body = if net {
        ifc::LayerBody::Net(ifc::geometry::lower::NetOptions::default())
    } else {
        ifc::LayerBody::Gross
    };
    let products = super::ids(products);
    ifc::product_sections(&model.inner, products.as_deref(), body, &plane)
        .into_iter()
        .map(|(product, found)| {
            let (global_id, type_name) = super::product_identity(model, product.0)?;
            let (found, refusal) = match found {
                Ok(found) => (found.unwrap_or_default(), None),
                Err(error) => (Default::default(), Some(super::refusal(&error))),
            };
            Ok(ProductSection {
                id: product.0,
                global_id,
                type_name,
                regions: found
                    .regions
                    .into_iter()
                    .map(|region| SectionRegion {
                        item: region.item.0,
                        outer: region.outer,
                        holes: region.holes,
                    })
                    .collect(),
                openings: found.openings.iter().map(|id| id.0).collect(),
                undeclared: found.undeclared.iter().map(|id| id.0).collect(),
                refusal,
            })
        })
        .collect()
}

impl ToRecord for SectionRegion {
    fn to_record(&self) -> Record {
        let ring = |ring: &Vec<[f64; 2]>| {
            let points = ring.iter();
            Field::List(
                points
                    .map(|point| Field::List(point.map(Field::Real).to_vec()))
                    .collect(),
            )
        };
        Record::new(
            "SectionRegion",
            vec![
                ("item", Field::Id(self.item)),
                ("outer", ring(&self.outer)),
                ("holes", Field::List(self.holes.iter().map(ring).collect())),
            ],
        )
    }
}

impl ToRecord for ProductSection {
    fn to_record(&self) -> Record {
        let regions = self.regions.iter();
        Record::new(
            "ProductSection",
            vec![
                ("id", Field::Id(self.id)),
                ("global_id", Field::text(self.global_id.clone())),
                ("type_name", Field::Text(self.type_name.clone())),
                (
                    "regions",
                    Field::List(
                        regions
                            .map(|region| Field::Record(region.to_record()))
                            .collect(),
                    ),
                ),
                ("openings", Field::ids(self.openings.iter().copied())),
                ("undeclared", Field::ids(self.undeclared.iter().copied())),
                ("refusal", Field::record(self.refusal.as_ref())),
            ],
        )
    }
}
