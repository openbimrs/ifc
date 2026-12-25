//! Presentation styles and layers (#491).

use openbim_ifc_binding_core::ToRecord;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::JsValue;

use super::IfcModel;
use crate::error::js_error;
use crate::records;

#[wasm_bindgen(typescript_custom_section)]
const IFC_STYLES_TYPES: &'static str = r#"
/** Every style and layer the file states, each list in file order. */
export interface Styles {
  /** `IfcPresentationLayerAssignment`s. */
  layers: PresentationLayer[];
  /** `IfcStyledItem`s. */
  styledItems: StyledItem[];
  /** `IfcSurfaceStyle`s. */
  surfaceStyles: SurfaceStyle[];
  /** `IfcCurveStyle`s. */
  curveStyles: CurveStyle[];
  /** `IfcFillAreaStyle`s. */
  fillStyles: FillStyle[];
  /** `IfcTextStyle`s. */
  textStyles: TextStyle[];
}

/** An `IfcTextStyle` with its `IfcTextStyleFontModel`. */
export interface TextStyle {
  /** Its entity id. */
  id: bigint;
  /** `Name`. */
  name: string | undefined;
  /** `TextFontStyle`: the font it names. */
  font: bigint;
  /** `FontFamily`: the names to try, in order; empty for an external font. */
  fontFamily: string[];
  /** `FontStyle`, such as `italic`. */
  fontStyle: string | undefined;
  /** `FontVariant`, such as `small-caps`. */
  fontVariant: string | undefined;
  /** `FontWeight`, such as `700`. */
  fontWeight: string | undefined;
  /** `FontSize`, typed. */
  fontSize: IfcValue | undefined;
}

/** An `IfcFillAreaStyle`. */
export interface FillStyle {
  /** Its entity id. */
  id: bigint;
  /** `Name`. */
  name: string | undefined;
  /** The solid colour among its fills. */
  colour: StyleColour | undefined;
  /** `FillStyles`: every fill, the colour and hatchings, tiles or external ones. */
  fills: bigint[];
  /** `ModelOrDraughting` (IFC4X3 `ModelorDraughting`); not in IFC2X3. */
  modelOrDraughting: boolean | undefined;
}

/** An `IfcCurveStyle`. */
export interface CurveStyle {
  /** Its entity id. */
  id: bigint;
  /** `Name`. */
  name: string | undefined;
  /** `CurveColour`. */
  colour: StyleColour | undefined;
  /** `CurveWidth`, typed, or a reference to a measure with a unit. */
  width: IfcValue | undefined;
  /** `CurveFont`: a reference to a font, its scaling or a predefined one. */
  font: IfcValue | undefined;
  /** `ModelOrDraughting`; not in IFC2X3. */
  modelOrDraughting: boolean | undefined;
}

/** An `IfcSurfaceStyle`. */
export interface SurfaceStyle {
  /** Its entity id. */
  id: bigint;
  /** `Name`. */
  name: string | undefined;
  /** `Side`: `POSITIVE`, `NEGATIVE` or `BOTH`. */
  side: string;
  /** `SurfaceColour` of its shading or rendering. */
  colour: StyleColour | undefined;
  /** `Transparency`: 0 opaque, 1 clear. */
  transparency: number | undefined;
  /** Its `IfcSurfaceStyleRendering`. */
  rendering: SurfaceRendering | undefined;
  /** `IfcSurfaceTexture`s of its `IfcSurfaceStyleWithTextures`. */
  textures: bigint[];
  /** `Styles`: every element, those above and lighting, refraction or an external style. */
  elements: bigint[];
}

/** The reflectance data of an `IfcSurfaceStyleRendering`. */
export interface SurfaceRendering {
  /** Its entity id. */
  id: bigint;
  /** `ReflectanceMethod`, such as `PHONG`. */
  reflectanceMethod: string;
  /** `DiffuseColour`. */
  diffuse: ColourOrFactor | undefined;
  /** `TransmissionColour`. */
  transmission: ColourOrFactor | undefined;
  /** `DiffuseTransmissionColour`. */
  diffuseTransmission: ColourOrFactor | undefined;
  /** `ReflectionColour`. */
  reflection: ColourOrFactor | undefined;
  /** `SpecularColour`. */
  specular: ColourOrFactor | undefined;
  /** `SpecularHighlight`: an exponent or a roughness, typed. */
  specularHighlight: IfcValue | undefined;
}

/** An `IfcColourOrFactor`: one of the two. */
export interface ColourOrFactor {
  /** A colour of its own. */
  colour: StyleColour | undefined;
  /** A factor of the surface colour. */
  factor: number | undefined;
}

/** An `IfcColour`. */
export interface StyleColour {
  /** Its entity id. */
  id: bigint;
  /** `Name`: of a predefined colour, such as `red`, what it is. */
  name: string | undefined;
  /** Red, green and blue, 0 to 1; empty for a colour the file only names, such as `by layer`. */
  rgb: number[];
}

/** An `IfcStyledItem`. */
export interface StyledItem {
  /** Its entity id. */
  id: bigint;
  /** `Name`. */
  name: string | undefined;
  /** The `IfcRepresentationItem` it styles; none when it styles a material. */
  item: bigint | undefined;
  /** Its styles, those of an `IfcPresentationStyleAssignment` in its place. */
  styles: bigint[];
}

/** An `IfcPresentationLayerAssignment`, with or without a style. */
export interface PresentationLayer {
  /** Its entity id. */
  id: bigint;
  /** `Name`. */
  name: string;
  /** `Description`. */
  description: string | undefined;
  /** `Identifier`. */
  identifier: string | undefined;
  /** `AssignedItems`: representations and representation items. */
  items: bigint[];
  /** `LayerOn`; only of an `IfcPresentationLayerWithStyle`, as the next three. */
  isOn: boolean | undefined;
  /** `LayerFrozen`. */
  isFrozen: boolean | undefined;
  /** `LayerBlocked`. */
  isBlocked: boolean | undefined;
  /** `LayerStyles`. */
  styles: bigint[];
}
"#;

#[wasm_bindgen]
impl IfcModel {
    /// Every presentation layer, styled item and surface, curve, fill and text
    /// style, as the file states them.
    #[wasm_bindgen(js_name = styles, unchecked_return_type = "Styles")]
    pub fn styles_js(&self) -> Result<JsValue, JsValue> {
        let found = self.0.styles().map_err(js_error)?;
        Ok(records::record_to_js(&found.to_record()))
    }
}
