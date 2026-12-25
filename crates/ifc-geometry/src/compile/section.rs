//! A product's Body cut by a plane, as closed outlines (#513).
//!
//! A floor plan is a cut at a metre above the floor, a cross-section one along
//! an axis. The Body is meshed item by item and each mesh is cut by Axiolid's
//! plane section, which decides on the exact plane which edges cross it. This
//! module picks the plane's frame and names the items.
//!
//! # What is cut
//!
//! The regions where a solid has material on both sides of the plane. A face
//! that lies in the plane is not one: a cut at exactly the top of a slab does
//! not show the slab. A caller who wants it moves the plane by a hair.
//!
//! # Items stay apart
//!
//! Each region names the representation item it was cut from, so that a drawing
//! can hatch it with that item's material or style. Items of one Body may
//! overlap, and so may their regions; within an item they do not.

use axiolid_contracts::ExecutionOptions;
use axiolid_core::{Frame3, Point2, Point3, Vec3};
use axiolid_mesh::audit::audit_mesh;
use axiolid_mesh::TriMesh;
use axiolid_mesh_section_contract::{
    CutRegionLimits, MeshPlaneSection, RegionLimits, SectionLimits, SectionRequest,
};
use axiolid_reference::ScalarSection;
use ifc_model::{EntityId, Model};

use super::items::{gross_items, net_items, Curves};
use super::joined::joined;
use super::{default_backend, ItemMesh, MeshClosure, Tolerance};
use crate::error::{GeometryError, GeometryResult};
use crate::lower::LayerBody;
use crate::transform::Transform;

/// A cutting plane with axes to state the outlines in, in world metres.
///
/// Its normal is `x` times `y`: seen against the normal, `x` points right and
/// `y` up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SectionPlane {
    frame: Frame3,
}

impl SectionPlane {
    /// The plane through `origin` with `normal`, whose x axis is `x` with its
    /// part along the normal taken off.
    ///
    /// `None` when a coordinate is not finite, a direction has no length or the
    /// two are parallel.
    #[must_use]
    pub fn new(origin: [f64; 3], normal: [f64; 3], x: [f64; 3]) -> Option<Self> {
        let origin = Point3::from_array(origin);
        let z = Vec3::from_array(normal).try_normalize()?;
        let x = Vec3::from_array(x).try_normalize()?;
        // Of two unit vectors: a nanoradian apart is parallel.
        let x = x - z * x.dot(z);
        if !origin.is_finite() || x.length() < 1e-9 {
            return None;
        }
        let x = x.normalize();
        let y = z.cross(x);
        Some(Self {
            frame: Frame3 { origin, x, y, z },
        })
    }

    /// The horizontal plane at `elevation`, seen from above, with the world's
    /// x and y axes: a floor plan. `None` when it is not finite.
    #[must_use]
    pub fn horizontal(elevation: f64) -> Option<Self> {
        Self::new([0.0, 0.0, elevation], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0])
    }

    /// The XY plane of a placement in metres, such as an annotation's: that of
    /// a drawing. `None` as for [`Self::new`].
    #[must_use]
    pub fn of_placement(placement: &Transform) -> Option<Self> {
        let [x, _, z] = placement.basis;
        Self::new(placement.origin, z, x)
    }

    /// The world coordinates of a point of an outline.
    #[must_use]
    pub fn to_world(&self, point: [f64; 2]) -> [f64; 3] {
        let Frame3 { origin, x, y, .. } = self.frame;
        (origin + x * point[0] + y * point[1]).to_array()
    }

    fn height(&self, point: Point3) -> f64 {
        (point - self.frame.origin).dot(self.frame.z)
    }
}

/// One connected piece of a cut, in the plane's coordinates and metres.
///
/// A ring does not repeat its first point.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct SectionRegion {
    /// The representation item it was cut from.
    pub item: EntityId,
    /// Its outline, counter-clockwise.
    pub outer: Vec<[f64; 2]>,
    /// Its holes, clockwise.
    pub holes: Vec<Vec<[f64; 2]>>,
}

impl SectionRegion {
    /// Its area, holes left out.
    #[must_use]
    pub fn area(&self) -> f64 {
        std::iter::once(&self.outer)
            .chain(&self.holes)
            .map(|ring| ring_area(ring))
            .sum()
    }
}

/// Positive for a counter-clockwise ring; about its first point, so that a
/// national grid's coordinates leave digits for the shape.
fn ring_area(ring: &[[f64; 2]]) -> f64 {
    let Some(base) = ring.first() else { return 0.0 };
    let local = |point: &[f64; 2]| [point[0] - base[0], point[1] - base[1]];
    let twice: f64 = ring
        .windows(2)
        .map(|pair| {
            let [a, b] = [local(&pair[0]), local(&pair[1])];
            a[0] * b[1] - a[1] * b[0]
        })
        .sum();
    twice / 2.0
}

/// A product's Body cut by a plane.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct ProductSection {
    /// The pieces, item by item in authored order. Empty when the plane misses
    /// the Body or only touches it.
    pub regions: Vec<SectionRegion>,
    /// The openings subtracted, in ascending id; empty for a gross Body.
    pub openings: Vec<EntityId>,
    /// The items cut although the file does not declare them solids: their
    /// faces close, as those of a face set whose `Closed` many exporters leave
    /// unset. Each is cut as what it encloses.
    pub undeclared: Vec<EntityId>,
}

/// Cut `product`'s Body, gross or net of its openings, by `plane`.
///
/// `Ok(None)` when it has no Body. Curved surfaces are cut on a mesh within
/// `tolerance` of them; planar ones exactly but for rounding.
///
/// # Errors
///
/// As [`compile_product_item_meshes`](super::compile_product_item_meshes) and
/// [`compile_product_item_meshes_net`](super::compile_product_item_meshes_net),
/// but that a curve in the Body is left out, as it has nothing to cut;
/// [`GeometryError::NotASolid`] naming an item whose faces do not close and that
/// the plane crosses, since a cut surface is a line without an inside; and
/// [`GeometryError::CompilationRefused`] naming the item whose mesh cannot be
/// cut, such as one that passes through itself.
pub fn section_product(
    model: &Model,
    product: EntityId,
    body: LayerBody,
    plane: &SectionPlane,
    tolerance: Tolerance,
) -> GeometryResult<Option<ProductSection>> {
    let backend = default_backend();
    let (items, openings) = match body {
        LayerBody::Gross => {
            let Some(items) = gross_items(&backend, model, product, Curves::LeaveOut, tolerance)?
            else {
                return Ok(None);
            };
            (items, Vec::new())
        }
        LayerBody::Net(options) => {
            let Some(net) = net_items(
                &backend,
                model,
                product,
                options,
                Curves::LeaveOut,
                tolerance,
            )?
            else {
                return Ok(None);
            };
            (net.items, net.openings)
        }
    };
    let (mut regions, mut undeclared) = (Vec::new(), Vec::new());
    for item in &items {
        let cut = section_item(item, plane, tolerance)?;
        if !cut.is_empty() && item.closure != MeshClosure::Solid {
            undeclared.push(item.item);
        }
        regions.extend(cut);
    }
    Ok(Some(ProductSection {
        regions,
        openings,
        undeclared,
    }))
}

fn section_item(
    item: &ItemMesh,
    plane: &SectionPlane,
    tolerance: Tolerance,
) -> GeometryResult<Vec<SectionRegion>> {
    // Most products of a storey are above or below a plane; only touching it
    // is no cut either.
    let mut sides = [false; 2];
    for position in &item.mesh.positions {
        let height = plane.height(*position);
        sides[0] |= height < 0.0;
        sides[1] |= height > 0.0;
    }
    if sides != [true; 2] {
        return Ok(Vec::new());
    }
    let mesh = joined(&item.mesh);
    if item.closure != MeshClosure::Solid
        && !audit_mesh(&mesh, Tolerance::ZERO).is_closed_two_manifold()
    {
        return Err(GeometryError::NotASolid {
            entity: item.item,
            closure: item.closure,
        });
    }
    let mesh = outward(mesh);
    // Bounds on hostile input belong to the reader's budget; these only say
    // that a cut may be as large as its mesh makes it.
    let any = usize::MAX;
    let request = SectionRequest::new(
        plane.frame,
        SectionLimits::new(any, any, any, any),
        RegionLimits::new(any, any, any),
    )
    .with_cut_regions(CutRegionLimits::new(any, any, any));
    let refused = |reason: String| GeometryError::CompilationRefused {
        entity: item.item,
        reason,
    };
    let section = ScalarSection::new()
        .section_request(&mesh, &request, &ExecutionOptions::new(tolerance))
        .map_err(|error| refused(format!("{error:?}")))?;
    let cut = section
        .cut_regions
        .ok_or_else(|| refused("the section reports no cut regions".to_owned()))?;
    let ring = |points: Vec<Point2>| points.iter().map(|point| [point.x, point.y]).collect();
    Ok(cut
        .into_iter()
        .map(|region| SectionRegion {
            item: item.item,
            outer: ring(region.outer),
            holes: region.holes.into_iter().map(ring).collect(),
        })
        .collect())
}

/// `mesh` with its faces outward: which way they face is the exporter's.
fn outward(mut mesh: TriMesh) -> TriMesh {
    let base = mesh.positions.first().copied().unwrap_or(Point3::ZERO);
    let (triangles, _) = mesh.indices.as_chunks_mut::<3>();
    let volume: f64 = triangles
        .iter()
        .map(|triangle| {
            let [a, b, c] = triangle.map(|index| mesh.positions[index as usize] - base);
            a.dot(b.cross(c))
        })
        .sum();
    if volume < 0.0 {
        for triangle in triangles {
            triangle.swap(1, 2);
        }
    }
    mesh
}
