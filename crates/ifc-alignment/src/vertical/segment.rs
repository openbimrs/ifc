//! IFC4x3 vertical alignment segment parameters.

use ifc_model::value::Value;
use ifc_model::{EntityId, Model};

use crate::error::{AlignmentError, AlignmentResult};
use crate::horizontal::AlignmentUnits;
use crate::slot;

/// `IfcAlignmentVerticalSegmentTypeEnum` member: the vertical curve law
/// applied over one segment's distance-along span.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerticalSegmentType {
    /// `CONSTANTGRADIENT`: a straight grade line (`start_gradient` ==
    /// `end_gradient` up to rounding, no or zero `radius_of_curvature`).
    /// Lowers exactly.
    ConstantGradient,
    /// `CIRCULARARC`: constant-radius vertical curve; requires
    /// `radius_of_curvature`. Lowers exactly, as the circle itself.
    CircularArc,
    /// `PARABOLICARC`: parabolic vertical curve; requires
    /// `radius_of_curvature`. Lowers exactly.
    ParabolicArc,
    /// `CLOTHOID`: a clothoid-law vertical transition. Refused by lowering:
    /// the segment states neither end curvature, so its law is undetermined.
    Clothoid,
    /// `USERDEFINED`: an author-supplied law outside the enumerated set.
    UserDefined,
    /// `NOTDEFINED`: no vertical segment kind was declared.
    NotDefined,
    /// An enumeration token this crate does not recognise, preserved verbatim.
    Other(String),
}

impl VerticalSegmentType {
    /// The `PredefinedType` enumeration token this variant was read from.
    #[must_use]
    pub fn source_name(&self) -> &str {
        match self {
            Self::CircularArc => "CIRCULARARC",
            Self::Clothoid => "CLOTHOID",
            Self::ConstantGradient => "CONSTANTGRADIENT",
            Self::ParabolicArc => "PARABOLICARC",
            Self::UserDefined => "USERDEFINED",
            Self::NotDefined => "NOTDEFINED",
            Self::Other(name) => name,
        }
    }
}

/// Resolved IFC4x3 `IfcAlignmentVerticalSegment` parameters in SI units.
#[derive(Debug, Clone, PartialEq)]
pub struct VerticalSegment {
    /// The `IfcAlignmentVerticalSegment` entity this was read from.
    pub entity: EntityId,
    /// `StartDistAlong`: distance along the parent alignment where this
    /// segment begins.
    pub start_dist_along: f64,
    /// `HorizontalLength`: the segment's span along the alignment.
    pub horizontal_length: f64,
    /// `StartHeight`: elevation at the segment start.
    pub start_height: f64,
    /// `StartGradient`.
    pub start_gradient: f64,
    /// `EndGradient`.
    pub end_gradient: f64,
    /// `RadiusOfCurvature`, required exactly for `CircularArc` and
    /// `ParabolicArc` segments, absent otherwise.
    pub radius_of_curvature: Option<f64>,
    /// `PredefinedType`: which vertical curve law governs this segment.
    pub predefined_type: VerticalSegmentType,
}

/// Read one `IfcAlignmentVerticalSegment` referenced by `id`.
///
/// Fails if `units` is non-finite or non-positive, `id` is missing or not an
/// `IfcAlignmentVerticalSegment`, an attribute is missing or the wrong kind,
/// `HorizontalLength` is negative, any value is non-finite, or
/// `RadiusOfCurvature` is present/absent inconsistently with `PredefinedType`
/// (required for `CircularArc`/`ParabolicArc`, absent or zero otherwise).
pub fn read_vertical_segment(
    model: &Model,
    id: EntityId,
    units: AlignmentUnits,
) -> AlignmentResult<VerticalSegment> {
    validate_units(units)?;
    let entity = model
        .get(id)
        .ok_or(AlignmentError::MissingEntity { entity: id })?;
    if !entity
        .type_name
        .eq_ignore_ascii_case("IFCALIGNMENTVERTICALSEGMENT")
    {
        return Err(AlignmentError::WrongType {
            entity: id,
            expected: "IFCALIGNMENTVERTICALSEGMENT",
            actual: entity.type_name.to_string(),
        });
    }
    // IFC4X3_ADD2: inherited StartTag/EndTag are slots 0..1; this declaration
    // contributes StartDistAlong through PredefinedType at slots 2..8.
    let values = &entity.attributes;
    let start_dist_along = length(
        number(
            values,
            id,
            slot::vertical::START_DIST_ALONG,
            "StartDistAlong",
        )?,
        units,
    );
    let horizontal_length = length(
        number(
            values,
            id,
            slot::vertical::HORIZONTAL_LENGTH,
            "HorizontalLength",
        )?,
        units,
    );
    let start_height = length(
        number(values, id, slot::vertical::START_HEIGHT, "StartHeight")?,
        units,
    );
    let start_gradient = number(values, id, slot::vertical::START_GRADIENT, "StartGradient")?;
    let end_gradient = number(values, id, slot::vertical::END_GRADIENT, "EndGradient")?;
    let radius_of_curvature = optional_number(
        values,
        id,
        slot::vertical::RADIUS_OF_CURVATURE,
        "RadiusOfCurvature",
    )?
    .map(|value| length(value, units));
    let predefined_type = parse_type(enum_name(
        values,
        id,
        slot::vertical::PREDEFINED_TYPE,
        "PredefinedType",
    )?);

    let finite = [
        start_dist_along,
        horizontal_length,
        start_height,
        start_gradient,
        end_gradient,
    ]
    .into_iter()
    .all(f64::is_finite)
        && radius_of_curvature.is_none_or(f64::is_finite);
    if !finite || horizontal_length < 0.0 {
        return Err(AlignmentError::InvalidSegment {
            entity: id,
            detail: "vertical parameters must be finite and horizontal length non-negative",
        });
    }
    let needs_radius = matches!(
        predefined_type,
        VerticalSegmentType::CircularArc | VerticalSegmentType::ParabolicArc
    );
    // A zero radius on a straight family is the "no curvature" convention
    // the horizontal LINE uses too; exporters write it (Trimble Quadri,
    // IFC4.x-IF STN01), so it is read as written rather than refused. Any
    // other radius on a straight family still contradicts it.
    let zero_on_straight = !needs_radius && radius_of_curvature == Some(0.0);
    if needs_radius != radius_of_curvature.is_some() && !zero_on_straight {
        return Err(AlignmentError::InvalidSegment {
            entity: id,
            detail: "radius is required exactly for circular and parabolic vertical segments",
        });
    }

    Ok(VerticalSegment {
        entity: id,
        start_dist_along,
        horizontal_length,
        start_height,
        start_gradient,
        end_gradient,
        radius_of_curvature,
        predefined_type,
    })
}

fn parse_type(name: &str) -> VerticalSegmentType {
    match name.to_ascii_uppercase().as_str() {
        "CONSTANTGRADIENT" => VerticalSegmentType::ConstantGradient,
        "CIRCULARARC" => VerticalSegmentType::CircularArc,
        "PARABOLICARC" => VerticalSegmentType::ParabolicArc,
        "CLOTHOID" => VerticalSegmentType::Clothoid,
        "USERDEFINED" => VerticalSegmentType::UserDefined,
        "NOTDEFINED" => VerticalSegmentType::NotDefined,
        _ => VerticalSegmentType::Other(name.to_string()),
    }
}

fn validate_units(units: AlignmentUnits) -> AlignmentResult<()> {
    if !units.length_to_metres.is_finite() || units.length_to_metres <= 0.0 {
        return Err(AlignmentError::InvalidUnits {
            detail: "length factor must be finite and positive",
        });
    }
    Ok(())
}

fn length(value: f64, units: AlignmentUnits) -> f64 {
    value * units.length_to_metres
}

fn number(values: &[Value], id: EntityId, slot: usize, name: &'static str) -> AlignmentResult<f64> {
    // A typed parameter (`IFCLENGTHMEASURE(1.)`) reads as the bare number,
    // as in the horizontal reader (#140).
    values
        .get(slot)
        .and_then(|value| value.unwrap_typed().as_f64())
        .ok_or(AlignmentError::InvalidAttribute {
            entity: id,
            index: slot,
            name,
        })
}

fn optional_number(
    values: &[Value],
    id: EntityId,
    slot: usize,
    name: &'static str,
) -> AlignmentResult<Option<f64>> {
    match values.get(slot) {
        Some(Value::Null) => Ok(None),
        _ => number(values, id, slot, name).map(Some),
    }
}

fn enum_name<'a>(
    values: &'a [Value],
    id: EntityId,
    slot: usize,
    name: &'static str,
) -> AlignmentResult<&'a str> {
    match values.get(slot) {
        Some(Value::Enum(value)) => Ok(value),
        _ => Err(AlignmentError::InvalidAttribute {
            entity: id,
            index: slot,
            name,
        }),
    }
}
