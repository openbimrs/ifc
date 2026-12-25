//! What a product looks like and measures (#328, #367, #458, #470):
//! placements, graphs, meshes, measures and curves.

use js_sys::Array;
use openbim_ifc_binding_core::record::to_records;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::JsValue;

use super::IfcModel;
use crate::error::js_error;
use crate::{geometry, records};

#[wasm_bindgen]
impl IfcModel {
    /// Each product's world placement (a column-major 4x4 in metres) and
    /// the Body representation a viewer draws, for `ids` or, without, for
    /// every product with a shape. A product that cannot be placed is a
    /// record with a typed `refusal`; the call itself throws only
    /// `unsupported-schema` or `feature-disabled` (feature `placements`).
    #[wasm_bindgen(js_name = productPlacements, unchecked_return_type = "ProductPlacement[]")]
    pub fn product_placements_js(
        &self,
        #[wasm_bindgen(unchecked_param_type = "bigint[] | BigUint64Array | undefined")]
        ids: &JsValue,
    ) -> Result<Array, JsValue> {
        let ids = geometry::ids(ids).map_err(js_error)?;
        let placements = self
            .0
            .product_placements(ids.as_deref())
            .map_err(js_error)?;
        Ok(records::records_to_js(&to_records(&placements)))
    }

    /// Each product's Body as Axiolid's neutral geometry graph (#367), exact
    /// (extrusions, sweeps, B-splines, unevaluated booleans), for `ids` or,
    /// without, every product with a shape, in Axiolid's versioned wire
    /// format: `{ format: "axiolid-geometry-graph", version: "1.0",
    /// graph: { nodes, roots } }` (the lowest version the content needs,
    /// `"1.0"` to `"1.5"`), in world coordinates, metres. `encoding`
    /// picks the `payload`: `"json"` (the default) the text, `"object"` the
    /// text parsed, `"cbor"` the CBOR bytes as a `Uint8Array`. A product
    /// that cannot be lowered has a typed `refusal`; the call itself throws
    /// only `unsupported-schema`, `feature-disabled` (feature `graph`) or
    /// `invalid-value` for an unknown encoding.
    #[wasm_bindgen(js_name = productGeometry, unchecked_return_type = "ProductGeometry[]")]
    pub fn product_geometry_js(
        &self,
        #[wasm_bindgen(unchecked_param_type = "bigint[] | BigUint64Array | undefined")]
        ids: &JsValue,
        #[wasm_bindgen(unchecked_param_type = "GeometryPayloadEncoding | undefined")]
        encoding: &JsValue,
    ) -> Result<Array, JsValue> {
        let ids = geometry::ids(ids).map_err(js_error)?;
        let form = geometry::PayloadForm::from_js(encoding).map_err(js_error)?;
        let graphs = self
            .0
            .product_geometry(ids.as_deref(), form.encoding())
            .map_err(js_error)?;
        Ok(geometry::graphs_to_js(&graphs, form))
    }

    /// Each product's Body as triangles from the reference backend:
    /// `positions` (`Float32Array`, metres, relative to `transform`) and
    /// `indices` (`Uint32Array`), for `ids` or, without, every product
    /// with a shape. A product that cannot be meshed has a typed
    /// `refusal`. `representation` meshes another one instead (#458), such
    /// as `"Surface"`; its curves are left to `productCurves`, and
    /// `closure` says `"solid"` or `"surface"`. Only a Body mesh carries a
    /// colour. `contexts` names the representation contexts to take it from,
    /// best first (#457): `"#12"`, `"ContextType/ContextIdentifier/TargetView"`
    /// with parts left empty or off (`"Model/Body"`, `"/Fine"`) or `"*"` for
    /// any; without, the first Body authored. Opt-in: a build without the `mesh` feature (the npm
    /// package's default entry) throws `feature-disabled`; import
    /// `@openbim/ifc/mesh` for it.
    #[wasm_bindgen(js_name = productMeshes, unchecked_return_type = "ProductMesh[]")]
    pub fn product_meshes_js(
        &self,
        #[wasm_bindgen(unchecked_param_type = "bigint[] | BigUint64Array | undefined")]
        ids: &JsValue,
        #[wasm_bindgen(unchecked_param_type = "RepresentationName | undefined")]
        representation: &JsValue,
        #[wasm_bindgen(unchecked_param_type = "string[] | undefined")] contexts: &JsValue,
    ) -> Result<Array, JsValue> {
        let ids = geometry::ids(ids).map_err(js_error)?;
        let representation = geometry::representation(representation, "Body").map_err(js_error)?;
        let contexts = geometry::contexts(contexts).map_err(js_error)?;
        let meshes = self
            .0
            .product_meshes_in(ids.as_deref(), &representation, &contexts)
            .map_err(js_error)?;
        Ok(geometry::meshes_to_js(&meshes))
    }

    /// The Body of each layered wall, slab or plate as one mesh per material
    /// layer (#700), for `ids` or, without, every product with a layer set
    /// usage and a shape. A product has one `positions` (`Float32Array`, metres,
    /// relative to `transform`) and one `indices` (`Uint32Array`), and each of
    /// its `layers` names its range of both, ready for a draw group per
    /// material. `net` leaves out the openings; one that states only a
    /// `Reference` shape refuses the product, unless `referenceOnlyApplied`
    /// takes the Body to carry it already. A product that cannot be split has a
    /// typed `refusal` and, when one layer is why, its index in `refusedLayer`.
    /// Opt-in with the meshes: import `@openbim/ifc/mesh`.
    #[wasm_bindgen(js_name = productLayerMeshes, unchecked_return_type = "ProductLayers[]")]
    pub fn product_layer_meshes_js(
        &self,
        #[wasm_bindgen(unchecked_param_type = "bigint[] | BigUint64Array | undefined")]
        ids: &JsValue,
        #[wasm_bindgen(unchecked_param_type = "boolean | undefined")] net: &JsValue,
        #[wasm_bindgen(js_name = referenceOnlyApplied, unchecked_param_type = "boolean | undefined")]
        reference_only_applied: &JsValue,
    ) -> Result<Array, JsValue> {
        let ids = geometry::ids(ids).map_err(js_error)?;
        let net = geometry::flag(net, "net").map_err(js_error)?;
        let applied = geometry::flag(reference_only_applied, "referenceOnlyApplied");
        let products = self
            .0
            .product_layer_meshes(ids.as_deref(), net, applied.map_err(js_error)?)
            .map_err(js_error)?;
        Ok(geometry::layers_to_js(&products))
    }
}
