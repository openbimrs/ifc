//! Railings.

use ifc_model::{EntityId, Model};

use super::shape::{Shaper, Solid};
use super::{GenerateError, Generated};

/// A round handrail on round posts. Lengths in metres.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct RailingDraft {
    /// The `IfcRailing`.
    pub railing: EntityId,
    /// The line it stands on, in its own placement. It may climb, as along a
    /// stair.
    pub path: Vec<[f64; 3]>,
    /// From the path to the top of the rail.
    pub height: f64,
    /// The diameter of the rail.
    pub rail: f64,
    /// The diameter of the posts; `None` for a rail without any.
    pub posts: Option<f64>,
    /// The widest gap between two posts. There is one at each corner.
    pub spacing: f64,
    /// Heights of further rails between the path and the top one, to their
    /// middle.
    pub rails_between: Vec<f64>,
    /// The contexts of `Body` and `Axis`;
    /// [`default_contexts`](super::default_contexts) when `None`.
    pub contexts: Option<(EntityId, EntityId)>,
}

impl RailingDraft {
    /// A railing 1 m high, its rail 50 mm and its posts 40 mm thick, a post
    /// every 1.2 m at least.
    #[must_use]
    pub const fn new(railing: EntityId, path: Vec<[f64; 3]>) -> Self {
        Self {
            railing,
            path,
            height: 1.0,
            rail: 0.05,
            posts: Some(0.04),
            spacing: 1.2,
            rails_between: Vec::new(),
            contexts: None,
        }
    }
}

/// Give a railing its `Body`: bars of round section, one for each rail and
/// post.
///
/// # Errors
///
/// [`GenerateError`]; the model is then unchanged.
pub fn railing(
    model: &mut Model,
    draft: &RailingDraft,
    seed: u128,
) -> Result<Generated, GenerateError> {
    let mut shaper = Shaper::new(model, draft.railing, &["IfcRailing"], draft.contexts)?;
    let radius = shaper.length(draft.rail, "its rail has no thickness")? / 2.0;
    let height = shaper.length(draft.height, "its height is not positive")?;
    let spacing = shaper.length(draft.spacing, "its posts have no spacing")?;
    let metre = shaper.metre;
    let path: Vec<[f64; 3]> = draft.path.iter().map(|p| p.map(|v| v * metre)).collect();
    let runs = path.windows(2).map(|pair| distance(pair[0], pair[1]));
    if path.len() < 2 || runs.clone().any(|run| !(run.is_finite() && run > 0.0)) {
        return shaper.invalid("its path has a leg without a length");
    }
    let middle = height - radius;
    if middle <= 0.0 {
        return shaper.invalid("its rail is thicker than it is high");
    }
    let raised =
        |by: f64| -> Vec<[f64; 3]> { path.iter().map(|[x, y, z]| [*x, *y, z + by]).collect() };
    let mut solids = vec![Solid::Bar {
        path: raised(middle),
        radius,
    }];
    for between in &draft.rails_between {
        let between = shaper.length(*between, "a rail between is not above the path")?;
        if between >= middle {
            return shaper.invalid("a rail between is above the top one");
        }
        solids.push(Solid::Bar {
            path: raised(between),
            radius,
        });
    }
    if let Some(posts) = draft.posts {
        let radius = shaper.length(posts, "its posts have no thickness")? / 2.0;
        for foot in feet(&path, spacing) {
            let [x, y, z] = foot;
            solids.push(Solid::Bar {
                path: vec![foot, [x, y, z + middle]],
                radius,
            });
        }
    }
    shaper.body(&solids);
    shaper.finish().apply(model, seed)
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b) * (a - b))
        .sum::<f64>()
        .sqrt()
}

/// A post at every corner, and evenly between them.
fn feet(path: &[[f64; 3]], spacing: f64) -> Vec<[f64; 3]> {
    let mut feet = vec![path[0]];
    for pair in path.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        // A gap that is the spacing up to rounding needs no more.
        let gaps = (distance(a, b) / spacing - 1e-9).ceil().max(1.0);
        let mut step = 1.0;
        while step <= gaps {
            let part = step / gaps;
            feet.push([0, 1, 2].map(|axis| a[axis] + (b[axis] - a[axis]) * part));
            step += 1.0;
        }
    }
    // A path that closes has one post where it does.
    if feet.len() > 1 && distance(feet[0], feet[feet.len() - 1]) < spacing * 1e-9 {
        feet.pop();
    }
    feet
}

#[cfg(test)]
mod tests {
    use super::feet;

    #[test]
    fn posts_stand_at_corners_and_evenly_between() {
        let path = [[0.0, 0.0, 0.0], [3.0, 0.0, 0.0], [3.0, 1.0, 0.5]];
        let found = feet(&path, 1.5);
        assert_eq!(found.len(), 4);
        assert_eq!(found[1], [1.5, 0.0, 0.0]);
        assert_eq!(found[3], path[2]);
        let square = [
            [0.0; 3],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0; 3],
        ];
        assert_eq!(feet(&square, 2.0).len(), 4);
    }
}
