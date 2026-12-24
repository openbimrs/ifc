//! The plan: from corners to lines, transitions and arcs.

use std::f64::consts::{PI, TAU};

use super::layout::{Bend, PlanRow};
use super::{AlignmentDesignError, HorizontalPoint, Transition, TransitionKind};

/// A length this short, in metres, is none.
pub(super) const NOTHING: f64 = 1e-7;

/// The share of the change of curvature done after `u` of a transition, summed
/// from its start: its turn, for a length and a change of 1. All kinds come to
/// one half.
fn turned(kind: TransitionKind, u: f64) -> f64 {
    match kind {
        TransitionKind::Clothoid => u * u / 2.0,
        TransitionKind::Bloss => u * u * u * (1.0 - u / 2.0),
        TransitionKind::Cosine => u / 2.0 - (PI * u).sin() / TAU,
        TransitionKind::Sine => u * u / 2.0 + ((TAU * u).cos() - 1.0) / (TAU * TAU),
        TransitionKind::Helmert if u <= 0.5 => 2.0 * u * u * u / 3.0,
        TransitionKind::Helmert => {
            let left = 1.0 - u;
            u + 2.0 * left * left * left / 3.0 - 0.5
        }
    }
}

impl PlanRow {
    /// 1/m at its start and end.
    pub(super) fn curvature(&self) -> [f64; 2] {
        self.radii
            .map(|radius| if radius == 0.0 { 0.0 } else { 1.0 / radius })
    }

    /// The turn from its start to `at` metres along it.
    pub(super) fn turn(&self, at: f64) -> f64 {
        let [from, to] = self.curvature();
        match self.bend {
            Bend::Transition(kind) => {
                from * at + (to - from) * self.length * turned(kind, at / self.length)
            }
            // The curvature of its tangent, nearly even: only used to join.
            Bend::Cubic => (to * at * at / (2.0 * self.length)).atan(),
            Bend::Line | Bend::Arc => from * at,
        }
    }

    /// Where it is `at` metres along it.
    pub(super) fn point(&self, at: f64) -> [f64; 2] {
        let [x, y] = self.run(at);
        let (sin, cos) = self.direction.sin_cos();
        [
            self.start[0] + x * cos - y * sin,
            self.start[1] + x * sin + y * cos,
        ]
    }

    /// The same along and across its own start.
    fn run(&self, at: f64) -> [f64; 2] {
        if at <= 0.0 {
            return [0.0; 2];
        }
        match self.bend {
            Bend::Line => return [at, 0.0],
            Bend::Arc => {
                let [k, _] = self.curvature();
                // The half angle keeps the digits of a flat arc.
                let half = (k * at / 2.0).sin();
                return [(k * at).sin() / k, 2.0 * half * half / k];
            }
            Bend::Transition(_) | Bend::Cubic => {}
        }
        // The heading is smooth except in the middle of a Helmert curve: an
        // even number of steps has a joint there when the whole is walked.
        let turn = self.turn(self.length).abs().max(self.turn(at).abs());
        let steps = 2.0 * (4.0 + 4.0 * turn).ceil();
        let width = at / steps;
        let mut sum = [0.0; 2];
        let mut step = 0.0;
        while step < steps {
            for (place, weight) in GAUSS {
                for place in [0.5 - place / 2.0, 0.5 + place / 2.0] {
                    let (sin, cos) = self.turn((step + place) * width).sin_cos();
                    sum[0] += weight * cos * width / 2.0;
                    sum[1] += weight * sin * width / 2.0;
                }
            }
            step += 1.0;
        }
        sum
    }
}

/// The ten points of Gauss and Legendre, one of each pair, with their weights.
const GAUSS: [(f64, f64); 5] = [
    (0.148_874_338_981_631_2, 0.295_524_224_714_752_9),
    (0.433_395_394_129_247_2, 0.269_266_719_309_996_4),
    (0.679_409_568_299_024_4, 0.219_086_362_515_982_04),
    (0.865_063_366_688_984_5, 0.149_451_349_150_580_6),
    (0.973_906_528_517_171_7, 0.066_671_344_308_688_14),
];

/// The segments through `points`, and the one of no length that ends them.
pub(super) fn rows(points: &[HorizontalPoint]) -> Result<Vec<PlanRow>, AlignmentDesignError> {
    let bad = |point, reason| AlignmentDesignError::Horizontal { point, reason };
    let refused = |point, reason| Err(bad(point, reason));
    if points.len() < 2 {
        return refused(points.len(), "a plan needs a start and an end");
    }
    let last = points.len() - 1;
    for (index, point) in points.iter().enumerate() {
        if !point.position.iter().all(|value| value.is_finite()) {
            return refused(index, "its position is not finite");
        }
        let is_plain = point.radius == 0.0 && point.entry.is_none() && point.exit.is_none();
        if (index == 0 || index == last) && !is_plain {
            return refused(index, "the start and the end have no curve");
        }
    }
    let mut legs = Vec::with_capacity(last);
    for (index, pair) in points.windows(2).enumerate() {
        let [a, b] = [pair[0].position, pair[1].position];
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        if dx.hypot(dy) < NOTHING {
            return refused(index + 1, "it is where the point before is");
        }
        legs.push((dx.hypot(dy), dy.atan2(dx)));
    }
    let mut rows: Vec<PlanRow> = Vec::new();
    // Where the straight before a corner starts.
    let mut from = points[0].position;
    let mut used = 0.0;
    for index in 1..=last {
        let (leg, direction) = legs[index - 1];
        let corner = match legs.get(index) {
            Some((_, next)) => {
                let turn = (next - direction + PI).rem_euclid(TAU) - PI;
                Some(Corner::new(&points[index], turn).map_err(|why| bad(index, why))?)
            }
            None => None,
        };
        let before = corner.as_ref().map_or(0.0, |corner| corner.tangents[0]);
        let straight = leg - used - before;
        if straight < -NOTHING {
            return refused(
                index,
                "its curve and the one before do not fit between them",
            );
        }
        if straight > NOTHING {
            rows.push(PlanRow {
                bend: Bend::Line,
                start: from,
                direction,
                radii: [0.0; 2],
                length: straight,
            });
        }
        let Some(corner) = corner else { break };
        let position = points[index].position;
        let mut start = along(position, direction, 0.0 - corner.tangents[0]);
        let mut heading = direction;
        for piece in corner.pieces {
            let row = PlanRow {
                start,
                direction: heading,
                ..piece
            };
            start = row.point(row.length);
            heading += row.turn(row.length);
            rows.push(row);
        }
        used = corner.tangents[1];
        from = along(position, legs[index].1, used);
    }
    rows.push(PlanRow {
        bend: Bend::Line,
        start: points[last].position,
        direction: legs[last - 1].1,
        radii: [0.0; 2],
        length: 0.0,
    });
    Ok(rows)
}

fn along(point: [f64; 2], direction: f64, distance: f64) -> [f64; 2] {
    let (sin, cos) = direction.sin_cos();
    [point[0] + distance * cos, point[1] + distance * sin]
}

/// The curve that rounds a corner.
struct Corner {
    /// Transition, arc and transition, not placed yet.
    pieces: Vec<PlanRow>,
    /// How far from the corner it starts and ends.
    tangents: [f64; 2],
}

impl Corner {
    fn new(point: &HorizontalPoint, turn: f64) -> Result<Self, &'static str> {
        if !(point.radius.is_finite() && point.radius > 0.0) {
            return Err("its radius is not positive");
        }
        if turn.abs() < 1e-9 {
            return Err("the plan does not turn there");
        }
        if PI - turn.abs() < 1e-9 {
            return Err("the plan turns back on itself there");
        }
        let radius = turn.signum() * point.radius;
        let transition = |transition: Option<Transition>, ends| {
            let Some(Transition { length, kind }) = transition else {
                return Ok(None);
            };
            if !(length.is_finite() && length > NOTHING) {
                return Err("the length of a transition is not positive");
            }
            Ok(Some(piece(Bend::Transition(kind), ends, length)))
        };
        let entry = transition(point.entry, [0.0, radius])?;
        let exit = transition(point.exit, [radius, 0.0])?;
        let own = |piece: &Option<PlanRow>| piece.map_or(0.0, |piece| piece.turn(piece.length));
        let rest = (turn - own(&entry) - own(&exit)) * radius;
        if rest < -NOTHING {
            return Err("its transitions turn more than the corner");
        }
        let arc = (rest > NOTHING).then(|| piece(Bend::Arc, [radius; 2], rest));
        let pieces: Vec<PlanRow> = [entry, arc, exit].into_iter().flatten().collect();
        // From the start of the curve, along the first straight, to its end.
        let (mut end, mut heading) = ([0.0; 2], 0.0);
        for piece in &pieces {
            let placed = PlanRow {
                start: end,
                direction: heading,
                ..*piece
            };
            end = placed.point(placed.length);
            heading += placed.turn(placed.length);
        }
        let after = end[1] / turn.sin();
        Ok(Self {
            pieces,
            tangents: [end[0] - after * turn.cos(), after],
        })
    }
}

fn piece(bend: Bend, radii: [f64; 2], length: f64) -> PlanRow {
    PlanRow {
        bend,
        start: [0.0; 2],
        direction: 0.0,
        radii,
        length,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [TransitionKind; 5] = [
        TransitionKind::Clothoid,
        TransitionKind::Bloss,
        TransitionKind::Cosine,
        TransitionKind::Sine,
        TransitionKind::Helmert,
    ];

    #[test]
    fn an_arc_starts_its_tangent_before_the_corner() {
        let points = [
            HorizontalPoint::end([0.0, 0.0]),
            HorizontalPoint::arc([100.0, 0.0], 50.0),
            HorizontalPoint::end([100.0, 80.0]),
        ];
        let rows = rows(&points).expect("a plan");
        let lengths: Vec<f64> = rows.iter().map(|row| row.length).collect();
        let expected = [50.0, 25.0 * PI, 30.0, 0.0];
        for (own, expected) in lengths.iter().zip(expected) {
            assert!((own - expected).abs() < 1e-9, "{lengths:?}");
        }
        assert_eq!(rows[1].radii, [50.0, 50.0], "to the left");
    }

    #[test]
    fn every_piece_starts_where_the_one_before_ends() {
        for entry in KINDS {
            for exit in KINDS {
                let mut right = HorizontalPoint::arc([400.0, 0.0], 200.0);
                right.entry = Some(Transition::new(60.0, entry));
                right.exit = Some(Transition::new(35.0, exit));
                let left = HorizontalPoint::arc([700.0, -300.0], 150.0);
                let points = [
                    HorizontalPoint::end([10.0, 5.0]),
                    right,
                    left.with_transitions(Transition::new(20.0, exit)),
                    HorizontalPoint::end([1000.0, -250.0]),
                ];
                let rows = rows(&points).expect("a plan");
                assert_eq!(rows.len(), 10);
                for pair in rows.windows(2) {
                    let end = pair[0].point(pair[0].length);
                    let gap = (end[0] - pair[1].start[0]).hypot(end[1] - pair[1].start[1]);
                    assert!(gap < 1e-9, "{entry:?} {exit:?}: {gap}");
                    let heading = pair[0].direction + pair[0].turn(pair[0].length);
                    let kink = (heading - pair[1].direction).sin().abs();
                    assert!(kink < 1e-12, "{entry:?} {exit:?}: {kink}");
                }
            }
        }
    }

    #[test]
    fn a_clothoid_agrees_with_its_series() {
        // x = L (1 - t^2/10 + t^4/216), y = L (t/3 - t^3/42 + t^5/1320).
        let row = piece(
            Bend::Transition(TransitionKind::Clothoid),
            [0.0, 300.0],
            100.0,
        );
        let t: f64 = 100.0 / 600.0;
        let x = 100.0 * (1.0 - t * t / 10.0 + t.powi(4) / 216.0 - t.powi(6) / 9360.0);
        let y = 100.0 * (t / 3.0 - t.powi(3) / 42.0 + t.powi(5) / 1320.0);
        let [own_x, own_y] = row.point(100.0);
        assert!((own_x - x).abs() < 1e-9 && (own_y - y).abs() < 1e-8);
    }

    #[test]
    fn what_makes_no_plan_is_refused() {
        let end = HorizontalPoint::end;
        let reason = |points: &[HorizontalPoint]| match rows(points) {
            Err(AlignmentDesignError::Horizontal { point, reason }) => (point, reason),
            other => panic!("{other:?}"),
        };
        let corner = |radius| {
            [
                end([0.0, 0.0]),
                HorizontalPoint::arc([100.0, 0.0], radius),
                end([100.0, 80.0]),
            ]
        };
        assert_eq!(
            reason(&corner(90.0)).0,
            2,
            "the arc is longer than the leg after"
        );
        assert_eq!(reason(&corner(0.0)).0, 1);
        let straight = [
            end([0.0, 0.0]),
            HorizontalPoint::arc([1.0, 0.0], 5.0),
            end([2.0, 0.0]),
        ];
        assert_eq!(reason(&straight), (1, "the plan does not turn there"));
        let mut long = corner(20.0);
        long[1] = long[1].with_transitions(Transition::new(40.0, TransitionKind::Clothoid));
        assert_eq!(
            reason(&long),
            (1, "its transitions turn more than the corner")
        );
        assert_eq!(reason(&[end([0.0, 0.0])]).0, 1);
        assert_eq!(reason(&[end([0.0, 0.0]), end([0.0, 0.0])]).0, 1);
    }
}
