//! The options of the commands that work on a whole model: `doctor`, `patch`,
//! `export-costs`, `import-costs`, `export-plan` and `import-plan`.

use std::path::PathBuf;

use clap::{Args, Subcommand, ValueEnum};

use super::{InputArgs, OutputArgs, SheetFormatArg, TextFormat};

/// `doctor`.
#[derive(Debug, Args)]
pub(crate) struct DoctorArgs {
    /// The files to examine. With several, the first is taken to be right
    /// and the others are compared with it.
    #[arg(required = true)]
    pub(crate) files: Vec<PathBuf>,
    /// The file that is right; all `files` are compared with it.
    #[arg(long, value_name = "FILE")]
    pub(crate) reference: Option<PathBuf>,
    /// Fix this problem of the one file examined, by the code the report
    /// gives; `PROBLEM:FIX` where several fixes fit.
    #[arg(long, value_name = "PROBLEM", requires = "output")]
    pub(crate) fix: Option<String>,
    /// The file to write the fixed model to.
    #[arg(short, long, value_name = "FILE", requires = "fix")]
    pub(crate) output: Option<PathBuf>,
    /// Replace the output file if it exists.
    #[arg(long)]
    pub(crate) force: bool,
    /// Report format.
    #[arg(long, value_enum, default_value_t = TextFormat::Human)]
    pub(crate) format: TextFormat,
    #[command(flatten)]
    pub(crate) input: InputArgs,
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
    /// Move far-off coordinates out of the shapes into the placements; nothing
    /// changes its place.
    AbsoluteCoordinates {
        #[command(flatten)]
        common: PatchCommon,
        /// How far from its placement a shape may be, in metres.
        #[arg(long, value_name = "METRES", default_value_t = 10_000.0)]
        beyond: f64,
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
    /// Write the model in another release, and list what does not carry over.
    Migrate {
        #[command(flatten)]
        common: PatchCommon,
        /// The release.
        #[arg(long, value_enum)]
        to: Release,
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

/// The handover a COBie workbook is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Phase {
    /// The end of design: makers, models and dates may still be open.
    Design,
    /// The end of construction.
    Construction,
}

/// Options of `export-cobie`.
#[derive(Debug, Args)]
pub(crate) struct ExportCobieArgs {
    /// The model to read.
    pub(crate) file: PathBuf,
    /// The workbook to write, if it ends in `.xlsx`; else a directory for one
    /// CSV file a sheet.
    pub(crate) output: PathBuf,
    /// The handover the sheets are checked for.
    #[arg(long, value_enum, default_value_t = Phase::Design)]
    pub(crate) phase: Phase,
    /// Exit 1 when the check finds something.
    #[arg(long)]
    pub(crate) strict: bool,
    /// Also take in elements of this class, which are left out by default,
    /// such as `IfcCovering`. Repeat for more.
    #[arg(long, value_name = "CLASS")]
    pub(crate) include: Vec<String>,
    /// The category of every attribute, such as `Requirement` or `As Built`,
    /// which the model does not say.
    #[arg(long, value_name = "TEXT")]
    pub(crate) attribute_category: Option<String>,
    /// Replace existing output files.
    #[arg(long)]
    pub(crate) force: bool,
    /// Report format: `human` on standard error, `json` on standard output.
    #[arg(long, value_enum, default_value_t = TextFormat::Human)]
    pub(crate) format: TextFormat,
    #[command(flatten)]
    pub(crate) input: InputArgs,
}

/// The releases `patch migrate` writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Release {
    /// IFC2X3 TC1.
    Ifc2x3,
    /// IFC4 ADD2 TC1.
    Ifc4,
    /// IFC4X3 ADD2.
    Ifc4x3,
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

/// The schedule formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum PlanFormat {
    /// Microsoft Project XML.
    Msproject,
    /// Primavera P6 XML.
    P6,
}

/// `export-plan`.
#[derive(Debug, Args)]
pub(crate) struct ExportPlanArgs {
    /// The model to read.
    pub(crate) file: PathBuf,
    /// The XML file to write, or `-` for standard output.
    pub(crate) output: PathBuf,
    /// The format to write.
    #[arg(long, value_enum)]
    pub(crate) to: PlanFormat,
    /// The `IfcWorkSchedule`, `#12` or its `GlobalId`; needed when the model
    /// has several.
    #[arg(long, value_name = "ID")]
    pub(crate) schedule: Option<String>,
    /// Replace an existing output file.
    #[arg(long)]
    pub(crate) force: bool,
    #[command(flatten)]
    pub(crate) input: InputArgs,
}

/// `import-plan`.
#[derive(Debug, Args)]
pub(crate) struct ImportPlanArgs {
    /// The model to add the schedule to.
    pub(crate) file: PathBuf,
    /// The XML file. Its root element tells the format.
    pub(crate) plan: PathBuf,
    /// The schedule's `CreationDate` [default: now, UTC].
    #[arg(long, value_name = "YYYY-MM-DDThh:mm:ss")]
    pub(crate) created: Option<String>,
    #[command(flatten)]
    pub(crate) output: OutputArgs,
    #[command(flatten)]
    pub(crate) input: InputArgs,
}
