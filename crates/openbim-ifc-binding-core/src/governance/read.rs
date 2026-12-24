//! The facade's readers into owned snapshots. Each relationship is read once,
//! not once per record it might name.

use std::collections::HashMap;

use ifc::approval::{ApprovalError, ApprovalView};
use ifc::constraint::{ConstraintError, ConstraintView, MetricValue};
use ifc::control::{read_controls, ControlError, ControlKind};
use ifc::{EntityId, Model, SchemaVersion};

use super::{Approval, Constraint, Control};
use crate::value::Tagged;
use crate::BindingError;

type Users = HashMap<EntityId, Vec<u64>>;

fn owned(text: Option<&str>) -> Option<String> {
    text.map(str::to_owned)
}

fn add(users: &mut Users, by: EntityId, what: Vec<EntityId>) {
    let list = users.entry(by).or_default();
    list.extend(what.into_iter().map(|id| id.0));
}

/// Refuse a header the readers cannot bind, before a model without any record
/// to read says "none". No schema reads as IFC4, as in the readers.
fn bound(model: &Model) -> Result<(), BindingError> {
    use SchemaVersion as V;
    match model.header().schema.as_slice() {
        [] => Ok(()),
        [token] => match V::from_header_token(token) {
            Some(V::Ifc2x3 | V::Ifc4 | V::Ifc4x3) => Ok(()),
            _ => Err(BindingError::UnsupportedSchema(token.clone())),
        },
        many => Err(BindingError::UnsupportedSchema(format!(
            "{} schemas declared",
            many.len()
        ))),
    }
}

fn ids(model: &Model, type_name: &str) -> Vec<EntityId> {
    model.of_type(type_name).map(|(id, _)| id).collect()
}

/// An attribute the release does not declare is absent, not an error.
fn declared<T>(value: Result<Option<T>, ApprovalError>) -> Result<Option<T>, BindingError> {
    match value {
        Err(ApprovalError::NotInSchema { .. }) => Ok(None),
        other => other.map_err(approval_error),
    }
}

/// Text, or the record IFC2X3 has in its place.
fn approval_time(
    value: Result<Option<&str>, ApprovalError>,
) -> Result<Option<Tagged>, BindingError> {
    match value {
        Err(ApprovalError::StructuredValue { target, .. }) => Ok(Some(Tagged::Ref(target.0))),
        other => Ok(declared(other)?.map(|text| Tagged::Text(text.to_owned()))),
    }
}

pub(super) fn approvals(model: &Model) -> Result<Vec<Approval>, BindingError> {
    bound(model)?;
    let view = ApprovalView::new(model);
    let (mut objects, mut resources, mut related) = (Users::new(), Users::new(), Users::new());
    for id in ids(model, "IFCRELASSOCIATESAPPROVAL") {
        let link = view.approval_assignment(id).map_err(approval_error)?;
        let by = link.relating_approval().map_err(approval_error)?;
        add(
            &mut objects,
            by,
            link.related_objects().map_err(approval_error)?,
        );
    }
    for id in ids(model, "IFCRESOURCEAPPROVALRELATIONSHIP") {
        let link = view
            .resource_approval_relationship(id)
            .map_err(approval_error)?;
        let by = link.relating_approval().map_err(approval_error)?;
        add(
            &mut resources,
            by,
            link.related_resources().map_err(approval_error)?,
        );
    }
    for id in ids(model, "IFCAPPROVALRELATIONSHIP") {
        let link = view.approval_relationship(id).map_err(approval_error)?;
        let by = link.relating_approval().map_err(approval_error)?;
        add(
            &mut related,
            by,
            link.related_approvals().map_err(approval_error)?,
        );
    }
    ids(model, "IFCAPPROVAL")
        .into_iter()
        .map(|id| {
            let approval = view.approval(id).map_err(approval_error)?;
            Ok(Approval {
                id: id.0,
                identifier: owned(declared(approval.identifier())?),
                name: owned(declared(approval.name())?),
                description: owned(declared(approval.description())?),
                time_of_approval: approval_time(approval.time_of_approval())?,
                status: owned(declared(approval.status())?),
                level: owned(declared(approval.level())?),
                qualifier: owned(declared(approval.qualifier())?),
                requesting_approval: declared(approval.requesting_approval())?.map(|id| id.0),
                giving_approval: declared(approval.giving_approval())?.map(|id| id.0),
                objects: objects.remove(&id).unwrap_or_default(),
                resources: resources.remove(&id).unwrap_or_default(),
                related_approvals: related.remove(&id).unwrap_or_default(),
            })
        })
        .collect()
}

fn stated<T>(value: Result<Option<T>, ConstraintError>) -> Result<Option<T>, BindingError> {
    match value {
        Err(ConstraintError::NotInSchema { .. }) => Ok(None),
        other => other.map_err(constraint_error),
    }
}

fn creation_time(
    value: Result<Option<&str>, ConstraintError>,
) -> Result<Option<Tagged>, BindingError> {
    match value {
        Err(ConstraintError::StructuredValue { target, .. }) => Ok(Some(Tagged::Ref(target.0))),
        other => Ok(stated(other)?.map(|text| Tagged::Text(text.to_owned()))),
    }
}

/// What metrics and objectives share.
macro_rules! base {
    ($constraint:expr, $id:expr, $type_name:expr) => {{
        let constraint = $constraint;
        Constraint {
            id: $id.0,
            type_name: $type_name.to_owned(),
            name: constraint.name().map_err(constraint_error)?.to_owned(),
            description: owned(stated(constraint.description())?),
            grade: constraint
                .grade()
                .map_err(constraint_error)?
                .token()
                .to_owned(),
            user_defined_grade: owned(stated(constraint.user_defined_grade())?),
            source: owned(stated(constraint.source())?),
            creating_actor: stated(constraint.creating_actor())?.map(|id| id.0),
            creation_time: creation_time(constraint.creation_time())?,
            benchmark: None,
            value_source: None,
            data_value: None,
            reference_path: None,
            qualifier: None,
            user_defined_qualifier: None,
            logical_aggregator: None,
            benchmark_values: Vec::new(),
            objects: Vec::new(),
            resources: Vec::new(),
        }
    }};
}

pub(super) fn constraints(model: &Model) -> Result<Vec<Constraint>, BindingError> {
    bound(model)?;
    let view = ConstraintView::new(model);
    let mut out = Vec::new();
    for id in ids(model, "IFCMETRIC") {
        let metric = view.metric(id).map_err(constraint_error)?;
        out.push(Constraint {
            benchmark: Some(
                metric
                    .benchmark()
                    .map_err(constraint_error)?
                    .token()
                    .to_owned(),
            ),
            value_source: owned(stated(metric.value_source())?),
            data_value: stated(metric.data_value())?.map(|value| match value {
                MetricValue::Entity(id) => Tagged::Ref(id.0),
                MetricValue::Typed { type_name, value } => Tagged::Typed {
                    type_name: type_name.to_owned(),
                    value: Box::new(Tagged::from_value(value)),
                },
            }),
            reference_path: stated(metric.reference_path())?.map(|id| id.0),
            ..base!(metric, id, "IFCMETRIC")
        });
    }
    for id in ids(model, "IFCOBJECTIVE") {
        let objective = view.objective(id).map_err(constraint_error)?;
        let aggregator = stated(objective.logical_aggregator())?;
        out.push(Constraint {
            qualifier: Some(
                objective
                    .qualifier()
                    .map_err(constraint_error)?
                    .token()
                    .to_owned(),
            ),
            user_defined_qualifier: owned(stated(objective.user_defined_qualifier())?),
            logical_aggregator: aggregator.map(|operator| operator.token().to_owned()),
            benchmark_values: stated(objective.benchmark_values())?
                .unwrap_or_default()
                .into_iter()
                .map(|id| id.0)
                .collect(),
            ..base!(objective, id, "IFCOBJECTIVE")
        });
    }
    let (mut objects, mut resources) = (Users::new(), Users::new());
    for id in ids(model, "IFCRELASSOCIATESCONSTRAINT") {
        let link = view.constraint_assignment(id).map_err(constraint_error)?;
        let by = link.relating_constraint().map_err(constraint_error)?;
        add(
            &mut objects,
            by,
            link.related_objects().map_err(constraint_error)?,
        );
    }
    for id in ids(model, "IFCRESOURCECONSTRAINTRELATIONSHIP") {
        let link = view
            .resource_constraint_relationship(id)
            .map_err(constraint_error)?;
        let by = link.relating_constraint().map_err(constraint_error)?;
        add(
            &mut resources,
            by,
            link.related_resources().map_err(constraint_error)?,
        );
    }
    for constraint in &mut out {
        let id = EntityId(constraint.id);
        constraint.objects = objects.remove(&id).unwrap_or_default();
        constraint.resources = resources.remove(&id).unwrap_or_default();
    }
    out.sort_by_key(|constraint| constraint.id);
    Ok(out)
}

pub(super) fn controls(model: &Model) -> Result<Vec<Control>, BindingError> {
    bound(model)?;
    let mut out = Vec::new();
    for kind in ControlKind::ALL {
        for control in read_controls(model, kind).map_err(control_error)? {
            out.push(Control {
                id: control.id().0,
                global_id: Some(control.global_id().to_owned()),
                type_name: kind.type_name().to_owned(),
                name: owned(control.name()),
                description: owned(control.description()),
                object_type: owned(control.object_type()),
                identification: owned(control.identification()),
                predefined_type: owned(control.predefined_type()),
                status: owned(control.status()),
                long_description: owned(control.long_description()),
                life_cycle_phase: owned(control.life_cycle_phase()),
                objects: Vec::new(),
            });
        }
    }
    let mut objects = Users::new();
    // `RelatedObjects` and `RelatingControl` have these places in every
    // release this crate reads.
    const RELATED: usize = 4;
    const RELATING: usize = 6;
    for (_, link) in model.of_type("IFCRELASSIGNSTOCONTROL") {
        if let (Some(by), Some(related)) = (link.reference(RELATING), link.attributes.get(RELATED))
        {
            let mut found = Vec::new();
            related.for_each_ref(&mut |id| found.push(id));
            add(&mut objects, by, found);
        }
    }
    for control in &mut out {
        control.objects = objects.remove(&EntityId(control.id)).unwrap_or_default();
    }
    out.sort_by_key(|control| control.id);
    Ok(out)
}

fn approval_error(error: ApprovalError) -> BindingError {
    use ApprovalError as E;
    match error {
        E::UnsupportedSchema { .. } | E::MultipleSchemas { .. } => {
            BindingError::UnsupportedSchema(error.to_string())
        }
        E::DanglingReference { .. } => BindingError::MissingReference(error.to_string()),
        other => BindingError::InvalidModel(other.to_string()),
    }
}

fn constraint_error(error: ConstraintError) -> BindingError {
    use ConstraintError as E;
    match error {
        E::UnsupportedSchema { .. } | E::MultipleSchemas { .. } => {
            BindingError::UnsupportedSchema(error.to_string())
        }
        E::DanglingReference { .. } => BindingError::MissingReference(error.to_string()),
        other => BindingError::InvalidModel(other.to_string()),
    }
}

fn control_error(error: ControlError) -> BindingError {
    use ControlError as E;
    match error {
        E::UnsupportedSchema { .. } | E::MultipleSchemas { .. } => {
            BindingError::UnsupportedSchema(error.to_string())
        }
        other => BindingError::InvalidModel(other.to_string()),
    }
}
