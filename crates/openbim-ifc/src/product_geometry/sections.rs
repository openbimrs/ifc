//! Bodies cut by a plane, per product (#513).

#![cfg(feature = "section")]

use ifc_geometry::compile::{section_product, Tolerance};
pub use ifc_geometry::compile::{ProductSection, SectionPlane, SectionRegion};
use ifc_geometry::lower::LayerBody;
use ifc_geometry::{geometric_products, GeometryResult};
use ifc_model::{EntityId, Model};

/// Each of `products`' Bodies, gross or net of the openings that void it, cut
/// by `plane`; with `None`, those of every product that has a shape, in id
/// order. `Ok(None)` for a product without a Body, and no regions for one the
/// plane misses.
///
/// The outlines are in the plane's own coordinates, in metres;
/// [`SectionPlane::to_world`] takes them back. Curved surfaces are cut on a mesh
/// within a millimetre of them.
///
/// ```no_run
/// # use ifc::{product_sections, LayerBody, Model, SectionPlane};
/// # fn plan(model: &Model, floor: f64) -> Option<()> {
/// let plane = SectionPlane::horizontal(floor + 1.0)?;
/// for (product, section) in product_sections(model, None, LayerBody::Net(Default::default()), &plane) {
///     match section {
///         Ok(Some(cut)) => println!("{product}: {} outlines", cut.regions.len()),
///         Ok(None) => {}
///         Err(error) => eprintln!("{error}"),
///     }
/// }
/// # Some(())
/// # }
/// ```
pub fn product_sections(
    model: &Model,
    products: Option<&[EntityId]>,
    body: LayerBody,
    plane: &SectionPlane,
) -> Vec<(EntityId, GeometryResult<Option<ProductSection>>)> {
    let products = products.map_or_else(|| geometric_products(model), <[EntityId]>::to_vec);
    products
        .into_iter()
        .map(|product| {
            let section = section_product(model, product, body, plane, Tolerance::MILLIMETRE);
            (product, section)
        })
        .collect()
}
