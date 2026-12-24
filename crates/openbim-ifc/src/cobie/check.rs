//! What the tables lack, by the rules of the format's own checker.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use super::columns::{Layout, Rule, LAYOUTS};
use super::Cobie;

/// The handover the tables are for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CobiePhase {
    /// The end of design: makers, models and dates may still be open.
    Design,
    /// The end of construction.
    Construction,
}

/// A cell, or a sheet, that does not follow a rule.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CobieFinding {
    /// The sheet.
    pub sheet: &'static str,
    /// The row, the header being 1; `None` for the sheet as a whole.
    pub row: Option<usize>,
    /// The column; `None` for the sheet as a whole.
    pub column: Option<&'static str>,
    /// What is wrong.
    pub problem: CobieProblem,
}

/// What is wrong with a cell or a sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CobieProblem {
    /// The sheet has no rows and needs one.
    NoRows,
    /// `Facility` has more than its one row.
    SeveralFacilities {
        /// How many.
        rows: usize,
    },
    /// The cell is empty or `n/a` and needs a value.
    Missing,
    /// No number.
    NotANumber,
    /// A number below zero.
    Negative,
    /// No `YYYY-MM-DDThh:mm:ss`.
    NotADateTime,
    /// No address.
    NotAnEmail,
    /// Neither `Type` nor `Component`.
    NotTypeOrComponent,
    /// It names a row that is not there.
    NoSuchRow {
        /// The sheet it should be on.
        sheet: String,
        /// The name.
        name: String,
    },
    /// An earlier row has the same key.
    Duplicate {
        /// The earlier row.
        first: usize,
    },
    /// No component has this type.
    Unused,
}

impl CobieProblem {
    /// A short name that stays the same, for a program.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoRows => "no-rows",
            Self::SeveralFacilities { .. } => "several-facilities",
            Self::Missing => "missing",
            Self::NotANumber => "not-a-number",
            Self::Negative => "negative",
            Self::NotADateTime => "not-a-date-time",
            Self::NotAnEmail => "not-an-email",
            Self::NotTypeOrComponent => "not-type-or-component",
            Self::NoSuchRow { .. } => "no-such-row",
            Self::Duplicate { .. } => "duplicate",
            Self::Unused => "unused",
        }
    }
}

impl fmt::Display for CobieProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoRows => write!(f, "no rows, at least one is needed"),
            Self::SeveralFacilities { rows } => write!(f, "{rows} rows, a workbook may have one"),
            Self::Missing => write!(f, "no value, one is needed"),
            Self::NotANumber => write!(f, "not a number"),
            Self::Negative => write!(f, "below zero"),
            Self::NotADateTime => write!(f, "not a date and time"),
            Self::NotAnEmail => write!(f, "not an e-mail address"),
            Self::NotTypeOrComponent => write!(f, "neither Type nor Component"),
            Self::NoSuchRow { sheet, name } => write!(f, "sheet {sheet} has no row {name:?}"),
            Self::Duplicate { first } => write!(f, "the same as in row {first}"),
            Self::Unused => write!(f, "no component has this type"),
        }
    }
}

/// The names of the rows of each sheet, as they are compared.
type Names = BTreeMap<&'static str, BTreeSet<String>>;

impl Cobie {
    /// Every cell and sheet that does not follow the rules, in their order.
    /// The [module](super) says which rules.
    #[must_use]
    pub fn check(&self, phase: CobiePhase) -> Vec<CobieFinding> {
        let mut names = Names::new();
        for sheet in &self.sheets {
            // The first column is the name, on `Contact` the address.
            let rows = sheet.table.rows.iter();
            let first = rows.filter_map(|row| row.first()).map(|name| folded(name));
            names.insert(sheet.name, first.collect());
        }
        let used: BTreeSet<String> = self.column("Component", "TypeName").map(folded).collect();
        let mut found = Vec::new();
        for layout in &LAYOUTS {
            if let Some(table) = self.sheet(layout.name) {
                let before = found.len();
                check_sheet(
                    layout,
                    &table.header,
                    &table.rows,
                    phase,
                    &names,
                    &mut found,
                );
                if layout.name == "Type" {
                    for (index, row) in table.rows.iter().enumerate() {
                        let name = row.first().map_or("", String::as_str);
                        if is_stated(name) && !used.contains(&folded(name)) {
                            found.push(CobieFinding {
                                sheet: "Type",
                                row: Some(index + 2),
                                column: Some("Name"),
                                problem: CobieProblem::Unused,
                            });
                        }
                    }
                }
                found[before..].sort_by_key(|finding| finding.row);
            }
        }
        found
    }

    fn column<'c>(&'c self, sheet: &str, column: &str) -> impl Iterator<Item = &'c str> {
        let table = self.sheet(sheet);
        let index = table.and_then(|table| table.header.iter().position(|name| name == column));
        let rows = table.map_or(&[][..], |table| &table.rows);
        rows.iter()
            .filter_map(move |row| row.get(index?))
            .map(String::as_str)
    }
}

fn check_sheet(
    layout: &Layout,
    header: &[String],
    rows: &[Vec<String>],
    phase: CobiePhase,
    names: &Names,
    found: &mut Vec<CobieFinding>,
) {
    let mut whole = |problem| {
        found.push(CobieFinding {
            sheet: layout.name,
            row: None,
            column: None,
            problem,
        });
    };
    if rows.is_empty() && layout.needed {
        whole(CobieProblem::NoRows);
    }
    if layout.name == "Facility" && rows.len() > 1 {
        whole(CobieProblem::SeveralFacilities { rows: rows.len() });
    }
    let place = |column: &str| header.iter().position(|name| name == column);
    let places: Vec<Option<usize>> = layout.columns.iter().map(|c| place(c.name)).collect();
    let key: Vec<Option<usize>> = layout.key.iter().map(|column| place(column)).collect();
    let sheet_name = place("SheetName");
    let mut seen: BTreeMap<Vec<String>, usize> = BTreeMap::new();
    for (index, row) in rows.iter().enumerate() {
        let cell = |at: Option<usize>| at.and_then(|at| row.get(at)).map_or("", String::as_str);
        let mut push = |column, problem| {
            found.push(CobieFinding {
                sheet: layout.name,
                row: Some(index + 2),
                column: Some(column),
                problem,
            });
        };
        for (column, at) in layout.columns.iter().zip(&places) {
            let rule = match phase {
                CobiePhase::Design => column.design,
                CobiePhase::Construction => column.construction,
            };
            if let Some(problem) = problem(rule, cell(*at), cell(sheet_name), names) {
                push(column.name, problem);
            }
        }
        // A missing name is said above; that two are missing is no news.
        if is_stated(cell(key[0])) {
            let key: Vec<String> = key.iter().map(|at| folded(cell(*at))).collect();
            match seen.get(&key) {
                Some(&first) => push(layout.key[0], CobieProblem::Duplicate { first }),
                None => {
                    seen.insert(key, index + 2);
                }
            }
        }
    }
}

fn problem(rule: Rule, cell: &str, sheet_name: &str, names: &Names) -> Option<CobieProblem> {
    let stated = is_stated(cell);
    match rule {
        Rule::Free | Rule::Number | Rule::Size if cell.trim().is_empty() => {
            return Some(CobieProblem::Missing)
        }
        Rule::Free
        | Rule::Number
        | Rule::Size
        | Rule::InOrNone(_)
        | Rule::ListInOrNone(_)
        | Rule::RowOrNone
            if !stated =>
        {
            return None
        }
        _ if !stated => return Some(CobieProblem::Missing),
        _ => {}
    }
    let has = |sheet: &str, name: &str| {
        names
            .iter()
            .find(|(own, _)| own.eq_ignore_ascii_case(sheet))
            .is_some_and(|(_, names)| names.contains(&folded(name)))
    };
    let row = |sheet: &str, name: &str| {
        (!has(sheet, name)).then(|| CobieProblem::NoSuchRow {
            sheet: sheet.to_owned(),
            name: name.trim().to_owned(),
        })
    };
    // A name may have a comma itself.
    let list = |sheet: &str| {
        row(sheet, cell).and_then(|_| cell.split(',').find_map(|name| row(sheet, name)))
    };
    match rule {
        Rule::Text | Rule::Free => None,
        Rule::Number | Rule::Size => match cell.trim().parse::<f64>() {
            Err(_) => Some(CobieProblem::NotANumber),
            Ok(number) if rule == Rule::Size && number < 0.0 => Some(CobieProblem::Negative),
            Ok(_) => None,
        },
        Rule::DateTime => (!is_date_time(cell)).then_some(CobieProblem::NotADateTime),
        Rule::Email => (!is_email(cell)).then_some(CobieProblem::NotAnEmail),
        Rule::In(sheet) | Rule::InOrNone(sheet) => row(sheet, cell),
        Rule::ListIn(sheet) | Rule::ListInOrNone(sheet) => list(sheet),
        Rule::Row | Rule::RowOrNone => row(sheet_name, cell),
        Rule::Rows => list(sheet_name),
        Rule::TypeOrComponent => {
            let known = ["type", "component"].contains(&folded(cell).as_str());
            (!known).then_some(CobieProblem::NotTypeOrComponent)
        }
    }
}

/// Names are the same without regard to case and to spaces beyond one.
fn folded(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    words.join(" ").to_lowercase()
}

fn is_stated(cell: &str) -> bool {
    let cell = cell.trim();
    !cell.is_empty() && !cell.eq_ignore_ascii_case("n/a")
}

fn is_email(text: &str) -> bool {
    text.split_once('@').is_some_and(|(name, host)| {
        let (first, rest) = host.split_once('.').unwrap_or_default();
        !name.is_empty() && !first.is_empty() && !rest.is_empty()
    })
}

/// The form of `xs:dateTime`, its fields in their ranges.
fn is_date_time(text: &str) -> bool {
    let text = text.trim();
    let (Some(head), rest) = (text.get(..19), text.get(19..).unwrap_or_default()) else {
        return false;
    };
    let form = head
        .bytes()
        .zip(b"dddd-dd-ddTdd:dd:dd")
        .all(|(byte, form)| match form {
            b'd' => byte.is_ascii_digit(),
            _ => byte == *form,
        });
    let part = |from: usize| {
        head.get(from..from + 2)
            .and_then(|part| part.parse::<u32>().ok())
            .unwrap_or(99)
    };
    let zone = rest.strip_prefix('.').map_or(rest, |rest| {
        rest.trim_start_matches(|c: char| c.is_ascii_digit())
    });
    let zoned = zone.is_empty() || zone == "Z" || (zone.len() == 6 && zone.as_bytes()[3] == b':');
    form && zoned
        && (1..=12).contains(&part(5))
        && (1..=31).contains(&part(8))
        && part(11) < 24
        && part(14) < 60
        && part(17) < 60
}

#[cfg(test)]
mod tests {
    use super::{is_date_time, is_email};

    #[test]
    fn dates_and_addresses_have_their_form() {
        for good in [
            "2026-12-24T08:30:00",
            "2026-12-24T08:30:00.5Z",
            "2026-12-24T08:30:00+01:00",
        ] {
            assert!(is_date_time(good), "{good}");
        }
        for bad in [
            "2026-12-24",
            "2026-13-24T08:30:00",
            "2026-12-24 08:30:00",
            "n/a",
            "ä",
        ] {
            assert!(!is_date_time(bad), "{bad}");
        }
        assert!(is_email("a@b.example"));
        for bad in ["a", "@b.example", "a@example", "a@.example"] {
            assert!(!is_email(bad), "{bad}");
        }
    }
}
