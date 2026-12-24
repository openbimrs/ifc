//! IFC-to-neutral-geometry lowering entry points.

pub mod bbox;
pub mod boolean;
pub mod brep;
pub mod collection;
pub mod connection;
pub mod context;
pub mod csg;
pub mod curve;
pub mod dispatch;
pub mod fill_area;
pub mod halfspace;
#[cfg(feature = "compile")]
pub(crate) mod items;
pub mod layers;
pub mod mapped;
pub mod net;
pub mod point;
pub mod profile;
mod sectioned;
pub mod session;
pub mod station;
pub mod surface;
pub mod swept;
pub mod tessellated;

use axiolid_model::{GeometryGraph, NodeId};

pub use crate::input::representation::RepresentationPurpose;
pub use bbox::lower_bounding_box_node;
pub use boolean::lower_boolean_result_node;
pub use brep::{lower_face_surface_node, lower_faceted_brep_node, lower_shell_node};
pub use collection::lower_collection_node;
pub use connection::{lower_connection_surface, lower_related_connection_surface};
pub use context::{
    geometric_products, lower_product_items, lower_product_representation, product_world_transform,
    select_shape_representation,
};
pub use csg::{lower_csg_primitive_node, lower_csg_solid_node, lower_swept_disk_node};
pub use curve::lower_curve_node;
pub use dispatch::lower_representation_item;
pub use fill_area::lower_annotation_fill_area_node;
pub use halfspace::lower_half_space_node;
pub use layers::{lower_product_layers, LayerBody, LayerCut, LayeredLowering};
pub use mapped::{lower_mapped_item_node, lower_representation};
pub use net::{
    lower_product_net, lower_product_net_with, AppliedReason, NetLowering, NetOptions,
    ReferenceOnlyOpenings, Subtraction, TakenAsApplied,
};
pub use point::{lower_point_on_curve_node, lower_point_on_surface_node};
pub use profile::{lower_open_profile_node, lower_profile, lower_profile_node};
pub use provenance::ProvenanceMap;
pub use session::{DegenerateFacePolicy, LoweringSession, SessionLimits};
pub use station::{lower_axis2_placement_linear_node, lower_point_by_distance_node};
pub use surface::{lower_linear_extrusion, lower_plane, lower_surface_node};
pub use swept::{
    lower_extruded_area_solid, lower_extruded_area_solid_node, lower_revolved_area_solid,
    lower_revolved_area_solid_node,
};
pub use tessellated::{lower_polygonal_face_set_node, lower_triangulated_face_set_node};

/// One lowered root and the immutable DAG that owns all of its dependencies.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct LoweredGeometry {
    /// Format-neutral exact geometry graph.
    pub graph: GeometryGraph,
    /// Root node for this source representation item.
    pub root: NodeId,
    /// IFC source entity for each attributed graph node.
    pub provenance: ProvenanceMap,
}

mod provenance;
