//! Layouts and geometry as one checked batch.

use std::f64::consts::{PI, TAU};

use ifc_alignment::AlignmentUnits;
use ifc_geometry::units;
use ifc_model::{EntityId, Model, Value};
use ifc_schema::Schema;

use super::geometry::{plan_pieces, profile_piece, Parent, Piece};
use super::layout::{Layouts, PlanRow, ProfileRow};
use super::read::{is, refs, representations, value, Existing, Segments};
use super::{view, AlignmentDesignError, AlignmentMade};
use crate::shape_contexts::default_contexts;
use crate::{
    apply_authoring, authoring_handle, AuthorOp, NamedValues, RelateOptions, RemoveProductOptions,
};

pub(super) struct Writer<'m> {
    pub(super) model: &'m Model,
    schema: &'static Schema,
    pub(super) units: AlignmentUnits,
    /// A radian in the model's unit.
    radian: f64,
    context: EntityId,
    history: Option<EntityId>,
    ops: Vec<AuthorOp>,
    /// The placement of the alignment.
    placement: Option<EntityId>,
    /// A placement at the origin all parent curves share, and a line.
    origin: Option<EntityId>,
    line: Option<EntityId>,
    /// A representation that holds the curve segments replaced, so that they
    /// go with it at the end.
    replaced: Option<EntityId>,
}

impl<'m> Writer<'m> {
    pub(super) fn new(model: &'m Model) -> Result<Self, AlignmentDesignError> {
        view(model)?;
        let units = units::resolve(model).map_err(AlignmentDesignError::Units)?;
        let angle = units
            .angle_to_radians
            .ok_or(AlignmentDesignError::Missing {
                what: "unit for plane angles",
            })?;
        let (_, context) = default_contexts(model).ok_or(AlignmentDesignError::Missing {
            what: "representation context for an axis",
        })?;
        Ok(Self {
            model,
            schema: ifc_schema::ifc4x3(),
            units: AlignmentUnits {
                length_to_metres: units.length_to_metres,
                angle_to_radians: units.angle_to_radians,
            },
            radian: 1.0 / angle,
            context,
            history: None,
            ops: Vec::new(),
            placement: None,
            origin: None,
            line: None,
            replaced: None,
        })
    }

    fn push(&mut self, op: AuthorOp) -> EntityId {
        self.ops.push(op);
        authoring_handle(self.ops.len() - 1)
    }

    fn create(&mut self, class: &str, attributes: Vec<(&str, Value)>) -> EntityId {
        self.push(AuthorOp::Create {
            type_name: class.to_owned(),
            attributes: named(attributes),
        })
    }

    /// The same with the owner history of the alignment.
    fn object(&mut self, class: &str, mut attributes: Vec<(&str, Value)>) -> EntityId {
        if let Some(history) = self.history {
            attributes.push(("OwnerHistory", Value::Ref(history)));
        }
        self.create(class, attributes)
    }

    /// Metres in the model's unit.
    fn length(&self, metres: f64) -> Value {
        // `+ 0.0` writes no negative zero.
        Value::Real(metres / self.units.length_to_metres + 0.0)
    }

    fn point(&mut self, [x, y]: [f64; 2]) -> EntityId {
        let list = Value::List(vec![self.length(x), self.length(y)]);
        self.create("IfcCartesianPoint", vec![("Coordinates", list)])
    }

    fn direction(&mut self, ratios: [f64; 2]) -> EntityId {
        let list = Value::List(ratios.map(|ratio| Value::Real(ratio + 0.0)).to_vec());
        self.create("IfcDirection", vec![("DirectionRatios", list)])
    }

    /// A new `IfcAlignment` under the project.
    pub(super) fn alignment(&mut self, name: &str) -> Result<EntityId, AlignmentDesignError> {
        let Some(&project) = self.model.ids_of_type("IFCPROJECT").first() else {
            return Err(AlignmentDesignError::Missing { what: "project" });
        };
        self.history = refs(self.model, self.schema, project, "OwnerHistory").pop();
        let placement = self.push(AuthorOp::Placement {
            relative_to: None,
            location: [0.0; 3],
            axes: None,
        });
        self.placement = Some(placement);
        let alignment = self.object(
            "IfcAlignment",
            vec![
                ("Name", Value::Text(name.into())),
                ("ObjectPlacement", Value::Ref(placement)),
            ],
        );
        self.push(AuthorOp::Aggregate {
            parent: project,
            parts: vec![alignment],
            owner_history: self.history,
            options: RelateOptions::default(),
        });
        Ok(alignment)
    }

    fn nest(&mut self, parent: EntityId, parts: Vec<EntityId>, into: Option<EntityId>) {
        let owner_history = self.history;
        self.push(AuthorOp::Nest {
            parent,
            parts,
            into,
            owner_history,
            options: RelateOptions::default(),
        });
    }

    /// Write the layouts, into those the alignment has.
    pub(super) fn layouts(
        &mut self,
        alignment: EntityId,
        existing: Option<&Existing>,
        layouts: &Layouts,
    ) -> Segments {
        if existing.is_some() {
            self.history = refs(self.model, self.schema, alignment, "OwnerHistory").pop();
            self.placement = refs(self.model, self.schema, alignment, "ObjectPlacement").pop();
        }
        let mut new = Vec::new();
        let horizontal = existing.map(|existing| existing.horizontal);
        let horizontal = horizontal.unwrap_or_else(|| {
            let id = self.object("IfcAlignmentHorizontal", Vec::new());
            new.push(id);
            id
        });
        let plan: Vec<EntityId> = layouts.plan.iter().map(|row| self.plan_row(row)).collect();
        self.nest(horizontal, plan.clone(), None);
        let mut profile = Vec::new();
        if !layouts.profile.is_empty() {
            let vertical = existing.and_then(|existing| existing.vertical);
            let vertical = vertical.unwrap_or_else(|| {
                let id = self.object("IfcAlignmentVertical", Vec::new());
                new.push(id);
                id
            });
            let rows = layouts.profile.iter();
            profile = rows.map(|row| self.profile_row(row)).collect();
            self.nest(vertical, profile.clone(), None);
        }
        if !new.is_empty() {
            // Beside the horizontal layout, after it.
            let into = existing.and_then(|existing| {
                let users = self.model.reverse_index().referrers(existing.horizontal);
                let mut nests = users.iter().map(|user| user.from);
                nests.find(|id| {
                    is(self.model, *id, "IFCRELNESTS")
                        && refs(self.model, self.schema, *id, "RelatingObject") == [alignment]
                })
            });
            self.nest(alignment, new, into);
        }
        Segments { plan, profile }
    }

    fn segment(&mut self, parameters: EntityId) -> EntityId {
        let mut attributes = vec![("DesignParameters", Value::Ref(parameters))];
        if let Some(placement) = self.placement {
            attributes.push(("ObjectPlacement", Value::Ref(placement)));
        }
        self.object("IfcAlignmentSegment", attributes)
    }

    fn plan_row(&mut self, row: &PlanRow) -> EntityId {
        let start = self.point(row.start);
        // Within half a turn either way.
        let direction = (row.direction + PI).rem_euclid(TAU) - PI;
        let parameters = vec![
            ("StartPoint", Value::Ref(start)),
            ("StartDirection", Value::Real(direction * self.radian + 0.0)),
            ("StartRadiusOfCurvature", self.length(row.radii[0])),
            ("EndRadiusOfCurvature", self.length(row.radii[1])),
            ("SegmentLength", self.length(row.length)),
            ("PredefinedType", Value::Enum(row.bend.token().into())),
        ];
        let parameters = self.create("IfcAlignmentHorizontalSegment", parameters);
        self.segment(parameters)
    }

    fn profile_row(&mut self, row: &ProfileRow) -> EntityId {
        let mut parameters = vec![
            ("StartDistAlong", self.length(row.start[0])),
            ("HorizontalLength", self.length(row.length)),
            ("StartHeight", self.length(row.start[1])),
            ("StartGradient", Value::Real(row.grades[0] + 0.0)),
            ("EndGradient", Value::Real(row.grades[1] + 0.0)),
            ("PredefinedType", Value::Enum(row.slope.token().into())),
        ];
        if row.radius != 0.0 {
            parameters.push(("RadiusOfCurvature", self.length(row.radius)));
        }
        let parameters = self.create("IfcAlignmentVerticalSegment", parameters);
        self.segment(parameters)
    }

    /// Write the curves, into those the alignment has, and show them.
    pub(super) fn geometry(
        &mut self,
        alignment: EntityId,
        existing: Option<&Existing>,
        layouts: &Layouts,
        segments: &Segments,
    ) -> Result<AlignmentMade, AlignmentDesignError> {
        if existing.is_some() {
            self.placement = refs(self.model, self.schema, alignment, "ObjectPlacement").pop();
        }
        let placement = match self.placement {
            Some(placement) => placement,
            None => {
                let placement = self.push(AuthorOp::Placement {
                    relative_to: None,
                    location: [0.0; 3],
                    axes: None,
                });
                self.edit(alignment, vec![("ObjectPlacement", Value::Ref(placement))]);
                placement
            }
        };
        self.placement = Some(placement);
        let old_curve = existing.and_then(|existing| existing.curve);
        let old_gradient = existing.and_then(|existing| existing.gradient);
        if let (Some(gradient), true) = (old_gradient, layouts.profile.is_empty()) {
            let users = self.model.reverse_index().referrers(gradient).iter();
            let mut others =
                users.filter(|user| !is(self.model, user.from, "IFCSHAPEREPRESENTATION"));
            if others.next().is_some() {
                return Err(AlignmentDesignError::Unsupported {
                    entity: gradient,
                    reason: "it has no profile any more and something is placed along it",
                });
            }
        }
        self.hold([old_curve, old_gradient]);

        let rows: Vec<Vec<Piece>> = layouts.plan.iter().map(plan_pieces).collect();
        let bends: Vec<[f64; 2]> = layouts.plan.iter().map(PlanRow::curvature).collect();
        let pieces = self.pieces(&rows, &bends);
        self.show_segments(existing.is_some(), &segments.plan, &pieces);
        let list = Value::List(pieces.into_iter().flatten().map(Value::Ref).collect());
        let plan = self.curve("IfcCompositeCurve", old_curve, vec![("Segments", list)]);

        let mut gradient = None;
        if !layouts.profile.is_empty() {
            let rows: Vec<Vec<Piece>> = layouts
                .profile
                .iter()
                .map(|row| vec![profile_piece(row)])
                .collect();
            let bends: Vec<[f64; 2]> = layouts.profile.iter().map(bend_of).collect();
            let pieces = self.pieces(&rows, &bends);
            self.show_segments(existing.is_some(), &segments.profile, &pieces);
            let list = Value::List(pieces.into_iter().flatten().map(Value::Ref).collect());
            let attributes = vec![("Segments", list), ("BaseCurve", Value::Ref(plan))];
            gradient = Some(self.curve("IfcGradientCurve", old_gradient, attributes));
        }

        let old = match existing {
            Some(_) => representations(self.model, self.schema, alignment, &["Axis", "FootPrint"]),
            None => Vec::new(),
        };
        match gradient {
            Some(gradient) => {
                self.show(alignment, "FootPrint", "Curve2D", vec![plan]);
                self.show(alignment, "Axis", "Curve3D", vec![gradient]);
            }
            None => self.show(alignment, "Axis", "Curve2D", vec![plan]),
        }
        self.hide(alignment, old);
        Ok(AlignmentMade {
            alignment,
            plan,
            gradient,
            without_cant: existing.and_then(|existing| existing.cant),
        })
    }

    fn edit(&mut self, entity: EntityId, attributes: Vec<(&str, Value)>) {
        self.push(AuthorOp::Edit {
            entity,
            attributes: named(attributes),
        });
    }

    fn curve(
        &mut self,
        class: &str,
        old: Option<EntityId>,
        mut attributes: Vec<(&str, Value)>,
    ) -> EntityId {
        if let Some(old) = old {
            if class == "IfcGradientCurve" {
                // The segment of no length says where it ends.
                attributes.push(("EndPoint", Value::Null));
            }
            self.edit(old, attributes);
            return old;
        }
        attributes.push(("SelfIntersect", Value::LogicalUnknown));
        self.create(class, attributes)
    }

    /// Keep the segments of the curves that are changed in a representation of
    /// their own until the end.
    fn hold(&mut self, curves: [Option<EntityId>; 2]) {
        let segments = curves.into_iter().flatten();
        let segments: Vec<EntityId> = segments
            .flat_map(|curve| refs(self.model, self.schema, curve, "Segments"))
            .filter(|id| is(self.model, *id, "IFCCURVESEGMENT"))
            .collect();
        if !segments.is_empty() {
            let representation = self.push(AuthorOp::ShapeRepresentation {
                context: self.context,
                items: segments,
                identifier: Some("Axis".to_owned()),
                representation_type: Some("Segment".to_owned()),
            });
            self.replaced = Some(representation);
        }
    }

    fn show(&mut self, product: EntityId, identifier: &str, kind: &str, items: Vec<EntityId>) {
        let representation = self.push(AuthorOp::ShapeRepresentation {
            context: self.context,
            items,
            identifier: Some(identifier.to_owned()),
            representation_type: Some(kind.to_owned()),
        });
        self.push(AuthorOp::AssignRepresentation {
            representation,
            to: product,
        });
    }

    fn hide(&mut self, product: EntityId, old: Vec<EntityId>) {
        for representation in old {
            self.push(AuthorOp::UnassignRepresentation {
                representation,
                from: product,
            });
            self.push(AuthorOp::RemoveRepresentation { representation });
        }
    }

    /// Show each segment of a layout by its own pieces.
    fn show_segments(&mut self, exists: bool, segments: &[EntityId], pieces: &[Vec<EntityId>]) {
        for (segment, pieces) in segments.iter().zip(pieces) {
            // New ones have nothing to replace, and no place of their own
            // would leave their shape without one.
            let known = exists && self.model.get(*segment).is_some();
            let old = if known {
                if value(self.model, self.schema, *segment, "ObjectPlacement")
                    .is_none_or(|value| *value == Value::Null)
                {
                    if let Some(placement) = self.placement {
                        self.edit(*segment, vec![("ObjectPlacement", Value::Ref(placement))]);
                    }
                }
                representations(self.model, self.schema, *segment, &["Axis"])
            } else {
                Vec::new()
            };
            self.show(*segment, "Axis", "Segment", pieces.clone());
            self.hide(*segment, old);
        }
    }

    /// An `IfcCurveSegment` for each piece of each row.
    fn pieces(&mut self, rows: &[Vec<Piece>], bends: &[[f64; 2]]) -> Vec<Vec<EntityId>> {
        let all: Vec<(usize, &Piece)> = rows
            .iter()
            .enumerate()
            .flat_map(|(row, pieces)| pieces.iter().map(move |piece| (row, piece)))
            .collect();
        let mut made: Vec<Vec<EntityId>> = vec![Vec::new(); rows.len()];
        for (index, (row, piece)) in all.iter().enumerate() {
            let transition = match all.get(index + 1) {
                None => "DISCONTINUOUS",
                // The halves of one curve.
                Some((next, _)) if next == row => "CONTSAMEGRADIENTSAMECURVATURE",
                Some((next, after)) => {
                    let kink = turn_at_end(piece, after);
                    let bend = (bends[*row][1] - bends[*next][0]).abs();
                    let ends = *next + 1 == rows.len();
                    match (kink < 1e-6, bend < 1e-9 && !ends) {
                        (true, true) => "CONTSAMEGRADIENTSAMECURVATURE",
                        (true, false) => "CONTSAMEGRADIENT",
                        (false, _) => "CONTINUOUS",
                    }
                }
            };
            let id = self.piece(piece, transition);
            made[*row].push(id);
        }
        made
    }

    fn piece(&mut self, piece: &Piece, transition: &str) -> EntityId {
        let at = self.point(piece.at);
        let along = self.direction(piece.along);
        let placement = vec![
            ("Location", Value::Ref(at)),
            ("RefDirection", Value::Ref(along)),
        ];
        let placement = self.create("IfcAxis2Placement2D", placement);
        let parent = self.parent(&piece.parent);
        let measure = |value| Value::Typed {
            type_name: "IFCLENGTHMEASURE".into(),
            value: Box::new(value),
        };
        let attributes = vec![
            ("Transition", Value::Enum(transition.into())),
            ("Placement", Value::Ref(placement)),
            ("SegmentStart", measure(self.length(piece.start))),
            ("SegmentLength", measure(self.length(piece.length))),
            ("ParentCurve", Value::Ref(parent)),
        ];
        self.create("IfcCurveSegment", attributes)
    }

    fn origin(&mut self) -> EntityId {
        if let Some(origin) = self.origin {
            return origin;
        }
        let point = self.point([0.0; 2]);
        let origin = self.create("IfcAxis2Placement2D", vec![("Location", Value::Ref(point))]);
        self.origin = Some(origin);
        origin
    }

    fn parent(&mut self, parent: &Parent) -> EntityId {
        if let (Parent::Line, Some(line)) = (parent, self.line) {
            return line;
        }
        match parent {
            Parent::Line => {
                let point = self.point([0.0; 2]);
                let along = self.direction([1.0, 0.0]);
                let vector = vec![
                    ("Orientation", Value::Ref(along)),
                    ("Magnitude", Value::Real(1.0)),
                ];
                let vector = self.create("IfcVector", vector);
                let line = vec![("Pnt", Value::Ref(point)), ("Dir", Value::Ref(vector))];
                let line = self.create("IfcLine", line);
                self.line = Some(line);
                line
            }
            Parent::Circle { radius } => {
                let position = self.origin();
                let radius = self.length(*radius);
                let circle = vec![("Position", Value::Ref(position)), ("Radius", radius)];
                self.create("IfcCircle", circle)
            }
            Parent::Spiral(class, terms) => {
                let position = self.origin();
                let mut attributes = vec![("Position", Value::Ref(position))];
                for (name, term) in terms {
                    attributes.push((*name, self.length(*term)));
                }
                self.create(class, attributes)
            }
            Parent::Polynomial(coefficients) => {
                let position = self.origin();
                // Both axes count in the model's unit.
                let unit = self.units.length_to_metres;
                let y = coefficients.iter().zip(-1..);
                let y = y.map(|(value, power)| Value::Real(value * unit.powi(power) + 0.0));
                let x = [0.0, 1.0].map(Value::Real).to_vec();
                self.create(
                    "IfcPolynomialCurve",
                    vec![
                        ("Position", Value::Ref(position)),
                        ("CoefficientsX", Value::List(x)),
                        ("CoefficientsY", Value::List(y.collect())),
                    ],
                )
            }
        }
    }

    /// Remove the segments that were replaced with their parameters, and a
    /// profile given up.
    pub(super) fn discard(&mut self, existing: &Existing) {
        let nested = || existing.plan.iter().chain(&existing.profile);
        let mut products: Vec<EntityId> = nested().map(|nested| nested.segment).collect();
        let has_profile = self.ops.iter().any(
            |op| matches!(op, AuthorOp::Nest { parent, .. } if Some(*parent) == existing.vertical),
        );
        if !has_profile {
            products.extend(existing.vertical);
        }
        self.push(AuthorOp::RemoveProducts {
            products,
            options: RemoveProductOptions::default(),
        });
    }

    pub(super) fn finish(mut self, made: AlignmentMade) -> Batch {
        if let Some(representation) = self.replaced {
            self.push(AuthorOp::RemoveRepresentation { representation });
        }
        Batch {
            ops: self.ops,
            schema: self.schema,
            made,
        }
    }
}

fn named(attributes: Vec<(&str, Value)>) -> NamedValues {
    let owned = |(name, value): (&str, Value)| (name.to_owned(), value);
    attributes.into_iter().map(owned).collect()
}

/// The curvature of a segment of the profile at its start and end.
fn bend_of(row: &ProfileRow) -> [f64; 2] {
    if row.radius == 0.0 {
        [0.0; 2]
    } else {
        [1.0 / row.radius; 2]
    }
}

/// The angle between the end of a piece and the start of the next.
fn turn_at_end(piece: &Piece, next: &Piece) -> f64 {
    let turn = match &piece.parent {
        Parent::Line => 0.0,
        Parent::Circle { radius } => piece.length / radius,
        Parent::Polynomial(coefficients) => {
            // At the place the next one starts, which is on it.
            let run = {
                let [dx, dy] = [0, 1].map(|axis| next.at[axis] - piece.at[axis]);
                // A parabola of the profile has the axes of the plane, a cubic
                // of the plan those of its own start.
                if coefficients.len() == 3 {
                    dx
                } else {
                    dx * piece.along[0] + dy * piece.along[1]
                }
            };
            let slope = |at: f64| {
                let powers = coefficients.iter().zip(0..).skip(1);
                let terms = powers.map(|(c, n)| f64::from(n) * c * at.powi(n - 1));
                terms.sum::<f64>()
            };
            slope(run).atan() - slope(0.0).atan()
        }
        // Whoever wrote the layout has joined it; the seams of a spiral are
        // the point of it.
        Parent::Spiral(..) => return 0.0,
    };
    let own = piece.along[1].atan2(piece.along[0]) + turn;
    let after = next.along[1].atan2(next.along[0]);
    ((after - own + PI).rem_euclid(TAU) - PI).abs()
}

/// A batch that no longer borrows the model.
pub(super) struct Batch {
    ops: Vec<AuthorOp>,
    schema: &'static Schema,
    made: AlignmentMade,
}

impl Batch {
    pub(super) fn apply(
        self,
        model: &mut Model,
        seed: u128,
    ) -> Result<AlignmentMade, AlignmentDesignError> {
        let outcome = apply_authoring(model, self.schema, &self.ops, seed)?;
        // A handle is the place of the operation that made the entity.
        let made = |id: EntityId| {
            let mut ids = outcome.ids.iter().zip(0..);
            let own = ids.find(|(_, index)| authoring_handle(*index) == id);
            own.and_then(|(made, _)| *made).unwrap_or(id)
        };
        Ok(AlignmentMade {
            alignment: made(self.made.alignment),
            plan: made(self.made.plan),
            gradient: self.made.gradient.map(made),
            without_cant: self.made.without_cant,
        })
    }
}
