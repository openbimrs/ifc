//! The facade's alignment readers into owned snapshots.

use ifc::alignment::{
    read_cant_segment, read_horizontal_segment, read_vertical_segment, AlignmentError,
    AlignmentUnits, AlignmentView, CantLayout, Stationing,
};
use ifc::EntityId;

use super::{Alignment, AlignmentStation, CantSegment, HorizontalSegment, VerticalSegment};
use crate::{BindingError, IfcModel};

fn ids(ids: Vec<EntityId>) -> Vec<u64> {
    ids.into_iter().map(|id| id.0).collect()
}

pub(super) fn alignments(model: &IfcModel) -> Result<Vec<Alignment>, BindingError> {
    let inner = &model.inner;
    let view = AlignmentView::for_model(inner).map_err(error)?;
    let found = view.alignments();
    if found.is_empty() {
        // No unit is needed for nothing.
        return Ok(Vec::new());
    }
    let scale = ifc::geometry::units::resolve(inner)
        .map_err(|error| BindingError::InvalidModel(error.to_string()))?;
    let units = AlignmentUnits {
        length_to_metres: scale.length_to_metres,
        angle_to_radians: scale.angle_to_radians,
    };
    let segments = |layout: Option<EntityId>| match layout {
        Some(layout) => view.layout_segments(layout).map_err(error),
        None => Ok(Vec::new()),
    };
    let mut out = Vec::with_capacity(found.len());
    for id in found {
        let hierarchy = view.hierarchy(id).map_err(error)?;
        let horizontal = segments(hierarchy.sole_horizontal().map_err(error)?)?
            .into_iter()
            .map(|id| {
                let segment = read_horizontal_segment(inner, id, units).map_err(error)?;
                Ok(HorizontalSegment {
                    id: id.0,
                    predefined_type: segment.segment_type.source_name().to_owned(),
                    start_point: vec![segment.start_point.x, segment.start_point.y],
                    start_direction: segment.start_direction,
                    start_radius: segment.start_radius,
                    end_radius: segment.end_radius,
                    length: segment.segment_length,
                    gravity_center_line_height: segment.gravity_center_line_height,
                })
            })
            .collect::<Result<_, BindingError>>()?;
        let vertical = segments(hierarchy.sole_vertical().map_err(error)?)?
            .into_iter()
            .map(|id| {
                let segment = read_vertical_segment(inner, id, units).map_err(error)?;
                Ok(VerticalSegment {
                    id: id.0,
                    predefined_type: segment.predefined_type.source_name().to_owned(),
                    start_distance: segment.start_dist_along,
                    length: segment.horizontal_length,
                    start_height: segment.start_height,
                    start_gradient: segment.start_gradient,
                    end_gradient: segment.end_gradient,
                    radius_of_curvature: segment.radius_of_curvature,
                })
            })
            .collect::<Result<_, BindingError>>()?;
        let cant_layout = hierarchy.sole_cant().map_err(error)?;
        let cant = segments(cant_layout)?
            .into_iter()
            .map(|id| {
                let segment = read_cant_segment(inner, id, units).map_err(error)?;
                Ok(CantSegment {
                    id: id.0,
                    predefined_type: segment.predefined_type_name().to_owned(),
                    start_distance: segment.start_dist_along,
                    length: segment.horizontal_length,
                    start_cant_left: segment.start_cant_left,
                    end_cant_left: segment.end_cant_left,
                    start_cant_right: segment.start_cant_right,
                    end_cant_right: segment.end_cant_right,
                })
            })
            .collect::<Result<_, BindingError>>()?;
        let rail_head_distance = cant_layout
            .map(|layout| CantLayout::resolve(inner, layout, units).map_err(error))
            .transpose()?
            .map(|layout| layout.rail_head_distance);
        let stationing = Stationing::resolve(inner, id, units).map_err(error)?;
        let stations = stationing
            .equations()
            .iter()
            .map(|equation| AlignmentStation {
                referent: equation.referent.0,
                distance: equation.distance_along,
                station: equation.station,
                incoming_station: equation.incoming_station,
                is_increasing: equation.has_increasing_station,
            })
            .collect();
        let identity = model.identity(id.0)?;
        out.push(Alignment {
            id: id.0,
            global_id: identity.global_id,
            name: inner
                .get(id)
                .and_then(|entity| entity.attributes.get(2)?.as_text())
                .map(str::to_owned),
            parent: hierarchy.parent.map(|id| id.0),
            children: ids(hierarchy.children),
            horizontal_layout: view.governing_horizontal(id).map_err(error)?.map(|id| id.0),
            horizontal,
            vertical,
            cant,
            rail_head_distance,
            stations,
            positioned: ids(hierarchy.positioned),
        });
    }
    Ok(out)
}

fn error(error: AlignmentError) -> BindingError {
    use AlignmentError as E;
    match error {
        E::MissingSchema | E::AmbiguousSchema { .. } | E::UnsupportedSchema { .. } => {
            BindingError::UnsupportedSchema(error.to_string())
        }
        E::MissingEntity { .. } | E::DanglingReference { .. } => {
            BindingError::MissingReference(error.to_string())
        }
        E::BudgetExceeded { .. } => BindingError::BudgetExceeded(error.to_string()),
        E::Unsupported { .. } => BindingError::Unsupported(error.to_string()),
        other => BindingError::InvalidModel(other.to_string()),
    }
}
