//! What a doctor can do.

use std::fmt;

use ifc_model::{Model, Transaction, Value};

use crate::recipe::{
    all, declared, move_model, reset_context_origin, slot, KeepOnReset, ModelMove, RecipeError,
};

/// A change that makes a diagnosis go away.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum Fix {
    /// Clear the origin the contexts state ([`reset_context_origin`]).
    ContextOrigin {
        /// Whether the placements keep their numbers or the objects their
        /// positions.
        keep: KeepOnReset,
    },
    /// Move the objects ([`move_model`]).
    Move {
        /// The shift, metres.
        by: [f64; 3],
    },
    /// Turn the objects about the vertical through the origin.
    Turn {
        /// Counter-clockwise from above.
        degrees: f64,
    },
    /// Measure the model from another point; it stays where it is on the map.
    Origin {
        /// The point that becomes 0, 0, 0, metres.
        at: [f64; 3],
    },
    /// State another place for the sites.
    SitePlace {
        /// Degrees, north positive.
        latitude: f64,
        /// Degrees, east positive.
        longitude: f64,
    },
}

impl Fix {
    /// A stable name.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::ContextOrigin {
                keep: KeepOnReset::Numbers,
            } => "context-origin-keep-numbers",
            Self::ContextOrigin { .. } => "context-origin-keep-positions",
            Self::Move { .. } => "move",
            Self::Turn { .. } => "turn",
            Self::Origin { .. } => "origin",
            Self::SitePlace { .. } => "site-place",
        }
    }

    /// Do it, as one step: `model` is changed as asked or not at all.
    ///
    /// # Errors
    ///
    /// As the recipe it runs.
    pub fn apply(&self, model: &mut Model) -> Result<(), RecipeError> {
        match *self {
            Self::ContextOrigin { keep } => reset_context_origin(model, keep).map(drop),
            Self::Move { by } => move_model(model, &ModelMove::by(by)).map(drop),
            Self::Turn { degrees } => {
                let how = ModelMove::by([0.0; 3]).turned(degrees.to_radians());
                move_model(model, &how).map(drop)
            }
            Self::Origin { at } => move_model(model, &ModelMove::origin_at(at)).map(drop),
            Self::SitePlace {
                latitude,
                longitude,
            } => set_place(model, latitude, longitude),
        }
    }
}

impl fmt::Display for Fix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let point = |p: &[f64; 3]| format!("{:.3}, {:.3}, {:.3}", p[0], p[1], p[2]);
        match self {
            Self::ContextOrigin {
                keep: KeepOnReset::Numbers,
            } => f.write_str("clear the stated origin and leave every placement alone"),
            Self::ContextOrigin { .. } => {
                f.write_str("clear the stated origin and carry it into the placements")
            }
            Self::Move { by } => write!(f, "move the objects by {}", point(by)),
            Self::Turn { degrees } => write!(f, "turn the objects by {degrees:.3} degrees"),
            Self::Origin { at } => write!(f, "measure the model from {}", point(at)),
            Self::SitePlace {
                latitude,
                longitude,
            } => write!(f, "state the site at {latitude:.6}, {longitude:.6}"),
        }
    }
}

/// Replace the place of every site that states one.
fn set_place(model: &mut Model, latitude: f64, longitude: f64) -> Result<(), RecipeError> {
    let schema = declared(model)?;
    for (what, value) in [("latitude", latitude), ("longitude", longitude)] {
        if !value.is_finite() {
            return Err(RecipeError::NotFinite { what });
        }
    }
    let mut edits = Transaction::new(model);
    for site in all(model, schema, "IfcSite") {
        for (name, value) in [("RefLatitude", latitude), ("RefLongitude", longitude)] {
            let Some(slot) = slot(schema, "IfcSite", name) else {
                continue;
            };
            let stated = model.get(site).and_then(|site| site.attributes.get(slot));
            if matches!(stated, Some(Value::List(_))) {
                edits.set_attribute(site, slot, compound(value));
            }
        }
    }
    edits.commit(model).map_err(RecipeError::Conflicts)?;
    Ok(())
}

/// Degrees, minutes, seconds and millionths of a second, all of one sign.
fn compound(degrees: f64) -> Value {
    #[allow(clippy::cast_possible_truncation)]
    let millionths = (degrees * 3_600.0 * 1e6).round() as i64;
    let parts = [
        millionths / 3_600_000_000,
        millionths / 60_000_000 % 60,
        millionths / 1_000_000 % 60,
        millionths % 1_000_000,
    ];
    Value::List(parts.into_iter().map(Value::Integer).collect())
}
