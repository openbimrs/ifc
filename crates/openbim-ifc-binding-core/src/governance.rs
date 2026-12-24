//! Approvals, constraints and controls (feature `governance`, #491): what has
//! been agreed, what is demanded, and the permits, orders and requests work is
//! done under, each with the objects it applies to.
//!
//! The facade's `approval`, `constraint` and `control` readers, against the
//! declared release; an attribute the release does not have is absent. They are
//! strict: the first record that does not fit its release refuses the call,
//! naming it, rather than being skipped. A release other than IFC2X3, IFC4 or
//! IFC4X3 is refused with `unsupported-schema`.

use crate::value::Tagged;
use crate::{BindingError, IfcModel};

/// An `IfcApproval`.
#[derive(Debug, Clone, PartialEq)]
pub struct Approval {
    /// Its entity id.
    pub id: u64,
    /// `Identifier`.
    pub identifier: Option<String>,
    /// `Name`.
    pub name: Option<String>,
    /// `Description`.
    pub description: Option<String>,
    /// `TimeOfApproval`: ISO 8601 text, or in IFC2X3 a reference to a date
    /// record.
    pub time_of_approval: Option<Tagged>,
    /// `Status`.
    pub status: Option<String>,
    /// `Level`.
    pub level: Option<String>,
    /// `Qualifier`.
    pub qualifier: Option<String>,
    /// `RequestingApproval`: the actor who asked.
    pub requesting_approval: Option<u64>,
    /// `GivingApproval`: the actor who agrees.
    pub giving_approval: Option<u64>,
    /// Objects it applies to (`IfcRelAssociatesApproval`), in file order.
    pub objects: Vec<u64>,
    /// Resources it applies to (`IfcResourceApprovalRelationship`), in file
    /// order.
    pub resources: Vec<u64>,
    /// Approvals related to it (`IfcApprovalRelationship`), in file order.
    pub related_approvals: Vec<u64>,
}

/// An `IfcMetric` or `IfcObjective`.
#[derive(Debug, Clone, PartialEq)]
pub struct Constraint {
    /// Its entity id.
    pub id: u64,
    /// Its entity type, upper-case: `IFCMETRIC` or `IFCOBJECTIVE`.
    pub type_name: String,
    /// `Name`.
    pub name: String,
    /// `Description`.
    pub description: Option<String>,
    /// `ConstraintGrade`, such as `HARD`.
    pub grade: String,
    /// `UserDefinedGrade`.
    pub user_defined_grade: Option<String>,
    /// `ConstraintSource`.
    pub source: Option<String>,
    /// `CreatingActor`.
    pub creating_actor: Option<u64>,
    /// `CreationTime`: ISO 8601 text, or in IFC2X3 a reference to a date
    /// record.
    pub creation_time: Option<Tagged>,
    /// A metric's `Benchmark`, such as `LESSTHANOREQUALTO`.
    pub benchmark: Option<String>,
    /// A metric's `ValueSource`.
    pub value_source: Option<String>,
    /// A metric's `DataValue`, typed, or a reference to a table or value.
    pub data_value: Option<Tagged>,
    /// A metric's `ReferencePath`: the `IfcReference` to what it measures.
    pub reference_path: Option<u64>,
    /// An objective's `ObjectiveQualifier`, such as `CODECOMPLIANCE`.
    pub qualifier: Option<String>,
    /// An objective's `UserDefinedQualifier`.
    pub user_defined_qualifier: Option<String>,
    /// An objective's `LogicalAggregator`: how its benchmarks combine.
    pub logical_aggregator: Option<String>,
    /// An objective's `BenchmarkValues`, in authored order.
    pub benchmark_values: Vec<u64>,
    /// Objects it applies to (`IfcRelAssociatesConstraint`), in file order.
    pub objects: Vec<u64>,
    /// Resources it applies to (`IfcResourceConstraintRelationship`), in file
    /// order.
    pub resources: Vec<u64>,
}

/// An `IfcPermit`, `IfcProjectOrder`, `IfcActionRequest` or
/// `IfcPerformanceHistory`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Control {
    /// Its entity id.
    pub id: u64,
    /// `GlobalId`.
    pub global_id: Option<String>,
    /// Its entity type, upper-case.
    pub type_name: String,
    /// `Name`.
    pub name: Option<String>,
    /// `Description`.
    pub description: Option<String>,
    /// `ObjectType`.
    pub object_type: Option<String>,
    /// `Identification`, or the IFC2X3 `PermitID`, `RequestID` or `ID`.
    pub identification: Option<String>,
    /// `PredefinedType`.
    pub predefined_type: Option<String>,
    /// `Status`.
    pub status: Option<String>,
    /// `LongDescription`.
    pub long_description: Option<String>,
    /// A performance history's `LifeCyclePhase`.
    pub life_cycle_phase: Option<String>,
    /// Objects it governs (`IfcRelAssignsToControl`), in file order.
    pub objects: Vec<u64>,
}

impl IfcModel {
    /// Every approval, in file order.
    ///
    /// Refused with `unsupported-schema`, `invalid-model` for a record that
    /// does not fit its release, `missing-reference` for one that names an
    /// entity the file lacks, and without the `governance` feature
    /// `feature-disabled`.
    pub fn approvals(&self) -> Result<Vec<Approval>, BindingError> {
        #[cfg(feature = "governance")]
        {
            read::approvals(&self.inner)
        }
        #[cfg(not(feature = "governance"))]
        {
            Err(BindingError::FeatureDisabled("governance"))
        }
    }

    /// Every metric and objective, in id order. Refused as
    /// [`Self::approvals`] is.
    pub fn constraints(&self) -> Result<Vec<Constraint>, BindingError> {
        #[cfg(feature = "governance")]
        {
            read::constraints(&self.inner)
        }
        #[cfg(not(feature = "governance"))]
        {
            Err(BindingError::FeatureDisabled("governance"))
        }
    }

    /// Every permit, project order, action request and performance history, in
    /// id order. Refused as [`Self::approvals`] is.
    pub fn controls(&self) -> Result<Vec<Control>, BindingError> {
        #[cfg(feature = "governance")]
        {
            read::controls(&self.inner)
        }
        #[cfg(not(feature = "governance"))]
        {
            Err(BindingError::FeatureDisabled("governance"))
        }
    }
}

#[cfg(feature = "governance")]
mod read;
mod records;
