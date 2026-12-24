//! One model beside another.

use ifc_geometry::transform::Transform;

use super::problem::{Diagnosis, Problem};
use super::survey::{Extent, Survey};
use super::Fix;
use crate::recipe::KeepOnReset;

/// Two models of one project share at least this much of their ground.
const TOGETHER: f64 = 0.8;
/// Sites of one project are within this distance, metres.
const ONE_PLACE: f64 = 2_000.0;
/// Origins closer than this, metres, are one.
const ONE_ORIGIN: f64 = 1e-3;
/// Factors between length units, one way.
const UNIT_FACTORS: [f64; 6] = [1000.0, 100.0, 10.0, 304.8, 25.4, 3.280_839_895_013_123];

impl Survey {
    /// Problems the model has beside `reference`, which is taken to be right.
    ///
    /// At most one of the diagnoses is about where the objects lie: the others
    /// of that kind would only restate it.
    #[must_use]
    pub fn compare(&self, reference: &Self) -> Vec<Diagnosis> {
        let mut found = Vec::new();
        if let (Some(own), Some(other)) = (self.extent, reference.extent) {
            found.extend(self.position(reference, &own, &other));
        }
        found.extend(self.place_differs(reference));
        found.extend(self.storeys_shifted(reference));
        found
    }

    fn position(&self, reference: &Self, own: &Extent, other: &Extent) -> Option<Diagnosis> {
        let diagnosis = |problem, fixes: Vec<Fix>, certain| Diagnosis {
            problem,
            entities: Vec::new(),
            fixes,
            certain,
        };
        let by_numbers = own.overlap(other);
        let as_stated = own
            .moved(&self.frame)
            .overlap(&other.moved(&reference.frame));
        if !same_frame(&self.frame, &reference.frame) {
            // The frames cannot both be meant when only one reading puts the
            // models together.
            let numbers = by_numbers >= TOGETHER;
            let stated = as_stated >= TOGETHER;
            if !numbers && !stated {
                return None;
            }
            let reset = |keep| Fix::ContextOrigin { keep };
            let fixes = match (numbers, stated) {
                (true, false) => vec![reset(KeepOnReset::Numbers)],
                (false, _) => vec![reset(KeepOnReset::Positions)],
                (true, true) => vec![reset(KeepOnReset::Numbers), reset(KeepOnReset::Positions)],
            };
            // A reset leads to the reference's frame only if that is none.
            let certain = numbers != stated && reference.frame == Transform::identity();
            let mut found = diagnosis(
                Problem::ContextOrigin {
                    stated: self.frame.origin,
                    reference: reference.frame.origin,
                    overlap_by_numbers: by_numbers,
                    overlap_as_stated: as_stated,
                },
                fixes,
                certain,
            );
            found.entities.extend(self.origin.map(|(id, _)| id));
            return Some(found);
        }
        if by_numbers > 0.0 {
            return self.size_differs(own, other);
        }
        if let Some(found) = self.local_origins(reference, own, other) {
            return Some(found);
        }
        if let Some(found) = self.size_differs(own, other) {
            return Some(found);
        }
        if let Some(degrees) = self.turn_to(reference, own, other) {
            let fixes = vec![Fix::Turn { degrees }];
            return Some(diagnosis(Problem::Turned { degrees }, fixes, false));
        }
        let (a, b) = (own.centre(), other.centre());
        let offset = std::array::from_fn(|i| b[i] - a[i]);
        // The middles say which way, not to the millimetre how far.
        Some(diagnosis(
            Problem::ObjectsApart {
                offset,
                gap: own.gap(other),
            },
            vec![Fix::Move {
                by: [offset[0], offset[1], 0.0],
            }],
            false,
        ))
    }

    /// Both models say where they are on the map, and there they do meet.
    fn local_origins(&self, reference: &Self, own: &Extent, other: &Extent) -> Option<Diagnosis> {
        let (ours, theirs) = (self.map.as_ref()?, reference.map.as_ref()?);
        if ours.target_crs.name != theirs.target_crs.name {
            return None;
        }
        // The reference's coordinates as this model measures.
        let here = |point| ours.project_point(theirs.map_point(point)).ok();
        let origin = here([0.0; 3])?;
        let x = here([1000.0, 0.0, 0.0])?;
        let turn = (x[1] - origin[1]).atan2(x[0] - origin[0]);
        let (sin, cos) = turn.sin_cos();
        let into_ours = Transform {
            basis: [[cos, sin, 0.0], [-sin, cos, 0.0], [0.0, 0.0, 1.0]],
            origin,
        };
        if own.overlap(&other.moved(&into_ours)) < TOGETHER {
            return None;
        }
        // Moving the origin keeps the axes; a turned grid needs a person.
        let straight = turn.abs() < 1e-9;
        Some(Diagnosis {
            problem: Problem::LocalOrigins {
                reference_origin: origin,
            },
            entities: vec![ours.operation],
            fixes: if straight {
                vec![Fix::Origin { at: origin }]
            } else {
                Vec::new()
            },
            certain: straight,
        })
    }

    fn size_differs(&self, own: &Extent, other: &Extent) -> Option<Diagnosis> {
        let (a, b) = (own.size(), other.size());
        if a < 1e-6 || b < 1e-6 {
            return None;
        }
        let ratio = a / b;
        // Disciplines differ in extent by a few times, not by twenty.
        if (1.0 / 20.0..=20.0).contains(&ratio) {
            return None;
        }
        let near = |factor: &f64| (ratio / factor).ln().abs();
        let factor = UNIT_FACTORS
            .iter()
            .flat_map(|factor| [*factor, 1.0 / factor])
            .min_by(|a, b| near(a).total_cmp(&near(b)))
            .filter(|factor| near(factor) < 2f64.ln())?;
        Some(Diagnosis {
            problem: Problem::LengthUnit { ratio, factor },
            entities: Vec::new(),
            fixes: Vec::new(),
            certain: false,
        })
    }

    /// The one turn that puts this model on the reference: a quarter, or the
    /// difference of their true norths.
    fn turn_to(&self, reference: &Self, own: &Extent, other: &Extent) -> Option<f64> {
        let north = self.true_north - reference.true_north;
        let mut turns = vec![90.0, 180.0, -90.0];
        if turns.iter().all(|turn: &f64| (turn - north).abs() > 0.1) && north.abs() > 0.1 {
            turns.extend([north, -north]);
        }
        turns.retain(|degrees| {
            let (sin, cos) = degrees.to_radians().sin_cos();
            let turn = Transform {
                basis: [[cos, sin, 0.0], [-sin, cos, 0.0], [0.0, 0.0, 1.0]],
                origin: [0.0; 3],
            };
            own.moved(&turn).overlap(other) >= TOGETHER
        });
        match turns[..] {
            [only] => Some(only),
            _ => None,
        }
    }

    fn place_differs(&self, reference: &Self) -> Option<Diagnosis> {
        let ((site, stated), (_, place)) = (self.place?, reference.place?);
        let distance = distance(stated, place);
        (distance > ONE_PLACE).then(|| Diagnosis {
            problem: Problem::SitePlace {
                stated,
                reference: place,
                distance,
            },
            entities: vec![site],
            fixes: vec![Fix::SitePlace {
                latitude: place[0],
                longitude: place[1],
            }],
            certain: false,
        })
    }

    fn storeys_shifted(&self, reference: &Self) -> Option<Diagnosis> {
        let (own, other) = (&self.storeys, &reference.storeys);
        if own.len() < 2 || own.len() != other.len() {
            return None;
        }
        let shifts: Vec<f64> = own
            .iter()
            .zip(other)
            .map(|(a, b)| a.height - b.height)
            .collect();
        let by = shifts[0];
        // Finished and structural floors are a hand's breadth apart by design.
        let alike = shifts.iter().all(|shift| (shift - by).abs() < 0.02);
        (alike && by.abs() > 0.5).then(|| Diagnosis {
            problem: Problem::StoreysShifted { by },
            entities: own.iter().map(|storey| storey.entity).collect(),
            fixes: vec![Fix::Move {
                by: [0.0, 0.0, -by],
            }],
            certain: false,
        })
    }
}

fn same_frame(a: &Transform, b: &Transform) -> bool {
    let near = |a: &[f64; 3], b: &[f64; 3], limit: f64| {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < limit)
    };
    near(&a.origin, &b.origin, ONE_ORIGIN)
        && a.basis.iter().zip(&b.basis).all(|(a, b)| near(a, b, 1e-6))
}

/// Metres between two places, on a sphere.
fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    let [lat_a, lon_a] = a.map(f64::to_radians);
    let [lat_b, lon_b] = b.map(f64::to_radians);
    let half = |x: f64| (x / 2.0).sin().powi(2);
    let h = half(lat_b - lat_a) + lat_a.cos() * lat_b.cos() * half(lon_b - lon_a);
    2.0 * 6_371_000.0 * h.sqrt().min(1.0).asin()
}
