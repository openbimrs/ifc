//! What the declared release says about a type (#491).

use js_sys::Array;
use openbim_ifc_binding_core::ToRecord;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::JsValue;

use super::IfcModel;
use crate::error::js_error;
use crate::records;

#[wasm_bindgen(typescript_custom_section)]
const IFC_SCHEMA_INFO_TYPES: &'static str = r#"
/** A type that is not an entity, as the declared release defines it. */
export interface TypeInfo {
  /** The declared name, in the schema's spelling. */
  name: string;
  /** `ENUMERATION`, `SELECT` or `DEFINED`. */
  kind: string;
  /** The values of an enumeration, or the types a select names. */
  items: string[];
  /** What a defined type is, such as `REAL` or `IfcLengthMeasure`. */
  definition: string | undefined;
}

/** An entity type, as the declared release defines it. */
export interface EntityInfo {
  /** The declared name, in the schema's spelling. */
  name: string;
  /** Whether it is `ABSTRACT`: no file has an instance of exactly this type. */
  isAbstract: boolean;
  /** Its supertypes, nearest first. */
  supertypes: string[];
  /** Its direct subtypes. */
  subtypes: string[];
  /** Its explicit attributes in slot order, inherited first. */
  attributes: AttributeInfo[];
  /** Its `INVERSE` attributes, inherited first. */
  inverseAttributes: InverseAttributeInfo[];
}
"#;

#[wasm_bindgen]
impl IfcModel {
    /// Entity type `typeName` (any case) in the declared release: its
    /// supertypes, subtypes and attributes.
    #[wasm_bindgen(js_name = entityInfo, unchecked_return_type = "EntityInfo")]
    pub fn entity_info_js(
        &self,
        #[wasm_bindgen(js_name = typeName)] type_name: &str,
    ) -> Result<JsValue, JsValue> {
        let found = self.0.entity_info(type_name).map_err(js_error)?;
        Ok(records::record_to_js(&found.to_record()))
    }

    /// Type `typeName` (any case) in the declared release: the values of an
    /// enumeration, the members of a select, or what a defined type is.
    #[wasm_bindgen(js_name = typeInfo, unchecked_return_type = "TypeInfo")]
    pub fn type_info_js(
        &self,
        #[wasm_bindgen(js_name = typeName)] type_name: &str,
    ) -> Result<JsValue, JsValue> {
        let found = self.0.type_info(type_name).map_err(js_error)?;
        Ok(records::record_to_js(&found.to_record()))
    }

    /// Every entity that entity `id` references, directly or through others,
    /// nearest first and each once, without `id` itself; `maxDepth` 1 stops
    /// at the direct ones. Throws `missing-reference` when one of them is not
    /// in the file.
    #[wasm_bindgen(js_name = referencedEntities, unchecked_return_type = "bigint[]")]
    pub fn referenced_entities_js(
        &self,
        id: u64,
        #[wasm_bindgen(js_name = maxDepth)] max_depth: Option<u32>,
    ) -> Result<Array, JsValue> {
        let depth = max_depth.map(|depth| depth as usize);
        let found = self.0.referenced_entities(id, depth).map_err(js_error)?;
        Ok(found.into_iter().map(super::big).collect())
    }
}
