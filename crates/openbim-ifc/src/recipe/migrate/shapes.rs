//! Constructs the target states another way.

use ifc_model::{Entity, EntityId, Value};

use super::{names, spelled, Migration, MigrationLoss};

fn ids(value: Option<&Value>) -> Vec<EntityId> {
    let mut found = Vec::new();
    if let Some(value) = value {
        value.for_each_ref(&mut |id| found.push(id));
    }
    found
}

fn list(value: Option<&Value>) -> &[Value] {
    match value {
        Some(Value::List(items)) => items,
        _ => &[],
    }
}

/// Indices counted from 1, as indices from 0.
fn indices(value: &Value) -> Vec<usize> {
    list(Some(value))
        .iter()
        .filter_map(|index| match index.unwrap_typed() {
            Value::Integer(index) => usize::try_from(*index - 1).ok(),
            _ => None,
        })
        .collect()
}

impl Migration<'_> {
    /// Rebuild a tessellation, an indexed polyline or a linear placement;
    /// whether `entity` was one.
    pub(super) fn rebuilt_shape(&mut self, id: EntityId, entity: &Entity) -> bool {
        let made = match &*entity.type_name {
            "IFCTRIANGULATEDFACESET" | "IFCTRIANGULATEDIRREGULARNETWORK" => {
                let faces = list(entity.attributes.get(3))
                    .iter()
                    .map(|face| vec![indices(face)]);
                self.faceted(entity, 0, 2, faces.collect())
            }
            "IFCPOLYGONALFACESET" => {
                let faces = ids(entity.attributes.get(2))
                    .into_iter()
                    .filter_map(|face| {
                        let face = self.source.get(face)?;
                        let mut rings = vec![indices(face.attributes.first()?)];
                        rings.extend(list(face.attributes.get(1)).iter().map(indices));
                        Some(rings)
                    });
                let faces = faces.collect();
                self.faceted(entity, 0, 1, faces)
            }
            "IFCINDEXEDPOLYCURVE" => self.polyline(entity),
            "IFCLINEARPLACEMENT" => entity
                .attributes
                .get(2)
                .and_then(Value::as_ref_id)
                .map(|at| {
                    let to = entity.attributes.first().cloned().unwrap_or(Value::Null);
                    Entity::new("IFCLOCALPLACEMENT", vec![to, Value::Ref(at)])
                }),
            _ => return false,
        };
        match made {
            Some(made) => {
                let to = spelled(self.into, &made.type_name);
                self.out.insert(id, made);
                self.find(id, MigrationLoss::Retyped { to });
            }
            None => {
                let reason = "the target has nothing like it".to_owned();
                self.find(id, MigrationLoss::Dropped { reason });
            }
        }
        true
    }

    /// Ports nested in their element, each by the relationship IFC2X3 has for
    /// that; whether `entity` nests ports only.
    pub(super) fn nested_ports(&mut self, entity: &Entity) -> bool {
        let is = |id: &EntityId, class| {
            self.source
                .get(*id)
                .is_some_and(|entity| self.from.is_a(&entity.type_name, class))
        };
        let (whole, parts) = (ids(entity.attributes.get(4)), ids(entity.attributes.get(5)));
        let [element] = whole[..] else {
            return false;
        };
        if !is(&element, "IfcElement") || !parts.iter().all(|part| is(part, "IfcPort")) {
            return false;
        }
        let own = entity.text(0).unwrap_or_default().to_owned();
        for part in parts {
            let guid = crate::name_based_guid(&["ifc-recipe-port", &own, &part.0.to_string()]);
            let owner = match entity.attributes.get(1) {
                Some(owner @ Value::Ref(_)) => owner.clone(),
                _ => Value::Ref(self.owner_history()),
            };
            let guid = Value::Text(guid.to_string().as_str().into());
            let ends = [Value::Ref(part), Value::Ref(element)];
            let mut attributes = vec![guid, owner, Value::Null, Value::Null];
            attributes.extend(ends);
            self.create("IfcRelConnectsPortToElement", attributes);
        }
        true
    }

    /// The coordinates of a point list.
    fn points(&self, of: &Entity, slot: usize) -> Option<Vec<Vec<Value>>> {
        let points = self.source.get(of.attributes.get(slot)?.as_ref_id()?)?;
        Some(
            list(points.attributes.first())
                .iter()
                .map(|point| list(Some(point)).to_vec())
                .collect(),
        )
    }

    /// A face set as a faceted solid when it says it is closed, else as a
    /// surface.
    fn faceted(
        &mut self,
        entity: &Entity,
        coordinates: usize,
        closed: usize,
        faces: Vec<Vec<Vec<usize>>>,
    ) -> Option<Entity> {
        let points = self.points(entity, coordinates)?;
        let mut made: Vec<Option<EntityId>> = vec![None; points.len()];
        let mut face_ids = Vec::with_capacity(faces.len());
        for rings in faces {
            let mut bounds = Vec::new();
            for (place, ring) in rings.into_iter().enumerate() {
                let mut loop_points = Vec::with_capacity(ring.len());
                for index in ring {
                    let point = points.get(index)?.clone();
                    let known = made[index];
                    let point = known.unwrap_or_else(|| {
                        self.create("IfcCartesianPoint", vec![Value::List(point)])
                    });
                    made[index] = Some(point);
                    loop_points.push(Value::Ref(point));
                }
                let ring = self.create("IfcPolyLoop", vec![Value::List(loop_points)]);
                let kind = if place == 0 {
                    "IfcFaceOuterBound"
                } else {
                    "IfcFaceBound"
                };
                let bound = self.create(kind, vec![Value::Ref(ring), Value::Bool(true)]);
                bounds.push(Value::Ref(bound));
            }
            face_ids.push(Value::Ref(
                self.create("IfcFace", vec![Value::List(bounds)]),
            ));
        }
        if face_ids.is_empty() {
            return None;
        }
        let is_closed = entity.attributes.get(closed) == Some(&Value::Bool(true));
        let faces = vec![Value::List(face_ids)];
        Some(if is_closed {
            let shell = self.create("IfcClosedShell", faces);
            Entity::new("IFCFACETEDBREP", vec![Value::Ref(shell)])
        } else {
            let shell = Value::Ref(self.create("IfcOpenShell", faces));
            Entity::new("IFCSHELLBASEDSURFACEMODEL", vec![Value::List(vec![shell])])
        })
    }

    /// An indexed curve of straight lines. One with arcs has no exact equal
    /// among the polylines.
    fn polyline(&mut self, entity: &Entity) -> Option<Entity> {
        let points = self.points(entity, 0)?;
        let segments = list(entity.attributes.get(1));
        let mut order: Vec<usize> = Vec::new();
        if segments.is_empty() {
            order.extend(0..points.len());
        }
        for segment in segments {
            let Value::Typed { type_name, value } = segment else {
                return None;
            };
            if !type_name.eq_ignore_ascii_case("IFCLINEINDEX") {
                return None;
            }
            let line = indices(value);
            let again = order.last() == line.first();
            order.extend(line.into_iter().skip(usize::from(again)));
        }
        let mut made: Vec<Option<EntityId>> = vec![None; points.len()];
        let mut refs = Vec::with_capacity(order.len());
        for index in order {
            let point = points.get(index)?.clone();
            let known = made[index];
            let point =
                known.unwrap_or_else(|| self.create("IfcCartesianPoint", vec![Value::List(point)]));
            made[index] = Some(point);
            refs.push(Value::Ref(point));
        }
        (refs.len() > 1).then(|| Entity::new("IFCPOLYLINE", vec![Value::List(refs)]))
    }

    /// Rebuild a set whose properties are attributes as one with property
    /// entities; whether `entity` was one.
    pub(super) fn rebuilt_properties(&mut self, id: EntityId, entity: &Entity) -> bool {
        let name = &*entity.type_name;
        let material = self.from.is_a(name, "IfcMaterialProperties")
            && self
                .into
                .entity("IfcMaterialProperties")
                .is_some_and(|e| !e.abstract_)
            && name != "IFCEXTENDEDMATERIALPROPERTIES";
        let set = self.from.is_a(name, "IfcPropertySetDefinition")
            && self.into.entity(name).is_none()
            && name != "IFCPROPERTYSET"
            && name != "IFCELEMENTQUANTITY";
        if !material && !set {
            return false;
        }
        let base = if material {
            "IfcMaterialProperties"
        } else {
            "IfcPropertySetDefinition"
        };
        let own = self.from.attributes(base).len();
        let mut properties = Vec::new();
        for (attribute, value) in self
            .from
            .attributes(name)
            .into_iter()
            .zip(&entity.attributes)
            .skip(own)
        {
            let measured = match value {
                Value::Null | Value::Derived => continue,
                Value::Typed { .. } => Some(value.clone()),
                Value::Text(_) | Value::Real(_) | Value::Integer(_) | Value::Bool(_)
                    if self.into.type_def(&attribute.type_name).is_some() =>
                {
                    Some(Value::Typed {
                        type_name: attribute.type_name.to_ascii_uppercase().as_str().into(),
                        value: Box::new(value.clone()),
                    })
                }
                Value::Enum(token) => Some(Value::Typed {
                    type_name: "IFCLABEL".into(),
                    value: Box::new(Value::Text(token.to_string().as_str().into())),
                }),
                _ => None,
            };
            let Some(measured) = measured else {
                let attribute = attribute.name.clone();
                self.find(id, MigrationLoss::AttributeLost { attribute });
                continue;
            };
            let word = Value::Text(attribute.name.as_str().into());
            let property = vec![word, Value::Null, measured, Value::Null];
            properties.push(Value::Ref(self.create("IfcPropertySingleValue", property)));
        }
        let title =
            names::property_set(name).map_or_else(|| spelled(self.from, name), str::to_owned);
        let title = Value::Text(title.as_str().into());
        let old = |slot: usize| entity.attributes.get(slot).cloned().unwrap_or(Value::Null);
        if properties.is_empty() {
            let reason = "it states nothing the target can hold".to_owned();
            self.find(id, MigrationLoss::Dropped { reason });
            return true;
        }
        let properties = Value::List(properties);
        let made = if material {
            // Name, Description, Properties, Material.
            let attributes = vec![title, Value::Null, properties, old(0)];
            Entity::new("IFCMATERIALPROPERTIES", attributes)
        } else {
            let named = if old(2) == Value::Null { title } else { old(2) };
            let attributes = vec![old(0), old(1), named, old(3), properties];
            Entity::new("IFCPROPERTYSET", attributes)
        };
        let to = spelled(self.into, &made.type_name);
        self.out.insert(id, made);
        self.find(id, MigrationLoss::Retyped { to });
        true
    }
}
