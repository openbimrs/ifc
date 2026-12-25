//! The text form of an [`ifc_model::ModelPatch`] (#708).
//!
//! Plain UTF-8, one line per instance the patch touches, then the new records
//! as an ordinary STEP file, so that values are written and read exactly as in
//! any other file:
//!
//! ```text
//! IFC-PATCH 1
//! base 5120 <header fingerprint> <model fingerprint, or ->
//! floor 9001
//! header
//! remove 17 <fingerprint>
//! change 20 <fingerprint>
//! place 9001 9000 -
//! ISO-10303-21;
//! ...
//! END-ISO-10303-21;
//! ```
//!
//! | Line | Says |
//! | --- | --- |
//! | `base` | how many instances the base has, and its fingerprints |
//! | `floor` | the highest id taken or reserved |
//! | `header` | the header of the STEP part replaces the base's |
//! | `remove ID FP` | the instance goes; `FP` is its record in the base |
//! | `change ID FP` | its record is replaced by the one in the STEP part |
//! | `place ID AFTER FP` | the instance is put behind `AFTER` (`-`: first); `FP` is `-` for a new one |
//!
//! `place` lines are in file order. A fingerprint is 32 hexadecimal digits
//! ([`Fingerprint`]). The same patch is always the same text. A reader refuses
//! another version, a line it does not know, a record without its line and a
//! line without its record.

use std::fmt;

use ifc_model::{
    Codec, Entity, EntityId, Fingerprint, Header, Model, ModelPatch, PatchBase, PlacedEntity,
};

use crate::{StepCodec, StepError};

const MAGIC: &str = "IFC-PATCH ";
const VERSION: &str = "1";
const PAYLOAD: &str = "ISO-10303-21;";

/// Why a text is no patch.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PatchTextError {
    /// It does not begin as a patch does.
    NotAPatch,
    /// It is of a version this build does not read.
    Version(String),
    /// A line is not one the version has.
    Line {
        /// The line, one-based.
        line: usize,
        /// What is wrong with it.
        detail: &'static str,
    },
    /// The STEP part does not read; the reader says why.
    Records(String),
    /// The STEP part has a record no line names, or lacks one a line names.
    Record(EntityId),
}

impl fmt::Display for PatchTextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAPatch => write!(f, "not a patch: it does not begin with {MAGIC:?}"),
            Self::Version(version) => {
                write!(f, "patch version {version:?}; this build reads {VERSION}")
            }
            Self::Line { line, detail } => write!(f, "line {line}: {detail}"),
            Self::Records(error) => write!(f, "the patch's records: {error}"),
            Self::Record(id) => write!(f, "the lines and the records disagree on {id}"),
        }
    }
}

impl std::error::Error for PatchTextError {}

/// Write `patch` as text.
///
/// # Errors
///
/// [`StepError::NonFiniteReal`] for a new record with a number STEP cannot
/// hold.
pub fn write_patch(patch: &ModelPatch) -> Result<Vec<u8>, StepError> {
    use std::fmt::Write as _;
    fn or_dash<T: ToString>(value: Option<T>) -> String {
        value.map_or_else(|| "-".to_owned(), |value| value.to_string())
    }
    let PatchBase {
        entities,
        header,
        model,
    } = &patch.base;
    let mut out = format!("{MAGIC}{VERSION}\n");
    let mut records = Model::new();
    let mut line = |text: fmt::Arguments<'_>| {
        // Writing to a `String` does not fail.
        let _ = out.write_fmt(text);
        out.push('\n');
    };
    line(format_args!("base {entities} {header} {}", or_dash(*model)));
    line(format_args!("floor {}", patch.id_floor.0));
    if let Some(header) = &patch.header {
        line(format_args!("header"));
        records.header_mut().clone_from(header);
    }
    for (id, was) in &patch.removed {
        line(format_args!("remove {} {was}", id.0));
    }
    for (id, was, entity) in &patch.changed {
        line(format_args!("change {} {was}", id.0));
        records.insert(*id, entity.clone());
    }
    for placed in &patch.placed {
        let after = or_dash(placed.after.map(|id| id.0));
        line(format_args!(
            "place {} {after} {}",
            placed.id.0,
            or_dash(placed.was)
        ));
        records.insert(placed.id, placed.entity.clone());
    }
    let mut out = out.into_bytes();
    crate::writer::write(&records, &mut out)?;
    Ok(out)
}

/// Read a patch [`write_patch`] wrote.
///
/// # Errors
///
/// [`PatchTextError`]. Whether it fits a model is
/// [`Model::apply_patch`]'s to say.
pub fn read_patch(bytes: &[u8]) -> Result<ModelPatch, PatchTextError> {
    let rest = bytes
        .strip_prefix(MAGIC.as_bytes())
        .ok_or(PatchTextError::NotAPatch)?;
    let mut offset = bytes.len() - rest.len();
    let mut number = 0;
    // The lines before the STEP part, each with its number.
    let mut next = || -> Result<Option<(usize, &str)>, PatchTextError> {
        number += 1;
        let rest = &bytes[offset..];
        if rest.starts_with(PAYLOAD.as_bytes()) {
            return Ok(None);
        }
        let error = |detail| PatchTextError::Line {
            line: number,
            detail,
        };
        let end = rest
            .iter()
            .position(|byte| *byte == b'\n')
            .ok_or_else(|| error("the text ends before the STEP part"))?;
        offset += end + 1;
        let text = std::str::from_utf8(&rest[..end]).map_err(|_| error("not UTF-8"))?;
        Ok(Some((number, text.trim_end_matches('\r'))))
    };
    match next()? {
        Some((_, VERSION)) => {}
        Some((_, other)) => return Err(PatchTextError::Version(other.to_owned())),
        None => return Err(PatchTextError::Version(String::new())),
    }

    let (mut base, mut floor, mut header) = (None, None, false);
    let mut removed = Vec::new();
    let mut changes: Vec<(EntityId, Fingerprint)> = Vec::new();
    let mut places: Vec<(EntityId, Option<EntityId>, Option<Fingerprint>)> = Vec::new();
    while let Some((line, text)) = next()? {
        let error = |detail| PatchTextError::Line { line, detail };
        let id = |text: &str| {
            text.parse()
                .map(EntityId)
                .map_err(|_| error("an id is a decimal number"))
        };
        let print = |text: &str| {
            (text.len() == 32)
                .then(|| text.parse::<Fingerprint>().ok())
                .flatten()
                .ok_or_else(|| error("a fingerprint is 32 hexadecimal digits"))
        };
        let words: Vec<&str> = text.split(' ').collect();
        match words.as_slice() {
            ["base", entities, of_header, of_model] if base.is_none() => {
                base = Some(PatchBase {
                    entities: entities
                        .parse()
                        .map_err(|_| error("a count is a decimal number"))?,
                    header: print(of_header)?,
                    model: (*of_model != "-").then(|| print(of_model)).transpose()?,
                });
            }
            ["floor", floor_id] if floor.is_none() => floor = Some(id(floor_id)?),
            ["header"] if !header => header = true,
            ["remove", entity, was] => removed.push((id(entity)?, print(was)?)),
            ["change", entity, was] => changes.push((id(entity)?, print(was)?)),
            ["place", entity, after, was] => places.push((
                id(entity)?,
                (*after != "-").then(|| id(after)).transpose()?,
                (*was != "-").then(|| print(was)).transpose()?,
            )),
            ["base" | "floor" | "header", ..] => {
                return Err(error("a line that occurs once, repeated or misspelt"))
            }
            _ => return Err(error("not a line of a patch")),
        }
    }
    let missing = |detail| PatchTextError::Line {
        line: number,
        detail,
    };
    let base = base.ok_or_else(|| missing("no `base` line"))?;
    let id_floor = floor.ok_or_else(|| missing("no `floor` line"))?;

    let records = StepCodec
        .read_bytes(&bytes[offset..])
        .map_err(|error| PatchTextError::Records(error.to_string()))?;
    let named = changes.len() + places.len();
    let record = |id: EntityId| -> Result<Entity, PatchTextError> {
        records.get(id).cloned().ok_or(PatchTextError::Record(id))
    };
    let mut patch = ModelPatch::empty(base, id_floor);
    patch.header = header.then(|| Header::clone(records.header()));
    patch.removed = removed;
    for (id, was) in changes {
        patch.changed.push((id, was, record(id)?));
    }
    for (id, after, was) in places {
        patch.placed.push(PlacedEntity {
            id,
            was,
            after,
            entity: record(id)?,
        });
    }
    if records.len() != named {
        let named: std::collections::HashSet<EntityId> = patch
            .changed
            .iter()
            .map(|(id, _, _)| *id)
            .chain(patch.placed.iter().map(|placed| placed.id))
            .collect();
        // Fewer records than lines is a line repeated; name the first.
        let extra = records.ids().find(|id| !named.contains(id));
        return Err(PatchTextError::Record(extra.unwrap_or(id_floor)));
    }
    Ok(patch)
}
