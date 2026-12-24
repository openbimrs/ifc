//! Reading a batch's numbers in SI (#638).
//!
//! [`SiInput`] runs between handle resolution and planning: it converts the
//! numbers an operation states into the unit that applies, and refuses an
//! operation that would change the units it converts into. The unit that
//! applies is resolved by `ifc-properties` against the model as it was
//! before the batch, so a batch cannot create the project or its units and
//! read numbers in SI at once; a raw batch creates those first.
//!
//! Only numbers the caller states are converted. Values the planner derives
//! or copies out of the model (a copied product, a propagated type) are
//! already in the model's units.

mod guard;
mod values;

use std::collections::HashMap;
use std::sync::Arc;

use ifc_model::{EntityId, Model};
use ifc_properties::{si_conversion, SchemaVersion, UnitConversion, UnitConversionError};
use ifc_schema::Schema;

use super::si_refusal::SiInputRefusal;
use super::{AuthorOp, AuthoringFailure as F, CopyPlacement, Overlay};
use crate::unit_rules::classify::Classifier;
use crate::unit_rules::space::attribute;

/// The point whose coordinates a placement location and an offset state.
const POINT: &str = "IFCCARTESIANPOINT";
const LENGTH: &str = "IFCLENGTHMEASURE";

/// A batch's SI conversion: the release's tables, and the conversions
/// resolved so far against the base model.
pub(super) struct SiInput<'m> {
    model: &'m Model,
    classifier: Classifier,
    conversions: HashMap<(Arc<str>, Option<EntityId>), UnitConversion>,
}

impl<'m> SiInput<'m> {
    /// Check the batch can be read in SI against `model`.
    ///
    /// # Errors
    ///
    /// [`SiInputRefusal::UnsupportedRelease`], [`SiInputRefusal::ReleaseMismatch`],
    /// [`SiInputRefusal::ContextUnits`] or [`SiInputRefusal::ParameterSpaceCurve`].
    pub(super) fn new(model: &'m Model, schema: &Schema) -> Result<Self, F> {
        let refuse = |reason| F::SiInput {
            entity_type: None,
            attribute: None,
            reason,
        };
        let unsupported = || {
            refuse(SiInputRefusal::UnsupportedRelease {
                schema: schema.name().to_owned(),
            })
        };
        let version = schema
            .version()
            .filter(|version| {
                matches!(
                    version,
                    SchemaVersion::Ifc2x3 | SchemaVersion::Ifc4 | SchemaVersion::Ifc4x3
                )
            })
            .ok_or_else(unsupported)?;
        let declared = &model.header().schema;
        if !matches!(declared.as_slice(), [token] if SchemaVersion::from_header_token(token) == Some(version))
        {
            return Err(refuse(SiInputRefusal::ReleaseMismatch {
                declared: declared.join(", "),
                schema: schema.name().to_owned(),
            }));
        }
        let tables = ifc_schema::for_version(version).map_err(|_| unsupported())?;
        for library in model.ids_of_type("IFCPROJECTLIBRARY") {
            if attribute(tables, model, *library, "UnitsInContext").is_some_and(|value| {
                !matches!(value, ifc_model::Value::Null | ifc_model::Value::Derived)
            }) {
                return Err(refuse(SiInputRefusal::ContextUnits { context: *library }));
            }
        }
        // A p-curve's reference curve states `(u, v)` as lengths, so on a
        // surface that is not length-parameterised in both directions an
        // edit of its points cannot be converted by what they are: the batch
        // is refused, as `convert_length_unit` refuses the model.
        for pcurve in model.ids_of_type("IFCPCURVE") {
            let found = crate::unit_rules::space::pcurve_surface(tables, model, *pcurve);
            if let Err((surface, surface_type)) = found {
                return Err(F::SiInput {
                    entity_type: Some("IFCPCURVE".to_owned()),
                    attribute: Some("BasisSurface".to_owned()),
                    reason: SiInputRefusal::ParameterSpaceCurve {
                        surface,
                        surface_type: surface_type.to_string(),
                    },
                });
            }
        }
        Ok(Self {
            model,
            classifier: Classifier::new(version, tables),
            conversions: HashMap::new(),
        })
    }

    /// `op` with the numbers it states converted from SI.
    ///
    /// # Errors
    ///
    /// [`F::SiInput`] for an operation that changes the units, and
    /// [`F::UnitConversion`] for a number that cannot be converted.
    pub(super) fn convert(&mut self, view: &Overlay<'_>, mut op: AuthorOp) -> Result<AuthorOp, F> {
        self.guard(view, &op)?;
        match &mut op {
            AuthorOp::Create {
                type_name,
                attributes,
            }
            | AuthorOp::Spatial {
                type_name,
                attributes,
                ..
            }
            | AuthorOp::Product {
                type_name,
                attributes,
                ..
            }
            | AuthorOp::TypeObject {
                type_name,
                attributes,
                ..
            } => self.attributes(view, type_name, None, attributes)?,
            AuthorOp::ReassignClass {
                entity,
                type_name,
                attributes,
                ..
            } => self.attributes(view, type_name, Some(*entity), attributes)?,
            AuthorOp::Project { attributes, .. } => {
                self.attributes(view, "IFCPROJECT", None, attributes)?;
            }
            AuthorOp::Edit { entity, attributes } => {
                // A missing entity is the planner's to refuse.
                if let Some(record) = view.get(*entity) {
                    let entity_type = record.type_name.clone();
                    self.attributes(view, &entity_type, Some(*entity), attributes)?;
                }
            }
            AuthorOp::Placement { location, .. } | AuthorOp::SurveyPoint { location, .. } => {
                for coordinate in location.iter_mut() {
                    *coordinate = self.length(*coordinate)?;
                }
            }
            AuthorOp::PlaceProduct { matrix, .. } => {
                for row in matrix.iter_mut().take(3) {
                    row[3] = self.length(row[3])?;
                }
            }
            AuthorOp::CopyProduct { options, .. } => {
                if let CopyPlacement::Offset(offset) = &mut options.placement {
                    for coordinate in offset.iter_mut() {
                        *coordinate = self.length(*coordinate)?;
                    }
                }
            }
            _ => {}
        }
        Ok(op)
    }

    /// A length of a point's coordinates, from SI into the project length
    /// unit.
    fn length(&mut self, value: f64) -> Result<f64, F> {
        if !value.is_finite() {
            return Err(self.unconverted(
                LENGTH,
                POINT,
                "Coordinates",
                UnitConversionError::NonFinite { value },
            ));
        }
        let conversion = self.resolve(LENGTH, None, POINT, "Coordinates")?;
        Ok(if conversion.is_identity() {
            value
        } else {
            conversion.apply(value)
        })
    }

    fn unconverted(
        &self,
        measure: &str,
        entity_type: &str,
        attribute: &str,
        error: UnitConversionError,
    ) -> F {
        F::UnitConversion {
            entity_type: entity_type.to_owned(),
            attribute: attribute.to_owned(),
            measure: measure.to_owned(),
            error: Box::new(error),
        }
    }

    /// The conversion from SI to the unit that applies to `measure`, with
    /// `unit` the explicit one, if stated; resolved once per measure and unit
    /// against the base model.
    fn resolve(
        &mut self,
        measure: &str,
        unit: Option<EntityId>,
        entity_type: &str,
        attribute: &str,
    ) -> Result<UnitConversion, F> {
        let key = (Arc::<str>::from(measure.to_ascii_uppercase()), unit);
        if let Some(conversion) = self.conversions.get(&key) {
            return Ok(*conversion);
        }
        let conversion = si_conversion(self.model, measure, unit)
            .map_err(|error| self.unconverted(measure, entity_type, attribute, error))?;
        self.conversions.insert(key, conversion);
        Ok(conversion)
    }
}

/// The numbers of single attribute writes, read in SI against one model by the
/// rules of an [`AuthorOp::Edit`] (#754).
#[cfg(feature = "selector")]
pub(crate) struct SiAttributes<'m> {
    model: &'m Model,
    input: SiInput<'m>,
}

#[cfg(feature = "selector")]
impl<'m> SiAttributes<'m> {
    pub(crate) fn new(model: &'m Model, schema: &Schema) -> Result<Self, F> {
        let input = SiInput::new(model, schema)?;
        Ok(Self { model, input })
    }

    /// `value` as writing it to attribute `name` of `entity` would store it.
    pub(crate) fn convert(
        &mut self,
        entity: EntityId,
        name: &str,
        value: &ifc_model::Value,
    ) -> Result<ifc_model::Value, F> {
        let op = AuthorOp::Edit {
            entity,
            attributes: vec![(name.to_owned(), value.clone())],
        };
        let converted = match self.input.convert(&Overlay::new(self.model), op)? {
            AuthorOp::Edit { mut attributes, .. } => attributes.pop().map(|(_, value)| value),
            _ => None,
        };
        Ok(converted.unwrap_or_else(|| value.clone()))
    }
}
