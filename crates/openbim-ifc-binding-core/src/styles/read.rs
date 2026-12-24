//! The facade's style readers into one owned snapshot.

use ifc::schema::{for_version, Schema};
use ifc::style::{draughting_rgb, ColourOrFactor as Component, StyleError, StyleResult, StyleView};
use ifc::{EntityId, Model, SchemaVersion, Value};

use super::{
    ColourOrFactor, CurveStyle, FillStyle, PresentationLayer, StyleColour, StyledItem, Styles,
    SurfaceRendering, SurfaceStyle, TextStyle,
};
use crate::value::Tagged;
use crate::BindingError;

/// The declared release's table. No schema reads as IFC4, as in the other
/// views.
fn table(model: &Model) -> Result<&'static Schema, BindingError> {
    use SchemaVersion as V;
    let version = match model.header().schema.as_slice() {
        [] => V::Ifc4,
        [token] => match V::from_header_token(token) {
            Some(version @ (V::Ifc2x3 | V::Ifc4 | V::Ifc4x3)) => version,
            _ => return Err(BindingError::UnsupportedSchema(token.clone())),
        },
        many => {
            let many = format!("{} schemas declared", many.len());
            return Err(BindingError::UnsupportedSchema(many));
        }
    };
    for_version(version).map_err(|error| BindingError::UnsupportedSchema(error.to_string()))
}

/// An attribute the release or the type does not declare is absent.
fn declared<T>(value: StyleResult<Option<T>>) -> Result<Option<T>, BindingError> {
    match value {
        Err(StyleError::UnsupportedAttribute { .. }) => Ok(None),
        other => other.map_err(error),
    }
}

fn owned(value: StyleResult<Option<&str>>) -> Result<Option<String>, BindingError> {
    Ok(declared(value)?.map(str::to_owned))
}

fn tagged(value: StyleResult<Option<&Value>>) -> Result<Option<Tagged>, BindingError> {
    Ok(declared(value)?.map(Tagged::from_value))
}

fn text(value: StyleResult<Option<&Value>>) -> Result<Option<String>, BindingError> {
    Ok(declared(value)?
        .and_then(|value| value.unwrap_typed().as_text())
        .map(str::to_owned))
}

fn ids(value: StyleResult<Vec<EntityId>>) -> Result<Vec<u64>, BindingError> {
    Ok(value.map_err(error)?.into_iter().map(|id| id.0).collect())
}

struct Reader<'m> {
    model: &'m Model,
    schema: &'static Schema,
    view: StyleView<'m, 'static>,
}

impl Reader<'_> {
    /// Instances of `ancestor` and its subtypes, in file order.
    fn of(&self, ancestor: &str) -> Vec<EntityId> {
        let all = self.model.iter();
        all.filter(|(_, entity)| self.schema.is_a(&entity.type_name, ancestor))
            .map(|(id, _)| id)
            .collect()
    }

    fn is_a(&self, id: EntityId, ancestor: &str) -> bool {
        let entity = self.model.get(id);
        entity.is_some_and(|entity| self.schema.is_a(&entity.type_name, ancestor))
    }

    fn colour(&self, id: EntityId) -> Result<StyleColour, BindingError> {
        if self.is_a(id, "IfcColourRgb") {
            let colour = self.view.colour_rgb(id).map_err(error)?;
            return Ok(StyleColour {
                id: id.0,
                name: owned(colour.name())?,
                rgb: colour.channels().map_err(error)?.to_vec(),
            });
        }
        // A predefined colour is its name, the only attribute it has.
        let name = self
            .model
            .get(id)
            .and_then(|entity| entity.attributes.first())
            .and_then(Value::as_text);
        Ok(StyleColour {
            id: id.0,
            name: name.map(str::to_owned),
            rgb: name
                .and_then(draughting_rgb)
                .map_or_else(Vec::new, |rgb| rgb.to_vec()),
        })
    }

    fn component(
        &self,
        value: StyleResult<Option<Component>>,
    ) -> Result<Option<ColourOrFactor>, BindingError> {
        Ok(match declared(value)? {
            None => None,
            Some(Component::Colour(id)) => Some(ColourOrFactor {
                colour: Some(self.colour(id)?),
                factor: None,
            }),
            Some(Component::Factor(factor)) => Some(ColourOrFactor {
                colour: None,
                factor: Some(factor),
            }),
        })
    }

    fn surface(&self, id: EntityId) -> Result<SurfaceStyle, BindingError> {
        let style = self.view.surface_style(id).map_err(error)?;
        let elements = style.elements().map_err(error)?;
        let (mut colour, mut transparency) = (None, None);
        let (mut rendering, mut textures) = (None, Vec::new());
        for element in &elements {
            // Rendering is a kind of shading, so it comes first.
            if self.is_a(*element, "IfcSurfaceStyleRendering") {
                let found = self.view.surface_style_rendering(*element).map_err(error)?;
                colour = Some(self.colour(found.surface_colour().map_err(error)?)?);
                transparency = declared(found.transparency())?;
                rendering = Some(SurfaceRendering {
                    id: element.0,
                    reflectance_method: found.reflectance_method().map_err(error)?.to_owned(),
                    diffuse: self.component(found.diffuse_colour())?,
                    transmission: self.component(found.transmission_colour())?,
                    diffuse_transmission: self.component(found.diffuse_transmission_colour())?,
                    reflection: self.component(found.reflection_colour())?,
                    specular: self.component(found.specular_colour())?,
                    specular_highlight: tagged(found.specular_highlight())?,
                });
            } else if self.is_a(*element, "IfcSurfaceStyleShading") {
                let found = self.view.surface_style_shading(*element).map_err(error)?;
                colour = Some(self.colour(found.surface_colour().map_err(error)?)?);
                transparency = declared(found.transparency())?;
            } else if self.is_a(*element, "IfcSurfaceStyleWithTextures") {
                let found = self.view.surface_style_with_textures(*element);
                textures = ids(found.map_err(error)?.textures())?;
            }
        }
        Ok(SurfaceStyle {
            id: id.0,
            name: owned(style.name())?,
            side: style.side().map_err(error)?.as_ifc().to_owned(),
            colour,
            transparency,
            rendering,
            textures,
            elements: elements.into_iter().map(|id| id.0).collect(),
        })
    }

    fn item(&self, id: EntityId) -> Result<StyledItem, BindingError> {
        let item = self.view.styled_item(id).map_err(error)?;
        let mut styles = Vec::new();
        for style in item.styles().map_err(error)? {
            if self.is_a(style, "IfcPresentationStyleAssignment") {
                let assignment = self.view.presentation_style_assignment(style);
                styles.extend(ids(assignment.map_err(error)?.styles())?);
            } else {
                styles.push(style.0);
            }
        }
        Ok(StyledItem {
            id: id.0,
            name: owned(item.name())?,
            item: declared(item.item())?.map(|id| id.0),
            styles,
        })
    }

    fn layer(&self, id: EntityId) -> Result<PresentationLayer, BindingError> {
        let layer = self.view.presentation_layer(id).map_err(error)?;
        Ok(PresentationLayer {
            id: id.0,
            name: layer.name().map_err(error)?.to_owned(),
            description: owned(layer.description())?,
            identifier: owned(layer.identifier())?,
            items: ids(layer.assigned_items())?,
            is_on: declared(layer.layer_on())?,
            is_frozen: declared(layer.layer_frozen())?,
            is_blocked: declared(layer.layer_blocked())?,
            styles: ids(layer.layer_styles())?,
        })
    }

    fn curve(&self, id: EntityId) -> Result<CurveStyle, BindingError> {
        let style = self.view.curve_style(id).map_err(error)?;
        Ok(CurveStyle {
            id: id.0,
            name: owned(style.name())?,
            colour: declared(style.curve_colour())?
                .map(|id| self.colour(id))
                .transpose()?,
            width: tagged(style.curve_width())?,
            font: tagged(style.curve_font())?,
            model_or_draughting: declared(style.model_or_draughting())?,
        })
    }

    fn fill(&self, id: EntityId) -> Result<FillStyle, BindingError> {
        let style = self.view.fill_area_style(id).map_err(error)?;
        let fills = style.fill_styles().map_err(error)?;
        let is_colour = |id: &&EntityId| {
            self.is_a(**id, "IfcColourSpecification") || self.is_a(**id, "IfcPreDefinedColour")
        };
        Ok(FillStyle {
            id: id.0,
            name: owned(style.name())?,
            colour: fills
                .iter()
                .find(is_colour)
                .map(|id| self.colour(*id))
                .transpose()?,
            fills: fills.iter().map(|id| id.0).collect(),
            model_or_draughting: declared(style.model_or_draughting())?,
        })
    }

    fn text(&self, id: EntityId) -> Result<TextStyle, BindingError> {
        let style = self.view.text_style(id).map_err(error)?;
        let font = style.text_font_style().map_err(error)?;
        let mut out = TextStyle {
            id: id.0,
            name: owned(style.name())?,
            font: font.0,
            font_family: Vec::new(),
            font_style: None,
            font_variant: None,
            font_weight: None,
            font_size: None,
        };
        if self.is_a(font, "IfcTextStyleFontModel") {
            let model = self.view.text_style_font_model(font).map_err(error)?;
            if let Some(Value::List(names)) = declared(model.font_family())? {
                let names = names
                    .iter()
                    .filter_map(|name| name.unwrap_typed().as_text());
                out.font_family = names.map(str::to_owned).collect();
            }
            out.font_style = text(model.font_style())?;
            out.font_variant = text(model.font_variant())?;
            out.font_weight = text(model.font_weight())?;
            out.font_size = Some(Tagged::from_value(model.font_size().map_err(error)?));
        }
        Ok(out)
    }
}

pub(super) fn styles(model: &Model) -> Result<Styles, BindingError> {
    let schema = table(model)?;
    let read = Reader {
        model,
        schema,
        view: StyleView::new(model, schema),
    };
    fn each<T>(
        ids: Vec<EntityId>,
        read: impl Fn(EntityId) -> Result<T, BindingError>,
    ) -> Result<Vec<T>, BindingError> {
        ids.into_iter().map(read).collect()
    }
    Ok(Styles {
        layers: each(read.of("IfcPresentationLayerAssignment"), |id| {
            read.layer(id)
        })?,
        styled_items: each(read.of("IfcStyledItem"), |id| read.item(id))?,
        surface_styles: each(read.of("IfcSurfaceStyle"), |id| read.surface(id))?,
        curve_styles: each(read.of("IfcCurveStyle"), |id| read.curve(id))?,
        fill_styles: each(read.of("IfcFillAreaStyle"), |id| read.fill(id))?,
        text_styles: each(read.of("IfcTextStyle"), |id| read.text(id))?,
    })
}

fn error(error: StyleError) -> BindingError {
    use StyleError as E;
    match error {
        E::UnsupportedSchema { .. } => BindingError::UnsupportedSchema(error.to_string()),
        E::DanglingReference { .. } | E::UnknownEntity { .. } => {
            BindingError::MissingReference(error.to_string())
        }
        other => BindingError::InvalidModel(other.to_string()),
    }
}
