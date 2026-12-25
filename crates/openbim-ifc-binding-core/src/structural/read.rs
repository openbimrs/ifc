//! The facade's structural readers into one owned snapshot. Groups, member
//! connections and activity assignments are read once: asked per record, the
//! readers scan the model each time.

use std::collections::HashMap;

use ifc::schema::{for_version, Schema};
use ifc::structural::{
    AxisValues, CoordinateSystem, StiffnessValue, StructuralError, StructuralResult, StructuralView,
};
use ifc::{Entity, EntityId, SchemaVersion, Value};

use super::{
    AnalysisModel, BoundaryCondition, LoadComponent, LoadGroup, LoadLocation, MemberConnection,
    ResultGroup, StructuralActivity, StructuralAnalysis, StructuralConnection, StructuralLoad,
    StructuralMember,
};
use crate::value::Tagged;
use crate::{BindingError, IfcModel};

fn view(model: &IfcModel) -> Result<StructuralView<'_, 'static>, BindingError> {
    // A header with no schema reads as IFC4, as in the other views.
    if model.inner.header().schema.is_empty() {
        let schema = for_version(SchemaVersion::Ifc4)
            .map_err(|error| BindingError::UnsupportedSchema(error.to_string()))?;
        return Ok(StructuralView::new(&model.inner, schema));
    }
    StructuralView::for_model(&model.inner).map_err(error)
}

/// An attribute the release or the type does not declare is absent.
fn declared<T>(value: StructuralResult<Option<T>>) -> Result<Option<T>, BindingError> {
    match value {
        Err(StructuralError::UnsupportedAttribute { .. }) => Ok(None),
        other => other.map_err(error),
    }
}

fn owned(value: StructuralResult<Option<&str>>) -> Result<Option<String>, BindingError> {
    Ok(declared(value)?.map(str::to_owned))
}

fn id(value: StructuralResult<Option<EntityId>>) -> Result<Option<u64>, BindingError> {
    Ok(declared(value)?.map(|id| id.0))
}

fn ids(value: StructuralResult<Vec<EntityId>>) -> Result<Vec<u64>, BindingError> {
    Ok(value.map_err(error)?.into_iter().map(|id| id.0).collect())
}

/// Reads relationship attributes by name.
struct Reader<'m> {
    model: &'m IfcModel,
    schema: &'static Schema,
    view: StructuralView<'m, 'static>,
}

impl<'m> Reader<'m> {
    /// Instances of `ancestor` and its subtypes, in file order.
    fn of(&self, ancestor: &str) -> Vec<(EntityId, &'m Entity)> {
        let is_a = |entity: &Entity| self.schema.is_a(&entity.type_name, ancestor);
        let all = self.model.inner.iter();
        all.filter(|(_, entity)| is_a(entity)).collect()
    }

    fn value(&self, entity: &'m Entity, attribute: &str) -> Option<&'m Value> {
        let names = self.schema.attribute_names(&entity.type_name);
        let slot = names.iter().position(|name| *name == attribute)?;
        entity.attributes.get(slot)
    }

    fn reference(&self, entity: &'m Entity, attribute: &str) -> Option<EntityId> {
        self.value(entity, attribute)?.as_ref_id()
    }

    /// A reference the schema requires.
    fn required(
        &self,
        (id, entity): (EntityId, &'m Entity),
        attribute: &str,
    ) -> Result<EntityId, BindingError> {
        let target = self.reference(entity, attribute).ok_or_else(|| {
            BindingError::InvalidModel(format!("{id} {} names no {attribute}", entity.type_name))
        })?;
        if self.model.inner.contains(target) {
            Ok(target)
        } else {
            Err(BindingError::MissingReference(format!(
                "{id} references missing {target}"
            )))
        }
    }

    fn head(&self, id: EntityId) -> Result<(Option<String>, String), BindingError> {
        let entity = self.model.inner.get(id);
        Ok((
            self.model.identity(id.0)?.global_id,
            entity.map_or_else(String::new, |entity| entity.type_name.to_string()),
        ))
    }

    fn condition(&self, id: Option<u64>) -> Result<Option<BoundaryCondition>, BindingError> {
        let Some(id) = id else {
            return Ok(None);
        };
        let condition = self.view.boundary_condition(EntityId(id)).map_err(error)?;
        let (_, type_name) = self.head(EntityId(id))?;
        let stiffness = |value: Option<StiffnessValue>| {
            value.map(|value| match value {
                StiffnessValue::Boolean(rigid) => Tagged::Bool(rigid),
                StiffnessValue::Measure(stiffness) => Tagged::Real(stiffness),
            })
        };
        let AxisValues { x, y, z } = condition.translational_stiffnesses().map_err(error)?;
        let turning = condition.rotational_stiffnesses().map_err(error)?;
        Ok(Some(BoundaryCondition {
            id,
            type_name,
            name: owned(condition.name())?,
            translational_x: stiffness(x),
            translational_y: stiffness(y),
            translational_z: stiffness(z),
            rotational_x: stiffness(turning.x),
            rotational_y: stiffness(turning.y),
            rotational_z: stiffness(turning.z),
            warping: stiffness(condition.warping_stiffness().map_err(error)?),
        }))
    }

    fn load(&self, id: EntityId, entity: &'m Entity) -> Result<StructuralLoad, BindingError> {
        let is_a = |ancestor| self.schema.is_a(&entity.type_name, ancestor);
        let (mut values, mut locations) = (Vec::new(), Vec::new());
        // The readers check what their kind of load may hold.
        let name = if is_a("IfcStructuralLoadConfiguration") {
            let load = self.view.load_configuration(id).map_err(error)?;
            values = ids(load.values())?;
            let stated = load.locations().map_err(error)?.unwrap_or_default();
            locations.extend(
                stated
                    .into_iter()
                    .map(|coordinates| LoadLocation { coordinates }),
            );
            owned(load.name())?
        } else if is_a("IfcSurfaceReinforcementArea") {
            let load = self.view.surface_reinforcement_area(id).map_err(error)?;
            owned(load.name())?
        } else {
            let load = self.view.static_load(id).map_err(error)?;
            load.components().map_err(error)?;
            owned(load.name())?
        };
        let names = self.schema.attribute_names(&entity.type_name);
        let components = names
            .iter()
            .zip(&entity.attributes)
            .filter_map(|(name, value)| {
                Some(LoadComponent {
                    name: (*name).to_owned(),
                    value: value.unwrap_typed().as_f64()?,
                })
            })
            .collect();
        Ok(StructuralLoad {
            id: id.0,
            type_name: entity.type_name.to_string(),
            name,
            components,
            values,
            locations,
        })
    }
}

fn frame(system: CoordinateSystem) -> String {
    match system {
        CoordinateSystem::Global => "GLOBAL_COORDS",
        CoordinateSystem::Local => "LOCAL_COORDS",
    }
    .to_owned()
}

pub(super) fn analysis(model: &IfcModel) -> Result<StructuralAnalysis, BindingError> {
    let view = view(model)?;
    let read = Reader {
        model,
        schema: view.schema(),
        view,
    };

    let mut items: HashMap<EntityId, Vec<u64>> = HashMap::new();
    for (_, relation) in read.of("IfcRelAssignsToGroup") {
        let (Some(group), Some(related)) = (
            read.reference(relation, "RelatingGroup"),
            read.value(relation, "RelatedObjects"),
        ) else {
            continue;
        };
        related.for_each_ref(&mut |id| items.entry(group).or_default().push(id.0));
    }
    let mut items = |id: EntityId| items.remove(&id).unwrap_or_default();

    let mut models = Vec::new();
    for (key, _) in read.of("IfcStructuralAnalysisModel") {
        let found = view.analysis_model(key).map_err(error)?;
        models.push(AnalysisModel {
            id: key.0,
            global_id: read.head(key)?.0,
            name: owned(found.name())?,
            object_type: owned(found.object_type())?,
            predefined_type: found.predefined_type().map_err(error)?.token().to_owned(),
            orientation_of_2d_plane: id(found.orientation_of_2d_plane())?,
            loaded_by: ids(found.loaded_by())?,
            result_groups: ids(found.result_groups())?,
            shared_placement: id(found.shared_placement())?,
            items: items(key),
        });
    }
    let mut load_groups = Vec::new();
    for (key, _) in read.of("IfcStructuralLoadGroup") {
        let found = view.load_group(key).map_err(error)?;
        let (global_id, type_name) = read.head(key)?;
        load_groups.push(LoadGroup {
            id: key.0,
            global_id,
            type_name,
            name: owned(found.name())?,
            predefined_type: found.predefined_type().map_err(error)?.to_owned(),
            action_type: found.action_type().map_err(error)?.to_owned(),
            action_source: found.action_source().map_err(error)?.to_owned(),
            coefficient: declared(found.coefficient())?,
            purpose: owned(found.purpose())?,
            items: items(key),
        });
    }
    let mut result_groups = Vec::new();
    for (key, _) in read.of("IfcStructuralResultGroup") {
        let found = view.result_group(key).map_err(error)?;
        result_groups.push(ResultGroup {
            id: key.0,
            global_id: read.head(key)?.0,
            name: owned(found.name())?,
            theory_type: found.theory_type().map_err(error)?.to_owned(),
            result_for_load_group: id(found.result_for_load_group())?,
            is_linear: found.is_linear().map_err(error)?,
            items: items(key),
        });
    }

    let mut members = Vec::new();
    for (key, entity) in read.of("IfcStructuralMember") {
        let found = view.member(key).map_err(error)?;
        let surface = read
            .schema
            .is_a(&entity.type_name, "IfcStructuralSurfaceMember");
        let (global_id, type_name) = read.head(key)?;
        members.push(StructuralMember {
            id: key.0,
            global_id,
            type_name,
            name: owned(found.name())?,
            predefined_type: found.predefined_type().map_err(error)?.to_owned(),
            axis: if surface { None } else { id(found.axis())? },
            thickness: if surface {
                declared(found.thickness())?
            } else {
                None
            },
        });
    }
    let mut connections = Vec::new();
    for (key, _) in read.of("IfcStructuralConnection") {
        let found = view.connection(key).map_err(error)?;
        let (global_id, type_name) = read.head(key)?;
        connections.push(StructuralConnection {
            id: key.0,
            global_id,
            type_name,
            name: owned(found.name())?,
            applied_condition: read.condition(id(found.applied_condition())?)?,
        });
    }
    let mut member_connections = Vec::new();
    for relation in read.of("IfcRelConnectsStructuralMember") {
        let (key, entity) = relation;
        let optional = |attribute| read.reference(entity, attribute).map(|id| id.0);
        member_connections.push(MemberConnection {
            id: key.0,
            member: read.required(relation, "RelatingStructuralMember")?.0,
            connection: read.required(relation, "RelatedStructuralConnection")?.0,
            applied_condition: read.condition(optional("AppliedCondition"))?,
            additional_conditions: optional("AdditionalConditions"),
            supported_length: read
                .value(entity, "SupportedLength")
                .and_then(|length| length.unwrap_typed().as_f64()),
            coordinate_system: optional("ConditionCoordinateSystem"),
        });
    }

    let mut targets: HashMap<EntityId, u64> = HashMap::new();
    for relation in read.of("IfcRelConnectsStructuralActivity") {
        let activity = read.required(relation, "RelatedStructuralActivity")?;
        let target = read.required(relation, "RelatingElement")?;
        if targets.insert(activity, target.0).is_some() {
            return Err(BindingError::InvalidModel(format!(
                "{activity} acts on more than one item"
            )));
        }
    }
    let mut activities = Vec::new();
    for (key, entity) in read.of("IfcStructuralActivity") {
        let (global_id, type_name) = read.head(key)?;
        let is_reaction = read.schema.is_a(&entity.type_name, "IfcStructuralReaction");
        let mut activity = StructuralActivity {
            id: key.0,
            global_id,
            type_name,
            name: read
                .value(entity, "Name")
                .and_then(Value::as_text)
                .map(str::to_owned),
            is_reaction,
            target: targets.get(&key).copied(),
            load: 0,
            coordinate_system: String::new(),
            predefined_type: None,
            destabilizing_load: None,
            projected_or_true: None,
            caused_by: None,
        };
        if is_reaction {
            let found = view.reaction(key).map_err(error)?;
            activity.load = found.applied_load().map_err(error)?.0;
            activity.coordinate_system = frame(found.coordinate_system().map_err(error)?);
            activity.predefined_type = owned(found.predefined_type())?;
        } else {
            let found = view.action(key).map_err(error)?;
            activity.load = found.applied_load().map_err(error)?.0;
            activity.coordinate_system = frame(found.coordinate_system().map_err(error)?);
            activity.predefined_type = owned(found.predefined_type())?;
            activity.destabilizing_load = declared(found.destabilizing_load())?;
            activity.projected_or_true = owned(found.projected_or_true())?;
            activity.caused_by = id(found.caused_by())?;
        }
        activities.push(activity);
    }
    let loads = read
        .of("IfcStructuralLoad")
        .into_iter()
        .map(|(id, entity)| read.load(id, entity))
        .collect::<Result<_, _>>()?;
    Ok(StructuralAnalysis {
        models,
        load_groups,
        result_groups,
        members,
        connections,
        member_connections,
        activities,
        loads,
    })
}

fn error(error: StructuralError) -> BindingError {
    use StructuralError as E;
    match error {
        E::MissingSchema | E::AmbiguousSchema { .. } | E::UnsupportedSchema { .. } => {
            BindingError::UnsupportedSchema(error.to_string())
        }
        E::DanglingReference { .. } | E::EntityNotFound { .. } => {
            BindingError::MissingReference(error.to_string())
        }
        other => BindingError::InvalidModel(other.to_string()),
    }
}
