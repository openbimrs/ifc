//! Presentation styles and layers (feature `styles`, #491): what the file says
//! about colours, lines, fills, text and layers, and which items they apply to.
//!
//! The facade's `style` readers, against the declared release; an attribute the
//! release does not have is absent. Colours are given as numbers, a predefined
//! one (`red`, `by layer`) with its name, and IFC2X3's and IFC4's
//! `IfcPresentationStyleAssignment` is looked through. This is what is stated,
//! not what a product ends up with: the colour of a mesh, inherited from layers
//! and materials, is on `product_meshes`.
//!
//! The readers are strict: the first record that does not fit its release
//! refuses the call and is named. A release other than IFC2X3, IFC4 or IFC4X3
//! is refused with `unsupported-schema`.

use crate::value::Tagged;
use crate::{BindingError, IfcModel};

/// Every style and layer the file states, each list in file order.
#[derive(Debug, Clone, PartialEq)]
pub struct Styles {
    /// `IfcPresentationLayerAssignment`s.
    pub layers: Vec<PresentationLayer>,
    /// `IfcStyledItem`s.
    pub styled_items: Vec<StyledItem>,
    /// `IfcSurfaceStyle`s.
    pub surface_styles: Vec<SurfaceStyle>,
    /// `IfcCurveStyle`s.
    pub curve_styles: Vec<CurveStyle>,
    /// `IfcFillAreaStyle`s.
    pub fill_styles: Vec<FillStyle>,
    /// `IfcTextStyle`s.
    pub text_styles: Vec<TextStyle>,
}

/// An `IfcPresentationLayerAssignment`, with or without a style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresentationLayer {
    /// Its entity id.
    pub id: u64,
    /// `Name`.
    pub name: String,
    /// `Description`.
    pub description: Option<String>,
    /// `Identifier`.
    pub identifier: Option<String>,
    /// `AssignedItems`: representations and representation items.
    pub items: Vec<u64>,
    /// `LayerOn`; only of an `IfcPresentationLayerWithStyle`, as the next three.
    pub is_on: Option<bool>,
    /// `LayerFrozen`.
    pub is_frozen: Option<bool>,
    /// `LayerBlocked`.
    pub is_blocked: Option<bool>,
    /// `LayerStyles`.
    pub styles: Vec<u64>,
}

/// An `IfcStyledItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyledItem {
    /// Its entity id.
    pub id: u64,
    /// `Name`.
    pub name: Option<String>,
    /// The `IfcRepresentationItem` it styles; none when it styles a material.
    pub item: Option<u64>,
    /// Its styles, those of an `IfcPresentationStyleAssignment` in its place.
    pub styles: Vec<u64>,
}

/// An `IfcSurfaceStyle`.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceStyle {
    /// Its entity id.
    pub id: u64,
    /// `Name`.
    pub name: Option<String>,
    /// `Side`: `POSITIVE`, `NEGATIVE` or `BOTH`.
    pub side: String,
    /// `SurfaceColour` of its shading or rendering.
    pub colour: Option<StyleColour>,
    /// `Transparency`: 0 opaque, 1 clear.
    pub transparency: Option<f64>,
    /// Its `IfcSurfaceStyleRendering`.
    pub rendering: Option<SurfaceRendering>,
    /// `IfcSurfaceTexture`s of its `IfcSurfaceStyleWithTextures`.
    pub textures: Vec<u64>,
    /// `Styles`: every element, those above and lighting, refraction or an
    /// external style.
    pub elements: Vec<u64>,
}

/// The reflectance data of an `IfcSurfaceStyleRendering`.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceRendering {
    /// Its entity id.
    pub id: u64,
    /// `ReflectanceMethod`, such as `PHONG`.
    pub reflectance_method: String,
    /// `DiffuseColour`.
    pub diffuse: Option<ColourOrFactor>,
    /// `TransmissionColour`.
    pub transmission: Option<ColourOrFactor>,
    /// `DiffuseTransmissionColour`.
    pub diffuse_transmission: Option<ColourOrFactor>,
    /// `ReflectionColour`.
    pub reflection: Option<ColourOrFactor>,
    /// `SpecularColour`.
    pub specular: Option<ColourOrFactor>,
    /// `SpecularHighlight`: an exponent or a roughness, typed.
    pub specular_highlight: Option<Tagged>,
}

/// An `IfcColourOrFactor`: one of the two.
#[derive(Debug, Clone, PartialEq)]
pub struct ColourOrFactor {
    /// A colour of its own.
    pub colour: Option<StyleColour>,
    /// A factor of the surface colour.
    pub factor: Option<f64>,
}

/// An `IfcColour`.
#[derive(Debug, Clone, PartialEq)]
pub struct StyleColour {
    /// Its entity id.
    pub id: u64,
    /// `Name`: of a predefined colour, such as `red`, what it is.
    pub name: Option<String>,
    /// Red, green and blue, 0 to 1; empty for a colour the file only names,
    /// such as `by layer`.
    pub rgb: Vec<f64>,
}

/// An `IfcCurveStyle`.
#[derive(Debug, Clone, PartialEq)]
pub struct CurveStyle {
    /// Its entity id.
    pub id: u64,
    /// `Name`.
    pub name: Option<String>,
    /// `CurveColour`.
    pub colour: Option<StyleColour>,
    /// `CurveWidth`, typed, or a reference to a measure with a unit.
    pub width: Option<Tagged>,
    /// `CurveFont`: a reference to a font, its scaling or a predefined one.
    pub font: Option<Tagged>,
    /// `ModelOrDraughting`; not in IFC2X3.
    pub model_or_draughting: Option<bool>,
}

/// An `IfcFillAreaStyle`.
#[derive(Debug, Clone, PartialEq)]
pub struct FillStyle {
    /// Its entity id.
    pub id: u64,
    /// `Name`.
    pub name: Option<String>,
    /// The solid colour among its fills.
    pub colour: Option<StyleColour>,
    /// `FillStyles`: every fill, the colour and hatchings, tiles or external
    /// ones.
    pub fills: Vec<u64>,
    /// `ModelOrDraughting` (IFC4X3 `ModelorDraughting`); not in IFC2X3.
    pub model_or_draughting: Option<bool>,
}

/// An `IfcTextStyle` with its `IfcTextStyleFontModel`.
#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    /// Its entity id.
    pub id: u64,
    /// `Name`.
    pub name: Option<String>,
    /// `TextFontStyle`: the font it names.
    pub font: u64,
    /// `FontFamily`: the names to try, in order; empty for an external font.
    pub font_family: Vec<String>,
    /// `FontStyle`, such as `italic`.
    pub font_style: Option<String>,
    /// `FontVariant`, such as `small-caps`.
    pub font_variant: Option<String>,
    /// `FontWeight`, such as `700`.
    pub font_weight: Option<String>,
    /// `FontSize`, typed.
    pub font_size: Option<Tagged>,
}

impl IfcModel {
    /// Every presentation layer, styled item and surface, curve, fill and text
    /// style, as the file states them.
    ///
    /// Refused with `unsupported-schema`, `invalid-model` for a record that
    /// does not fit its release, `missing-reference` for one that names an
    /// entity the file lacks, and without the `styles` feature
    /// `feature-disabled`.
    pub fn styles(&self) -> Result<Styles, BindingError> {
        #[cfg(feature = "styles")]
        {
            read::styles(&self.inner)
        }
        #[cfg(not(feature = "styles"))]
        {
            Err(BindingError::FeatureDisabled("styles"))
        }
    }
}

#[cfg(feature = "styles")]
mod read;
mod records;
