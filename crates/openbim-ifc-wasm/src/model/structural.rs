//! Structural analysis models (#491).

use openbim_ifc_binding_core::ToRecord;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::JsValue;

use super::IfcModel;
use crate::error::js_error;
use crate::records;

#[wasm_bindgen(typescript_custom_section)]
const IFC_STRUCTURAL_TYPES: &'static str = r#"
/** Everything the file states for structural analysis, each list in file order. */
export interface StructuralAnalysis {
  /** `IfcStructuralAnalysisModel`s. */
  models: AnalysisModel[];
  /** `IfcStructuralLoadGroup`s, load cases included. */
  loadGroups: LoadGroup[];
  /** `IfcStructuralResultGroup`s. */
  resultGroups: ResultGroup[];
  /** `IfcStructuralMember`s. */
  members: StructuralMember[];
  /** `IfcStructuralConnection`s: supports and joints. */
  connections: StructuralConnection[];
  /** `IfcRelConnectsStructuralMember`s: which connection holds which member. */
  memberConnections: MemberConnection[];
  /** `IfcStructuralActivity`s: actions and reactions. */
  activities: StructuralActivity[];
  /** `IfcStructuralLoad`s, which the activities name. */
  loads: StructuralLoad[];
}

/** An `IfcStructuralLoad`. */
export interface StructuralLoad {
  /** Its entity id. */
  id: bigint;
  /** Its entity type, upper-case, such as `IFCSTRUCTURALLOADSINGLEFORCE`. */
  typeName: string;
  /** `Name`. */
  name: string | undefined;
  /** Its stated numbers, in the order of its attributes; an unset one is not listed. */
  components: LoadComponent[];
  /** The loads of an `IfcStructuralLoadConfiguration`, in order. */
  values: bigint[];
  /** Where each of `values` acts, when stated. */
  locations: LoadLocation[];
}

/** Where one load of a configuration acts. */
export interface LoadLocation {
  /** One length along a curve, or two on a surface. */
  coordinates: number[];
}

/** One number of a load. */
export interface LoadComponent {
  /** The attribute, such as `ForceZ`. */
  name: string;
  /** Its value. */
  value: number;
}

/** An `IfcStructuralAction` or `IfcStructuralReaction`. */
export interface StructuralActivity {
  /** Its entity id. */
  id: bigint;
  /** `GlobalId`. */
  globalId: string | undefined;
  /** Its entity type, upper-case, such as `IFCSTRUCTURALPOINTACTION`. */
  typeName: string;
  /** `Name`. */
  name: string | undefined;
  /** Whether it is a reaction, not an action. */
  isReaction: boolean;
  /** The member, connection or element it acts on (`IfcRelConnectsStructuralActivity`). */
  target: bigint | undefined;
  /** `AppliedLoad`: one of the loads. */
  load: bigint;
  /** `GlobalOrLocal`: `GLOBAL_COORDS` or `LOCAL_COORDS`. */
  coordinateSystem: string;
  /** `PredefinedType`, such as `CONST`; not of a point activity. */
  predefinedType: string | undefined;
  /** An action's `DestabilizingLoad`. */
  destabilizingLoad: boolean | undefined;
  /** `ProjectedOrTrue`, such as `TRUE_LENGTH`. */
  projectedOrTrue: string | undefined;
  /** IFC2X3 `CausedBy`: the reaction that causes the action. */
  causedBy: bigint | undefined;
}

/** An `IfcRelConnectsStructuralMember`. */
export interface MemberConnection {
  /** Its entity id. */
  id: bigint;
  /** `RelatingStructuralMember`. */
  member: bigint;
  /** `RelatedStructuralConnection`. */
  connection: bigint;
  /** `AppliedCondition`: how the member is held at the connection, such as a hinge. */
  appliedCondition: BoundaryCondition | undefined;
  /** `AdditionalConditions`: an `IfcStructuralConnectionCondition`. */
  additionalConditions: bigint | undefined;
  /** `SupportedLength`. */
  supportedLength: number | undefined;
  /** `ConditionCoordinateSystem`. */
  coordinateSystem: bigint | undefined;
}

/** An `IfcStructuralPointConnection`, `IfcStructuralCurveConnection` or `IfcStructuralSurfaceConnection`. */
export interface StructuralConnection {
  /** Its entity id. */
  id: bigint;
  /** `GlobalId`. */
  globalId: string | undefined;
  /** Its entity type, upper-case. */
  typeName: string;
  /** `Name`. */
  name: string | undefined;
  /** `AppliedCondition`: how it is supported. */
  appliedCondition: BoundaryCondition | undefined;
}

/** An `IfcBoundaryCondition`. A stiffness is a real, or from IFC4 on a boolean: true is rigid, false is free. */
export interface BoundaryCondition {
  /** Its entity id. */
  id: bigint;
  /** Its entity type, upper-case: at a node, along an edge or on a face. */
  typeName: string;
  /** `Name`. */
  name: string | undefined;
  /** Stiffness against moving along X. */
  translationalX: IfcValue | undefined;
  /** Along Y. */
  translationalY: IfcValue | undefined;
  /** Along Z. */
  translationalZ: IfcValue | undefined;
  /** Stiffness against turning about X; none on a face. */
  rotationalX: IfcValue | undefined;
  /** About Y. */
  rotationalY: IfcValue | undefined;
  /** About Z. */
  rotationalZ: IfcValue | undefined;
  /** `WarpingStiffness` of an `IfcBoundaryNodeConditionWarping`. */
  warping: IfcValue | undefined;
}

/** An `IfcStructuralCurveMember` or `IfcStructuralSurfaceMember`. */
export interface StructuralMember {
  /** Its entity id. */
  id: bigint;
  /** `GlobalId`. */
  globalId: string | undefined;
  /** Its entity type, upper-case. */
  typeName: string;
  /** `Name`. */
  name: string | undefined;
  /** `PredefinedType`, such as `RIGID_JOINED_MEMBER` or `SHELL`. */
  predefinedType: string;
  /** A curve member's `Axis`, the direction of its local z; not in IFC2X3. */
  axis: bigint | undefined;
  /** A surface member's `Thickness`. */
  thickness: number | undefined;
}

/** An `IfcStructuralResultGroup`. */
export interface ResultGroup {
  /** Its entity id. */
  id: bigint;
  /** `GlobalId`. */
  globalId: string | undefined;
  /** `Name`. */
  name: string | undefined;
  /** `TheoryType`, such as `FIRST_ORDER_THEORY`. */
  theoryType: string;
  /** `ResultForLoadGroup`. */
  resultForLoadGroup: bigint | undefined;
  /** `IsLinear`. */
  isLinear: boolean;
  /** The reactions grouped in it (`IfcRelAssignsToGroup`). */
  items: bigint[];
}

/** An `IfcStructuralLoadGroup` or `IfcStructuralLoadCase`. */
export interface LoadGroup {
  /** Its entity id. */
  id: bigint;
  /** `GlobalId`. */
  globalId: string | undefined;
  /** Its entity type, upper-case. */
  typeName: string;
  /** `Name`. */
  name: string | undefined;
  /** `PredefinedType`, such as `LOAD_CASE`. */
  predefinedType: string;
  /** `ActionType`, such as `PERMANENT_G`. */
  actionType: string;
  /** `ActionSource`, such as `SNOW_S`. */
  actionSource: string;
  /** `Coefficient`. */
  coefficient: number | undefined;
  /** `Purpose`. */
  purpose: string | undefined;
  /** The actions or load groups grouped in it (`IfcRelAssignsToGroup`). */
  items: bigint[];
}

/** An `IfcStructuralAnalysisModel`. */
export interface AnalysisModel {
  /** Its entity id. */
  id: bigint;
  /** `GlobalId`. */
  globalId: string | undefined;
  /** `Name`. */
  name: string | undefined;
  /** `ObjectType`. */
  objectType: string | undefined;
  /** `PredefinedType`, such as `LOADING_3D`. */
  predefinedType: string;
  /** `OrientationOf2DPlane`. */
  orientationOf2dPlane: bigint | undefined;
  /** `LoadedBy`: its load groups. */
  loadedBy: bigint[];
  /** `HasResults`: its result groups. */
  resultGroups: bigint[];
  /** `SharedPlacement`; not in IFC2X3. */
  sharedPlacement: bigint | undefined;
  /** The members and connections grouped in it (`IfcRelAssignsToGroup`). */
  items: bigint[];
}
"#;

#[wasm_bindgen]
impl IfcModel {
    /// Every structural analysis model with its groups, members, supports,
    /// actions, reactions and loads, as the file states them.
    #[wasm_bindgen(js_name = structuralAnalysis, unchecked_return_type = "StructuralAnalysis")]
    pub fn structural_analysis_js(&self) -> Result<JsValue, JsValue> {
        let found = self.0.structural_analysis().map_err(js_error)?;
        Ok(records::record_to_js(&found.to_record()))
    }
}
