//! What `convert` and `export` say on standard error: a line of text, or one
//! JSON object per line for a program that runs them.

use ifc::EntityId;

use crate::cli::LogFormat;
use crate::error::CliError;
use crate::json::Json;

/// How grave a message is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Level {
    /// What was done.
    Info,
    /// The output is written but lacks something. Only `export` has any.
    #[cfg_attr(not(feature = "mesh"), allow(dead_code))]
    Warning,
    /// Nothing, or not everything, was written.
    Error,
}

impl Level {
    fn name(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }
}

/// Write `message`, about `entity` of a class when it is about one.
pub(crate) fn write(
    format: LogFormat,
    level: Level,
    entity: Option<(EntityId, &str)>,
    message: &str,
) {
    match format {
        LogFormat::Text => match entity {
            Some((id, class)) => eprintln!("openbim-ifc: {id} {class}: {message}"),
            None => eprintln!("openbim-ifc: {message}"),
        },
        LogFormat::Json => {
            let mut fields = vec![("level", Json::str(level.name()))];
            if let Some((id, class)) = entity {
                fields.push(("entity", Json::uint(id.0)));
                fields.push(("class", Json::str(class)));
            }
            fields.push(("message", Json::str(message)));
            eprintln!("{}", Json::object(fields).compact());
        }
    }
}

/// Write the error that ended the run, its kind a field of its own in JSON.
pub(crate) fn failure(format: LogFormat, error: &CliError) {
    match format {
        LogFormat::Text => eprintln!("openbim-ifc: {error}"),
        LogFormat::Json => {
            let fields = [
                ("level", Json::str(Level::Error.name())),
                ("kind", Json::str(error.kind())),
                ("message", Json::str(error.to_string())),
            ];
            eprintln!("{}", Json::object(fields).compact());
        }
    }
}
