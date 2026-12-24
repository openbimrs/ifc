//! The snapshots as records, their fields in declaration order.

use super::*;
use crate::record::{Field, Record, ToRecord};

impl ToRecord for Alignment {
    fn to_record(&self) -> Record {
        Record::new(
            "Alignment",
            vec![
                ("id", Field::Id(self.id)),
                ("global_id", Field::text(self.global_id.clone())),
                ("name", Field::text(self.name.clone())),
                ("parent", Field::id(self.parent)),
                ("children", Field::ids(self.children.iter().copied())),
                ("horizontal_layout", Field::id(self.horizontal_layout)),
                ("horizontal", Field::records(&self.horizontal)),
                ("vertical", Field::records(&self.vertical)),
                ("cant", Field::records(&self.cant)),
                (
                    "rail_head_distance",
                    Field::optional(self.rail_head_distance, Field::Real),
                ),
                ("stations", Field::records(&self.stations)),
                ("positioned", Field::ids(self.positioned.iter().copied())),
            ],
        )
    }
}

impl ToRecord for HorizontalSegment {
    fn to_record(&self) -> Record {
        Record::new(
            "HorizontalSegment",
            vec![
                ("id", Field::Id(self.id)),
                ("predefined_type", Field::Text(self.predefined_type.clone())),
                (
                    "start_point",
                    Field::List(self.start_point.iter().copied().map(Field::Real).collect()),
                ),
                ("start_direction", Field::Real(self.start_direction)),
                ("start_radius", Field::Real(self.start_radius)),
                ("end_radius", Field::Real(self.end_radius)),
                ("length", Field::Real(self.length)),
                (
                    "gravity_center_line_height",
                    Field::optional(self.gravity_center_line_height, Field::Real),
                ),
            ],
        )
    }
}

impl ToRecord for VerticalSegment {
    fn to_record(&self) -> Record {
        Record::new(
            "VerticalSegment",
            vec![
                ("id", Field::Id(self.id)),
                ("predefined_type", Field::Text(self.predefined_type.clone())),
                ("start_distance", Field::Real(self.start_distance)),
                ("length", Field::Real(self.length)),
                ("start_height", Field::Real(self.start_height)),
                ("start_gradient", Field::Real(self.start_gradient)),
                ("end_gradient", Field::Real(self.end_gradient)),
                (
                    "radius_of_curvature",
                    Field::optional(self.radius_of_curvature, Field::Real),
                ),
            ],
        )
    }
}

impl ToRecord for CantSegment {
    fn to_record(&self) -> Record {
        Record::new(
            "CantSegment",
            vec![
                ("id", Field::Id(self.id)),
                ("predefined_type", Field::Text(self.predefined_type.clone())),
                ("start_distance", Field::Real(self.start_distance)),
                ("length", Field::Real(self.length)),
                ("start_cant_left", Field::Real(self.start_cant_left)),
                (
                    "end_cant_left",
                    Field::optional(self.end_cant_left, Field::Real),
                ),
                ("start_cant_right", Field::Real(self.start_cant_right)),
                (
                    "end_cant_right",
                    Field::optional(self.end_cant_right, Field::Real),
                ),
            ],
        )
    }
}

impl ToRecord for AlignmentStation {
    fn to_record(&self) -> Record {
        Record::new(
            "AlignmentStation",
            vec![
                ("referent", Field::Id(self.referent)),
                ("distance", Field::Real(self.distance)),
                ("station", Field::Real(self.station)),
                (
                    "incoming_station",
                    Field::optional(self.incoming_station, Field::Real),
                ),
                ("is_increasing", Field::Bool(self.is_increasing)),
            ],
        )
    }
}
