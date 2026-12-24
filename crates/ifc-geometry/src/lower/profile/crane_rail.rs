//! The outline of `IfcCraneRailAShapeProfileDef` (IFC2X3, DIN 536 shape A).
//!
//! The IFC2X3 TC1 figure gives the outline as corners joined by straight
//! edges: the head with sides `HeadDepth3` deep sloping in to the web at
//! `HeadDepth2`, and the base rising from `BaseDepth1` at its sides through
//! `BaseDepth3` at `BaseWidth4` to `BaseDepth2` at the web. `Radius` rounds
//! the two top edges of the head. The figure draws the other corners rounded
//! too, but states no parameter for them, so they are sharp here.

use std::f64::consts::{FRAC_PI_2, PI};

use axiolid_core::{Frame2, Interval, Point2, Vec2};
use axiolid_curve::{Circle2, Curve2, Line2};
use axiolid_profile::{Contour, ContourProfile, Profile, ProfileSegment};

use crate::error::{GeometryError, GeometryResult};
use crate::input::profile::{ProfileDescription, ProfileParameters};

/// The contour, anticlockwise from the bottom left corner.
pub(super) fn contour(
    description: &ProfileDescription,
    parameters: &ProfileParameters,
) -> GeometryResult<Profile> {
    let ProfileParameters::CraneRailA {
        overall_height: height,
        base_width,
        radius,
        head_width,
        head_depth_web,
        head_depth_side,
        web_thickness,
        base_width_break,
        base_depth_side,
        base_depth_web,
        base_depth_break,
    } = *parameters
    else {
        unreachable!("called for a crane rail")
    };
    let refuse = |detail: &str| GeometryError::Degenerate {
        entity: description.entity,
        type_name: description.type_name.clone(),
        detail: detail.to_owned(),
    };
    let radius = radius.unwrap_or(0.0);
    let ordered = |values: &[f64]| {
        values[0] > 0.0
            && values.windows(2).all(|w| w[0] <= w[1])
            && values.iter().all(|v| v.is_finite())
    };
    if !ordered(&[web_thickness, base_width_break, base_width])
        || !ordered(&[web_thickness, head_width])
    {
        return Err(refuse(
            "WebThickness, BaseWidth4 and BaseWidth2 must not decrease, nor HeadWidth fall \
             below WebThickness",
        ));
    }
    if !ordered(&[head_depth_side, head_depth_web])
        || !ordered(&[base_depth_side, base_depth_break, base_depth_web])
        || !height.is_finite()
        || head_depth_web + base_depth_web > height
    {
        return Err(refuse(
            "HeadDepth3 and HeadDepth2, and BaseDepth1, BaseDepth3 and BaseDepth2, must not \
             decrease, and head and base must fit in OverallHeight",
        ));
    }
    if !(radius >= 0.0 && radius <= head_width / 2.0 && radius <= head_depth_side) {
        return Err(refuse("Radius does not fit the head"));
    }

    let (top, bottom) = (height / 2.0, -height / 2.0);
    // The right half from the bottom up to the head's side.
    let right = [
        (base_width / 2.0, bottom),
        (base_width / 2.0, bottom + base_depth_side),
        (base_width_break / 2.0, bottom + base_depth_break),
        (web_thickness / 2.0, bottom + base_depth_web),
        (web_thickness / 2.0, top - head_depth_web),
        (head_width / 2.0, top - head_depth_side),
        (head_width / 2.0, top - radius),
    ];
    let mut segments = Vec::new();
    let mut run: Vec<Point2> = vec![Point2::new(-base_width / 2.0, bottom)];
    run.extend(right.iter().map(|&(x, y)| Point2::new(x, y)));
    lines(&mut segments, &run);
    if radius > 0.0 {
        let centre = head_width / 2.0 - radius;
        segments.push(arc(centre, top - radius, radius, 0.0));
        lines(
            &mut segments,
            &[Point2::new(centre, top), Point2::new(-centre, top)],
        );
        segments.push(arc(-centre, top - radius, radius, FRAC_PI_2));
    } else {
        let corner = head_width / 2.0;
        lines(
            &mut segments,
            &[Point2::new(corner, top), Point2::new(-corner, top)],
        );
    }
    let run: Vec<Point2> = right
        .iter()
        .rev()
        .map(|&(x, y)| Point2::new(-x, y))
        .collect();
    lines(&mut segments, &run);
    Ok(Profile::Contour(ContourProfile {
        outer: Contour::new(segments),
        holes: Vec::new(),
    }))
}

/// Straight edges through `run`, without the zero-length ones that equal
/// widths or depths give.
fn lines(segments: &mut Vec<ProfileSegment>, run: &[Point2]) {
    for pair in run.windows(2) {
        let (origin, next) = (pair[0], pair[1]);
        if origin != next {
            segments.push(ProfileSegment {
                curve: Curve2::Line(Line2 {
                    origin,
                    direction: next - origin,
                }),
                domain: Interval::UNIT,
                same_sense: true,
            });
        }
    }
}

/// A quarter turn anticlockwise from `start` about `(x, y)`.
fn arc(x: f64, y: f64, radius: f64, start: f64) -> ProfileSegment {
    let end = if start == 0.0 { FRAC_PI_2 } else { PI };
    ProfileSegment {
        curve: Curve2::Circle(Circle2 {
            frame: Frame2 {
                origin: Point2::new(x, y),
                x: Vec2::X,
                y: Vec2::Y,
            },
            radius,
        }),
        domain: Interval::new(start, end),
        same_sense: true,
    }
}
