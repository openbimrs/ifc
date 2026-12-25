//! Approvals, constraints and controls (#491).

use js_sys::Array;
use openbim_ifc_binding_core::record::to_records;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::JsValue;

use super::IfcModel;
use crate::error::js_error;
use crate::records;

#[wasm_bindgen(typescript_custom_section)]
const IFC_GOVERNANCE_TYPES: &'static str = r#"
/** An `IfcPermit`, `IfcProjectOrder`, `IfcActionRequest` or `IfcPerformanceHistory`. */
export interface Control {
  /** Its entity id. */
  id: bigint;
  /** `GlobalId`. */
  globalId: string | undefined;
  /** Its entity type, upper-case. */
  typeName: string;
  /** `Name`. */
  name: string | undefined;
  /** `Description`. */
  description: string | undefined;
  /** `ObjectType`. */
  objectType: string | undefined;
  /** `Identification`, or the IFC2X3 `PermitID`, `RequestID` or `ID`. */
  identification: string | undefined;
  /** `PredefinedType`. */
  predefinedType: string | undefined;
  /** `Status`. */
  status: string | undefined;
  /** `LongDescription`. */
  longDescription: string | undefined;
  /** A performance history's `LifeCyclePhase`. */
  lifeCyclePhase: string | undefined;
  /** Objects it governs (`IfcRelAssignsToControl`), in file order. */
  objects: bigint[];
}

/** An `IfcMetric` or `IfcObjective`. */
export interface Constraint {
  /** Its entity id. */
  id: bigint;
  /** Its entity type, upper-case: `IFCMETRIC` or `IFCOBJECTIVE`. */
  typeName: string;
  /** `Name`. */
  name: string;
  /** `Description`. */
  description: string | undefined;
  /** `ConstraintGrade`, such as `HARD`. */
  grade: string;
  /** `UserDefinedGrade`. */
  userDefinedGrade: string | undefined;
  /** `ConstraintSource`. */
  source: string | undefined;
  /** `CreatingActor`. */
  creatingActor: bigint | undefined;
  /** `CreationTime`: ISO 8601 text, or in IFC2X3 a reference to a date record. */
  creationTime: IfcValue | undefined;
  /** A metric's `Benchmark`, such as `LESSTHANOREQUALTO`. */
  benchmark: string | undefined;
  /** A metric's `ValueSource`. */
  valueSource: string | undefined;
  /** A metric's `DataValue`, typed, or a reference to a table or value. */
  dataValue: IfcValue | undefined;
  /** A metric's `ReferencePath`: the `IfcReference` to what it measures. */
  referencePath: bigint | undefined;
  /** An objective's `ObjectiveQualifier`, such as `CODECOMPLIANCE`. */
  qualifier: string | undefined;
  /** An objective's `UserDefinedQualifier`. */
  userDefinedQualifier: string | undefined;
  /** An objective's `LogicalAggregator`: how its benchmarks combine. */
  logicalAggregator: string | undefined;
  /** An objective's `BenchmarkValues`, in authored order. */
  benchmarkValues: bigint[];
  /** Objects it applies to (`IfcRelAssociatesConstraint`), in file order. */
  objects: bigint[];
  /** Resources it applies to (`IfcResourceConstraintRelationship`), in file order. */
  resources: bigint[];
}

/** An `IfcApproval`. */
export interface Approval {
  /** Its entity id. */
  id: bigint;
  /** `Identifier`. */
  identifier: string | undefined;
  /** `Name`. */
  name: string | undefined;
  /** `Description`. */
  description: string | undefined;
  /** `TimeOfApproval`: ISO 8601 text, or in IFC2X3 a reference to a date record. */
  timeOfApproval: IfcValue | undefined;
  /** `Status`. */
  status: string | undefined;
  /** `Level`. */
  level: string | undefined;
  /** `Qualifier`. */
  qualifier: string | undefined;
  /** `RequestingApproval`: the actor who asked. */
  requestingApproval: bigint | undefined;
  /** `GivingApproval`: the actor who agrees. */
  givingApproval: bigint | undefined;
  /** Objects it applies to (`IfcRelAssociatesApproval`), in file order. */
  objects: bigint[];
  /** Resources it applies to (`IfcResourceApprovalRelationship`), in file order. */
  resources: bigint[];
  /** Approvals related to it (`IfcApprovalRelationship`), in file order. */
  relatedApprovals: bigint[];
}
"#;

#[wasm_bindgen]
impl IfcModel {
    /// Every approval, in file order.
    #[wasm_bindgen(js_name = approvals, unchecked_return_type = "Approval[]")]
    pub fn approvals_js(&self) -> Result<Array, JsValue> {
        let found = self.0.approvals().map_err(js_error)?;
        Ok(records::records_to_js(&to_records(&found)))
    }

    /// Every metric and objective, in id order.
    #[wasm_bindgen(js_name = constraints, unchecked_return_type = "Constraint[]")]
    pub fn constraints_js(&self) -> Result<Array, JsValue> {
        let found = self.0.constraints().map_err(js_error)?;
        Ok(records::records_to_js(&to_records(&found)))
    }

    /// Every permit, project order, action request and performance history, in
    /// id order.
    #[wasm_bindgen(js_name = controls, unchecked_return_type = "Control[]")]
    pub fn controls_js(&self) -> Result<Array, JsValue> {
        let found = self.0.controls().map_err(js_error)?;
        Ok(records::records_to_js(&to_records(&found)))
    }
}
