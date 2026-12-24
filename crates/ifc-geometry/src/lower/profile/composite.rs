//! `IfcCompositeCurve` profile boundaries as exact contours (#43), and every
//! single curve that closes on itself (#452).
//!
//! # What is lowered
//!
//! A composite is an ordered list of `IfcCompositeCurveSegment`s, each wrapping
//! a parent curve and a `SameSense` flag. Parents lowered here:
//!
//! - `IfcPolyline`: one straight `Line2` segment per edge.
//! - `IfcTrimmedCurve` over `IfcCircle` or `IfcLine`: one exact segment with a
//!   parameter domain. The arc stays an arc; nothing is chorded here.
//! - A nested `IfcCompositeCurve`, bounded by [`MAX_NESTING`].
//! - For a profile, a whole `IfcCircle` or `IfcEllipse`, an
//!   `IfcBSplineCurveWithKnots` (rational or not), and an `IfcTrimmedCurve`
//!   over an `IfcEllipse` or, by parameters, over such a spline (#452).
//!
//! Each of these may also be the whole boundary of a profile, when it closes.
//!
//! Anything else keeps a typed `Unsupported` naming the parent's own type, so
//! a gap in coverage is a diagnostic rather than a wrong shape.
//!
//! # Orientation
//!
//! A segment's traversal direction is the product of every flag above it:
//! the enclosing composite segment's `SameSense`, the trimmed curve's
//! `SenseAgreement`, and the same for each nesting level. The neutral
//! `ProfileSegment` carries that product as `same_sense` against a domain
//! written in the curve's own increasing parameter, which is exactly what the
//! kernel's flattener and exact lowerer both consume.
//!
//! # Gaps are refused, never closed
//!
//! Consecutive segments must meet, and the last must return to the first.
//! A gap wider than [`GAP_TOLERANCE`] is `Degenerate`, naming the segment
//! whose start misses the previous end. Closing it silently would put a
//! straight edge into the profile that the file never authored.
//!
//! # Half-space boundaries (#393)
//!
//! `IfcPolygonalBoundedHalfSpace.PolygonalBoundary` is read by this same walk
//! under [`BoundaryRole::HalfSpace`]. IFC4 ADD2 TC1 and IFC4X3 ADD2 state that
//! such a composite "shall only have IfcCompositeCurveSegment's of type
//! IfcPolyline, or IfcTrimmedCurve (having a BasisCurve of type IfcLine, or
//! IfcCircle)". A trimmed `IfcCircle` stays an exact arc there too (#398):
//! the kernel's bounded half-space takes a `Profile` contour of lines and
//! arcs (axiolid/kernel#277, Axiolid ADR 0084). A point must lie in
//! `Position`'s XY plane (`z == 0` exactly, as for a boundary `IfcPolyline`),
//! so must a circle's placement (an `IfcAxis2Placement2D`), and joints are
//! judged within the model's `Precision`, "the tolerance under which two
//! given points are still assumed to be identical", rather than the fixed
//! profile tolerance.

use std::f64::consts::TAU;

use axiolid_core::{Frame2, Interval, Point2, Vec2};
use axiolid_curve::{BSplineCurve2, Circle2, Curve2, Ellipse2, Line2};
use axiolid_profile::{Contour, ProfileSegment};
use ifc_model::{EntityId, Model};

use super::polyline_points;
use super::role::BoundaryRole;
use super::spline;
use crate::constraint::tolerance::{model_precision_metres, points_coincide};
use crate::curve::composite::{CompositeCurve, CompositeCurveSegment};
use crate::curve::conic::{Circle, Ellipse};
use crate::curve::line::Line;
use crate::curve::trimmed::{TrimPoint, TrimmedCurve};
use crate::error::{GeometryError, GeometryResult};
use crate::resource::direction::resolve_unit;
use crate::resource::placement::Axis2Placement2D;
use crate::resource::point::cartesian_point_3d;
use crate::slots::Slots;
use crate::units::UnitScale;

/// How far two consecutive segment ends may be apart and still meet, in metres.
///
/// IFC's own default model precision is 1e-5 in the project length unit
/// (`NVL(ParentContext.Precision, 1.E-5)`). Every real composite surveyed for
/// #43 closes to well under that; a gap as wide as the arc test's 0.1 m is a
/// fault, not rounding. The value is in metres because lowering has already
/// converted every coordinate, so one constant serves metre and millimetre
/// files alike.
const GAP_TOLERANCE: f64 = 1e-5;

/// Two ends of an open path this close, in metres, are one point.
const SAME_POINT: f64 = 1e-12;

/// Refusal for an IFC4X3 `IfcCurveSegment` member of a profile boundary.
///
/// `lower::curve` lowers such a member as a placed, arc-length-trimmed piece
/// (often a spiral on an intrinsic curve). A profile contour is built from
/// `Line2` and `Circle2` pieces with parameter domains, which cannot hold an
/// intrinsic curve, so the member is refused by name rather than misread.
pub(crate) const CURVE_SEGMENT_BOUNDARY: &str = "an IfcCurveSegment member of a profile \
     boundary: profile contours hold only line and circle pieces, and the \
     segment's placed arc-length piece has no exact form among them";

/// [`CURVE_SEGMENT_BOUNDARY`] for a polygonal half-space boundary.
const CURVE_SEGMENT_HALF_SPACE: &str = "an IfcCurveSegment member of a polygonal half-space \
     boundary: IFC4X3 admits only IfcCompositeCurveSegments of IfcPolyline or IfcTrimmedCurve \
     there, and the segment's placed arc-length piece is not lowered as one";

/// Maximum depth of composite-in-composite nesting.
///
/// Real files nest at most one level. The bound exists because a hostile file
/// can make a composite contain itself, which would otherwise recurse forever.
const MAX_NESTING: usize = 8;

/// Lower a closed `IfcCompositeCurve` boundary into one contour.
pub(super) fn composite_contour(
    model: &Model,
    id: EntityId,
    units: &UnitScale,
    role: BoundaryRole,
) -> GeometryResult<Contour> {
    let precision = match role {
        BoundaryRole::Profile => GAP_TOLERANCE,
        BoundaryRole::HalfSpace => model_precision_metres(model, units)?,
    };
    let mut walk = Walk::new(model, units, role, precision);
    walk.composite(id, true, 0)?;
    walk.check_closed(id)?;
    Ok(Contour::new(walk.segments))
}

/// Lower a profile boundary that is one curve closing on itself: a circle, an
/// ellipse, a B-spline or a trimmed curve (#452). One that does not close is
/// refused as a composite's gap is.
pub(super) fn single_curve_contour(
    model: &Model,
    id: EntityId,
    units: &UnitScale,
) -> GeometryResult<Contour> {
    let mut walk = Walk::new(model, units, BoundaryRole::Profile, GAP_TOLERANCE);
    walk.parent(id, id, true, 0)?;
    walk.check_closed(id)?;
    Ok(Contour::new(walk.segments))
}

/// The pieces of an open curve that is no `IfcPolyline`, in order (#452):
/// what an open profile is drawn along. Joints are checked as
/// a boundary's are; ends that meet are refused, since a closed path is not
/// open.
pub(super) fn open_segments(
    model: &Model,
    id: EntityId,
    units: &UnitScale,
) -> GeometryResult<Vec<ProfileSegment>> {
    let mut walk = Walk::new(model, units, BoundaryRole::Profile, GAP_TOLERANCE);
    walk.parent(id, id, true, 0)?;
    let ends = walk.joined(id)?;
    let (start, end) = (ends[0].0, ends[ends.len() - 1].1);
    // Rounding alone parts the ends of a whole circle.
    if start.distance(end) <= SAME_POINT {
        return Err(Slots::new(id, walk.entity(id, id)?)
            .degenerate("open profile path is geometrically closed"));
    }
    Ok(walk.segments)
}

/// Accumulates oriented segments while walking a (possibly nested) composite.
struct Walk<'a> {
    model: &'a Model,
    units: &'a UnitScale,
    role: BoundaryRole,
    /// How far apart two joined ends may be, in metres: [`GAP_TOLERANCE`]
    /// for a profile, the model's `Precision` for a half-space boundary.
    precision: f64,
    segments: Vec<ProfileSegment>,
    /// The entity each segment came from, for naming a gap's culprit.
    owners: Vec<EntityId>,
}

impl<'a> Walk<'a> {
    fn new(model: &'a Model, units: &'a UnitScale, role: BoundaryRole, precision: f64) -> Self {
        Self {
            model,
            units,
            role,
            precision,
            segments: Vec::new(),
            owners: Vec::new(),
        }
    }

    fn entity(&self, referrer: EntityId, id: EntityId) -> GeometryResult<&ifc_model::Entity> {
        self.model.get(id).ok_or(GeometryError::MissingEntity {
            referrer,
            missing: id,
        })
    }

    /// Append every segment of one composite, traversed forward when `forward`.
    ///
    /// A reversed composite is walked last segment first, and each of its
    /// segments is itself reversed: reversing a chain reverses both its order
    /// and every member's direction.
    fn composite(&mut self, id: EntityId, forward: bool, depth: usize) -> GeometryResult<()> {
        if depth > MAX_NESTING {
            return Err(GeometryError::ChainTooDeep {
                entity: id,
                kind: "composite curve",
                limit: MAX_NESTING,
            });
        }
        let entity = self.entity(id, id)?;
        let mut segment_refs = CompositeCurve::new(id, entity).segment_refs()?;
        if !forward {
            segment_refs.reverse();
        }
        for segment_ref in segment_refs {
            let segment_entity = self.entity(id, segment_ref)?;
            if segment_entity.is_type("IFCCURVESEGMENT") {
                return Err(GeometryError::Unsupported {
                    entity: segment_ref,
                    type_name: "IFCCURVESEGMENT".to_string(),
                    detail: match self.role {
                        BoundaryRole::Profile => CURVE_SEGMENT_BOUNDARY,
                        BoundaryRole::HalfSpace => CURVE_SEGMENT_HALF_SPACE,
                    },
                });
            }
            let segment = CompositeCurveSegment::new(segment_ref, segment_entity);
            if segment.is_reparametrised() {
                return Err(GeometryError::Unsupported {
                    entity: segment_ref,
                    type_name: "IFCREPARAMETRISEDCOMPOSITECURVESEGMENT".to_string(),
                    detail: match self.role {
                        BoundaryRole::Profile => {
                            "reparametrised composite segments are not lowered as profile \
                             boundaries"
                        }
                        BoundaryRole::HalfSpace => {
                            "reparametrised composite segments are not lowered as polygonal \
                             half-space boundaries"
                        }
                    },
                });
            }
            let parent = segment.parent_curve_ref()?;
            let sense = segment.same_sense()? == forward;
            self.parent(segment_ref, parent, sense, depth)?;
        }
        Ok(())
    }

    /// Append one segment's parent curve, traversed forward when `forward`.
    fn parent(
        &mut self,
        segment: EntityId,
        id: EntityId,
        forward: bool,
        depth: usize,
    ) -> GeometryResult<()> {
        let type_name = self.entity(segment, id)?.type_name.to_ascii_uppercase();
        match type_name.as_str() {
            "IFCPOLYLINE" => self.polyline(id, forward),
            "IFCTRIMMEDCURVE" => self.trimmed(id, forward),
            "IFCCOMPOSITECURVE" => self.composite(id, forward, depth + 1),
            "IFCCIRCLE"
            | "IFCELLIPSE"
            | "IFCBSPLINECURVEWITHKNOTS"
            | "IFCRATIONALBSPLINECURVEWITHKNOTS"
                if self.role == BoundaryRole::Profile =>
            {
                let basis = self.basis(segment, id)?;
                let domain = basis.whole();
                self.push(
                    id,
                    ProfileSegment {
                        curve: basis.into_curve(),
                        domain,
                        same_sense: forward,
                    },
                );
                Ok(())
            }
            _ => Err(GeometryError::Unsupported {
                entity: id,
                type_name,
                detail: match self.role {
                    BoundaryRole::Profile => {
                        "profile boundary curves lower IfcPolyline, IfcCircle, IfcEllipse, \
                         IfcBSplineCurveWithKnots, IfcTrimmedCurve over one of these or an \
                         IfcLine, and nested IfcCompositeCurve only"
                    }
                    BoundaryRole::HalfSpace => {
                        "composite half-space boundary segments lower IfcPolyline, \
                         IfcTrimmedCurve over IfcCircle or IfcLine, and nested \
                         IfcCompositeCurve only"
                    }
                },
            }),
        }
    }

    /// One straight segment per polyline edge.
    ///
    /// A reversed polyline is walked from its last point back to its first.
    /// Zero-length edges (a repeated point) carry no boundary and are dropped
    /// rather than handed to the kernel as a degenerate line.
    fn polyline(&mut self, id: EntityId, forward: bool) -> GeometryResult<()> {
        let mut points = polyline_points(self.model, id, self.units, self.role)?;
        if points.len() < 2 {
            return Err(Slots::new(id, self.entity(id, id)?)
                .degenerate("composite polyline segment has fewer than 2 points"));
        }
        if !forward {
            points.reverse();
        }
        for pair in points.windows(2) {
            let (origin, next) = (pair[0], pair[1]);
            if origin == next {
                continue;
            }
            self.push(
                id,
                ProfileSegment {
                    curve: Curve2::Line(Line2 {
                        origin,
                        direction: next - origin,
                    }),
                    domain: Interval::UNIT,
                    same_sense: true,
                },
            );
        }
        Ok(())
    }

    /// The curve an `IfcTrimmedCurve` trims, or a whole segment is.
    fn basis(&self, owner: EntityId, id: EntityId) -> GeometryResult<Basis> {
        let type_name = self.entity(owner, id)?.type_name.to_ascii_uppercase();
        let profile = self.role == BoundaryRole::Profile;
        match type_name.as_str() {
            "IFCCIRCLE" => self.circle(id),
            "IFCLINE" => self.line(id),
            "IFCELLIPSE" if profile => self.ellipse(id),
            "IFCBSPLINECURVEWITHKNOTS" | "IFCRATIONALBSPLINECURVEWITHKNOTS" if profile => {
                spline::read(self.model, self.units, id, self.role).map(Basis::Spline)
            }
            _ => Err(GeometryError::Unsupported {
                entity: id,
                type_name,
                detail: if profile {
                    "trimmed profile segments lower IfcCircle, IfcEllipse, IfcLine and \
                     IfcBSplineCurveWithKnots bases only"
                } else {
                    "trimmed half-space boundary segments lower IfcCircle and IfcLine bases only"
                },
            }),
        }
    }

    /// One exact segment for a trimmed curve.
    fn trimmed(&mut self, id: EntityId, forward: bool) -> GeometryResult<()> {
        let entity = self.entity(id, id)?;
        let view = TrimmedCurve::new(id, entity);
        let spec = view.spec()?;
        let preference = view.master_representation();
        let (trim1, trim2) = spec.endpoints();
        let basis_ref = spec.basis_curve;
        let basis = self.basis(id, basis_ref)?;

        let resolve = |trim: crate::curve::trimmed::Trim| -> GeometryResult<f64> {
            match trim.preferred(preference) {
                Some(TrimPoint::Parameter(raw)) => basis.parameter(id, raw, self.units),
                Some(TrimPoint::Cartesian(point)) => {
                    let c = self.planar_point(id, point)?;
                    let at = Point2::new(self.units.length(c[0]), self.units.length(c[1]));
                    basis.project(at).ok_or_else(|| GeometryError::Unsupported {
                        entity: basis_ref,
                        type_name: "IFCBSPLINECURVEWITHKNOTS".to_string(),
                        detail: "a B-spline profile segment trimmed by a point alone: the \
                                     point's parameter is not stated",
                    })
                }
                None => Err(Slots::new(id, entity)
                    .degenerate("a trim end carries neither a parameter nor a point")),
            }
        };
        let t1 = resolve(trim1)?;
        let mut t2 = resolve(trim2)?;
        let sense = spec.sense_agreement;

        // IFC traverses from Trim1 to Trim2 in the direction SenseAgreement
        // names. On a circle or an ellipse that wraps: 270 deg -> 90 deg with .T. is a half
        // turn through 0, not a backwards half turn. Unwrap the end so the
        // interval runs the authored way, then write it in increasing order.
        if basis.is_periodic() {
            if sense {
                while t2 <= t1 {
                    t2 += TAU;
                }
            } else {
                while t2 >= t1 {
                    t2 -= TAU;
                }
            }
        }
        if t1 == t2 {
            return Err(Slots::new(id, entity).degenerate("trimmed segment has zero extent"));
        }
        if let Basis::Spline(curve) = &basis {
            let whole = spline::domain(curve);
            if [t1, t2]
                .iter()
                .any(|t| !(whole.start..=whole.end).contains(t))
            {
                return Err(Slots::new(id, entity).degenerate(format!(
                    "a trim lies outside the B-spline's parameters {} to {}",
                    whole.start, whole.end
                )));
            }
        }
        let domain = Interval::new(t1.min(t2), t1.max(t2));
        // Which way along the increasing parameter the file walks this segment:
        // SenseAgreement for the trimmed curve itself, then the enclosing
        // segment's orientation on top.
        let increasing = (t2 > t1) == forward;
        self.push(
            id,
            ProfileSegment {
                curve: basis.into_curve(),
                domain,
                same_sense: increasing,
            },
        );
        Ok(())
    }

    fn circle(&self, id: EntityId) -> GeometryResult<Basis> {
        let entity = self.entity(id, id)?;
        let view = Circle::new(id, entity);
        let radius = self.units.length(view.radius()?);
        if !(radius.is_finite() && radius > 0.0) {
            return Err(Slots::new(id, entity).degenerate("circle radius must be positive"));
        }
        let frame = self.frame(id, view.position_ref()?)?;
        Ok(Basis::Circle(Circle2 { frame, radius }))
    }

    fn ellipse(&self, id: EntityId) -> GeometryResult<Basis> {
        let entity = self.entity(id, id)?;
        let view = Ellipse::new(id, entity);
        let semi = [view.semi_axis_1()?, view.semi_axis_2()?].map(|axis| self.units.length(axis));
        if !semi.iter().all(|axis| axis.is_finite() && *axis > 0.0) {
            return Err(Slots::new(id, entity).degenerate("ellipse semi-axes must be positive"));
        }
        let frame = self.frame(id, view.position_ref()?)?;
        Ok(Basis::Ellipse(Ellipse2 {
            frame,
            semi_axis_x: semi[0],
            semi_axis_y: semi[1],
        }))
    }

    fn line(&self, id: EntityId) -> GeometryResult<Basis> {
        let entity = self.entity(id, id)?;
        let view = Line::new(id, entity);
        let p = self.planar_point(id, view.point_ref()?)?;
        let origin = Point2::new(self.units.length(p[0]), self.units.length(p[1]));
        let vector_ref = view.direction_vector_ref()?;
        let vector = Slots::new(vector_ref, self.entity(id, vector_ref)?);
        let unit = resolve_unit(self.model, id, vector.req_ref(0, "Orientation")?)?;
        // A half-space boundary line must stay in Position's XY plane.
        if self.role == BoundaryRole::HalfSpace && unit[2] != 0.0 {
            return Err(vector.degenerate(format!(
                "a polygonal half-space boundary line has direction z = {}; the boundary \
                 must lie in Position's XY plane (BoundaryDim)",
                unit[2]
            )));
        }
        // The magnitude is a length: a line parameter counts multiples of it.
        let magnitude = self.units.length(vector.req_f64(1, "Magnitude")?);
        let direction = Vec2::new(unit[0], unit[1]) * magnitude;
        if !(direction.is_finite() && direction.length() > 0.0) {
            return Err(vector.degenerate("line direction must be finite and non-zero"));
        }
        Ok(Basis::Line(Line2 { origin, direction }))
    }

    /// The 2D placement of a profile or half-space boundary conic, in metres.
    ///
    /// A 3D placement is refused: a profile lies in its own XY plane, as a
    /// half-space boundary lies in `Position`'s, so a tilted axis would have
    /// no meaning, and dropping it silently would place the arc somewhere the
    /// file never said.
    fn frame(&self, owner: EntityId, position_ref: EntityId) -> GeometryResult<Frame2> {
        let position = self.entity(owner, position_ref)?;
        if !position
            .type_name
            .eq_ignore_ascii_case("IFCAXIS2PLACEMENT2D")
        {
            return Err(GeometryError::Unsupported {
                entity: position_ref,
                type_name: position.type_name.to_ascii_uppercase(),
                detail: match self.role {
                    BoundaryRole::Profile => "a profile conic needs an IfcAxis2Placement2D",
                    BoundaryRole::HalfSpace => {
                        "a polygonal half-space boundary circle is lowered only on an \
                         IfcAxis2Placement2D, in Position's XY plane"
                    }
                },
            });
        }
        let view = Axis2Placement2D::new(position_ref, position);
        let origin = view.location(self.model)?;
        let x = view.ref_direction(self.model)?;
        Ok(Frame2 {
            origin: Point2::new(self.units.length(origin[0]), self.units.length(origin[1])),
            x: Vec2::new(x[0], x[1]),
            y: Vec2::new(-x[1], x[0]),
        })
    }

    /// A point of a trimmed or line segment, in FILE units, under the role's
    /// plane rule (a half-space boundary point needs `z == 0`).
    fn planar_point(&self, owner: EntityId, point: EntityId) -> GeometryResult<[f64; 2]> {
        let c = cartesian_point_3d(self.model, owner, point)?;
        self.role.planar(point, "IFCCARTESIANPOINT", &c)
    }

    fn push(&mut self, owner: EntityId, segment: ProfileSegment) {
        self.segments.push(segment);
        self.owners.push(owner);
    }

    /// Every segment's start meets the previous end, and the chain closes.
    fn check_closed(&self, id: EntityId) -> GeometryResult<()> {
        let ends = self.joined(id)?;
        self.check_joint(id, &ends, 0)
    }

    /// Each segment's two ends, once every segment starts at the previous
    /// end.
    fn joined(&self, id: EntityId) -> GeometryResult<Vec<(Point2, Point2)>> {
        if self.segments.is_empty() {
            return Err(GeometryError::Degenerate {
                entity: id,
                type_name: "IFCCOMPOSITECURVE".to_string(),
                detail: match self.role {
                    BoundaryRole::Profile => "composite profile boundary has no segments",
                    BoundaryRole::HalfSpace => "composite half-space boundary has no segments",
                }
                .to_string(),
            });
        }
        let ends: Vec<(Point2, Point2)> = self.segments.iter().map(endpoints).collect();
        for index in 1..ends.len() {
            self.check_joint(id, &ends, index)?;
        }
        Ok(ends)
    }

    /// Segment `index` starts where the one before it ends; the first one
    /// where the last ends.
    fn check_joint(
        &self,
        id: EntityId,
        ends: &[(Point2, Point2)],
        index: usize,
    ) -> GeometryResult<()> {
        let previous = ends[(index + ends.len() - 1) % ends.len()].1;
        let start = ends[index].0;
        let gap = previous.distance(start);
        // A NaN gap (from a non-finite coordinate) must refuse, not pass.
        let meets = match self.role {
            BoundaryRole::Profile => !gap.is_nan() && gap <= GAP_TOLERANCE,
            BoundaryRole::HalfSpace => {
                points_coincide(self.precision, previous.to_array(), start.to_array())
            }
        };
        if meets {
            return Ok(());
        }
        let what = if index == 0 {
            "the curve does not close: its last segment ends"
        } else {
            "segment starts"
        };
        let tolerance = match self.role {
            BoundaryRole::Profile => format!("the {GAP_TOLERANCE} m gap tolerance"),
            BoundaryRole::HalfSpace => format!("the model's {} m Precision", self.precision),
        };
        let owner = self.owners[index];
        Err(GeometryError::Degenerate {
            entity: owner,
            // The boundary's own type: the fault is in how its pieces join.
            type_name: self.entity(id, id)?.type_name.to_ascii_uppercase(),
            detail: format!(
                "{what} {gap} m from the previous end, over {tolerance} (boundary {id}); gaps \
                 are refused, never closed"
            ),
        })
    }
}

/// A trimmed segment's basis, with its parameter interpretation.
enum Basis {
    Circle(Circle2),
    Ellipse(Ellipse2),
    Line(Line2),
    Spline(BSplineCurve2),
}

impl Basis {
    /// Whether the curve closes on itself after a turn of its parameter.
    fn is_periodic(&self) -> bool {
        matches!(self, Self::Circle(_) | Self::Ellipse(_))
    }

    /// The parameters of the whole curve; a line's, which has no end, are one
    /// multiple of its vector.
    fn whole(&self) -> Interval {
        match self {
            Self::Circle(_) | Self::Ellipse(_) => Interval::new(0.0, TAU),
            Self::Line(_) => Interval::UNIT,
            Self::Spline(curve) => spline::domain(curve),
        }
    }

    /// Convert an authored trim parameter into the kernel's parameter.
    ///
    /// A conic's parameter is an angle in the project's plane-angle unit. A
    /// line parameter counts multiples of its `IfcVector`, which already
    /// carries the length, and a spline's is its knots', so both are
    /// dimensionless and pass through.
    fn parameter(&self, entity: EntityId, raw: f64, units: &UnitScale) -> GeometryResult<f64> {
        match self {
            Self::Circle(_) | Self::Ellipse(_) => units.angle(entity, raw),
            Self::Line(_) | Self::Spline(_) => Ok(raw),
        }
    }

    /// The parameter of the point `at` on this curve; `None` for a spline.
    ///
    /// A cartesian trim point is authored ON the basis, so this inverts the
    /// parameterisation rather than genuinely projecting; an off-curve point
    /// still lands on the curve, and the gap check then reports how far off
    /// the composite's joints are.
    fn project(&self, at: Point2) -> Option<f64> {
        let turn = |frame: &Frame2, x: f64, y: f64| {
            let d = at - frame.origin;
            let angle = (d.dot(frame.y) / y).atan2(d.dot(frame.x) / x);
            if angle < 0.0 {
                angle + TAU
            } else {
                angle
            }
        };
        match self {
            Self::Circle(c) => Some(turn(&c.frame, 1.0, 1.0)),
            Self::Ellipse(e) => Some(turn(&e.frame, e.semi_axis_x, e.semi_axis_y)),
            Self::Line(l) => Some((at - l.origin).dot(l.direction) / l.direction.length_squared()),
            Self::Spline(_) => None,
        }
    }

    fn into_curve(self) -> Curve2 {
        match self {
            Self::Circle(c) => Curve2::Circle(c),
            Self::Ellipse(e) => Curve2::Ellipse(e),
            Self::Line(l) => Curve2::Line(l),
            Self::Spline(s) => Curve2::BSpline(s),
        }
    }
}

/// Start and end of a segment, in traversal order.
fn endpoints(segment: &ProfileSegment) -> (Point2, Point2) {
    let turn = |frame: &Frame2, x: f64, y: f64, t: f64| {
        let (sin, cos) = t.sin_cos();
        frame.origin + frame.x * (x * cos) + frame.y * (y * sin)
    };
    let at = |t: f64| match &segment.curve {
        Curve2::Line(l) => l.origin + l.direction * t,
        Curve2::Circle(c) => turn(&c.frame, c.radius, c.radius, t),
        Curve2::Ellipse(e) => turn(&e.frame, e.semi_axis_x, e.semi_axis_y, t),
        Curve2::BSpline(s) => spline::point(s, t),
        // Only `Basis` curves are ever pushed by this module.
        _ => unreachable!("composite lowering emits no other curve"),
    };
    let (a, b) = (at(segment.domain.start), at(segment.domain.end));
    if segment.same_sense {
        (a, b)
    } else {
        (b, a)
    }
}
