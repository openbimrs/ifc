//! The snapshots as records, their fields in declaration order.

use super::*;
use crate::record::{Field, Record, ToRecord};

impl ToRecord for EntityInfo {
    fn to_record(&self) -> Record {
        Record::new(
            "EntityInfo",
            vec![
                ("name", Field::Text(self.name.clone())),
                ("is_abstract", Field::Bool(self.is_abstract)),
                (
                    "supertypes",
                    Field::List(self.supertypes.iter().cloned().map(Field::Text).collect()),
                ),
                (
                    "subtypes",
                    Field::List(self.subtypes.iter().cloned().map(Field::Text).collect()),
                ),
                ("attributes", Field::records(&self.attributes)),
                (
                    "inverse_attributes",
                    Field::records(&self.inverse_attributes),
                ),
            ],
        )
    }
}

impl ToRecord for TypeInfo {
    fn to_record(&self) -> Record {
        Record::new(
            "TypeInfo",
            vec![
                ("name", Field::Text(self.name.clone())),
                ("kind", Field::Text(self.kind.clone())),
                (
                    "items",
                    Field::List(self.items.iter().cloned().map(Field::Text).collect()),
                ),
                ("definition", Field::text(self.definition.clone())),
            ],
        )
    }
}
