//! Alignments of roads and railways (#491).

use js_sys::Array;
use openbim_ifc_binding_core::record::to_records;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::JsValue;

use super::IfcModel;
use crate::error::js_error;
use crate::records;

#[wasm_bindgen(typescript_custom_section)]
const IFC_ALIGNMENTS_TYPES: &'static str = r#"
/** An `IfcAlignment`. */
export interface Alignment {
  /** Its entity id. */
  id: bigint;
  /** `GlobalId`. */
  globalId: string | undefined;
  /** `Name`. */
  name: string | undefined;
  /** The alignment it is a part of (`IfcRelAggregates`). */
  parent: bigint | undefined;
  /** Alignments that are part of it, such as one per track. */
  children: bigint[];
  /** The `IfcAlignmentHorizontal` that governs it: its own, or for a child without one its parent's. */
  horizontalLayout: bigint | undefined;
  /** The segments of its own horizontal layout, in order; the last has no length. */
  horizontal: HorizontalSegment[];
  /** The segments of its vertical layout. */
  vertical: VerticalSegment[];
  /** The segments of its cant layout. */
  cant: CantSegment[];
  /** `RailHeadDistance` of the cant layout, metres. */
  railHeadDistance: number | undefined;
  /** Its stationing: where which station applies, ascending. */
  stations: AlignmentStation[];
  /** Products it positions (`IfcRelPositions`), referents included. */
  positioned: bigint[];
}

/** An `IfcReferent` with a `Pset_Stationing`. */
export interface AlignmentStation {
  /** The `IfcReferent`. */
  referent: bigint;
  /** Where it is, metres along the alignment. */
  distance: number;
  /** `Station`: what is counted from here on, metres. */
  station: number;
  /** `IncomingStation`: what was counted up to here, at a station equation. */
  incomingStation: number | undefined;
  /** `HasIncreasingStation`; true when it is not stated. */
  isIncreasing: boolean;
}

/** An `IfcAlignmentCantSegment`. */
export interface CantSegment {
  /** Its entity id. */
  id: bigint;
  /** `PredefinedType`, such as `CONSTANTCANT` or `LINEARTRANSITION`. */
  predefinedType: string;
  /** `StartDistAlong`, metres along the horizontal layout. */
  startDistance: number;
  /** `HorizontalLength`, metres. */
  length: number;
  /** `StartCantLeft`, metres. */
  startCantLeft: number;
  /** `EndCantLeft`; unset when the cant stays. */
  endCantLeft: number | undefined;
  /** `StartCantRight`, metres. */
  startCantRight: number;
  /** `EndCantRight`; unset when the cant stays. */
  endCantRight: number | undefined;
}

/** An `IfcAlignmentVerticalSegment`. */
export interface VerticalSegment {
  /** Its entity id. */
  id: bigint;
  /** `PredefinedType`, such as `CONSTANTGRADIENT` or `PARABOLICARC`. */
  predefinedType: string;
  /** `StartDistAlong`, metres along the horizontal layout. */
  startDistance: number;
  /** `HorizontalLength`, metres. */
  length: number;
  /** `StartHeight`, metres. */
  startHeight: number;
  /** `StartGradient`: 0.02 rises 2 %. */
  startGradient: number;
  /** `EndGradient`. */
  endGradient: number;
  /** `RadiusOfCurvature` of an arc, metres. */
  radiusOfCurvature: number | undefined;
}

/** An `IfcAlignmentHorizontalSegment`. */
export interface HorizontalSegment {
  /** Its entity id. */
  id: bigint;
  /** `PredefinedType`, such as `LINE`, `CIRCULARARC` or `CLOTHOID`. */
  predefinedType: string;
  /** `StartPoint`: x and y, metres. */
  startPoint: number[];
  /** `StartDirection`, radians from the x axis. */
  startDirection: number;
  /** `StartRadiusOfCurvature`, metres; 0 is straight, positive turns left. */
  startRadius: number;
  /** `EndRadiusOfCurvature`. */
  endRadius: number;
  /** `SegmentLength`, metres. */
  length: number;
  /** `GravityCenterLineHeight` of a Viennese bend, metres. */
  gravityCenterLineHeight: number | undefined;
}
"#;

#[wasm_bindgen]
impl IfcModel {
    /// Every alignment, in file order, with its layouts and stationing.
    #[wasm_bindgen(js_name = alignments, unchecked_return_type = "Alignment[]")]
    pub fn alignments_js(&self) -> Result<Array, JsValue> {
        let found = self.0.alignments().map_err(js_error)?;
        Ok(records::records_to_js(&to_records(&found)))
    }
}
