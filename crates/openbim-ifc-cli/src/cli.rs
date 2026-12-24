//! The argument grammar.
//!
//! Every command takes its input as a path; a file whose content is not
//! STEP or ifcXML is refused before anything is read into a model. The
//! output format of a report is `--format`; `convert` takes its output
//! format from the output file's extension unless `--to` names it.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};

/// Validate, convert, inspect and query IFC files (STEP, ifcXML and ifcZIP).
///
/// Exit codes: 0 success, 1 findings (validate, lint) or products left out
/// (export), 2 usage error,
/// unreadable input or a refusal, 3 an edit refused (edit, import-table;
/// nothing written).
#[derive(Debug, Parser)]
#[command(
    name = "openbim-ifc",
    version,
    about,
    long_about = None,
    after_help = "Exit codes: 0 success, 1 findings (validate, lint) or products left out \
                  (export), 2 usage error, \
                  unreadable input or a refusal, 3 an edit refused (edit, import-table; \
                  nothing written).\nGuide: https://openbimrs.github.io/ifc/guide/cli"
)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Command,
}

/// The commands.
#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// Validate against the schema each file declares (exit 1 on findings).
    Validate(ValidateArgs),
    /// Convert between STEP, ifcXML (native or XSD layout) and ifcZIP.
    Convert(ConvertArgs),
    /// Write each product's mesh as glTF, GLB or OBJ (exit 1 when a product
    /// had to be left out). Needs a build with the `mesh` feature.
    Export(ExportArgs),
    /// Show the header, the declared schema and entity counts.
    Info(InfoArgs),
    /// Show the property and quantity sets of one entity or type object.
    Psets(PsetsArgs),
    /// Show the spatial structure: project, site, building, storey, space.
    Tree(TreeArgs),
    /// Report products no model viewer will draw (exit 1 on findings).
    Lint(LintArgs),
    /// List the entities a selector selects, with values read by path.
    Select(SelectArgs),
    /// Convert the model's length unit, rescaling every length, area and
    /// volume, and write it as STEP.
    ConvertUnits(ConvertUnitsArgs),
    /// Change the whole model by a recipe: purge it, give it new GlobalIds,
    /// move it or its origin, reset the origin of its contexts, extract
    /// elements, join other models or split it by storey.
    Patch(PatchArgs),
    /// Set values by path on the entities a selector selects, as one
    /// checked transaction, into a new file (exit 3 on a refusal).
    Edit(EditArgs),
    /// Write the entities a selector selects as a table: one column per
    /// value path, keyed by GlobalId or id (CSV, TSV or XLSX).
    ExportTable(ExportTableArgs),
    /// Write a table's edited cells back by key, as one checked
    /// transaction, into a new file (exit 3 on a refusal).
    ImportTable(ImportTableArgs),
    /// Show what one entity is related to: container, parent, type,
    /// openings, materials, classifications, groups, and every
    /// relationship naming it.
    Relations(RelationsArgs),
    /// Show the material definition of each selected entity, with its
    /// layers, profiles or constituents.
    Materials(MaterialsArgs),
    /// Show every cost schedule with its tree of cost items, values and
    /// rolled-up totals.
    Cost(CostArgs),
    /// Write a cost schedule, worked out, as a table: one row for each item
    /// with its level, quantity, costs by category and total.
    ExportCosts(ExportCostsArgs),
    /// Build a cost schedule from such a table into a new file, with
    /// quantities linked to the elements a selector selects.
    ImportCosts(ImportCostsArgs),
    /// Show every work schedule and work plan with its tree of tasks and
    /// their scheduled times.
    Schedule(CostArgs),
}

/// How the input's ifcXML layout is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum InputLayout {
    /// The native layout when the root element carries a `schema`
    /// attribute, else the XSD layout of the release whose namespace the
    /// root declares; anything else is refused.
    Auto,
    /// This library's own lossless layout.
    Native,
    /// The buildingSMART XSD configuration (IFC4 ADD2 TC1, IFC4X3 ADD2).
    Xsd,
}

/// Options shared by every command that reads one model.
#[derive(Debug, Clone, Args)]
pub(crate) struct InputArgs {
    /// The ifcXML layout of the input (STEP input ignores it).
    #[arg(long, value_enum, default_value_t = InputLayout::Auto)]
    pub(crate) input_layout: InputLayout,
}

/// Report formats of `validate` and `lint`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum ReportFormat {
    /// One line per finding, then a summary.
    Human,
    /// One JSON document.
    Json,
    /// SARIF 2.1.0, for code-scanning tools.
    Sarif,
}

/// `validate`.
#[derive(Debug, Args)]
pub(crate) struct ValidateArgs {
    /// Files to validate; each against the schema its own header declares.
    #[arg(required = true)]
    pub(crate) files: Vec<PathBuf>,
    /// Report format.
    #[arg(long, value_enum, default_value_t = ReportFormat::Human)]
    pub(crate) format: ReportFormat,
    /// Record at most this many findings per file; a truncated report
    /// fails the run, since its verdict is not final.
    #[arg(long, value_name = "N")]
    pub(crate) max_findings: Option<usize>,
    /// Fail the run on warnings too, not only on errors.
    #[arg(long)]
    pub(crate) deny_warnings: bool,
    /// Also list the rules this validator does not evaluate; they are
    /// counted in the summary either way and never fail the run.
    #[arg(long)]
    pub(crate) include_unsupported: bool,
    /// Also evaluate every WHERE, type and global rule of the release from
    /// its EXPRESS schema text (`IFC4.exp` and the like), which you supply:
    /// the schemas are CC BY-ND and not bundled. Repeat it for several
    /// releases, one file each; a file is checked with the one that declares
    /// its release, and refused with `express-mismatch` when none or
    /// several do.
    #[arg(long = "express", value_name = "FILE.exp")]
    pub(crate) express: Vec<PathBuf>,
    #[command(flatten)]
    pub(crate) input: InputArgs,
}

/// Output formats of `convert`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum ModelFormat {
    /// ISO 10303-21 (`.ifc`).
    Step,
    /// ISO 10303-28 (`.ifcxml`).
    Ifcxml,
    /// ifcZIP (`.ifczip`): one STEP or ifcXML document (`--inner`) in a
    /// ZIP archive.
    Ifczip,
}

/// The document an ifcZIP archive holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum InnerFormat {
    /// ISO 10303-21, as `<name>.ifc`.
    Step,
    /// ISO 10303-28, as `<name>.ifcXML`, in `--layout`.
    Ifcxml,
}

/// The ifcXML layout `convert` writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum OutputLayout {
    /// This library's own lossless layout, any release.
    Native,
    /// The buildingSMART XSD configuration; IFC4 and IFC4X3_ADD2 only.
    Xsd,
}

/// How `convert` and `export` write to standard error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum LogFormat {
    /// Readable lines.
    Text,
    /// One JSON object per line.
    Json,
}

/// Which products `convert` and `export` work on.
#[derive(Debug, Clone, Args)]
pub(crate) struct FilterArgs {
    /// Only what this selector selects: a class (`IfcWall`), a `GlobalId`, or
    /// any other selector. Repeat it to add more.
    #[arg(long, value_name = "QUERY")]
    pub(crate) include: Vec<String>,
    /// All but what this selector selects. Repeat it to leave out more.
    #[arg(long, value_name = "QUERY")]
    pub(crate) exclude: Vec<String>,
}

/// `convert`.
#[derive(Debug, Args)]
pub(crate) struct ConvertArgs {
    /// The file to read (STEP, ifcXML or ifcZIP).
    pub(crate) input: PathBuf,
    /// The file to write, or `-` for standard output (needs `--to`).
    pub(crate) output: PathBuf,
    /// The output format; by default from the output extension (`.ifc`,
    /// `.step`, `.stp`, `.ifcxml`, `.xml` or `.ifczip`).
    #[arg(long, value_enum)]
    pub(crate) to: Option<ModelFormat>,
    /// The document an ifcZIP output holds [default: step].
    #[arg(long, value_enum)]
    pub(crate) inner: Option<InnerFormat>,
    /// The ifcXML layout to write [default: native].
    #[arg(long, value_enum)]
    pub(crate) layout: Option<OutputLayout>,
    /// Replace the output file if it exists.
    #[arg(long)]
    pub(crate) force: bool,
    #[command(flatten)]
    pub(crate) filter: FilterArgs,
    /// How to write messages to standard error.
    #[arg(long, value_enum, default_value_t = LogFormat::Text)]
    pub(crate) log_format: LogFormat,
    #[command(flatten)]
    pub(crate) input_options: InputArgs,
}

/// Output formats of `export`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum MeshFormat {
    /// glTF 2.0 as one JSON file, its buffer inside.
    Gltf,
    /// glTF 2.0 binary.
    Glb,
    /// Wavefront OBJ, with an `.mtl` beside it.
    Obj,
}

/// `export`.
#[derive(Debug, Args)]
#[cfg_attr(not(feature = "mesh"), allow(dead_code))]
pub(crate) struct ExportArgs {
    /// The file to read (STEP, ifcXML or ifcZIP).
    pub(crate) input: PathBuf,
    /// The file to write, or `-` for standard output (needs `--to gltf` or
    /// `--to glb`).
    pub(crate) output: PathBuf,
    /// The mesh format; by default from the output extension (`.gltf`,
    /// `.glb` or `.obj`).
    #[arg(long, value_enum)]
    pub(crate) to: Option<MeshFormat>,
    /// By default every product with a shape except openings and spatial
    /// elements such as spaces.
    #[command(flatten)]
    pub(crate) filter: FilterArgs,
    /// Leave openings in place instead of subtracting them.
    #[arg(long)]
    pub(crate) gross: bool,
    /// Take shapes from this representation context; repeat it, best first.
    /// `#12`, `ContextType/ContextIdentifier/TargetView` with parts left
    /// empty or off (`Model/Body`, `/Fine`), or `*` for any [default: the
    /// first Body each product has].
    #[arg(long = "context", value_name = "CONTEXT")]
    pub(crate) contexts: Vec<String>,
    /// Turn the model this many degrees about the vertical axis through the
    /// origin, counter-clockwise seen from above, before any offset.
    #[arg(
        long,
        value_name = "DEGREES",
        default_value_t = 0.0,
        allow_negative_numbers = true
    )]
    pub(crate) rotate: f64,
    /// Move the model by these metres.
    #[arg(
        long,
        value_name = "X,Y,Z",
        value_delimiter = ',',
        num_args = 1,
        allow_hyphen_values = true,
        conflicts_with = "center"
    )]
    pub(crate) offset: Vec<f64>,
    /// Move the model so that the middle of its bounds is the origin; the
    /// offset used is reported.
    #[arg(long)]
    pub(crate) center: bool,
    /// How many threads mesh the products [default: one per processor].
    #[arg(short = 'j', long, value_name = "N")]
    pub(crate) threads: Option<std::num::NonZeroUsize>,
    /// How to write messages to standard error.
    #[arg(long, value_enum, default_value_t = LogFormat::Text)]
    pub(crate) log_format: LogFormat,
    /// Replace the output file if it exists.
    #[arg(long)]
    pub(crate) force: bool,
    #[command(flatten)]
    pub(crate) input_options: InputArgs,
}

/// Formats of the inspection commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum TextFormat {
    /// Readable text.
    Human,
    /// One JSON document.
    Json,
}

/// `info`.
#[derive(Debug, Args)]
pub(crate) struct InfoArgs {
    /// The file to read.
    pub(crate) file: PathBuf,
    /// Output format.
    #[arg(long, value_enum, default_value_t = TextFormat::Human)]
    pub(crate) format: TextFormat,
    /// List the count of every entity type, not only the 20 most frequent.
    #[arg(long)]
    pub(crate) all_types: bool,
    #[command(flatten)]
    pub(crate) input: InputArgs,
}

/// Formats of `psets`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum TableFormat {
    /// An aligned text table.
    Table,
    /// One JSON document.
    Json,
    /// RFC 4180 CSV with a header row.
    Csv,
}

/// `psets`.
#[derive(Debug, Args)]
pub(crate) struct PsetsArgs {
    /// The file to read.
    pub(crate) file: PathBuf,
    /// The entity: `#12`, `12`, or its 22-character `GlobalId`.
    pub(crate) entity: String,
    /// Output format.
    #[arg(long, value_enum, default_value_t = TableFormat::Table)]
    pub(crate) format: TableFormat,
    #[command(flatten)]
    pub(crate) input: InputArgs,
}

/// `tree`.
#[derive(Debug, Args)]
pub(crate) struct TreeArgs {
    /// The file to read.
    pub(crate) file: PathBuf,
    /// Output format.
    #[arg(long, value_enum, default_value_t = TextFormat::Human)]
    pub(crate) format: TextFormat,
    /// List each container's elements, not only their count.
    #[arg(long)]
    pub(crate) elements: bool,
    #[command(flatten)]
    pub(crate) input: InputArgs,
}

/// `lint`.
#[derive(Debug, Args)]
pub(crate) struct LintArgs {
    /// Files to check.
    #[arg(required = true)]
    pub(crate) files: Vec<PathBuf>,
    /// Report format.
    #[arg(long, value_enum, default_value_t = ReportFormat::Human)]
    pub(crate) format: ReportFormat,
    #[command(flatten)]
    pub(crate) input: InputArgs,
}

/// `select`.
#[derive(Debug, Args)]
pub(crate) struct SelectArgs {
    /// The file to read.
    pub(crate) file: PathBuf,
    /// The selector, e.g. `IfcWall, Pset_WallCommon.IsExternal=TRUE +
    /// IfcSlab` (grammar 1.0; see the guide's selector page).
    pub(crate) query: String,
    /// A value path to show for each entity, e.g. `type.Name` or
    /// `Pset_WallCommon.FireRating`; repeat for several columns.
    #[arg(long = "value", value_name = "PATH")]
    pub(crate) values: Vec<String>,
    /// Output format.
    #[arg(long, value_enum, default_value_t = TableFormat::Table)]
    pub(crate) format: TableFormat,
    #[command(flatten)]
    pub(crate) input: InputArgs,
}

/// `convert-units`.
#[derive(Debug, Args)]
pub(crate) struct ConvertUnitsArgs {
    /// The file to read.
    pub(crate) input: PathBuf,
    /// The STEP file to write, or `-` for standard output.
    pub(crate) output: PathBuf,
    /// The new length unit: `METRE`, `MILLIMETRE`, `CENTIMETRE` (any SI
    /// prefix), `inch`, `foot`, `yard`, `mile` or `US survey foot`.
    #[arg(long, value_name = "UNIT")]
    pub(crate) unit: String,
    /// Keep the area and volume units (and their values) instead of
    /// replacing them by the square and cube of the new length unit.
    #[arg(long)]
    pub(crate) keep_area_volume: bool,
    /// Keep replaced unit entities nothing else uses.
    #[arg(long)]
    pub(crate) keep_replaced_units: bool,
    /// Report what would change and write nothing.
    #[arg(long)]
    pub(crate) dry_run: bool,
    /// Report format, on standard error (standard output for a dry run).
    #[arg(long, value_enum, default_value_t = TextFormat::Human)]
    pub(crate) format: TextFormat,
    /// Replace an existing output file.
    #[arg(long)]
    pub(crate) force: bool,
    #[command(flatten)]
    pub(crate) input_options: InputArgs,
}

/// `patch`.
#[derive(Debug, Args)]
pub(crate) struct PatchArgs {
    #[command(subcommand)]
    pub(crate) recipe: Recipe,
}

/// The recipes of `patch`.
#[derive(Debug, Subcommand)]
pub(crate) enum Recipe {
    /// Remove what no object of the model uses.
    Purge {
        #[command(flatten)]
        common: PatchCommon,
        /// Remove an unused owner history and unused contexts too.
        #[arg(long)]
        owner_history: bool,
    },
    /// Replace GlobalIds that are missing, malformed or used twice.
    GlobalIds {
        #[command(flatten)]
        common: PatchCommon,
        /// Replace every GlobalId: the result is another model.
        #[arg(long)]
        all: bool,
    },
    /// Move the building: it ends up elsewhere on the map.
    Move {
        #[command(flatten)]
        common: PatchCommon,
        /// The shift in metres, whatever the model's unit.
        #[arg(long, value_name = "X,Y,Z", value_parser = triple, allow_hyphen_values = true, default_value = "0,0,0")]
        by: Triple,
        /// Turn about the vertical through the origin first, in degrees,
        /// counter-clockwise.
        #[arg(
            long,
            value_name = "DEGREES",
            allow_hyphen_values = true,
            default_value_t = 0.0
        )]
        turn: f64,
    },
    /// Measure the model from another point: the building stays where it is
    /// on the map, and its map conversion and true north change to match.
    Origin {
        #[command(flatten)]
        common: PatchCommon,
        /// The point that becomes 0,0,0, in metres as measured now.
        #[arg(long, value_name = "X,Y,Z", value_parser = triple, allow_hyphen_values = true)]
        at: Triple,
    },
    /// Set the origin that the representation contexts state to 0,0,0.
    ContextOrigin {
        #[command(flatten)]
        common: PatchCommon,
        /// What stays the same.
        #[arg(long, value_enum)]
        keep: Keep,
    },
    /// Keep only the elements a selector selects, with the spatial structure
    /// and what they need.
    Extract {
        #[command(flatten)]
        common: PatchCommon,
        /// The elements to keep; repeatable.
        #[arg(long, value_name = "SELECTOR", required = true)]
        include: Vec<String>,
        /// Of those, the ones to leave out; repeatable.
        #[arg(long, value_name = "SELECTOR")]
        exclude: Vec<String>,
    },
    /// Join other models into this one, under its project.
    Merge {
        #[command(flatten)]
        common: PatchCommon,
        /// A model to join; repeatable.
        #[arg(long, value_name = "FILE", required = true)]
        with: Vec<PathBuf>,
        /// Keep objects with the same GlobalId apart, the later one with a
        /// new GlobalId, instead of taking them for one object.
        #[arg(long)]
        separate: bool,
    },
    /// Write one model for each storey into a directory.
    Split {
        /// The file to read.
        file: PathBuf,
        /// The directory to write to; it is created if needed.
        #[arg(short, long, value_name = "DIRECTORY")]
        output: PathBuf,
        /// Report the files and write nothing.
        #[arg(long)]
        dry_run: bool,
        /// Replace files that exist.
        #[arg(long)]
        force: bool,
        /// Report format.
        #[arg(long, value_enum, default_value_t = TextFormat::Human)]
        format: TextFormat,
        #[command(flatten)]
        input: InputArgs,
    },
}

/// What every recipe takes.
#[derive(Debug, Args)]
pub(crate) struct PatchCommon {
    /// The file to read.
    pub(crate) file: PathBuf,
    #[command(flatten)]
    pub(crate) output: OutputArgs,
    /// Report format.
    #[arg(long, value_enum, default_value_t = TextFormat::Human)]
    pub(crate) format: TextFormat,
    #[command(flatten)]
    pub(crate) input: InputArgs,
}

/// What `patch context-origin` keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Keep {
    /// The placements keep their numbers: the context stated a wrong origin.
    Numbers,
    /// The objects stay where they are: the origin goes into the placements.
    Positions,
}

/// Three numbers, `X,Y,Z`.
pub(crate) type Triple = [f64; 3];

fn triple(text: &str) -> Result<Triple, String> {
    let numbers = text
        .split(',')
        .map(|part| part.trim().parse::<f64>().map_err(|_| part))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|part| format!("{part:?} is not a number"))?;
    <[f64; 3]>::try_from(numbers).map_err(|_| "takes three numbers: X,Y,Z".to_owned())
}

/// Where an edited model is written.
#[derive(Debug, Clone, Args)]
pub(crate) struct OutputArgs {
    /// The file to write (`.ifc`, `.ifcxml` or `.ifczip`); the input is
    /// never changed unless `--in-place` asks for it.
    #[arg(short, long, value_name = "FILE", conflicts_with = "in_place")]
    pub(crate) output: Option<PathBuf>,
    /// Replace the input file itself, in its own format.
    #[arg(long)]
    pub(crate) in_place: bool,
    /// Plan and report the changes; write nothing.
    #[arg(long)]
    pub(crate) dry_run: bool,
    /// Replace the output file if it exists.
    #[arg(long)]
    pub(crate) force: bool,
}

/// `edit`.
#[derive(Debug, Args)]
pub(crate) struct EditArgs {
    /// The file to read.
    pub(crate) file: PathBuf,
    /// The selector choosing the entities to edit, e.g. `IfcWall,
    /// type=WT-200` (grammar 1.0).
    pub(crate) query: String,
    /// A value path and the value to write there, e.g. `--set Name "Wall
    /// A"` or `--set Pset_WallCommon.FireRating F90`; repeat for several.
    /// The value is read as the target's type; `IFCLABEL(F90)` names one.
    #[arg(long = "set", num_args = 2, value_names = ["PATH", "VALUE"], required = true)]
    pub(crate) set: Vec<String>,
    /// The value text that writes `$` (NULL).
    #[arg(long, value_name = "TEXT", default_value = "$")]
    pub(crate) null: String,
    /// Read every number as an SI value (metres, square metres, cubic metres,
    /// radians, kilograms ...) and convert it into the unit that applies.
    /// Without it, numbers are in the model's units.
    #[arg(long)]
    pub(crate) si: bool,
    /// Report format.
    #[arg(long, value_enum, default_value_t = TextFormat::Human)]
    pub(crate) format: TextFormat,
    #[command(flatten)]
    pub(crate) output: OutputArgs,
    #[command(flatten)]
    pub(crate) input: InputArgs,
}

/// Table file formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum SheetFormatArg {
    /// RFC 4180 CSV, UTF-8.
    Csv,
    /// Tab-separated values, UTF-8, with `\t`, `\n` and `\\` escapes.
    Tsv,
    /// An Office Open XML workbook; every cell is text.
    Xlsx,
}

/// The column rows are matched by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum KeyArg {
    /// `GlobalId`, stable across tools.
    GlobalId,
    /// `id`, the entity's `#id` in this file.
    Id,
}

/// `export-table`.
#[derive(Debug, Args)]
pub(crate) struct ExportTableArgs {
    /// The file to read.
    pub(crate) file: PathBuf,
    /// The selector choosing the rows, e.g. `IfcWall + IfcSlab`.
    pub(crate) query: String,
    /// A value path per column, e.g. `Name`, `type.Name`,
    /// `Pset_WallCommon.FireRating`, `container.Name`; repeat for several
    /// [default: class, Name].
    #[arg(long = "column", short = 'c', value_name = "PATH")]
    pub(crate) columns: Vec<String>,
    /// The table to write, or `-` for standard output.
    #[arg(short, long, value_name = "FILE", default_value = "-")]
    pub(crate) output: PathBuf,
    /// The table format; by default from the output extension (`.csv`,
    /// `.tsv`, `.xlsx`), else CSV.
    #[arg(long, value_enum)]
    pub(crate) to: Option<SheetFormatArg>,
    /// The key column, first in the table.
    #[arg(long, value_enum, default_value_t = KeyArg::GlobalId)]
    pub(crate) key: KeyArg,
    /// The cell text of `$` (NULL).
    #[arg(long, value_name = "TEXT", default_value = "")]
    pub(crate) null: String,
    /// Replace the output file if it exists.
    #[arg(long)]
    pub(crate) force: bool,
    #[command(flatten)]
    pub(crate) input: InputArgs,
}

/// `import-table`.
#[derive(Debug, Args)]
pub(crate) struct ImportTableArgs {
    /// The model to read.
    pub(crate) file: PathBuf,
    /// The table to apply (CSV, TSV or XLSX).
    pub(crate) table: PathBuf,
    /// The table format; by default from its extension.
    #[arg(long, value_enum)]
    pub(crate) from: Option<SheetFormatArg>,
    /// The key column [default: GlobalId when the table has one, else id].
    #[arg(long, value_enum)]
    pub(crate) key: Option<KeyArg>,
    /// The cell text of `$` (NULL).
    #[arg(long, value_name = "TEXT", default_value = "")]
    pub(crate) null: String,
    /// Read every number as an SI value (metres, square metres, cubic metres,
    /// radians, kilograms ...) and convert it into the unit that applies.
    /// Without it, numbers are in the model's units. So are those of an exported
    /// table: do not import one unchanged with this.
    #[arg(long)]
    pub(crate) si: bool,
    /// Report format.
    #[arg(long, value_enum, default_value_t = TextFormat::Human)]
    pub(crate) format: TextFormat,
    #[command(flatten)]
    pub(crate) output: OutputArgs,
    #[command(flatten)]
    pub(crate) input: InputArgs,
}

/// `export-costs`.
#[derive(Debug, Args)]
pub(crate) struct ExportCostsArgs {
    /// The model to read.
    pub(crate) file: PathBuf,
    /// The table to write (CSV, TSV or XLSX), or `-` for standard output.
    pub(crate) output: PathBuf,
    /// The table format; by default from the output's extension, else CSV.
    #[arg(long, value_enum)]
    pub(crate) to: Option<SheetFormatArg>,
    /// The `IfcCostSchedule`, `#12` or its `GlobalId`; needed when the model
    /// has several.
    #[arg(long, value_name = "ID")]
    pub(crate) schedule: Option<String>,
    /// The quantity to sum over the elements of an item without quantities of
    /// its own, such as `NetSideArea`.
    #[arg(long, value_name = "NAME")]
    pub(crate) quantity: Option<String>,
    /// The day to work out the costs for; needed when costs have dates.
    #[arg(long, value_name = "YYYY-MM-DD")]
    pub(crate) on: Option<String>,
    /// Replace an existing output file.
    #[arg(long)]
    pub(crate) force: bool,
    #[command(flatten)]
    pub(crate) input: InputArgs,
}

/// `import-costs`.
#[derive(Debug, Args)]
pub(crate) struct ImportCostsArgs {
    /// The model to add the schedule to.
    pub(crate) file: PathBuf,
    /// The table (CSV, TSV or XLSX).
    pub(crate) table: PathBuf,
    /// The table format; by default from its extension.
    #[arg(long, value_enum)]
    pub(crate) from: Option<SheetFormatArg>,
    /// The schedule's name [default: the table's file name].
    #[arg(long)]
    pub(crate) name: Option<String>,
    /// The schedule's type, such as BUDGET, ESTIMATE or TENDER.
    #[arg(long, value_name = "TYPE")]
    pub(crate) predefined_type: Option<String>,
    /// Numbers are written 1234,5.
    #[arg(long)]
    pub(crate) decimal_comma: bool,
    #[command(flatten)]
    pub(crate) output: OutputArgs,
    #[command(flatten)]
    pub(crate) input: InputArgs,
}

/// `relations`.
#[derive(Debug, Args)]
pub(crate) struct RelationsArgs {
    /// The file to read.
    pub(crate) file: PathBuf,
    /// The entity: `#12`, `12`, or its 22-character `GlobalId`.
    pub(crate) entity: String,
    /// List the chain of parents up to the project instead.
    #[arg(long)]
    pub(crate) traverse_up: bool,
    /// Output format.
    #[arg(long, value_enum, default_value_t = TextFormat::Human)]
    pub(crate) format: TextFormat,
    #[command(flatten)]
    pub(crate) input: InputArgs,
}

/// `materials`.
#[derive(Debug, Args)]
pub(crate) struct MaterialsArgs {
    /// The file to read.
    pub(crate) file: PathBuf,
    /// The selector choosing the entities.
    #[arg(default_value = "IfcElement + IfcElementType")]
    pub(crate) query: String,
    /// Output format.
    #[arg(long, value_enum, default_value_t = TextFormat::Human)]
    pub(crate) format: TextFormat,
    #[command(flatten)]
    pub(crate) input: InputArgs,
}

/// `cost` and `schedule`.
#[derive(Debug, Args)]
pub(crate) struct CostArgs {
    /// The file to read.
    pub(crate) file: PathBuf,
    /// Expand at most this many levels of nested items or sub-tasks.
    #[arg(long, value_name = "N")]
    pub(crate) depth: Option<usize>,
    /// Output format.
    #[arg(long, value_enum, default_value_t = TextFormat::Human)]
    pub(crate) format: TextFormat,
    #[command(flatten)]
    pub(crate) input: InputArgs,
}

impl Command {
    /// How the command writes to standard error.
    pub(crate) fn log_format(&self) -> LogFormat {
        match self {
            Self::Convert(args) => args.log_format,
            Self::Export(args) => args.log_format,
            _ => LogFormat::Text,
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    #[test]
    fn the_grammar_is_consistent() {
        super::Cli::command().debug_assert();
    }
}
