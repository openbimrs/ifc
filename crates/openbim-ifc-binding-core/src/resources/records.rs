//! The snapshots as records, their fields in declaration order.

use super::*;
use crate::record::{Field, Record, ToRecord};

impl ToRecord for ConstructionResource {
    fn to_record(&self) -> Record {
        Record::new(
            "ConstructionResource",
            vec![
                ("id", Field::Id(self.id)),
                ("global_id", Field::text(self.global_id.clone())),
                ("type_name", Field::Text(self.type_name.clone())),
                ("name", Field::text(self.name.clone())),
                ("identification", Field::text(self.identification.clone())),
                (
                    "long_description",
                    Field::text(self.long_description.clone()),
                ),
                ("predefined_type", Field::text(self.predefined_type.clone())),
                ("parent", Field::id(self.parent)),
                ("children", Field::ids(self.children.iter().copied())),
                ("usage", Field::record(self.usage.as_ref())),
                ("base_costs", Field::ids(self.base_costs.iter().copied())),
                ("base_quantity", Field::id(self.base_quantity)),
                ("objects", Field::ids(self.objects.iter().copied())),
                ("resource_group", Field::text(self.resource_group.clone())),
                (
                    "resource_consumption",
                    Field::text(self.resource_consumption.clone()),
                ),
                ("skill_set", Field::text(self.skill_set.clone())),
                ("suppliers", Field::ids(self.suppliers.iter().copied())),
                (
                    "usage_ratio",
                    Field::optional(self.usage_ratio, Field::Real),
                ),
                ("sub_contractor", Field::id(self.sub_contractor)),
                ("job_description", Field::text(self.job_description.clone())),
            ],
        )
    }
}

impl ToRecord for ResourceTime {
    fn to_record(&self) -> Record {
        Record::new(
            "ResourceTime",
            vec![
                ("id", Field::Id(self.id)),
                ("schedule_work", Field::text(self.schedule_work.clone())),
                (
                    "schedule_usage",
                    Field::optional(self.schedule_usage, Field::Real),
                ),
                ("schedule_start", Field::text(self.schedule_start.clone())),
                ("schedule_finish", Field::text(self.schedule_finish.clone())),
                ("leveling_delay", Field::text(self.leveling_delay.clone())),
                (
                    "is_over_allocated",
                    Field::optional(self.is_over_allocated, Field::Bool),
                ),
                ("actual_work", Field::text(self.actual_work.clone())),
                (
                    "actual_usage",
                    Field::optional(self.actual_usage, Field::Real),
                ),
                ("remaining_work", Field::text(self.remaining_work.clone())),
                (
                    "remaining_usage",
                    Field::optional(self.remaining_usage, Field::Real),
                ),
                ("completion", Field::optional(self.completion, Field::Real)),
            ],
        )
    }
}

impl ToRecord for Inventory {
    fn to_record(&self) -> Record {
        Record::new(
            "Inventory",
            vec![
                ("id", Field::Id(self.id)),
                ("global_id", Field::text(self.global_id.clone())),
                ("name", Field::text(self.name.clone())),
                ("description", Field::text(self.description.clone())),
                ("predefined_type", Field::text(self.predefined_type.clone())),
                ("jurisdiction", Field::id(self.jurisdiction)),
                (
                    "responsible_persons",
                    Field::ids(self.responsible_persons.iter().copied()),
                ),
                (
                    "last_update_date",
                    Field::optional(self.last_update_date.clone(), Field::Value),
                ),
                ("current_value", Field::id(self.current_value)),
                ("original_value", Field::id(self.original_value)),
                ("items", Field::ids(self.items.iter().copied())),
            ],
        )
    }
}
