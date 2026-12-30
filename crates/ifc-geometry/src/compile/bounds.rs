//! World-space bounds read straight off a lowered graph, without tessellating.
//!
//! Only leaves whose extent is exact as written are bounded here: triangle
//! and polygon meshes (their vertices are the shape), authored bounding
//! boxes, and the solids in [`solid`] -- extrusions and revolutions of
//! profiles made of lines and arcs, and the CSG primitives. Mesh positions
//! are already in world coordinates, because lowering bakes placement into
//! them. An `Instance` above a leaf applies its transform to the leaf, never
//! to an intermediate box, so the result stays tight.
//!
//! A union is as large as its operands together. Any other boolean, and any
//! other leaf, returns `None`, and the caller falls back to the compiled
//! mesh. Refusing is cheaper than guessing: a difference can only shrink its
//! operand, so taking the operand's box would over-state the result.

use axiolid_core::{Aabb, BooleanOperator, Point3, Transform3};
use axiolid_mesh::{PolygonMesh, TriMesh};
use axiolid_model::{GeometryGraph, GeometryNode, NodeId, SolidOperation};

mod outline;
mod solid;

use solid::Solid;

/// Nodes visited before giving up. Lowering never builds a cycle, but a
/// mapped item repeated many times can multiply work; falling back to the
/// mesh path is always available.
const NODE_BUDGET: usize = 1_000_000;

/// The exact world bounds under `root`, or `None` when some reachable leaf
/// is not exactly boundable without tessellation.
pub(super) fn exact(graph: &GeometryGraph, root: NodeId) -> Option<Aabb> {
    let mut aabb = Aabb::empty();
    let mut stack = vec![(root, Transform3::IDENTITY)];
    let mut visited = 0usize;
    while let Some((id, transform)) = stack.pop() {
        visited += 1;
        if visited > NODE_BUDGET {
            return None;
        }
        match graph.get(id)? {
            GeometryNode::TriMesh(mesh) => {
                extend(&mut aabb, &triangle_vertices(mesh)?, transform);
            }
            GeometryNode::PolygonMesh(mesh) => {
                extend(&mut aabb, &polygon_vertices(mesh)?, transform);
            }
            GeometryNode::BoundingBox(authored) => {
                extend(&mut aabb, &corners(authored), transform);
            }
            GeometryNode::SolidOperation(SolidOperation::Boolean {
                left,
                right,
                operator: BooleanOperator::Union,
            }) => stack.extend([(*left, transform), (*right, transform)]),
            GeometryNode::SolidOperation(operation) => {
                join(&mut aabb, Solid::of(graph, operation)?.bounds(transform));
            }
            GeometryNode::Primitive(primitive) => {
                join(&mut aabb, Solid::primitive(primitive)?.bounds(transform));
            }
            GeometryNode::Instance(instance) => {
                stack.push((instance.source, transform * instance.transform));
            }
            GeometryNode::Collection(children) => {
                stack.extend(children.iter().map(|child| (*child, transform)));
            }
            _ => return None,
        }
    }
    Some(aabb)
}

/// The bounds of the triangles of `mesh`: a position no triangle uses is no
/// part of the shape. An index out of range leaves the box empty.
pub(super) fn triangles(mesh: &TriMesh) -> Aabb {
    let mut aabb = Aabb::empty();
    if let Some(vertices) = triangle_vertices(mesh) {
        extend(&mut aabb, &vertices, Transform3::IDENTITY);
    }
    aabb
}

/// The positions the triangles use. A shared or padded point list holds
/// others (#653).
fn triangle_vertices(mesh: &TriMesh) -> Option<Vec<Point3>> {
    referenced(&mesh.positions, mesh.indices.iter().copied())
}

/// The positions the faces use.
fn polygon_vertices(mesh: &PolygonMesh) -> Option<Vec<Point3>> {
    let indices = mesh.faces.iter().flat_map(|face| {
        let holes = face.holes.iter().flatten();
        face.outer.iter().chain(holes).copied()
    });
    referenced(&mesh.positions, indices)
}

/// Each position `indices` name, once; `None` for one out of range.
fn referenced(positions: &[Point3], indices: impl Iterator<Item = u32>) -> Option<Vec<Point3>> {
    let mut used = vec![false; positions.len()];
    for index in indices {
        *used.get_mut(index as usize)? = true;
    }
    Some(
        positions
            .iter()
            .zip(used)
            .filter_map(|(point, used)| used.then_some(*point))
            .collect(),
    )
}

fn join(aabb: &mut Aabb, other: Aabb) {
    aabb.extend(other.min);
    aabb.extend(other.max);
}

fn extend(aabb: &mut Aabb, points: &[Point3], transform: Transform3) {
    for point in points {
        aabb.extend(transform.transform_point3(*point));
    }
}

/// The eight corners, so a rotated box is bounded by where its corners land.
fn corners(aabb: &Aabb) -> [Point3; 8] {
    let (a, b) = (aabb.min, aabb.max);
    [
        Point3::new(a.x, a.y, a.z),
        Point3::new(b.x, a.y, a.z),
        Point3::new(a.x, b.y, a.z),
        Point3::new(b.x, b.y, a.z),
        Point3::new(a.x, a.y, b.z),
        Point3::new(b.x, a.y, b.z),
        Point3::new(a.x, b.y, b.z),
        Point3::new(b.x, b.y, b.z),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use axiolid_mesh::PolygonFace;
    use axiolid_model::{GeometryGraphBuilder, Instance};

    fn mesh(points: &[[f64; 3]]) -> GeometryNode {
        let positions = points.iter().map(|p| Point3::from_array(*p)).collect();
        GeometryNode::TriMesh(TriMesh::new(positions, vec![0, 1, 2]))
    }

    #[test]
    fn an_instance_transforms_points_not_a_box() {
        // A thin diagonal triangle rotated 45°: bounding its points after
        // rotation is tighter than rotating its local box.
        let mut builder = GeometryGraphBuilder::default();
        let leaf = builder
            .push(mesh(&[[0.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 0.0]]))
            .unwrap();
        let rotate = Transform3::from_rotation_z(-std::f64::consts::FRAC_PI_4);
        let root = builder
            .push(GeometryNode::Instance(Instance {
                source: leaf,
                transform: rotate,
            }))
            .unwrap();
        let graph = builder.finish(vec![root]).unwrap();
        let aabb = exact(&graph, root).expect("meshes are exact");
        assert!((aabb.max.x - 2f64.sqrt()).abs() < 1e-12);
        assert!(aabb.max.y.abs() < 1e-12 && aabb.min.y.abs() < 1e-12);
    }

    /// A shared or padded point list holds positions no face uses (#653).
    #[test]
    fn unreferenced_positions_are_not_bounded() {
        let positions: Vec<Point3> = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [90.0, 90.0, 90.0],
        ]
        .map(Point3::from_array)
        .to_vec();
        let mut builder = GeometryGraphBuilder::default();
        let triangle = builder
            .push(GeometryNode::TriMesh(TriMesh::new(
                positions.clone(),
                vec![0, 1, 2],
            )))
            .unwrap();
        let polygon = builder
            .push(GeometryNode::PolygonMesh(PolygonMesh {
                positions: positions.clone(),
                faces: vec![PolygonFace {
                    outer: vec![0, 1, 2],
                    holes: Vec::new(),
                }],
            }))
            .unwrap();
        let graph = builder.finish(vec![triangle, polygon]).unwrap();
        for root in [triangle, polygon] {
            let aabb = exact(&graph, root).expect("meshes are exact");
            assert_eq!(aabb.max, Point3::new(1.0, 1.0, 0.0));
        }
        let mesh = TriMesh::new(positions, vec![0, 1, 2]);
        assert_eq!(triangles(&mesh).max, Point3::new(1.0, 1.0, 0.0));
    }

    #[test]
    fn a_collection_unions_its_members_and_a_foreign_leaf_refuses() {
        let mut builder = GeometryGraphBuilder::default();
        let a = builder
            .push(mesh(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]))
            .unwrap();
        let b = builder
            .push(GeometryNode::BoundingBox(Aabb {
                min: Point3::new(-1.0, 0.0, 2.0),
                max: Point3::new(0.0, 3.0, 4.0),
            }))
            .unwrap();
        let root = builder.push(GeometryNode::Collection(vec![a, b])).unwrap();
        let point = builder.push(GeometryNode::Point3(Point3::ZERO)).unwrap();
        let mixed = builder
            .push(GeometryNode::Collection(vec![a, point]))
            .unwrap();
        let graph = builder.finish(vec![root, mixed]).unwrap();
        let aabb = exact(&graph, root).unwrap();
        assert_eq!(aabb.min, Point3::new(-1.0, 0.0, 0.0));
        assert_eq!(aabb.max, Point3::new(1.0, 3.0, 4.0));
        assert_eq!(exact(&graph, mixed), None);
    }

    /// An extrusion that builds no solid falls back, so the compiler names
    /// the defect instead of this returning a flat or empty box.
    #[test]
    fn a_degenerate_extrusion_is_not_bounded_here() {
        use axiolid_core::Vec3;
        use axiolid_profile::{Profile, RectangleProfile};

        let mut builder = GeometryGraphBuilder::default();
        let profile = builder
            .push(GeometryNode::Profile(Profile::Rectangle(
                RectangleProfile {
                    x: 2.0,
                    y: 1.0,
                    thickness: None,
                    outer_radius: None,
                    inner_radius: None,
                },
            )))
            .unwrap();
        let mut extrusion = |direction: Vec3, depth: f64| {
            builder
                .push(GeometryNode::SolidOperation(SolidOperation::Extrusion {
                    profile,
                    direction,
                    depth,
                }))
                .unwrap()
        };
        let sound = extrusion(Vec3::Z, 3.0);
        let flat = extrusion(Vec3::Z, 0.0);
        let aimless = extrusion(Vec3::ZERO, 3.0);
        let graph = builder.finish(vec![sound, flat, aimless]).unwrap();

        let aabb = exact(&graph, sound).expect("a rectangle extrusion is exact");
        assert_eq!(aabb.min, Point3::new(-1.0, -0.5, 0.0));
        assert_eq!(aabb.max, Point3::new(1.0, 0.5, 3.0));
        assert_eq!(exact(&graph, flat), None);
        assert_eq!(exact(&graph, aimless), None);
    }
}
