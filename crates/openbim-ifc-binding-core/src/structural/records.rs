//! The snapshots as records, their fields in declaration order.

use super::*;
use crate::record::{Field, Record, ToRecord};

impl ToRecord for StructuralAnalysis {
    fn to_record(&self) -> Record {
        Record::new(
            "StructuralAnalysis",
            vec![
                ("models", Field::records(&self.models)),
                ("load_groups", Field::records(&self.load_groups)),
                ("result_groups", Field::records(&self.result_groups)),
                ("members", Field::records(&self.members)),
                ("connections", Field::records(&self.connections)),
                (
                    "member_connections",
                    Field::records(&self.member_connections),
                ),
                ("activities", Field::records(&self.activities)),
                ("loads", Field::records(&self.loads)),
            ],
        )
    }
}

impl ToRecord for AnalysisModel {
    fn to_record(&self) -> Record {
        Record::new(
            "AnalysisModel",
            vec![
                ("id", Field::Id(self.id)),
                ("global_id", Field::text(self.global_id.clone())),
                ("name", Field::text(self.name.clone())),
                ("object_type", Field::text(self.object_type.clone())),
                ("predefined_type", Field::Text(self.predefined_type.clone())),
                (
                    "orientation_of_2d_plane",
                    Field::id(self.orientation_of_2d_plane),
                ),
                ("loaded_by", Field::ids(self.loaded_by.iter().copied())),
                (
                    "result_groups",
                    Field::ids(self.result_groups.iter().copied()),
                ),
                ("shared_placement", Field::id(self.shared_placement)),
                ("items", Field::ids(self.items.iter().copied())),
            ],
        )
    }
}

impl ToRecord for LoadGroup {
    fn to_record(&self) -> Record {
        Record::new(
            "LoadGroup",
            vec![
                ("id", Field::Id(self.id)),
                ("global_id", Field::text(self.global_id.clone())),
                ("type_name", Field::Text(self.type_name.clone())),
                ("name", Field::text(self.name.clone())),
                ("predefined_type", Field::Text(self.predefined_type.clone())),
                ("action_type", Field::Text(self.action_type.clone())),
                ("action_source", Field::Text(self.action_source.clone())),
                (
                    "coefficient",
                    Field::optional(self.coefficient, Field::Real),
                ),
                ("purpose", Field::text(self.purpose.clone())),
                ("items", Field::ids(self.items.iter().copied())),
            ],
        )
    }
}

impl ToRecord for ResultGroup {
    fn to_record(&self) -> Record {
        Record::new(
            "ResultGroup",
            vec![
                ("id", Field::Id(self.id)),
                ("global_id", Field::text(self.global_id.clone())),
                ("name", Field::text(self.name.clone())),
                ("theory_type", Field::Text(self.theory_type.clone())),
                (
                    "result_for_load_group",
                    Field::id(self.result_for_load_group),
                ),
                ("is_linear", Field::Bool(self.is_linear)),
                ("items", Field::ids(self.items.iter().copied())),
            ],
        )
    }
}

impl ToRecord for StructuralMember {
    fn to_record(&self) -> Record {
        Record::new(
            "StructuralMember",
            vec![
                ("id", Field::Id(self.id)),
                ("global_id", Field::text(self.global_id.clone())),
                ("type_name", Field::Text(self.type_name.clone())),
                ("name", Field::text(self.name.clone())),
                ("predefined_type", Field::Text(self.predefined_type.clone())),
                ("axis", Field::id(self.axis)),
                ("thickness", Field::optional(self.thickness, Field::Real)),
            ],
        )
    }
}

impl ToRecord for StructuralConnection {
    fn to_record(&self) -> Record {
        Record::new(
            "StructuralConnection",
            vec![
                ("id", Field::Id(self.id)),
                ("global_id", Field::text(self.global_id.clone())),
                ("type_name", Field::Text(self.type_name.clone())),
                ("name", Field::text(self.name.clone())),
                (
                    "applied_condition",
                    Field::record(self.applied_condition.as_ref()),
                ),
            ],
        )
    }
}

impl ToRecord for MemberConnection {
    fn to_record(&self) -> Record {
        Record::new(
            "MemberConnection",
            vec![
                ("id", Field::Id(self.id)),
                ("member", Field::Id(self.member)),
                ("connection", Field::Id(self.connection)),
                (
                    "applied_condition",
                    Field::record(self.applied_condition.as_ref()),
                ),
                (
                    "additional_conditions",
                    Field::id(self.additional_conditions),
                ),
                (
                    "supported_length",
                    Field::optional(self.supported_length, Field::Real),
                ),
                ("coordinate_system", Field::id(self.coordinate_system)),
            ],
        )
    }
}

impl ToRecord for BoundaryCondition {
    fn to_record(&self) -> Record {
        Record::new(
            "BoundaryCondition",
            vec![
                ("id", Field::Id(self.id)),
                ("type_name", Field::Text(self.type_name.clone())),
                ("name", Field::text(self.name.clone())),
                (
                    "translational_x",
                    Field::optional(self.translational_x.clone(), Field::Value),
                ),
                (
                    "translational_y",
                    Field::optional(self.translational_y.clone(), Field::Value),
                ),
                (
                    "translational_z",
                    Field::optional(self.translational_z.clone(), Field::Value),
                ),
                (
                    "rotational_x",
                    Field::optional(self.rotational_x.clone(), Field::Value),
                ),
                (
                    "rotational_y",
                    Field::optional(self.rotational_y.clone(), Field::Value),
                ),
                (
                    "rotational_z",
                    Field::optional(self.rotational_z.clone(), Field::Value),
                ),
                (
                    "warping",
                    Field::optional(self.warping.clone(), Field::Value),
                ),
            ],
        )
    }
}

impl ToRecord for StructuralActivity {
    fn to_record(&self) -> Record {
        Record::new(
            "StructuralActivity",
            vec![
                ("id", Field::Id(self.id)),
                ("global_id", Field::text(self.global_id.clone())),
                ("type_name", Field::Text(self.type_name.clone())),
                ("name", Field::text(self.name.clone())),
                ("is_reaction", Field::Bool(self.is_reaction)),
                ("target", Field::id(self.target)),
                ("load", Field::Id(self.load)),
                (
                    "coordinate_system",
                    Field::Text(self.coordinate_system.clone()),
                ),
                ("predefined_type", Field::text(self.predefined_type.clone())),
                (
                    "destabilizing_load",
                    Field::optional(self.destabilizing_load, Field::Bool),
                ),
                (
                    "projected_or_true",
                    Field::text(self.projected_or_true.clone()),
                ),
                ("caused_by", Field::id(self.caused_by)),
            ],
        )
    }
}

impl ToRecord for StructuralLoad {
    fn to_record(&self) -> Record {
        Record::new(
            "StructuralLoad",
            vec![
                ("id", Field::Id(self.id)),
                ("type_name", Field::Text(self.type_name.clone())),
                ("name", Field::text(self.name.clone())),
                ("components", Field::records(&self.components)),
                ("values", Field::ids(self.values.iter().copied())),
                ("locations", Field::records(&self.locations)),
            ],
        )
    }
}

impl ToRecord for LoadComponent {
    fn to_record(&self) -> Record {
        Record::new(
            "LoadComponent",
            vec![
                ("name", Field::Text(self.name.clone())),
                ("value", Field::Real(self.value)),
            ],
        )
    }
}

impl ToRecord for LoadLocation {
    fn to_record(&self) -> Record {
        Record::new(
            "LoadLocation",
            vec![(
                "coordinates",
                Field::List(self.coordinates.iter().copied().map(Field::Real).collect()),
            )],
        )
    }
}
