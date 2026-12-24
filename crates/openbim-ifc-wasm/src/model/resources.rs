//! Construction resources and inventories (#491).

use js_sys::Array;
use openbim_ifc_binding_core::record::to_records;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::JsValue;

use super::IfcModel;
use crate::error::js_error;
use crate::records;

#[wasm_bindgen(typescript_custom_section)]
const IFC_RESOURCES_TYPES: &'static str = r#"
/** An `IfcInventory`. */
export interface Inventory {
  /** Its entity id. */
  id: bigint;
  /** `GlobalId`. */
  globalId: string | undefined;
  /** `Name`. */
  name: string | undefined;
  /** `Description`. */
  description: string | undefined;
  /** `PredefinedType` (IFC2X3 `InventoryType`). */
  predefinedType: string | undefined;
  /** `Jurisdiction`: the actor who owns it. */
  jurisdiction: bigint | undefined;
  /** `ResponsiblePersons`. */
  responsiblePersons: bigint[];
  /** `LastUpdateDate`: text, or in IFC2X3 a reference to an `IfcCalendarDate`. */
  lastUpdateDate: IfcValue | undefined;
  /** `CurrentValue`: an `IfcCostValue`. */
  currentValue: bigint | undefined;
  /** `OriginalValue`: an `IfcCostValue`. */
  originalValue: bigint | undefined;
  /** What it lists (`IfcRelAssignsToGroup`), in file order. */
  items: bigint[];
}

/** An `IfcConstructionResource`. */
export interface ConstructionResource {
  /** Its entity id. */
  id: bigint;
  /** `GlobalId`. */
  globalId: string | undefined;
  /** Its entity type, upper-case, such as `IFCLABORRESOURCE`. */
  typeName: string;
  /** `Name`. */
  name: string | undefined;
  /** `Identification` (IFC2X3 `ResourceIdentifier`). */
  identification: string | undefined;
  /** `LongDescription`. */
  longDescription: string | undefined;
  /** `PredefinedType`. */
  predefinedType: string | undefined;
  /** The resource it is nested in (`IfcRelNests`), such as its crew. */
  parent: bigint | undefined;
  /** Resources nested in it, in authored order. */
  children: bigint[];
  /** `Usage`. */
  usage: ResourceTime | undefined;
  /** `BaseCosts`: `IfcAppliedValue`s. */
  baseCosts: bigint[];
  /** `BaseQuantity`: an `IfcPhysicalQuantity`, in IFC2X3 an `IfcMeasureWithUnit`. */
  baseQuantity: bigint | undefined;
  /** What it is assigned to (`IfcRelAssignsToResource`), such as the tasks it works on, in file order. */
  objects: bigint[];
  /** IFC2X3 `ResourceGroup`. */
  resourceGroup: string | undefined;
  /** IFC2X3 `ResourceConsumption`. */
  resourceConsumption: string | undefined;
  /** IFC2X3 `SkillSet` of labour. */
  skillSet: string | undefined;
  /** IFC2X3 `Suppliers` of a material. */
  suppliers: bigint[];
  /** IFC2X3 `UsageRatio` of a material. */
  usageRatio: number | undefined;
  /** IFC2X3 `SubContractor` of a subcontract. */
  subContractor: bigint | undefined;
  /** IFC2X3 `JobDescription` of a subcontract. */
  jobDescription: string | undefined;
}

/** An `IfcResourceTime`. Dates and durations are ISO 8601 text, usages a ratio: 2 is two of it at once. */
export interface ResourceTime {
  /** Its entity id. */
  id: bigint;
  /** `ScheduleWork`. */
  scheduleWork: string | undefined;
  /** `ScheduleUsage`. */
  scheduleUsage: number | undefined;
  /** `ScheduleStart`. */
  scheduleStart: string | undefined;
  /** `ScheduleFinish`. */
  scheduleFinish: string | undefined;
  /** `LevelingDelay`. */
  levelingDelay: string | undefined;
  /** `IsOverAllocated`. */
  isOverAllocated: boolean | undefined;
  /** `ActualWork`. */
  actualWork: string | undefined;
  /** `ActualUsage`. */
  actualUsage: number | undefined;
  /** `RemainingWork`. */
  remainingWork: string | undefined;
  /** `RemainingUsage`. */
  remainingUsage: number | undefined;
  /** `Completion`. */
  completion: number | undefined;
}
"#;

#[wasm_bindgen]
impl IfcModel {
    /// Every construction resource, in file order.
    #[wasm_bindgen(js_name = resources, unchecked_return_type = "ConstructionResource[]")]
    pub fn resources_js(&self) -> Result<Array, JsValue> {
        let found = self.0.resources().map_err(js_error)?;
        Ok(records::records_to_js(&to_records(&found)))
    }

    /// Every inventory, in file order.
    #[wasm_bindgen(js_name = inventories, unchecked_return_type = "Inventory[]")]
    pub fn inventories_js(&self) -> Result<Array, JsValue> {
        let found = self.0.inventories().map_err(js_error)?;
        Ok(records::records_to_js(&to_records(&found)))
    }
}
