//! Structural analysis models (feature `structural`, #491): what is analysed,
//! how it is supported, the loads on it and the reactions stated for them.
//!
//! The facade's `structural` readers, against the declared release; an
//! attribute the release does not have is absent. Nothing is computed, combined
//! or converted: every number is in the unit the project assigns its measure.
//! The readers are strict: the first record that does not fit its release
//! refuses the call and is named. A release other than IFC2X3, IFC4 or IFC4X3
//! is refused with `unsupported-schema`.

use crate::value::Tagged;
use crate::{BindingError, IfcModel};

/// Everything the file states for structural analysis, each list in file order.
#[derive(Debug, Clone, PartialEq)]
pub struct StructuralAnalysis {
    /// `IfcStructuralAnalysisModel`s.
    pub models: Vec<AnalysisModel>,
    /// `IfcStructuralLoadGroup`s, load cases included.
    pub load_groups: Vec<LoadGroup>,
    /// `IfcStructuralResultGroup`s.
    pub result_groups: Vec<ResultGroup>,
    /// `IfcStructuralMember`s.
    pub members: Vec<StructuralMember>,
    /// `IfcStructuralConnection`s: supports and joints.
    pub connections: Vec<StructuralConnection>,
    /// `IfcRelConnectsStructuralMember`s: which connection holds which member.
    pub member_connections: Vec<MemberConnection>,
    /// `IfcStructuralActivity`s: actions and reactions.
    pub activities: Vec<StructuralActivity>,
    /// `IfcStructuralLoad`s, which the activities name.
    pub loads: Vec<StructuralLoad>,
}

/// An `IfcStructuralAnalysisModel`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalysisModel {
    /// Its entity id.
    pub id: u64,
    /// `GlobalId`.
    pub global_id: Option<String>,
    /// `Name`.
    pub name: Option<String>,
    /// `ObjectType`.
    pub object_type: Option<String>,
    /// `PredefinedType`, such as `LOADING_3D`.
    pub predefined_type: String,
    /// `OrientationOf2DPlane`.
    pub orientation_of_2d_plane: Option<u64>,
    /// `LoadedBy`: its load groups.
    pub loaded_by: Vec<u64>,
    /// `HasResults`: its result groups.
    pub result_groups: Vec<u64>,
    /// `SharedPlacement`; not in IFC2X3.
    pub shared_placement: Option<u64>,
    /// The members and connections grouped in it (`IfcRelAssignsToGroup`).
    pub items: Vec<u64>,
}

/// An `IfcStructuralLoadGroup` or `IfcStructuralLoadCase`.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadGroup {
    /// Its entity id.
    pub id: u64,
    /// `GlobalId`.
    pub global_id: Option<String>,
    /// Its entity type, upper-case.
    pub type_name: String,
    /// `Name`.
    pub name: Option<String>,
    /// `PredefinedType`, such as `LOAD_CASE`.
    pub predefined_type: String,
    /// `ActionType`, such as `PERMANENT_G`.
    pub action_type: String,
    /// `ActionSource`, such as `SNOW_S`.
    pub action_source: String,
    /// `Coefficient`.
    pub coefficient: Option<f64>,
    /// `Purpose`.
    pub purpose: Option<String>,
    /// The actions or load groups grouped in it (`IfcRelAssignsToGroup`).
    pub items: Vec<u64>,
}

/// An `IfcStructuralResultGroup`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultGroup {
    /// Its entity id.
    pub id: u64,
    /// `GlobalId`.
    pub global_id: Option<String>,
    /// `Name`.
    pub name: Option<String>,
    /// `TheoryType`, such as `FIRST_ORDER_THEORY`.
    pub theory_type: String,
    /// `ResultForLoadGroup`.
    pub result_for_load_group: Option<u64>,
    /// `IsLinear`.
    pub is_linear: bool,
    /// The reactions grouped in it (`IfcRelAssignsToGroup`).
    pub items: Vec<u64>,
}

/// An `IfcStructuralCurveMember` or `IfcStructuralSurfaceMember`.
#[derive(Debug, Clone, PartialEq)]
pub struct StructuralMember {
    /// Its entity id.
    pub id: u64,
    /// `GlobalId`.
    pub global_id: Option<String>,
    /// Its entity type, upper-case.
    pub type_name: String,
    /// `Name`.
    pub name: Option<String>,
    /// `PredefinedType`, such as `RIGID_JOINED_MEMBER` or `SHELL`.
    pub predefined_type: String,
    /// A curve member's `Axis`, the direction of its local z; not in IFC2X3.
    pub axis: Option<u64>,
    /// A surface member's `Thickness`.
    pub thickness: Option<f64>,
}

/// An `IfcStructuralPointConnection`, `IfcStructuralCurveConnection` or
/// `IfcStructuralSurfaceConnection`.
#[derive(Debug, Clone, PartialEq)]
pub struct StructuralConnection {
    /// Its entity id.
    pub id: u64,
    /// `GlobalId`.
    pub global_id: Option<String>,
    /// Its entity type, upper-case.
    pub type_name: String,
    /// `Name`.
    pub name: Option<String>,
    /// `AppliedCondition`: how it is supported.
    pub applied_condition: Option<BoundaryCondition>,
}

/// An `IfcRelConnectsStructuralMember`.
#[derive(Debug, Clone, PartialEq)]
pub struct MemberConnection {
    /// Its entity id.
    pub id: u64,
    /// `RelatingStructuralMember`.
    pub member: u64,
    /// `RelatedStructuralConnection`.
    pub connection: u64,
    /// `AppliedCondition`: how the member is held at the connection, such as a
    /// hinge.
    pub applied_condition: Option<BoundaryCondition>,
    /// `AdditionalConditions`: an `IfcStructuralConnectionCondition`.
    pub additional_conditions: Option<u64>,
    /// `SupportedLength`.
    pub supported_length: Option<f64>,
    /// `ConditionCoordinateSystem`.
    pub coordinate_system: Option<u64>,
}

/// An `IfcBoundaryCondition`. A stiffness is a real, or from IFC4 on a boolean:
/// true is rigid, false is free.
#[derive(Debug, Clone, PartialEq)]
pub struct BoundaryCondition {
    /// Its entity id.
    pub id: u64,
    /// Its entity type, upper-case: at a node, along an edge or on a face.
    pub type_name: String,
    /// `Name`.
    pub name: Option<String>,
    /// Stiffness against moving along X.
    pub translational_x: Option<Tagged>,
    /// Along Y.
    pub translational_y: Option<Tagged>,
    /// Along Z.
    pub translational_z: Option<Tagged>,
    /// Stiffness against turning about X; none on a face.
    pub rotational_x: Option<Tagged>,
    /// About Y.
    pub rotational_y: Option<Tagged>,
    /// About Z.
    pub rotational_z: Option<Tagged>,
    /// `WarpingStiffness` of an `IfcBoundaryNodeConditionWarping`.
    pub warping: Option<Tagged>,
}

/// An `IfcStructuralAction` or `IfcStructuralReaction`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructuralActivity {
    /// Its entity id.
    pub id: u64,
    /// `GlobalId`.
    pub global_id: Option<String>,
    /// Its entity type, upper-case, such as `IFCSTRUCTURALPOINTACTION`.
    pub type_name: String,
    /// `Name`.
    pub name: Option<String>,
    /// Whether it is a reaction, not an action.
    pub is_reaction: bool,
    /// The member, connection or element it acts on
    /// (`IfcRelConnectsStructuralActivity`).
    pub target: Option<u64>,
    /// `AppliedLoad`: one of the loads.
    pub load: u64,
    /// `GlobalOrLocal`: `GLOBAL_COORDS` or `LOCAL_COORDS`.
    pub coordinate_system: String,
    /// `PredefinedType`, such as `CONST`; not of a point activity.
    pub predefined_type: Option<String>,
    /// An action's `DestabilizingLoad`.
    pub destabilizing_load: Option<bool>,
    /// `ProjectedOrTrue`, such as `TRUE_LENGTH`.
    pub projected_or_true: Option<String>,
    /// IFC2X3 `CausedBy`: the reaction that causes the action.
    pub caused_by: Option<u64>,
}

/// An `IfcStructuralLoad`.
#[derive(Debug, Clone, PartialEq)]
pub struct StructuralLoad {
    /// Its entity id.
    pub id: u64,
    /// Its entity type, upper-case, such as `IFCSTRUCTURALLOADSINGLEFORCE`.
    pub type_name: String,
    /// `Name`.
    pub name: Option<String>,
    /// Its stated numbers, in the order of its attributes; an unset one is not
    /// listed.
    pub components: Vec<LoadComponent>,
    /// The loads of an `IfcStructuralLoadConfiguration`, in order.
    pub values: Vec<u64>,
    /// Where each of `values` acts, when stated.
    pub locations: Vec<LoadLocation>,
}

/// One number of a load.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadComponent {
    /// The attribute, such as `ForceZ`.
    pub name: String,
    /// Its value.
    pub value: f64,
}

/// Where one load of a configuration acts.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadLocation {
    /// One length along a curve, or two on a surface.
    pub coordinates: Vec<f64>,
}

impl IfcModel {
    /// Every structural analysis model with its groups, members, supports,
    /// actions, reactions and loads, as the file states them.
    ///
    /// Refused with `unsupported-schema`, `invalid-model` for a record that
    /// does not fit its release, `missing-reference` for one that names an
    /// entity the file lacks, and without the `structural` feature
    /// `feature-disabled`.
    pub fn structural_analysis(&self) -> Result<StructuralAnalysis, BindingError> {
        #[cfg(feature = "structural")]
        {
            read::analysis(self)
        }
        #[cfg(not(feature = "structural"))]
        {
            Err(BindingError::FeatureDisabled("structural"))
        }
    }
}

#[cfg(feature = "structural")]
mod read;
mod records;
