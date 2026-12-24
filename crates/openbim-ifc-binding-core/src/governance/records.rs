//! The snapshots as records, their fields in declaration order.

use super::*;
use crate::record::{Field, Record, ToRecord};

impl ToRecord for Approval {
    fn to_record(&self) -> Record {
        Record::new(
            "Approval",
            vec![
                ("id", Field::Id(self.id)),
                ("identifier", Field::text(self.identifier.clone())),
                ("name", Field::text(self.name.clone())),
                ("description", Field::text(self.description.clone())),
                (
                    "time_of_approval",
                    Field::optional(self.time_of_approval.clone(), Field::Value),
                ),
                ("status", Field::text(self.status.clone())),
                ("level", Field::text(self.level.clone())),
                ("qualifier", Field::text(self.qualifier.clone())),
                ("requesting_approval", Field::id(self.requesting_approval)),
                ("giving_approval", Field::id(self.giving_approval)),
                ("objects", Field::ids(self.objects.iter().copied())),
                ("resources", Field::ids(self.resources.iter().copied())),
                (
                    "related_approvals",
                    Field::ids(self.related_approvals.iter().copied()),
                ),
            ],
        )
    }
}

impl ToRecord for Constraint {
    fn to_record(&self) -> Record {
        Record::new(
            "Constraint",
            vec![
                ("id", Field::Id(self.id)),
                ("type_name", Field::Text(self.type_name.clone())),
                ("name", Field::Text(self.name.clone())),
                ("description", Field::text(self.description.clone())),
                ("grade", Field::Text(self.grade.clone())),
                (
                    "user_defined_grade",
                    Field::text(self.user_defined_grade.clone()),
                ),
                ("source", Field::text(self.source.clone())),
                ("creating_actor", Field::id(self.creating_actor)),
                (
                    "creation_time",
                    Field::optional(self.creation_time.clone(), Field::Value),
                ),
                ("benchmark", Field::text(self.benchmark.clone())),
                ("value_source", Field::text(self.value_source.clone())),
                (
                    "data_value",
                    Field::optional(self.data_value.clone(), Field::Value),
                ),
                ("reference_path", Field::id(self.reference_path)),
                ("qualifier", Field::text(self.qualifier.clone())),
                (
                    "user_defined_qualifier",
                    Field::text(self.user_defined_qualifier.clone()),
                ),
                (
                    "logical_aggregator",
                    Field::text(self.logical_aggregator.clone()),
                ),
                (
                    "benchmark_values",
                    Field::ids(self.benchmark_values.iter().copied()),
                ),
                ("objects", Field::ids(self.objects.iter().copied())),
                ("resources", Field::ids(self.resources.iter().copied())),
            ],
        )
    }
}

impl ToRecord for Control {
    fn to_record(&self) -> Record {
        Record::new(
            "Control",
            vec![
                ("id", Field::Id(self.id)),
                ("global_id", Field::text(self.global_id.clone())),
                ("type_name", Field::Text(self.type_name.clone())),
                ("name", Field::text(self.name.clone())),
                ("description", Field::text(self.description.clone())),
                ("object_type", Field::text(self.object_type.clone())),
                ("identification", Field::text(self.identification.clone())),
                ("predefined_type", Field::text(self.predefined_type.clone())),
                ("status", Field::text(self.status.clone())),
                (
                    "long_description",
                    Field::text(self.long_description.clone()),
                ),
                (
                    "life_cycle_phase",
                    Field::text(self.life_cycle_phase.clone()),
                ),
                ("objects", Field::ids(self.objects.iter().copied())),
            ],
        )
    }
}
