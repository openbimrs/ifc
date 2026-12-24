//! Volume, areas and bounds per product, measured on its geometry (#470).
//!
//! One answer per product from [`measure_product`], like
//! [`product_meshes`](super::product_meshes): what the shape measures, not what
//! the file's `Qto_*` sets say. [`MeasureSource`] tells an exact volume from a
//! tessellated one.

#![cfg(feature = "measure")]

use ifc_geometry::compile::{measure_product, measure_product_in_contexts, Tolerance};
pub use ifc_geometry::compile::{MeasureSource, Measured, NoVolume, ProductMeasures};
use ifc_geometry::lower::LayerBody;
use ifc_geometry::{geometric_products, ContextSelector, GeometryResult};
use ifc_model::{EntityId, Model};

/// The measures of each of `products`' Bodies, gross or net of the openings
/// that void it, or, with `None`, of every product that has a shape, in id
/// order. In metres, square metres and cubic metres; `Ok(None)` for a product
/// without a Body.
///
/// Curved shapes the exact compiler does not build are meshed within a
/// millimetre. See [`ProductMeasures`] for what each measure means.
///
/// ```no_run
/// # use ifc::{product_measures, LayerBody, Model};
/// # fn report(model: &Model) {
/// for (product, measures) in product_measures(model, None, LayerBody::Gross) {
///     match measures {
///         Ok(Some(found)) => println!("{product}: {:?} m³", found.volume),
///         Ok(None) => {}
///         Err(error) => eprintln!("{error}"),
///     }
/// }
/// # }
/// ```
pub fn product_measures(
    model: &Model,
    products: Option<&[EntityId]>,
    body: LayerBody,
) -> Vec<(EntityId, GeometryResult<Option<ProductMeasures>>)> {
    each(model, products, |product| {
        measure_product(model, product, body, Tolerance::MILLIMETRE)
    })
}

/// [`product_measures`] of the Body in the representation contexts `contexts`
/// asks for (#457), best first; `Ok(None)` for a product without one there.
pub fn product_measures_in_contexts(
    model: &Model,
    products: Option<&[EntityId]>,
    contexts: &ContextSelector,
    body: LayerBody,
) -> Vec<(EntityId, GeometryResult<Option<ProductMeasures>>)> {
    each(model, products, |product| {
        measure_product_in_contexts(model, product, body, contexts, Tolerance::MILLIMETRE)
    })
}

fn each<T>(
    model: &Model,
    products: Option<&[EntityId]>,
    measure: impl Fn(EntityId) -> T,
) -> Vec<(EntityId, T)> {
    let products = products.map_or_else(|| geometric_products(model), <[EntityId]>::to_vec);
    products
        .into_iter()
        .map(|product| (product, measure(product)))
        .collect()
}
