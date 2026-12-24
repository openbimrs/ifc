//! The tools that take a whole model (#801): `runTool`.

use js_sys::{Array, Object, Reflect, Uint8Array};
use openbim_ifc_binding_core::{BindingError, Plain, ToRecord, ToolInput, ToolOutcome};
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::{JsCast, JsValue};

use super::IfcModel;
use crate::error::js_error;
use crate::records;
use crate::value::plain_from_js;

#[wasm_bindgen(typescript_custom_section)]
const TOOL_TYPES: &'static str = r#"
/** The tools of `IfcModel.runTool` and their arguments. Lengths are metres. */
export interface ToolArguments {
  /** New GlobalIds for the unusable ones, or for all. */
  "global-ids": { all?: boolean };
  /** Move the building; `turn` in degrees, counter-clockwise, before it. */
  move: { by?: [number, number, number]; turn?: number };
  /** Measure the model from another point; the building stays on the map. */
  origin: { at: [number, number, number] };
  /** Reset the origin of the representation contexts. */
  "context-origin": { keep: "numbers" | "positions" };
  /** Take far-off coordinates out of the shapes. */
  "absolute-coordinates": { beyond?: number };
  migrate: { to: "ifc2x3" | "ifc4" | "ifc4x3" };
  /** Keep only the elements selectors select. */
  extract: { include?: string | string[]; exclude?: string | string[] };
  /** Join another model; by `runToolWith`. */
  merge: { separate?: boolean };
  /** A STEP file for each storey. */
  split: {};
  /** What is wrong with a valid model; by `runToolWith` beside a reference. */
  doctor: { fix?: string };
  /** What a cost item comes to. */
  cost: { item: bigint | number; quantity?: string; on?: string };
  /** What a construction resource has to do. */
  work: { resource: bigint | number };
  "export-costs": {
    schedule?: bigint | number;
    format?: "csv" | "tsv" | "xlsx";
    quantity?: string;
    on?: string;
  };
  /** A cost schedule from the table `data`. */
  "import-costs": {
    name?: string;
    format?: "csv" | "tsv" | "xlsx";
    predefinedType?: string;
    decimalComma?: boolean;
  };
  "export-plan": { schedule?: bigint | number; format: "msproject" | "p6" };
  /** A work schedule from the XML `data`. */
  "import-plan": { created?: string };
  /** COBie 2.4 sheets, checked for a handover. */
  "export-cobie": {
    format?: "xlsx" | "csv";
    phase?: "design" | "construction";
    include?: string | string[];
    attributeCategory?: string;
  };
}

/** A tool's arguments; `dryRun` reports what would change. */
export type ToolArgumentsOf<T extends keyof ToolArguments> = ToolArguments[T] & {
  dryRun?: boolean;
};

/** Entities a tool changed in one way. */
export interface ToolChange {
  what: string;
  entities: bigint[];
}

/** Something a tool found or could not carry over. */
export interface ToolNote {
  /** A short name for its kind that stays the same. */
  code: string;
  entities: bigint[];
  message: string;
  /** How `doctor` can fix it, each to pass as `fix`. */
  fixes: string[];
}

/** A number a tool worked out. */
export interface ToolValue {
  name: string;
  entity: bigint | undefined;
  amount: number | undefined;
}

/** What `IfcModel.runTool` did. */
export interface ToolReport {
  tool: string;
  /** Whether the model was changed. */
  applied: boolean;
  /** The schedule an import made. */
  entity: bigint | undefined;
  changes: ToolChange[];
  notes: ToolNote[];
  values: ToolValue[];
  /** The names of the files written. */
  files: string[];
}

/** A tool's report and the files it wrote. */
export interface ToolOutcome {
  report: ToolReport;
  files: { name: string; data: Uint8Array }[];
}
"#;

/// `decimalComma` as the core names it, `decimal_comma`.
fn snake_case(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            out.push('_');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

fn arguments(value: &JsValue) -> Result<Vec<(String, Plain)>, BindingError> {
    if value.is_undefined() || value.is_null() {
        return Ok(Vec::new());
    }
    let wrong = || BindingError::InvalidValue("tool arguments must be an object".into());
    let object = value.dyn_ref::<Object>().ok_or_else(wrong)?;
    let mut found = Vec::new();
    for entry in Object::entries(object).iter() {
        let entry: Array = entry.unchecked_into();
        let value = entry.get(1);
        // An optional argument passed on as it is.
        if value.is_undefined() {
            continue;
        }
        let name = entry.get(0).as_string().ok_or_else(wrong)?;
        found.push((snake_case(&name), plain_from_js(&value)?));
    }
    Ok(found)
}

fn outcome(outcome: &ToolOutcome) -> JsValue {
    let files = Array::new();
    for file in &outcome.files {
        let entry = Object::new();
        // Setting a field of a fresh object cannot fail.
        let _ = Reflect::set(&entry, &"name".into(), &file.name.as_str().into());
        let data = Uint8Array::from(file.data.as_slice());
        let _ = Reflect::set(&entry, &"data".into(), &data);
        files.push(&entry);
    }
    let result = Object::new();
    let report = records::record_to_js(&outcome.report.to_record());
    let _ = Reflect::set(&result, &"report".into(), &report);
    let _ = Reflect::set(&result, &"files".into(), &files);
    result.into()
}

#[wasm_bindgen]
impl IfcModel {
    /// Run a tool that takes a whole model (#801) by name with named
    /// arguments: `ToolArguments` lists them, and each also takes `dryRun`,
    /// which reports what would change. `data` is the table or schedule an
    /// import reads. The answer is the report and the files written; a
    /// refused call leaves the model unchanged.
    ///
    /// The tools are in the package's `@openbim/ifc/mesh` entry; the default
    /// entry throws `feature-disabled`. Throws `invalid-value` for an unknown
    /// tool or argument, and as the tool refuses.
    #[wasm_bindgen(js_name = runTool, unchecked_return_type = "ToolOutcome")]
    pub fn run_tool_js(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "keyof ToolArguments")] name: &str,
        #[wasm_bindgen(
            js_name = args,
            unchecked_param_type = "ToolArgumentsOf<keyof ToolArguments> | undefined"
        )]
        args: &JsValue,
        #[wasm_bindgen(unchecked_param_type = "Uint8Array | undefined")] data: Option<Vec<u8>>,
    ) -> Result<JsValue, JsValue> {
        self.tool(name, args, data.as_deref(), None)
    }

    /// `runTool` with another model: the one `merge` joins, or the reference
    /// of `doctor`. That model is not changed.
    #[wasm_bindgen(js_name = runToolWith, unchecked_return_type = "ToolOutcome")]
    pub fn run_tool_with_js(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "keyof ToolArguments")] name: &str,
        other: &IfcModel,
        #[wasm_bindgen(
            js_name = args,
            unchecked_param_type = "ToolArgumentsOf<keyof ToolArguments> | undefined"
        )]
        args: &JsValue,
    ) -> Result<JsValue, JsValue> {
        self.tool(name, args, None, Some(other))
    }
}

impl IfcModel {
    fn tool(
        &mut self,
        name: &str,
        args: &JsValue,
        data: Option<&[u8]>,
        other: Option<&IfcModel>,
    ) -> Result<JsValue, JsValue> {
        let mut arguments = arguments(args).map_err(js_error)?;
        if name == "import-plan" && !arguments.iter().any(|(name, _)| name == "created") {
            // The module has no clock of its own.
            let now: String = js_sys::Date::new_0().to_iso_string().into();
            let now = now.split('.').next().unwrap_or_default().to_owned();
            arguments.push(("created".to_owned(), Plain::Text(now)));
        }
        let other = other.map(|other| &other.0);
        let done = self
            .0
            .run_tool(name, arguments, ToolInput { data, other })
            .map_err(js_error)?;
        Ok(outcome(&done))
    }
}
