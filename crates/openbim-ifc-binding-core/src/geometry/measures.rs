//! Volume, areas and bounds per product for the hosts (#470), measured on
//! the product's Body. The facade's `product_measures`.
//!
//! These are what the geometry measures, in metres, not the `Qto_*`
//! quantities the file states. Each [`Measured`] says what it was measured
//! on, `exact` or `tessellated`, and how far in metres the authored surface
//! may lie from that. A product that is refused carries a
//! [`GeometryRefusal`]; one without a Body has no measures and no refusal.

use super::GeometryRefusal;
use crate::record::{Field, Record, ToRecord};
use crate::{BindingError, IfcModel};

/// One measure.
#[derive(Debug, Clone, PartialEq)]
pub struct Measured {
    /// The value, in square or cubic metres.
    pub value: f64,
    /// `exact` (the exact boundary) or `tessellated` (its triangles).
    pub source: String,
    /// The certified distance in metres within which the authored surface
    /// lies of what was measured; `None` when none is certified.
    pub deviation: Option<f64>,
}

/// One product's measures.
#[derive(Debug, Clone, PartialEq)]
pub struct ProductMeasures {
    /// The product's entity id.
    pub id: u64,
    /// Its `GlobalId`.
    pub global_id: Option<String>,
    /// Its entity type, upper-case.
    pub type_name: String,
    /// The enclosed volume; `None` for a shape that is no declared solid.
    pub volume: Option<Measured>,
    /// For a shape the file does not declare a solid: what its triangles
    /// enclose, when they happen to close.
    pub undeclared_volume: Option<Measured>,
    /// The area of the surface.
    pub surface_area: Option<Measured>,
    /// The area seen from above, along world Z.
    pub footprint_area: Option<Measured>,
    /// The lower corner of the bounds in world coordinates, metres.
    pub bounds_min: Option<[f64; 3]>,
    /// The upper corner.
    pub bounds_max: Option<[f64; 3]>,
    /// The openings subtracted, in ascending id; empty for gross measures.
    pub openings: Vec<u64>,
    /// Why there are no measures.
    pub refusal: Option<GeometryRefusal>,
}

impl IfcModel {
    /// The measures of each of `products`' Bodies (#470), or, with `None`, of
    /// every product that has a shape, in id order: gross, or with `net` less
    /// the openings that void it.
    ///
    /// Refused as a whole with `unsupported-schema`, and with
    /// `feature-disabled` without the `mesh` feature.
    pub fn product_measures(
        &self,
        products: Option<&[u64]>,
        net: bool,
    ) -> Result<Vec<ProductMeasures>, BindingError> {
        #[cfg(feature = "mesh")]
        {
            measures(self, products, net)
        }
        #[cfg(not(feature = "mesh"))]
        {
            let _ = (products, net);
            Err(BindingError::FeatureDisabled("mesh"))
        }
    }
}

#[cfg(feature = "mesh")]
fn measures(
    model: &IfcModel,
    products: Option<&[u64]>,
    net: bool,
) -> Result<Vec<ProductMeasures>, BindingError> {
    let body = if net {
        ifc::LayerBody::Net(ifc::geometry::lower::NetOptions::default())
    } else {
        ifc::LayerBody::Gross
    };
    let products = super::ids(products);
    let mut out = Vec::new();
    for (product, found) in ifc::product_measures(&model.inner, products.as_deref(), body) {
        let (global_id, type_name) = super::product_identity(model, product.0)?;
        let mut record = ProductMeasures {
            id: product.0,
            global_id,
            type_name,
            volume: None,
            undeclared_volume: None,
            surface_area: None,
            footprint_area: None,
            bounds_min: None,
            bounds_max: None,
            openings: Vec::new(),
            refusal: None,
        };
        match found {
            Ok(Some(found)) => {
                match found.volume {
                    Ok(volume) => record.volume = Some(measured(volume)),
                    Err(ifc::NoVolume::NotASolid { enclosed }) => {
                        record.undeclared_volume = enclosed.map(measured);
                    }
                    Err(_) => {}
                }
                record.surface_area = Some(measured(found.surface_area));
                record.footprint_area = Some(measured(found.footprint_area));
                let (min, max) = (found.bounds.min, found.bounds.max);
                record.bounds_min = Some([min.x, min.y, min.z]);
                record.bounds_max = Some([max.x, max.y, max.z]);
                record.openings = found.openings.iter().map(|id| id.0).collect();
            }
            Ok(None) => {}
            Err(error) => record.refusal = Some(super::refusal(&error)),
        }
        out.push(record);
    }
    Ok(out)
}

#[cfg(feature = "mesh")]
fn measured(measured: ifc::Measured) -> Measured {
    Measured {
        value: measured.value,
        source: match measured.source {
            ifc::MeasureSource::Exact => "exact",
            _ => "tessellated",
        }
        .to_owned(),
        deviation: measured.deviation,
    }
}

impl ToRecord for Measured {
    fn to_record(&self) -> Record {
        Record::new(
            "Measured",
            vec![
                ("value", Field::Real(self.value)),
                ("source", Field::Text(self.source.clone())),
                ("deviation", Field::optional(self.deviation, Field::Real)),
            ],
        )
    }
}

impl ToRecord for ProductMeasures {
    fn to_record(&self) -> Record {
        let corner = |corner: Option<[f64; 3]>| {
            Field::optional(corner, |c| Field::List(c.map(Field::Real).to_vec()))
        };
        Record::new(
            "ProductMeasures",
            vec![
                ("id", Field::Id(self.id)),
                ("global_id", Field::text(self.global_id.clone())),
                ("type_name", Field::Text(self.type_name.clone())),
                ("volume", Field::record(self.volume.as_ref())),
                (
                    "undeclared_volume",
                    Field::record(self.undeclared_volume.as_ref()),
                ),
                ("surface_area", Field::record(self.surface_area.as_ref())),
                (
                    "footprint_area",
                    Field::record(self.footprint_area.as_ref()),
                ),
                ("bounds_min", corner(self.bounds_min)),
                ("bounds_max", corner(self.bounds_max)),
                ("openings", Field::ids(self.openings.iter().copied())),
                ("refusal", Field::record(self.refusal.as_ref())),
            ],
        )
    }
}
