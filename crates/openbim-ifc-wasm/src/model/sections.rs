//! Bodies cut by a plane (#818): `productSections`.

use js_sys::Array;
use openbim_ifc_binding_core::record::to_records;
use openbim_ifc_binding_core::{BindingError, SectionPlane};
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::JsValue;

use super::IfcModel;
use crate::error::js_error;
use crate::{geometry, records};

#[wasm_bindgen(typescript_custom_section)]
const SECTION_TYPES: &'static str = r#"
/**
 * A cutting plane in world metres: horizontal at an `elevation`, seen from
 * above with the world's axes, or through `origin` with a `normal`, against
 * which `xAxis` points right.
 */
export type SectionPlane =
  | { elevation: number }
  | {
      origin: [number, number, number];
      normal: [number, number, number];
      xAxis: [number, number, number];
    };

/** A closed outline, `[x, y]` in the plane, that does not repeat its first point. */
export type SectionRing = [number, number][];

/** One connected piece of a cut. */
export interface SectionRegion {
  /** The representation item it was cut from; a style or material is found by it. */
  item: bigint;
  /** Counter-clockwise. */
  outer: SectionRing;
  /** Clockwise. */
  holes: SectionRing[];
}

/** One product's Body cut by a plane, from `IfcModel.productSections` (#513). */
export interface ProductSection {
  id: bigint;
  globalId: string | undefined;
  typeName: string;
  /** Empty when the plane misses the Body or only touches it. */
  regions: SectionRegion[];
  /** The openings subtracted; empty for a gross cut. */
  openings: bigint[];
  /** The items cut although the file does not declare them solids, as their faces close. */
  undeclared: bigint[];
  refusal: GeometryRefusal | undefined;
}
"#;

fn invalid(key: &str) -> BindingError {
    BindingError::InvalidValue(format!("a section plane's `{key}` must be three numbers"))
}

fn vector(plane: &JsValue, key: &str) -> Result<[f64; 3], BindingError> {
    let value = records::option(plane, key)?;
    if !Array::is_array(&value) {
        return Err(invalid(key));
    }
    let numbers: Option<Vec<f64>> = Array::from(&value).iter().map(|n| n.as_f64()).collect();
    numbers
        .and_then(|numbers| numbers.try_into().ok())
        .ok_or_else(|| invalid(key))
}

fn plane_from_js(plane: &JsValue) -> Result<SectionPlane, BindingError> {
    let elevation = records::option(plane, "elevation")?;
    if !elevation.is_undefined() {
        return elevation
            .as_f64()
            .map(SectionPlane::horizontal)
            .ok_or_else(|| {
                BindingError::InvalidValue("a section plane's `elevation` must be a number".into())
            });
    }
    Ok(SectionPlane {
        origin: vector(plane, "origin")?,
        normal: vector(plane, "normal")?,
        x_axis: vector(plane, "xAxis")?,
    })
}

#[wasm_bindgen]
impl IfcModel {
    /// Bodies cut by a plane (#513), for floor plans and cross-sections: each
    /// product's `regions` as closed outlines with holes, in the plane's own
    /// coordinates and metres, for `ids` or, without, every product with a
    /// shape. `net` leaves out the openings. Curved surfaces are cut within a
    /// millimetre; a face that lies in the plane is not cut. A plane without
    /// two directions throws `invalid-value`. Opt-in with the meshes: import
    /// `@openbim/ifc/mesh`.
    #[wasm_bindgen(js_name = productSections, unchecked_return_type = "ProductSection[]")]
    pub fn product_sections_js(
        &self,
        #[wasm_bindgen(unchecked_param_type = "SectionPlane")] plane: &JsValue,
        #[wasm_bindgen(unchecked_param_type = "bigint[] | BigUint64Array | undefined")]
        ids: &JsValue,
        #[wasm_bindgen(unchecked_param_type = "boolean | undefined")] net: &JsValue,
    ) -> Result<Array, JsValue> {
        let plane = plane_from_js(plane).map_err(js_error)?;
        let ids = geometry::ids(ids).map_err(js_error)?;
        let net = geometry::flag(net, "net").map_err(js_error)?;
        let sections = self
            .0
            .product_sections(&plane, ids.as_deref(), net)
            .map_err(js_error)?;
        Ok(records::records_to_js(&to_records(&sections)))
    }
}
