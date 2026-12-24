//! B-spline boundaries of a profile (#452).
//!
//! The control points are the file's, in metres; the spline is not chorded or
//! split. A joint needs the curve's ends, so this module also evaluates a
//! spline, by de Boor's recurrence in homogeneous coordinates.

use axiolid_core::{Interval, Point2};
use axiolid_curve::BSplineCurve2;
use ifc_model::{EntityId, Model};

use super::role::BoundaryRole;
use crate::curve::bspline::BSplineCurve;
use crate::error::{GeometryError, GeometryResult};
use crate::lower::curve::bspline_knot_spec;
use crate::slots::Slots;
use crate::units::UnitScale;

/// Read an `IfcBSplineCurveWithKnots` or its rational subtype.
pub(super) fn read(
    model: &Model,
    units: &UnitScale,
    id: EntityId,
    role: BoundaryRole,
) -> GeometryResult<BSplineCurve2> {
    let entity = model.get(id).ok_or(GeometryError::MissingEntity {
        referrer: id,
        missing: id,
    })?;
    let slots = Slots::new(id, entity);
    let view = BSplineCurve::new(id, entity);
    let degree =
        u16::try_from(view.degree()?).map_err(|_| slots.degenerate("Degree exceeds u16"))?;
    let knots = view
        .knots()?
        .ok_or_else(|| slots.unsupported("a B-spline profile boundary needs explicit knots"))?;
    let control_points = view
        .control_point_refs()?
        .into_iter()
        .map(|point| {
            let entity = slots.resolve(model, point)?;
            let coordinates = Slots::new(point, entity).req_f64_list(0, "Coordinates")?;
            let [x, y] = role.planar(point, &entity.type_name, &coordinates)?;
            Ok(Point2::new(units.length(x), units.length(y)))
        })
        .collect::<GeometryResult<_>>()?;
    let multiplicities = knots
        .multiplicities
        .iter()
        .map(|&value| {
            u32::try_from(value).map_err(|_| slots.degenerate("multiplicity exceeds u32"))
        })
        .collect::<GeometryResult<_>>()?;
    Ok(BSplineCurve2 {
        degree,
        control_points,
        knots: knots.values,
        multiplicities,
        weights: view.weights()?,
        // `.U.` declares nothing; the contour's own closure check decides.
        closed: view.closed_curve().unwrap_or(false),
        self_intersect: view.self_intersect(),
        knot_spec: bspline_knot_spec(view.knot_spec()),
    })
}

/// The knot vector with every multiplicity written out.
fn expanded(curve: &BSplineCurve2) -> Vec<f64> {
    curve
        .knots
        .iter()
        .zip(&curve.multiplicities)
        .flat_map(|(&knot, &times)| std::iter::repeat_n(knot, times as usize))
        .collect()
}

/// The parameters the curve is defined over.
pub(super) fn domain(curve: &BSplineCurve2) -> Interval {
    let knots = expanded(curve);
    Interval::new(
        knots[usize::from(curve.degree)],
        knots[curve.control_points.len()],
    )
}

/// The point at `t`, which lies in [`domain`].
pub(super) fn point(curve: &BSplineCurve2, t: f64) -> Point2 {
    let knots = expanded(curve);
    let degree = usize::from(curve.degree);
    let last = curve.control_points.len() - 1;
    // The last span with a start no later than `t`.
    let span = (degree..=last)
        .rev()
        .find(|&span| knots[span] <= t && knots[span] < knots[span + 1])
        .unwrap_or(degree);
    let mut points: Vec<[f64; 3]> = (0..=degree)
        .map(|j| {
            let index = span - degree + j;
            let weight = curve.weights.as_ref().map_or(1.0, |all| all[index]);
            let at = curve.control_points[index];
            [at.x * weight, at.y * weight, weight]
        })
        .collect();
    for level in 1..=degree {
        for j in (level..=degree).rev() {
            let (start, end) = (knots[span - degree + j], knots[span + 1 + j - level]);
            let a = (t - start) / (end - start);
            points[j] = [0, 1, 2].map(|k| (1.0 - a) * points[j - 1][k] + a * points[j][k]);
        }
    }
    let [x, y, weight] = points[degree];
    Point2::new(x / weight, y / weight)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axiolid_curve::KnotSpec;

    /// A quarter circle as a rational quadratic, and an unclamped cubic.
    #[test]
    fn a_spline_is_evaluated_where_it_is() {
        let quarter = BSplineCurve2 {
            degree: 2,
            control_points: vec![
                Point2::new(1.0, 0.0),
                Point2::new(1.0, 1.0),
                Point2::new(0.0, 1.0),
            ],
            knots: vec![0.0, 1.0],
            multiplicities: vec![3, 3],
            weights: Some(vec![1.0, std::f64::consts::FRAC_1_SQRT_2, 1.0]),
            closed: false,
            self_intersect: None,
            knot_spec: KnotSpec::Unspecified,
        };
        assert_eq!(domain(&quarter), Interval::UNIT);
        for t in [0.0, 0.3, 0.5, 1.0] {
            assert!((point(&quarter, t).length() - 1.0).abs() < 1e-15, "{t}");
        }
        assert_eq!(point(&quarter, 1.0), Point2::new(0.0, 1.0));

        let uniform = BSplineCurve2 {
            degree: 3,
            control_points: [0.0, 1.0, 2.0, 3.0, 4.0]
                .map(|x| Point2::new(x, 2.0 * x))
                .to_vec(),
            knots: (0..9).map(f64::from).collect(),
            multiplicities: vec![1; 9],
            weights: None,
            ..quarter
        };
        assert_eq!(domain(&uniform), Interval::new(3.0, 5.0));
        // Linear precision: the Greville abscissae are 2, 3, ..., 6.
        for t in [3.0, 3.7, 5.0] {
            let found = point(&uniform, t);
            assert!((found - Point2::new(t - 2.0, 2.0 * (t - 2.0))).length() < 1e-14);
        }
    }
}
