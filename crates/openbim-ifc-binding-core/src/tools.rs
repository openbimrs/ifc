//! The facade's tools (#801): changes to a whole model, diagnosis, costing and
//! the exchange of tables, schedules and handover sheets.
//!
//! [`IfcModel::run_tool`] runs one by name with named arguments and answers
//! with a [`ToolReport`] and the files it wrote, so every host reaches all of
//! them through one call. An argument that is not known, missing or of another
//! kind is refused with `invalid-value`; a name that is no tool too.
//!
//! | Tool | Arguments | Does |
//! | --- | --- | --- |
//! | `global-ids` | `all` | New `GlobalId`s for the unusable ones, or all |
//! | `move` | `by`, `turn` | Moves the building, metres and degrees |
//! | `origin` | `at` | Measures it from another point |
//! | `context-origin` | `keep` (`numbers`, `positions`) | Resets the contexts' origin |
//! | `absolute-coordinates` | `beyond` | Far-off coordinates into the placements |
//! | `migrate` | `to` (`ifc2x3`, `ifc4`, `ifc4x3`) | Another release |
//! | `extract` | `include`, `exclude` (selectors) | Keeps only these elements |
//! | `merge` | `separate`; the other model | Joins the other model |
//! | `split` | | A STEP file for each storey |
//! | `doctor` | `fix`; optionally a reference model | What is wrong with a valid model |
//! | `cost` | `item`, `quantity`, `on` | What a cost item comes to |
//! | `work` | `resource` | What a construction resource has to do |
//! | `export-costs` | `schedule`, `format`, `quantity`, `on` | A cost schedule as a table |
//! | `import-costs` | `name`, `format`, `predefined_type`, `decimal_comma`; data | One from a table |
//! | `export-plan` | `schedule`, `format` (`msproject`, `p6`) | A work schedule as XML |
//! | `import-plan` | `created`; data | One from such XML |
//! | `export-cobie` | `format` (`xlsx`, `csv`), `phase`, `include`, `attribute_category` | COBie 2.4 sheets, checked |
//!
//! Every tool that changes the model takes `dry_run`, which reports what would
//! change. A refused call leaves the model unchanged.

mod args;
#[cfg(feature = "cobie")]
mod cobie;
#[cfg(any(feature = "costing", feature = "cost-sheet"))]
mod costs;
#[cfg(feature = "doctor")]
mod doctor;
#[cfg(feature = "plan-exchange")]
mod plans;
#[cfg(feature = "recipes")]
mod recipes;

use crate::coerce::Plain;
use crate::record::{Field, Record, ToRecord};
use crate::{BindingError, IfcModel};
use args::Args;

/// What a tool did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ToolReport {
    /// Its name.
    pub tool: String,
    /// Whether the model was changed.
    pub applied: bool,
    /// The entity it made: a cost schedule or a work schedule.
    pub entity: Option<u64>,
    /// What it changed, by kind.
    pub changes: Vec<ToolChange>,
    /// What it found or could not carry over.
    pub notes: Vec<ToolNote>,
    /// What it worked out.
    pub values: Vec<ToolValue>,
    /// The names of the files it wrote, in the order of
    /// [`ToolOutcome::files`].
    pub files: Vec<String>,
}

/// Entities changed in one way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolChange {
    /// The way, in words that stay the same.
    pub what: String,
    /// The entities.
    pub entities: Vec<u64>,
}

/// A finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolNote {
    /// A short name for its kind that stays the same.
    pub code: String,
    /// What it is about; empty when it is about no entity.
    pub entities: Vec<u64>,
    /// In words.
    pub message: String,
    /// How `doctor` can fix it, each to pass as `fix`.
    pub fixes: Vec<String>,
}

/// A number worked out.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolValue {
    /// `total`, `quantity`, a cost category, ...
    pub name: String,
    /// The entity that states it, if one does.
    pub entity: Option<u64>,
    /// The number; `None` when the model does not say.
    pub amount: Option<f64>,
}

/// A file a tool wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolFile {
    /// Its name.
    pub name: String,
    /// Its bytes.
    pub data: Vec<u8>,
}

/// What [`IfcModel::run_tool`] gives back.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ToolOutcome {
    /// What was done.
    pub report: ToolReport,
    /// The files written.
    pub files: Vec<ToolFile>,
}

/// What goes into a tool beside its arguments.
#[derive(Debug, Clone, Copy, Default)]
pub struct ToolInput<'a> {
    /// The bytes of a table or a schedule.
    pub data: Option<&'a [u8]>,
    /// Another model: the one to join, or the reference of `doctor`.
    pub other: Option<&'a IfcModel>,
}

impl ToRecord for ToolChange {
    fn to_record(&self) -> Record {
        Record::new(
            "ToolChange",
            vec![
                ("what", Field::Text(self.what.clone())),
                ("entities", Field::ids(self.entities.iter().copied())),
            ],
        )
    }
}

impl ToRecord for ToolNote {
    fn to_record(&self) -> Record {
        let fixes = self.fixes.iter().cloned().map(Field::Text).collect();
        Record::new(
            "ToolNote",
            vec![
                ("code", Field::Text(self.code.clone())),
                ("entities", Field::ids(self.entities.iter().copied())),
                ("message", Field::Text(self.message.clone())),
                ("fixes", Field::List(fixes)),
            ],
        )
    }
}

impl ToRecord for ToolValue {
    fn to_record(&self) -> Record {
        Record::new(
            "ToolValue",
            vec![
                ("name", Field::Text(self.name.clone())),
                ("entity", Field::id(self.entity)),
                ("amount", Field::optional(self.amount, Field::Real)),
            ],
        )
    }
}

impl ToRecord for ToolReport {
    fn to_record(&self) -> Record {
        let files = self.files.iter().cloned().map(Field::Text).collect();
        Record::new(
            "ToolReport",
            vec![
                ("tool", Field::Text(self.tool.clone())),
                ("applied", Field::Bool(self.applied)),
                ("entity", Field::id(self.entity)),
                ("changes", Field::records(&self.changes)),
                ("notes", Field::records(&self.notes)),
                ("values", Field::records(&self.values)),
                ("files", Field::List(files)),
            ],
        )
    }
}

/// Every tool and the feature of this crate it needs.
pub const TOOLS: [(&str, &str); 17] = [
    ("global-ids", "recipes"),
    ("move", "recipes"),
    ("origin", "recipes"),
    ("context-origin", "recipes"),
    ("absolute-coordinates", "recipes"),
    ("migrate", "recipes"),
    ("extract", "recipes"),
    ("merge", "recipes"),
    ("split", "recipes"),
    ("doctor", "doctor"),
    ("cost", "costing"),
    ("work", "costing"),
    ("export-costs", "cost-sheet"),
    ("import-costs", "cost-sheet"),
    ("export-plan", "plan-exchange"),
    ("import-plan", "plan-exchange"),
    ("export-cobie", "cobie"),
];

impl IfcModel {
    /// Run the tool `name`. The [module](crate::tools) lists them.
    ///
    /// `invalid-value` for an unknown tool or argument, `feature-disabled` for
    /// one this build leaves out, `missing-entity`, `wrong-entity-type`,
    /// `invalid-selector`, `parse` for data that cannot be read,
    /// `unsupported-schema`, `invalid-model` and `unsupported` for a model the
    /// tool refuses.
    pub fn run_tool(
        &mut self,
        name: &str,
        arguments: Vec<(String, Plain)>,
        input: ToolInput<'_>,
    ) -> Result<ToolOutcome, BindingError> {
        let Some((_, feature)) = TOOLS.iter().find(|(tool, _)| *tool == name) else {
            return Err(BindingError::InvalidValue(format!("no tool {name:?}")));
        };
        let mut args = Args::new(arguments, input);
        let dry_run = args.flag("dry_run")?;
        // On a copy, so that a dry run reports exactly what a real one does.
        let mut copy = dry_run.then(|| self.inner.clone());
        let mut run = |model: &mut ifc::Model| -> Result<ToolOutcome, BindingError> {
            let outcome = dispatch(model, name, feature, &mut args)?;
            Ok(outcome)
        };
        let mut outcome = match &mut copy {
            Some(copy) => run(copy)?,
            None => self.tracked(|this| run(&mut this.inner))?,
        };
        outcome.report.applied &= !dry_run;
        name.clone_into(&mut outcome.report.tool);
        let names = outcome.files.iter().map(|file| file.name.clone());
        outcome.report.files = names.collect();
        Ok(outcome)
    }
}

/// `args` is consumed by whichever tools this build has.
#[allow(unused_variables)]
fn dispatch(
    model: &mut ifc::Model,
    name: &str,
    feature: &'static str,
    args: &mut Args<'_>,
) -> Result<ToolOutcome, BindingError> {
    match feature {
        #[cfg(feature = "recipes")]
        "recipes" => recipes::run(model, name, args),
        #[cfg(feature = "doctor")]
        "doctor" => doctor::run(model, args),
        #[cfg(feature = "costing")]
        "costing" => costs::work_out(model, name, args),
        #[cfg(feature = "cost-sheet")]
        "cost-sheet" => costs::exchange(model, name, args),
        #[cfg(feature = "plan-exchange")]
        "plan-exchange" => plans::run(model, name, args),
        #[cfg(feature = "cobie")]
        "cobie" => cobie::run(model, args),
        _ => Err(BindingError::FeatureDisabled(feature)),
    }
}

/// The only entity of `class` where `stated` names none.
#[cfg(any(feature = "cost-sheet", feature = "plan-exchange"))]
fn only(
    model: &ifc::Model,
    class: &str,
    stated: Option<ifc::EntityId>,
) -> Result<ifc::EntityId, BindingError> {
    if let Some(stated) = stated {
        return if model.get(stated).is_some() {
            Ok(stated)
        } else {
            Err(BindingError::MissingEntity(stated.0))
        };
    }
    match model.ids_of_type(&class.to_ascii_uppercase()) {
        [only] => Ok(*only),
        [] => Err(BindingError::InvalidModel(format!("it has no {class}"))),
        several => Err(BindingError::InvalidValue(format!(
            "the model has {} {class}s; name one as `schedule`",
            several.len()
        ))),
    }
}

/// Notes that say the same become one with all their entities.
#[cfg(any(
    feature = "recipes",
    feature = "cost-sheet",
    feature = "plan-exchange",
    feature = "cobie"
))]
fn note(code: &str, entities: Vec<u64>, message: impl Into<String>) -> ToolNote {
    ToolNote {
        code: code.to_owned(),
        entities,
        message: message.into(),
        fixes: Vec::new(),
    }
}
