//! Reading what an alignment has, and the points it was designed by.

use ifc_alignment::{
    read_horizontal_segment, read_vertical_segment, AlignmentUnits, HorizontalSegment,
    VerticalSegment, VerticalSegmentType,
};
use ifc_geometry::units;
use ifc_model::{EntityId, Model, Value};
use ifc_schema::Schema;

use super::layout::{Bend, Layouts, PlanRow, ProfileRow, Slope};
use super::{
    view, AlignmentDesign, AlignmentDesignError, HorizontalPoint, Transition, VerticalCurve,
    VerticalPoint,
};

/// A nested segment and its parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Nested {
    pub(super) segment: EntityId,
    pub(super) parameters: EntityId,
}

/// What an alignment has.
#[derive(Debug, Clone)]
pub(super) struct Existing {
    pub(super) horizontal: EntityId,
    pub(super) plan: Vec<Nested>,
    pub(super) vertical: Option<EntityId>,
    pub(super) profile: Vec<Nested>,
    pub(super) cant: Option<EntityId>,
    /// The `IfcCompositeCurve` and the `IfcGradientCurve` it is shown by.
    pub(super) curve: Option<EntityId>,
    pub(super) gradient: Option<EntityId>,
}

/// The segments of the layouts, in the order of their rows.
#[derive(Debug, Clone, Default)]
pub(super) struct Segments {
    pub(super) plan: Vec<EntityId>,
    pub(super) profile: Vec<EntityId>,
}

/// `attribute` of an entity.
pub(super) fn value<'m>(
    model: &'m Model,
    schema: &Schema,
    id: EntityId,
    attribute: &str,
) -> Option<&'m Value> {
    let entity = model.get(id)?;
    let names = schema.attribute_names(&entity.type_name);
    let slot = names.iter().position(|name| *name == attribute)?;
    entity.attributes.get(slot)
}

pub(super) fn refs(model: &Model, schema: &Schema, id: EntityId, attribute: &str) -> Vec<EntityId> {
    let mut found = Vec::new();
    if let Some(value) = value(model, schema, id, attribute) {
        value.for_each_ref(&mut |id| found.push(id));
    }
    found
}

/// The representations a product has under one of `names`.
pub(super) fn representations(
    model: &Model,
    schema: &Schema,
    product: EntityId,
    names: &[&str],
) -> Vec<EntityId> {
    let shapes = refs(model, schema, product, "Representation").into_iter();
    shapes
        .flat_map(|shape| refs(model, schema, shape, "Representations"))
        .filter(|id| {
            let name = value(model, schema, *id, "RepresentationIdentifier");
            let name = name.and_then(Value::as_text).unwrap_or_default();
            names.contains(&name)
        })
        .collect()
}

pub(super) fn is(model: &Model, id: EntityId, class: &str) -> bool {
    model.get(id).is_some_and(|entity| entity.is_type(class))
}

impl Existing {
    pub(super) fn of(model: &Model, alignment: EntityId) -> Result<Self, AlignmentDesignError> {
        let view = view(model)?;
        let schema = ifc_schema::ifc4x3();
        let hierarchy = view.hierarchy(alignment)?;
        let Some(horizontal) = hierarchy.sole_horizontal()? else {
            return Err(AlignmentDesignError::Unsupported {
                entity: alignment,
                reason: "it has no horizontal layout of its own",
            });
        };
        let nested = |layout| -> Result<Vec<Nested>, AlignmentDesignError> {
            let parameters = view.layout_segments(layout)?.into_iter();
            Ok(parameters
                .filter_map(|parameters| {
                    let users = model.reverse_index().referrers(parameters);
                    let segment = users
                        .iter()
                        .find(|user| is(model, user.from, "IFCALIGNMENTSEGMENT"))?
                        .from;
                    Some(Nested {
                        segment,
                        parameters,
                    })
                })
                .collect())
        };
        let vertical = hierarchy.sole_vertical()?;
        let shown = representations(model, schema, alignment, &["Axis", "FootPrint"]);
        let items: Vec<EntityId> = shown
            .iter()
            .flat_map(|id| refs(model, schema, *id, "Items"))
            .collect();
        let find = |class| items.iter().copied().find(|id| is(model, *id, class));
        let gradient = find("IFCGRADIENTCURVE");
        let base = gradient.and_then(|id| refs(model, schema, id, "BaseCurve").pop());
        let base = base.filter(|id| is(model, *id, "IFCCOMPOSITECURVE"));
        Ok(Self {
            horizontal,
            plan: nested(horizontal)?,
            profile: vertical.map(nested).transpose()?.unwrap_or_default(),
            vertical,
            cant: hierarchy.sole_cant()?,
            curve: base.or_else(|| find("IFCCOMPOSITECURVE")),
            gradient,
        })
    }

    pub(super) fn segments(&self) -> Segments {
        let ids = |nested: &[Nested]| nested.iter().map(|nested| nested.segment).collect();
        Segments {
            plan: ids(&self.plan),
            profile: ids(&self.profile),
        }
    }

    /// Its layouts as numbers, each ended by a segment of no length also when
    /// the file leaves that out.
    pub(super) fn layouts(
        &self,
        model: &Model,
        units: AlignmentUnits,
    ) -> Result<Layouts, AlignmentDesignError> {
        let mut plan = Vec::with_capacity(self.plan.len() + 1);
        for nested in &self.plan {
            let segment = read_horizontal_segment(model, nested.parameters, units)?;
            plan.push(plan_row(&segment)?);
        }
        let mut profile = Vec::with_capacity(self.profile.len() + 1);
        for nested in &self.profile {
            let segment = read_vertical_segment(model, nested.parameters, units)?;
            profile.push(profile_row(&segment)?);
        }
        let misplaced = |entity| AlignmentDesignError::Unsupported {
            entity,
            reason: "a segment of no length before the end of its layout",
        };
        let zero = plan.iter().position(|row| row.length == 0.0);
        match (zero, plan.last().copied()) {
            (_, None) => {
                return Err(AlignmentDesignError::Unsupported {
                    entity: self.horizontal,
                    reason: "the layout has no segments",
                })
            }
            (Some(at), _) if at + 1 < plan.len() || at == 0 => {
                return Err(misplaced(self.plan[at].parameters))
            }
            (Some(_), _) => {}
            (None, Some(last)) => plan.push(PlanRow {
                bend: Bend::Line,
                start: last.point(last.length),
                direction: last.direction + last.turn(last.length),
                radii: [0.0; 2],
                length: 0.0,
            }),
        }
        let zero = profile.iter().position(|row| row.length == 0.0);
        match (zero, profile.last().copied()) {
            (Some(at), _) if at + 1 < profile.len() || at == 0 => {
                return Err(misplaced(self.profile[at].parameters))
            }
            (Some(_), _) | (None, None) => {}
            (None, Some(last)) => profile.push(ProfileRow {
                slope: Slope::Constant,
                start: [last.start[0] + last.length, last.height(last.length)],
                grades: [last.grades[1]; 2],
                radius: 0.0,
                length: 0.0,
            }),
        }
        Ok(Layouts { plan, profile })
    }
}

fn plan_row(segment: &HorizontalSegment) -> Result<PlanRow, AlignmentDesignError> {
    let entity = segment.entity;
    let unsupported = |reason| Err(AlignmentDesignError::Unsupported { entity, reason });
    let radii = [segment.start_radius, segment.end_radius];
    let bend = match Bend::from_token(segment.segment_type.source_name()) {
        // The type of a segment without a length says nothing.
        _ if segment.segment_length == 0.0 => Bend::Line,
        Some(bend) => bend,
        None if segment.segment_type.source_name() == "VIENNESEBEND" => {
            return unsupported("a Viennese bend depends on the cant")
        }
        None => return unsupported("its type states no curve"),
    };
    match bend {
        Bend::Arc if radii[0] == 0.0 => return unsupported("an arc without a radius"),
        Bend::Cubic if radii[0] != 0.0 || radii[1] == 0.0 => {
            return unsupported("a cubic that does not lead from a straight into a curve")
        }
        _ => {}
    }
    Ok(PlanRow {
        bend,
        start: [segment.start_point.x, segment.start_point.y],
        direction: segment.start_direction,
        radii,
        length: segment.segment_length,
    })
}

fn profile_row(segment: &VerticalSegment) -> Result<ProfileRow, AlignmentDesignError> {
    let entity = segment.entity;
    let unsupported = |reason| Err(AlignmentDesignError::Unsupported { entity, reason });
    let radius = segment.radius_of_curvature.unwrap_or(0.0);
    let slope = match segment.predefined_type {
        _ if segment.horizontal_length == 0.0 => Slope::Constant,
        VerticalSegmentType::ConstantGradient => Slope::Constant,
        VerticalSegmentType::ParabolicArc => Slope::Parabola,
        VerticalSegmentType::CircularArc if radius != 0.0 => Slope::Circle,
        VerticalSegmentType::Clothoid => {
            return unsupported("a vertical clothoid does not state its curvature")
        }
        _ => return unsupported("its type states no curve"),
    };
    let row = ProfileRow {
        slope,
        start: [segment.start_dist_along, segment.start_height],
        grades: [segment.start_gradient, segment.end_gradient],
        radius,
        length: segment.horizontal_length,
    };
    if row.height(row.length).is_finite() {
        Ok(row)
    } else {
        unsupported("the arc turns upright before its end")
    }
}

/// The points an alignment was designed by.
///
/// # Errors
///
/// [`AlignmentDesignError`]; [`AlignmentDesignError::Unsupported`] for a layout
/// that cannot be stated by points, such as one with a transition between two
/// arcs, a `CUBIC` or a corner without an arc.
pub fn read_design(
    model: &Model,
    alignment: EntityId,
) -> Result<AlignmentDesign, AlignmentDesignError> {
    let existing = Existing::of(model, alignment)?;
    let units = units::resolve(model).map_err(AlignmentDesignError::Units)?;
    let units = AlignmentUnits {
        length_to_metres: units.length_to_metres,
        angle_to_radians: units.angle_to_radians,
    };
    let layouts = existing.layouts(model, units)?;
    Ok(AlignmentDesign {
        horizontal: corners(&layouts.plan, &existing.plan)?,
        vertical: grades(&layouts.profile, &existing.profile)?,
    })
}

fn corners(rows: &[PlanRow], ids: &[Nested]) -> Result<Vec<HorizontalPoint>, AlignmentDesignError> {
    let Some((end, body)) = rows.split_last() else {
        return Ok(Vec::new());
    };
    let refused = |index: usize, reason| {
        Err(AlignmentDesignError::Unsupported {
            entity: ids[index].parameters,
            reason,
        })
    };
    let mut points = vec![HorizontalPoint::end(rows[0].start)];
    let mut at = 0;
    while at < body.len() {
        let first = at;
        if body[at].bend == Bend::Line {
            at += 1;
            let next = &rows[at];
            if next.bend == Bend::Line
                && (next.direction - body[first].direction).sin().abs() > 1e-6
            {
                return refused(first, "a corner without an arc");
            }
            continue;
        }
        let transition = |row: Option<&PlanRow>, side: usize| {
            let row = row.filter(|row| row.radii[side] == 0.0)?;
            match row.bend {
                Bend::Transition(kind) => {
                    Some((Transition::new(row.length, kind), row.radii[1 - side]))
                }
                _ => None,
            }
        };
        let entry = transition(body.get(at), 0);
        at += usize::from(entry.is_some());
        let arc = body.get(at).filter(|row| row.bend == Bend::Arc);
        at += usize::from(arc.is_some());
        let exit = transition(body.get(at), 1);
        at += usize::from(exit.is_some());
        let radii = [
            entry.map(|(_, radius)| radius),
            arc.map(|row| row.radii[0]),
            exit.map(|(_, radius)| radius),
        ];
        let mut stated = radii.into_iter().flatten();
        let Some(radius) = stated.next() else {
            return refused(first, "no line, arc or transition between them");
        };
        if stated.any(|other| (other - radius).abs() > 1e-6 * radius.abs()) {
            return refused(
                first,
                "its transition ends in another radius than the arc has",
            );
        }
        // Where the straights before and after it would meet.
        let (start, next) = (&body[first], &rows[at]);
        let [dx, dy] = [0, 1].map(|axis| next.start[axis] - start.start[axis]);
        let (sin, cos) = start.direction.sin_cos();
        let (next_sin, next_cos) = next.direction.sin_cos();
        let across = cos * next_sin - sin * next_cos;
        if across.abs() < 1e-9 {
            return refused(first, "the straights beside it do not meet");
        }
        let run = (dx * next_sin - dy * next_cos) / across;
        if run <= 0.0 {
            return refused(first, "it turns by half a circle or more");
        }
        points.push(HorizontalPoint {
            position: [start.start[0] + run * cos, start.start[1] + run * sin],
            radius: radius.abs(),
            entry: entry.map(|(transition, _)| transition),
            exit: exit.map(|(transition, _)| transition),
        });
    }
    points.push(HorizontalPoint::end(end.start));
    Ok(points)
}

fn grades(rows: &[ProfileRow], ids: &[Nested]) -> Result<Vec<VerticalPoint>, AlignmentDesignError> {
    let Some((end, body)) = rows.split_last() else {
        return Ok(Vec::new());
    };
    let mut points = vec![VerticalPoint::new(rows[0].start[0], rows[0].start[1])];
    for (index, row) in body.iter().enumerate() {
        let [from, to] = row.grades;
        if index > 0 && (body[index - 1].grades[1] - from).abs() > 1e-9 {
            let sharp = [&body[index - 1], row]
                .iter()
                .all(|r| r.slope == Slope::Constant);
            if !sharp {
                return Err(AlignmentDesignError::Unsupported {
                    entity: ids[index].parameters,
                    reason: "the grade breaks at a rounded change of grade",
                });
            }
            points.push(VerticalPoint::new(row.start[0], row.start[1]));
        }
        let curve = match row.slope {
            Slope::Constant => continue,
            Slope::Parabola => VerticalCurve::Parabola(row.length),
            Slope::Circle => VerticalCurve::Circle(row.radius.abs()),
        };
        if (to - from).abs() < 1e-12 {
            continue;
        }
        let rise = row.height(row.length) - row.start[1];
        let run = (rise - to * row.length) / (from - to);
        let point = VerticalPoint::new(row.start[0] + run, row.start[1] + from * run);
        points.push(point.rounded(curve));
    }
    points.push(VerticalPoint::new(end.start[0], end.start[1]));
    Ok(points)
}
