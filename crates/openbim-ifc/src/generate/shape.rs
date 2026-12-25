//! What all generators share: reading the element, writing solids.

use ifc_geometry::units;
use ifc_model::{EntityId, Model, Value};
use ifc_schema::{for_version, Schema, SchemaVersion};

use super::{default_contexts, GenerateError, Generated};
use crate::{apply_authoring, authoring_handle, AuthorOp, NamedValues};

/// A solid in the element's coordinates and the model's unit.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Solid {
    /// An outline with holes, extruded.
    Prism {
        outline: Vec<[f64; 2]>,
        holes: Vec<Vec<[f64; 2]>>,
        frame: Frame,
        depth: f64,
    },
    /// A profile of the model, extruded.
    Profile {
        profile: EntityId,
        frame: Frame,
        depth: f64,
    },
    /// A round bar along a path.
    Bar { path: Vec<[f64; 3]>, radius: f64 },
}

/// How an outline lies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Frame {
    /// Its axes are x and y, and it grows along z from this height.
    Flat(f64),
    /// Its axes are x and z, and it grows along y from this depth.
    Upright(f64),
}

pub(super) fn rectangle([x0, x1]: [f64; 2], [y0, y1]: [f64; 2]) -> Vec<[f64; 2]> {
    vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
}

/// The element to give a shape, and the batch that does it.
pub(super) struct Shaper<'m> {
    pub(super) model: &'m Model,
    pub(super) schema: &'static Schema,
    version: SchemaVersion,
    pub(super) entity: EntityId,
    /// A metre in the model's unit.
    pub(super) metre: f64,
    contexts: (EntityId, EntityId),
    pub(super) ops: Vec<AuthorOp>,
    done: Handles,
}

/// The positions of the operations that make what is reported.
#[derive(Debug, Default)]
struct Handles {
    body: Option<usize>,
    axis: Option<usize>,
    usage: Option<usize>,
    replaced: Vec<EntityId>,
}

impl<'m> Shaper<'m> {
    /// `entity` has to be one of the `classes`.
    pub(super) fn new(
        model: &'m Model,
        entity: EntityId,
        classes: &[&'static str],
        contexts: Option<(EntityId, EntityId)>,
    ) -> Result<Self, GenerateError> {
        let token = model.header().schema_token().unwrap_or_default();
        let refused = || GenerateError::Schema {
            token: token.to_owned(),
        };
        let version = SchemaVersion::from_header_token(token).ok_or_else(refused)?;
        let schema = for_version(version).map_err(|_| refused())?;
        let units = units::resolve(model).map_err(GenerateError::Units)?;
        let contexts = contexts
            .or_else(|| default_contexts(model))
            .ok_or(GenerateError::NoContext)?;
        let shaper = Self {
            model,
            schema,
            version,
            entity,
            metre: 1.0 / units.length_to_metres,
            contexts,
            ops: Vec::new(),
            done: Handles::default(),
        };
        if classes.iter().any(|class| shaper.is_a(entity, class)) {
            Ok(shaper)
        } else {
            Err(GenerateError::NotA {
                entity,
                expected: classes[0],
            })
        }
    }

    pub(super) fn is_a(&self, id: EntityId, class: &str) -> bool {
        self.model
            .get(id)
            .is_some_and(|entity| self.schema.accepts_type(class, &entity.type_name))
    }

    pub(super) fn value(&self, id: EntityId, attribute: &str) -> Option<&'m Value> {
        let entity = self.model.get(id)?;
        let names = self.schema.attribute_names(&entity.type_name);
        let slot = names.iter().position(|name| *name == attribute)?;
        let value = entity.attributes.get(slot)?;
        (*value != Value::Null).then_some(value)
    }

    pub(super) fn number(&self, id: EntityId, attribute: &str) -> Option<f64> {
        self.value(id, attribute)?.unwrap_typed().as_f64()
    }

    pub(super) fn token(&self, id: EntityId, attribute: &str) -> Option<&'m str> {
        match self.value(id, attribute)? {
            Value::Enum(token) => Some(token),
            _ => None,
        }
    }

    pub(super) fn refs(&self, id: EntityId, attribute: &str) -> Vec<EntityId> {
        let mut found = Vec::new();
        if let Some(value) = self.value(id, attribute) {
            value.for_each_ref(&mut |id| found.push(id));
        }
        found
    }

    /// The relationships of `class` that name the element in `attribute`.
    pub(super) fn relations(&self, class: &str, attribute: &str) -> Vec<EntityId> {
        let mut found: Vec<EntityId> = Vec::new();
        for user in self.model.reverse_index().referrers(self.entity) {
            let named = self.is_a(user.from, class)
                && self.refs(user.from, attribute).contains(&self.entity);
            if named && !found.contains(&user.from) {
                found.push(user.from);
            }
        }
        found
    }

    pub(super) fn invalid<T>(&self, reason: &'static str) -> Result<T, GenerateError> {
        Err(GenerateError::Invalid {
            entity: self.entity,
            reason,
        })
    }

    /// A length of a draft in the model's unit, refused unless positive.
    pub(super) fn length(&self, metres: f64, reason: &'static str) -> Result<f64, GenerateError> {
        if metres.is_finite() && metres > 0.0 {
            Ok(metres * self.metre)
        } else {
            self.invalid(reason)
        }
    }

    /// The sum of the layers of an `IfcMaterialLayerSet`.
    pub(super) fn thickness(&self, layer_set: EntityId) -> Result<f64, GenerateError> {
        if !self.is_a(layer_set, "IfcMaterialLayerSet") {
            return Err(GenerateError::NotA {
                entity: layer_set,
                expected: "IfcMaterialLayerSet",
            });
        }
        let mut sum = 0.0;
        for layer in self.refs(layer_set, "MaterialLayers") {
            let own = self.number(layer, "LayerThickness");
            sum += own.ok_or(GenerateError::Missing {
                entity: layer,
                what: "LayerThickness",
            })?;
        }
        if sum > 0.0 {
            Ok(sum)
        } else {
            Err(GenerateError::Invalid {
                entity: layer_set,
                reason: "its layers have no thickness",
            })
        }
    }

    pub(super) fn push(&mut self, op: AuthorOp) -> EntityId {
        self.ops.push(op);
        authoring_handle(self.ops.len() - 1)
    }

    pub(super) fn create(&mut self, class: &str, attributes: &[(&str, Value)]) -> EntityId {
        let attributes: NamedValues = attributes
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect();
        self.push(AuthorOp::Create {
            type_name: class.to_owned(),
            attributes,
        })
    }

    fn vector(&mut self, class: &str, attribute: &str, numbers: &[f64]) -> Value {
        // `+ 0.0` writes no negative zero.
        let numbers = numbers.iter().map(|value| Value::Real(value + 0.0));
        let list = Value::List(numbers.collect());
        Value::Ref(self.create(class, &[(attribute, list)]))
    }

    pub(super) fn polyline<const N: usize>(&mut self, points: &[[f64; N]], closed: bool) -> Value {
        let mut refs: Vec<Value> = points
            .iter()
            .map(|point| self.vector("IfcCartesianPoint", "Coordinates", point))
            .collect();
        if closed {
            refs.extend(refs.first().cloned());
        }
        Value::Ref(self.create("IfcPolyline", &[("Points", Value::List(refs))]))
    }

    fn solid(&mut self, solid: &Solid) -> EntityId {
        match solid {
            Solid::Prism {
                outline,
                holes,
                frame,
                depth,
            } => {
                let mut attributes = vec![
                    ("ProfileType", Value::Enum("AREA".into())),
                    ("OuterCurve", self.polyline(outline, true)),
                ];
                let mut class = "IfcArbitraryClosedProfileDef";
                if !holes.is_empty() {
                    class = "IfcArbitraryProfileDefWithVoids";
                    let inner = holes.iter().map(|hole| self.polyline(hole, true));
                    attributes.push(("InnerCurves", Value::List(inner.collect())));
                }
                let profile = self.create(class, &attributes);
                self.extrude(profile, *frame, *depth)
            }
            Solid::Profile {
                profile,
                frame,
                depth,
            } => self.extrude(*profile, *frame, *depth),
            Solid::Bar { path, radius } => {
                let directrix = self.polyline(path, false);
                let mut attributes =
                    vec![("Directrix", directrix), ("Radius", Value::Real(*radius))];
                if self.version == SchemaVersion::Ifc2x3 {
                    // Not optional there: the whole path, a unit for each leg.
                    let end = (path.len() - 1) as f64;
                    attributes.push(("StartParam", Value::Real(0.0)));
                    attributes.push(("EndParam", Value::Real(end)));
                }
                self.create("IfcSweptDiskSolid", &attributes)
            }
        }
    }

    fn extrude(&mut self, profile: EntityId, frame: Frame, depth: f64) -> EntityId {
        let position = match frame {
            Frame::Flat(height) => {
                let location = self.vector("IfcCartesianPoint", "Coordinates", &[0.0, 0.0, height]);
                self.create("IfcAxis2Placement3D", &[("Location", location)])
            }
            Frame::Upright(from) => {
                // x and z of the element are x and y here, so this z runs
                // against the element's y: start at the far side.
                let far = [0.0, from + depth, 0.0];
                let location = self.vector("IfcCartesianPoint", "Coordinates", &far);
                let axis = self.vector("IfcDirection", "DirectionRatios", &[0.0, -1.0, 0.0]);
                let x = self.vector("IfcDirection", "DirectionRatios", &[1.0, 0.0, 0.0]);
                self.create(
                    "IfcAxis2Placement3D",
                    &[("Location", location), ("Axis", axis), ("RefDirection", x)],
                )
            }
        };
        let up = self.vector("IfcDirection", "DirectionRatios", &[0.0, 0.0, 1.0]);
        self.create(
            "IfcExtrudedAreaSolid",
            &[
                ("SweptArea", Value::Ref(profile)),
                ("Position", Value::Ref(position)),
                ("ExtrudedDirection", up),
                ("Depth", Value::Real(depth)),
            ],
        )
    }

    pub(super) fn body(&mut self, solids: &[Solid]) {
        let items = solids.iter().map(|solid| self.solid(solid)).collect();
        let index = self.represent("Body", self.contexts.0, items);
        self.done.body = Some(index);
    }

    pub(super) fn axis(&mut self, from: [f64; 2], to: [f64; 2]) {
        let Value::Ref(line) = self.polyline(&[from, to], false) else {
            return;
        };
        let index = self.represent("Axis", self.contexts.1, vec![line]);
        self.done.axis = Some(index);
    }

    /// Assign a new representation and take off those it replaces.
    fn represent(&mut self, identifier: &str, context: EntityId, items: Vec<EntityId>) -> usize {
        let representation = self.push(AuthorOp::ShapeRepresentation {
            context,
            items,
            identifier: Some(identifier.to_owned()),
            representation_type: None,
        });
        let index = self.ops.len() - 1;
        self.push(AuthorOp::AssignRepresentation {
            representation,
            to: self.entity,
        });
        for old in self.representations(identifier) {
            self.push(AuthorOp::UnassignRepresentation {
                representation: old,
                from: self.entity,
            });
            self.push(AuthorOp::RemoveRepresentation {
                representation: old,
            });
            self.done.replaced.push(old);
        }
        index
    }

    /// The representations the element or type has under a name.
    fn representations(&self, identifier: &str) -> Vec<EntityId> {
        let shapes = self.refs(self.entity, "Representation");
        let own = shapes
            .iter()
            .flat_map(|shape| self.refs(*shape, "Representations"));
        let maps = self.refs(self.entity, "RepresentationMaps");
        let mapped = maps
            .iter()
            .flat_map(|map| self.refs(*map, "MappedRepresentation"));
        own.chain(mapped)
            .filter(|id| {
                let name = self.value(*id, "RepresentationIdentifier");
                name.and_then(Value::as_text) == Some(identifier)
            })
            .collect()
    }

    /// Use `layer_set` along an axis, in place of any other layer set usage.
    pub(super) fn use_layers(&mut self, layer_set: EntityId, axis: &str, along: bool, offset: f64) {
        let sense = if along { "POSITIVE" } else { "NEGATIVE" };
        let usage = self.create(
            "IfcMaterialLayerSetUsage",
            &[
                ("ForLayerSet", Value::Ref(layer_set)),
                ("LayerSetDirection", Value::Enum(axis.into())),
                ("DirectionSense", Value::Enum(sense.into())),
                ("OffsetFromReferenceLine", Value::Real(offset + 0.0)),
            ],
        );
        self.done.usage = Some(self.ops.len() - 1);
        for relation in self.relations("IfcRelAssociatesMaterial", "RelatedObjects") {
            let others: Vec<Value> = self
                .refs(relation, "RelatedObjects")
                .into_iter()
                .filter(|id| *id != self.entity)
                .map(Value::Ref)
                .collect();
            self.push(if others.is_empty() {
                AuthorOp::RemoveRelationship {
                    relationship: relation,
                }
            } else {
                AuthorOp::Edit {
                    entity: relation,
                    attributes: vec![("RelatedObjects".to_owned(), Value::List(others))],
                }
            });
        }
        let mut attributes = vec![
            ("RelatedObjects", Value::List(vec![Value::Ref(self.entity)])),
            ("RelatingMaterial", Value::Ref(usage)),
        ];
        // Made by whoever made the element; IFC2X3 requires it.
        if let Some(history) = self.value(self.entity, "OwnerHistory") {
            attributes.push(("OwnerHistory", history.clone()));
        }
        self.create("IfcRelAssociatesMaterial", &attributes);
    }

    /// The batch, its schema and what to report of it.
    pub(super) fn finish(self) -> Batch {
        Batch {
            ops: self.ops,
            schema: self.schema,
            done: self.done,
        }
    }
}

/// A batch that no longer borrows the model.
pub(super) struct Batch {
    ops: Vec<AuthorOp>,
    schema: &'static Schema,
    done: Handles,
}

impl Batch {
    pub(super) fn apply(self, model: &mut Model, seed: u128) -> Result<Generated, GenerateError> {
        let outcome = apply_authoring(model, self.schema, &self.ops, seed)?;
        let made = |index: Option<usize>| outcome.ids.get(index?).copied().flatten();
        Ok(Generated {
            body: made(self.done.body),
            axis: made(self.done.axis),
            usage: made(self.done.usage),
            replaced: self.done.replaced,
        })
    }
}
