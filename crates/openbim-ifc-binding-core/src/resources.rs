//! Construction resources and inventories (feature `resources`, #491): the
//! crews, labour, equipment, materials and subcontracts work is done with, how
//! long each is used, and what each is assigned to.
//!
//! The facade's `resource` readers, against the declared release; an attribute
//! the release does not have is absent. They are strict: the first record that
//! does not fit its release refuses the call and is named. A release other than
//! IFC2X3, IFC4 or IFC4X3 is refused with `unsupported-schema`.

use crate::value::Tagged;
use crate::{BindingError, IfcModel};

/// An `IfcConstructionResource`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstructionResource {
    /// Its entity id.
    pub id: u64,
    /// `GlobalId`.
    pub global_id: Option<String>,
    /// Its entity type, upper-case, such as `IFCLABORRESOURCE`.
    pub type_name: String,
    /// `Name`.
    pub name: Option<String>,
    /// `Identification` (IFC2X3 `ResourceIdentifier`).
    pub identification: Option<String>,
    /// `LongDescription`.
    pub long_description: Option<String>,
    /// `PredefinedType`.
    pub predefined_type: Option<String>,
    /// The resource it is nested in (`IfcRelNests`), such as its crew.
    pub parent: Option<u64>,
    /// Resources nested in it, in authored order.
    pub children: Vec<u64>,
    /// `Usage`.
    pub usage: Option<ResourceTime>,
    /// `BaseCosts`: `IfcAppliedValue`s.
    pub base_costs: Vec<u64>,
    /// `BaseQuantity`: an `IfcPhysicalQuantity`, in IFC2X3 an
    /// `IfcMeasureWithUnit`.
    pub base_quantity: Option<u64>,
    /// What it is assigned to (`IfcRelAssignsToResource`), such as the tasks
    /// it works on, in file order.
    pub objects: Vec<u64>,
    /// IFC2X3 `ResourceGroup`.
    pub resource_group: Option<String>,
    /// IFC2X3 `ResourceConsumption`.
    pub resource_consumption: Option<String>,
    /// IFC2X3 `SkillSet` of labour.
    pub skill_set: Option<String>,
    /// IFC2X3 `Suppliers` of a material.
    pub suppliers: Vec<u64>,
    /// IFC2X3 `UsageRatio` of a material.
    pub usage_ratio: Option<f64>,
    /// IFC2X3 `SubContractor` of a subcontract.
    pub sub_contractor: Option<u64>,
    /// IFC2X3 `JobDescription` of a subcontract.
    pub job_description: Option<String>,
}

/// An `IfcResourceTime`. Dates and durations are ISO 8601 text, usages a ratio:
/// 2 is two of it at once.
#[derive(Debug, Clone, PartialEq)]
pub struct ResourceTime {
    /// Its entity id.
    pub id: u64,
    /// `ScheduleWork`.
    pub schedule_work: Option<String>,
    /// `ScheduleUsage`.
    pub schedule_usage: Option<f64>,
    /// `ScheduleStart`.
    pub schedule_start: Option<String>,
    /// `ScheduleFinish`.
    pub schedule_finish: Option<String>,
    /// `LevelingDelay`.
    pub leveling_delay: Option<String>,
    /// `IsOverAllocated`.
    pub is_over_allocated: Option<bool>,
    /// `ActualWork`.
    pub actual_work: Option<String>,
    /// `ActualUsage`.
    pub actual_usage: Option<f64>,
    /// `RemainingWork`.
    pub remaining_work: Option<String>,
    /// `RemainingUsage`.
    pub remaining_usage: Option<f64>,
    /// `Completion`.
    pub completion: Option<f64>,
}

/// An `IfcInventory`.
#[derive(Debug, Clone, PartialEq)]
pub struct Inventory {
    /// Its entity id.
    pub id: u64,
    /// `GlobalId`.
    pub global_id: Option<String>,
    /// `Name`.
    pub name: Option<String>,
    /// `Description`.
    pub description: Option<String>,
    /// `PredefinedType` (IFC2X3 `InventoryType`).
    pub predefined_type: Option<String>,
    /// `Jurisdiction`: the actor who owns it.
    pub jurisdiction: Option<u64>,
    /// `ResponsiblePersons`.
    pub responsible_persons: Vec<u64>,
    /// `LastUpdateDate`: text, or in IFC2X3 a reference to an
    /// `IfcCalendarDate`.
    pub last_update_date: Option<Tagged>,
    /// `CurrentValue`: an `IfcCostValue`.
    pub current_value: Option<u64>,
    /// `OriginalValue`: an `IfcCostValue`.
    pub original_value: Option<u64>,
    /// What it lists (`IfcRelAssignsToGroup`), in file order.
    pub items: Vec<u64>,
}

impl IfcModel {
    /// Every construction resource, in file order.
    ///
    /// Refused with `unsupported-schema`, `invalid-model` for a record that
    /// does not fit its release, `missing-reference` for one that names an
    /// entity the file lacks, and without the `resources` feature
    /// `feature-disabled`.
    pub fn resources(&self) -> Result<Vec<ConstructionResource>, BindingError> {
        #[cfg(feature = "resources")]
        {
            read::resources(self)
        }
        #[cfg(not(feature = "resources"))]
        {
            Err(BindingError::FeatureDisabled("resources"))
        }
    }

    /// Every inventory, in file order. Refused as [`Self::resources`] is.
    pub fn inventories(&self) -> Result<Vec<Inventory>, BindingError> {
        #[cfg(feature = "resources")]
        {
            read::inventories(self)
        }
        #[cfg(not(feature = "resources"))]
        {
            Err(BindingError::FeatureDisabled("resources"))
        }
    }
}

#[cfg(feature = "resources")]
mod read;
mod records;
