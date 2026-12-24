//! The snapshots as records, their fields in declaration order.

use super::*;
use crate::record::{Field, Record, ToRecord};

impl ToRecord for Styles {
    fn to_record(&self) -> Record {
        Record::new(
            "Styles",
            vec![
                ("layers", Field::records(&self.layers)),
                ("styled_items", Field::records(&self.styled_items)),
                ("surface_styles", Field::records(&self.surface_styles)),
                ("curve_styles", Field::records(&self.curve_styles)),
                ("fill_styles", Field::records(&self.fill_styles)),
                ("text_styles", Field::records(&self.text_styles)),
            ],
        )
    }
}

impl ToRecord for PresentationLayer {
    fn to_record(&self) -> Record {
        Record::new(
            "PresentationLayer",
            vec![
                ("id", Field::Id(self.id)),
                ("name", Field::Text(self.name.clone())),
                ("description", Field::text(self.description.clone())),
                ("identifier", Field::text(self.identifier.clone())),
                ("items", Field::ids(self.items.iter().copied())),
                ("is_on", Field::optional(self.is_on, Field::Bool)),
                ("is_frozen", Field::optional(self.is_frozen, Field::Bool)),
                ("is_blocked", Field::optional(self.is_blocked, Field::Bool)),
                ("styles", Field::ids(self.styles.iter().copied())),
            ],
        )
    }
}

impl ToRecord for StyledItem {
    fn to_record(&self) -> Record {
        Record::new(
            "StyledItem",
            vec![
                ("id", Field::Id(self.id)),
                ("name", Field::text(self.name.clone())),
                ("item", Field::id(self.item)),
                ("styles", Field::ids(self.styles.iter().copied())),
            ],
        )
    }
}

impl ToRecord for SurfaceStyle {
    fn to_record(&self) -> Record {
        Record::new(
            "SurfaceStyle",
            vec![
                ("id", Field::Id(self.id)),
                ("name", Field::text(self.name.clone())),
                ("side", Field::Text(self.side.clone())),
                ("colour", Field::record(self.colour.as_ref())),
                (
                    "transparency",
                    Field::optional(self.transparency, Field::Real),
                ),
                ("rendering", Field::record(self.rendering.as_ref())),
                ("textures", Field::ids(self.textures.iter().copied())),
                ("elements", Field::ids(self.elements.iter().copied())),
            ],
        )
    }
}

impl ToRecord for SurfaceRendering {
    fn to_record(&self) -> Record {
        Record::new(
            "SurfaceRendering",
            vec![
                ("id", Field::Id(self.id)),
                (
                    "reflectance_method",
                    Field::Text(self.reflectance_method.clone()),
                ),
                ("diffuse", Field::record(self.diffuse.as_ref())),
                ("transmission", Field::record(self.transmission.as_ref())),
                (
                    "diffuse_transmission",
                    Field::record(self.diffuse_transmission.as_ref()),
                ),
                ("reflection", Field::record(self.reflection.as_ref())),
                ("specular", Field::record(self.specular.as_ref())),
                (
                    "specular_highlight",
                    Field::optional(self.specular_highlight.clone(), Field::Value),
                ),
            ],
        )
    }
}

impl ToRecord for ColourOrFactor {
    fn to_record(&self) -> Record {
        Record::new(
            "ColourOrFactor",
            vec![
                ("colour", Field::record(self.colour.as_ref())),
                ("factor", Field::optional(self.factor, Field::Real)),
            ],
        )
    }
}

impl ToRecord for StyleColour {
    fn to_record(&self) -> Record {
        Record::new(
            "StyleColour",
            vec![
                ("id", Field::Id(self.id)),
                ("name", Field::text(self.name.clone())),
                (
                    "rgb",
                    Field::List(self.rgb.iter().copied().map(Field::Real).collect()),
                ),
            ],
        )
    }
}

impl ToRecord for CurveStyle {
    fn to_record(&self) -> Record {
        Record::new(
            "CurveStyle",
            vec![
                ("id", Field::Id(self.id)),
                ("name", Field::text(self.name.clone())),
                ("colour", Field::record(self.colour.as_ref())),
                ("width", Field::optional(self.width.clone(), Field::Value)),
                ("font", Field::optional(self.font.clone(), Field::Value)),
                (
                    "model_or_draughting",
                    Field::optional(self.model_or_draughting, Field::Bool),
                ),
            ],
        )
    }
}

impl ToRecord for FillStyle {
    fn to_record(&self) -> Record {
        Record::new(
            "FillStyle",
            vec![
                ("id", Field::Id(self.id)),
                ("name", Field::text(self.name.clone())),
                ("colour", Field::record(self.colour.as_ref())),
                ("fills", Field::ids(self.fills.iter().copied())),
                (
                    "model_or_draughting",
                    Field::optional(self.model_or_draughting, Field::Bool),
                ),
            ],
        )
    }
}

impl ToRecord for TextStyle {
    fn to_record(&self) -> Record {
        Record::new(
            "TextStyle",
            vec![
                ("id", Field::Id(self.id)),
                ("name", Field::text(self.name.clone())),
                ("font", Field::Id(self.font)),
                (
                    "font_family",
                    Field::List(self.font_family.iter().cloned().map(Field::Text).collect()),
                ),
                ("font_style", Field::text(self.font_style.clone())),
                ("font_variant", Field::text(self.font_variant.clone())),
                ("font_weight", Field::text(self.font_weight.clone())),
                (
                    "font_size",
                    Field::optional(self.font_size.clone(), Field::Value),
                ),
            ],
        )
    }
}
