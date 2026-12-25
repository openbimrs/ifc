//! The profile: from changes of grade to grades, parabolas and circles.

use super::layout::{ProfileRow, Slope};
use super::plan::NOTHING;
use super::{AlignmentDesignError, VerticalCurve, VerticalPoint};

impl ProfileRow {
    /// Its height `at` metres of distance after its start.
    pub(super) fn height(&self, at: f64) -> f64 {
        let [from, to] = self.grades;
        let rise = match self.slope {
            Slope::Constant => from * at,
            Slope::Parabola => from * at + (to - from) * at * at / (2.0 * self.length),
            Slope::Circle => {
                let start = from.atan();
                let end = (start.sin() + at / self.radius).asin();
                self.radius * (start.cos() - end.cos())
            }
        };
        self.start[1] + rise
    }
}

/// The segments through `points` over a plan of `length`, and the one of no
/// length that ends them; none without points.
pub(super) fn rows(
    points: &[VerticalPoint],
    length: f64,
) -> Result<Vec<ProfileRow>, AlignmentDesignError> {
    let bad = |point, reason| AlignmentDesignError::Vertical { point, reason };
    let refused = |point, reason| Err(bad(point, reason));
    let (Some(first), Some(end)) = (points.first(), points.last()) else {
        return Ok(Vec::new());
    };
    let last = points.len() - 1;
    if last == 0 {
        return refused(0, "a profile needs a start and an end");
    }
    for (index, point) in points.iter().enumerate() {
        if !(point.distance.is_finite() && point.height.is_finite()) {
            return refused(index, "its distance or height is not finite");
        }
        if (index == 0 || index == last) && point.curve != VerticalCurve::None {
            return refused(index, "the start and the end have no curve");
        }
        if index > 0 && point.distance - points[index - 1].distance < NOTHING {
            return refused(index, "it is not further along than the point before");
        }
    }
    if first.distance != 0.0 {
        return refused(0, "a profile starts at distance 0, where the plan does");
    }
    // As exact as anyone states a distance.
    if (end.distance - length).abs() > 1e-3 {
        return Err(AlignmentDesignError::ProfileLength {
            plan: length,
            profile: end.distance,
        });
    }
    let distance = |index: usize| {
        if index == last {
            length
        } else {
            points[index].distance
        }
    };
    let grades: Vec<f64> = (0..last)
        .map(|i| (points[i + 1].height - points[i].height) / (distance(i + 1) - distance(i)))
        .collect();
    let mut rows = Vec::new();
    let mut from = [0.0, first.height];
    for index in 1..=last {
        let grade = grades[index - 1];
        let here = distance(index);
        let curve = match grades.get(index) {
            Some(next) => round(&points[index], [grade, *next]).map_err(|why| bad(index, why))?,
            None => None,
        };
        let start = curve.map_or(here, |curve| here - curve.before);
        if start - from[0] < -NOTHING {
            return refused(
                index,
                "its curve and the one before do not fit between them",
            );
        }
        if start - from[0] > NOTHING {
            rows.push(ProfileRow {
                slope: Slope::Constant,
                start: from,
                grades: [grade; 2],
                radius: 0.0,
                length: start - from[0],
            });
        }
        let height = points[index].height;
        from = match curve {
            None => [here, height],
            Some(Rounded { before, row }) => {
                let row = ProfileRow {
                    start: [start, height - grade * before],
                    ..row
                };
                rows.push(row);
                [start + row.length, row.height(row.length)]
            }
        };
    }
    rows.push(ProfileRow {
        slope: Slope::Constant,
        start: [length, end.height],
        grades: [grades[last - 1]; 2],
        radius: 0.0,
        length: 0.0,
    });
    Ok(rows)
}

#[derive(Clone, Copy)]
struct Rounded {
    /// How far before the point it starts.
    before: f64,
    row: ProfileRow,
}

fn round(point: &VerticalPoint, grades: [f64; 2]) -> Result<Option<Rounded>, &'static str> {
    let positive = |value: f64| value.is_finite() && value > NOTHING;
    let row = |slope, radius, length| ProfileRow {
        slope,
        start: [0.0; 2],
        grades,
        radius,
        length,
    };
    let [from, to] = grades;
    let change = to - from;
    if point.curve != VerticalCurve::None && change.abs() < 1e-12 {
        return Err("the grade does not change there");
    }
    Ok(match point.curve {
        VerticalCurve::None => None,
        VerticalCurve::Parabola(length) if positive(length) => Some(Rounded {
            before: length / 2.0,
            row: row(Slope::Parabola, length / change, length),
        }),
        VerticalCurve::Circle(radius) if positive(radius) => {
            let radius = radius * change.signum();
            let angles = [from.atan(), to.atan()];
            // The tangents of a circle from a point are equal.
            let tangent = radius * ((angles[1] - angles[0]) / 2.0).tan();
            Some(Rounded {
                before: tangent * angles[0].cos(),
                row: row(
                    Slope::Circle,
                    radius,
                    radius * (angles[1].sin() - angles[0].sin()),
                ),
            })
        }
        _ => return Err("the length or radius of its curve is not positive"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_join_their_grades() {
        let points = [
            VerticalPoint::new(0.0, 10.0),
            VerticalPoint::new(200.0, 16.0).rounded(VerticalCurve::Parabola(80.0)),
            VerticalPoint::new(500.0, 4.0).rounded(VerticalCurve::Circle(2000.0)),
            VerticalPoint::new(650.0, 7.0),
            VerticalPoint::new(800.0, 7.0),
        ];
        let rows = rows(&points, 800.0).expect("a profile");
        assert_eq!(rows.len(), 7);
        for pair in rows.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            assert!(
                (a.start[0] + a.length - b.start[0]).abs() < 1e-9,
                "{a:?} {b:?}"
            );
            assert!(
                (a.height(a.length) - b.start[1]).abs() < 1e-9,
                "{a:?} {b:?}"
            );
        }
        // A crest: 3 % up to 4 % down over 80 m.
        assert!((rows[1].radius - 80.0 / -0.07).abs() < 1e-9);
        assert_eq!(rows[1].start, [160.0, 14.8]);
        assert!(rows[3].radius > 0.0, "a sag");
    }

    #[test]
    fn a_profile_ends_where_the_plan_does() {
        let points = [VerticalPoint::new(0.0, 0.0), VerticalPoint::new(100.0, 1.0)];
        assert!(rows(&points, 100.0004).is_ok());
        let error = rows(&points, 101.0).expect_err("too short");
        assert!(matches!(error, AlignmentDesignError::ProfileLength { .. }));
        assert_eq!(rows(&[], 5.0), Ok(Vec::new()));
        let long = VerticalPoint::new(50.0, 1.0).rounded(VerticalCurve::Parabola(120.0));
        let points = [points[0], long, points[1]];
        let error = rows(&points, 100.0).expect_err("no room");
        assert!(matches!(
            error,
            AlignmentDesignError::Vertical { point: 1, .. }
        ));
    }
}
