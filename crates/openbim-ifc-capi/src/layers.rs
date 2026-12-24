//! Meshes per material layer (#700) as a handle to a compiled set, read as a
//! mesh set is.
//!
//! One record per product, whose `LayerMesh` records each name a range of the
//! product's one position and one index array: the host uploads both once and
//! draws a range per material. The set owns its data, as a mesh set does.

use openbim_ifc_binding_core::value::Tagged;
use openbim_ifc_binding_core::{ProductLayers, ToRecord};

use crate::buffer::{fill, put};
use crate::domains::Out;
use crate::geometry::selection;
use crate::model::{with_model, OpenbimIfcModel};
use crate::registry;
use crate::status::{boundary, OpenbimIfcStatus};
use crate::tape::OpenbimIfcValueNode;

/// Opaque handle to a compiled layer set. Zero is never a valid handle.
pub type OpenbimIfcLayers = u64;

/// `openbim_ifc_v0_1_model_product_layer_meshes`: split the Body less the
/// openings that void it.
pub const OPENBIM_IFC_LAYERS_NET: u32 = 1;

/// `openbim_ifc_v0_1_model_product_layer_meshes`, with
/// `OPENBIM_IFC_LAYERS_NET`: take the Body to carry an opening that states only
/// a `Reference` shape already, instead of refusing the product.
pub const OPENBIM_IFC_LAYERS_REFERENCE_ONLY_APPLIED: u32 = 2;

/// Compile the Body of each layered wall, slab or plate as one mesh per
/// material layer (#700), for `ids` (`id_count` of them) or, with `ids` null and
/// `id_count` 0, every product with an `IfcMaterialLayerSetUsage` and a shape,
/// and write the new set's handle to `out_layers`. `flags`:
/// `OPENBIM_IFC_LAYERS_NET` and `OPENBIM_IFC_LAYERS_REFERENCE_ONLY_APPLIED`; 0
/// is the gross Body. Read the set with `openbim_ifc_v0_1_layers_records`,
/// `_layers_positions` and `_layers_indices`; destroy it with
/// `openbim_ifc_v0_1_layers_destroy`.
///
/// A product that cannot be split is a record with a refusal, not a failed
/// call. `InvalidValue` for an unknown flag, and for
/// `OPENBIM_IFC_LAYERS_REFERENCE_ONLY_APPLIED` alone; `UnsupportedSchema`;
/// `FeatureDisabled` in a library built without the `mesh` feature (the default
/// build).
///
/// # Safety
/// `ids` valid for `id_count` reads when non-null; `out_layers` valid for one
/// write.
#[no_mangle]
pub unsafe extern "C" fn openbim_ifc_v0_1_model_product_layer_meshes(
    model: OpenbimIfcModel,
    ids: *const u64,
    id_count: usize,
    flags: u32,
    out_layers: *mut OpenbimIfcLayers,
) -> OpenbimIfcStatus {
    boundary(|| {
        if out_layers.is_null() {
            return OpenbimIfcStatus::NullPointer;
        }
        if flags & !(OPENBIM_IFC_LAYERS_NET | OPENBIM_IFC_LAYERS_REFERENCE_ONLY_APPLIED) != 0 {
            return OpenbimIfcStatus::InvalidValue;
        }
        // SAFETY: caller contract above.
        let ids = match unsafe { selection(ids, id_count) } {
            Ok(ids) => ids,
            Err(status) => return status,
        };
        let net = flags & OPENBIM_IFC_LAYERS_NET != 0;
        let applied = flags & OPENBIM_IFC_LAYERS_REFERENCE_ONLY_APPLIED != 0;
        with_model(model, |m| {
            let handle = registry::insert_layers(m.product_layer_meshes(ids, net, applied)?);
            // SAFETY: checked non-null; caller contract above.
            Ok(unsafe { put(out_layers, handle) }
                .err()
                .unwrap_or(OpenbimIfcStatus::Ok))
        })
    })
}

/// Run `read` on the live set behind `layers`.
fn with_layers(
    layers: OpenbimIfcLayers,
    read: impl FnOnce(&[ProductLayers]) -> OpenbimIfcStatus,
) -> OpenbimIfcStatus {
    boundary(|| match registry::layers(layers) {
        Some(set) => read(&set),
        None => OpenbimIfcStatus::InvalidHandle,
    })
}

/// The set's `ProductLayers` records as a tape, in the order compiled;
/// `out_count` gets their number. `ProductLayers`: id (`REF`), global id, type
/// name, transform (`LIST` of 16 `REAL`s, column-major, metres, or `NULL`),
/// usage and layer set (`REF`s or `NULL`), normal (`LIST` of 3 `REAL`s or
/// `NULL`) and boundaries (`LIST` of `REAL`s: the signed distances along the
/// normal of the planes between the layers, metres, one more than there are
/// layers), layers (`LIST` of `LayerMesh`), openings subtracted and openings
/// taken as applied (`LIST`s of `REF`s), refusal (`GeometryRefusal` or `NULL`),
/// refused layer (`INTEGER`: the index of the layer that could not be split
/// off, or `NULL`). `LayerMesh`: index in
/// `IfcMaterialLayerSet.MaterialLayers` (`INTEGER`), layer (`REF`), material
/// (`REF`, or `NULL` for an air gap), thickness (`REAL`, metres), first vertex,
/// vertex count, first index and index count (`INTEGER`s: its ranges of the
/// positions and the indices), closure (`solid`, `surface`, or `unknown` for a
/// layer of no thickness, whose ranges are empty). No layers and no refusal is
/// a product without a layer set usage, or without a Body.
///
/// # Safety
/// `out_count` valid for one write; otherwise as for
/// `openbim_ifc_v0_1_entity_attribute`.
#[no_mangle]
pub unsafe extern "C" fn openbim_ifc_v0_1_layers_records(
    layers: OpenbimIfcLayers,
    out_count: *mut usize,
    nodes: *mut OpenbimIfcValueNode,
    node_capacity: usize,
    out_nodes_required: *mut usize,
    strings: *mut u8,
    string_capacity: usize,
    out_strings_required: *mut usize,
) -> OpenbimIfcStatus {
    let out = Out {
        nodes,
        node_capacity,
        out_nodes_required,
        strings,
        string_capacity,
        out_strings_required,
    };
    with_layers(layers, |set| {
        // SAFETY: caller contract above.
        if let Err(status) = unsafe { put(out_count, set.len()) } {
            return status;
        }
        let tape = Tagged::List(
            set.iter()
                .map(|product| product.to_record().to_tagged())
                .collect(),
        );
        // SAFETY: caller contract above.
        unsafe { out.write(&tape) }.unwrap_or_else(|error| OpenbimIfcStatus::from(&error))
    })
}

/// Copy the positions of product `index` -- `x, y, z` per vertex, metres,
/// relative to its record's transform, every layer's in turn -- into `buffer`
/// (`capacity` floats), after writing the count needed to `out_required`.
/// `OutOfRange` for an index past the set.
///
/// # Safety
/// As for `openbim_ifc_v0_1_meshes_positions`.
#[no_mangle]
pub unsafe extern "C" fn openbim_ifc_v0_1_layers_positions(
    layers: OpenbimIfcLayers,
    index: usize,
    buffer: *mut f32,
    capacity: usize,
    out_required: *mut usize,
) -> OpenbimIfcStatus {
    with_layers(layers, |set| match set.get(index) {
        // SAFETY: caller contract above.
        Some(product) => unsafe { fill(&product.positions, buffer, capacity, out_required) },
        None => OpenbimIfcStatus::OutOfRange,
    })
}

/// Copy the triangle indices of product `index` -- three per triangle, into all
/// of the product's vertices, every layer's in turn -- into `buffer` (`capacity`
/// values), after writing the count needed to `out_required`. `OutOfRange` for
/// an index past the set.
///
/// # Safety
/// As for `openbim_ifc_v0_1_meshes_positions`.
#[no_mangle]
pub unsafe extern "C" fn openbim_ifc_v0_1_layers_indices(
    layers: OpenbimIfcLayers,
    index: usize,
    buffer: *mut u32,
    capacity: usize,
    out_required: *mut usize,
) -> OpenbimIfcStatus {
    with_layers(layers, |set| match set.get(index) {
        // SAFETY: caller contract above.
        Some(product) => unsafe { fill(&product.indices, buffer, capacity, out_required) },
        None => OpenbimIfcStatus::OutOfRange,
    })
}

/// Destroy a layer set. A stale or repeated handle is `InvalidHandle`.
#[no_mangle]
pub extern "C" fn openbim_ifc_v0_1_layers_destroy(layers: OpenbimIfcLayers) -> OpenbimIfcStatus {
    boundary(|| {
        if registry::remove_layers(layers) {
            OpenbimIfcStatus::Ok
        } else {
            OpenbimIfcStatus::InvalidHandle
        }
    })
}
