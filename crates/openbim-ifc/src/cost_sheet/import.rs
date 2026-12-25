//! A table into a cost schedule.

use std::collections::BTreeMap;

use ifc_model::{EntityId, Model, Value};
use ifc_properties::{ExactResolution, ExactSetKind, PropertyIndex};

use super::units::{measure_of, typed, TableUnit};
use super::{CostSheetError, CostSheetNote};
use crate::costing::{cost_of, CostingError, CostingOptions};
use crate::selector::{Selector, SelectorIndex};
use crate::sheet::Sheet;
use crate::{apply_authoring, authoring_handle, AuthorOp, NamedValues};

/// How to import.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CostSheetOptions {
    /// The schedule's name.
    pub name: String,
    /// Its `PredefinedType`, such as `BUDGET` or `ESTIMATE`.
    pub predefined_type: Option<String>,
    /// Whether numbers are written `1234,5` rather than `1234.5`. A thousands
    /// separator is refused either way.
    pub decimal_comma: bool,
    /// What the new `GlobalId`s derive from; draw it with
    /// [`fresh_seed`](crate::fresh_seed).
    pub seed: u128,
}

impl CostSheetOptions {
    /// A schedule named `name`, with a decimal point.
    #[must_use]
    pub fn new(name: impl Into<String>, seed: u128) -> Self {
        Self {
            name: name.into(),
            predefined_type: None,
            decimal_comma: false,
            seed,
        }
    }

    /// With [`Self::decimal_comma`] set.
    #[must_use]
    pub fn decimal_comma(mut self, comma: bool) -> Self {
        self.decimal_comma = comma;
        self
    }

    /// With [`Self::predefined_type`] set.
    #[must_use]
    pub fn predefined_type(mut self, token: impl Into<String>) -> Self {
        self.predefined_type = Some(token.into());
        self
    }
}

/// What [`import`] made.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ImportedCosts {
    /// The `IfcCostSchedule`.
    pub schedule: EntityId,
    /// The `IfcCostItem` of each row that has one, with the row's number, the
    /// header being 1.
    pub items: Vec<(usize, EntityId)>,
    /// What did not carry over.
    pub notes: Vec<CostSheetNote>,
}

const FIXED: [&str; 10] = [
    "Index",
    "Identification",
    "Name",
    "Description",
    "Unit",
    "Quantity",
    "Query",
    "Property",
    "Value",
    "Total",
];

struct Columns {
    fixed: BTreeMap<&'static str, usize>,
    /// Category and column.
    costs: Vec<(String, usize)>,
}

/// Build a cost schedule in `model` from `sheet`, as one checked transaction.
/// The [module](super) describes the columns. Rows without an `Index` are
/// skipped.
///
/// # Errors
///
/// Every [`CostSheetError`], naming the row and column. The model is then
/// unchanged.
pub fn import(
    model: &mut Model,
    sheet: &Sheet,
    options: &CostSheetOptions,
) -> Result<ImportedCosts, CostSheetError> {
    let mut notes = Vec::new();
    let columns = columns(sheet, &mut notes)?;
    let token = model.header().schema_token().unwrap_or_default().to_owned();
    let schema = ifc_schema::SchemaVersion::from_header_token(&token)
        .filter(|version| {
            use ifc_schema::SchemaVersion::{Ifc4, Ifc4x3};
            matches!(version, Ifc4 | Ifc4x3)
        })
        .and_then(|version| ifc_schema::for_version(version).ok())
        .ok_or(CostSheetError::Costing(CostingError::Model(
            ifc_properties::ExactPropertyError::UnsupportedSchema { schema: token },
        )))?;
    let (ops, rows, totals) = {
        let mut import = Import {
            sheet,
            columns: &columns,
            options,
            selector: SelectorIndex::new(model, schema),
            properties: PropertyIndex::build(model),
            model,
            ops: Vec::new(),
            units: BTreeMap::new(),
            notes: &mut notes,
        };
        let mut named = vec![("Name".to_owned(), text(&options.name))];
        if let Some(token) = &options.predefined_type {
            named.push((
                "PredefinedType".to_owned(),
                Value::Enum(token.as_str().into()),
            ));
        }
        import.create("IfcCostSchedule", named);
        let (rows, totals) = import.rows()?;
        (import.ops, rows, totals)
    };
    let mut changed = model.clone();
    let outcome = apply_authoring(&mut changed, schema, &ops, options.seed)
        .map_err(CostSheetError::Authoring)?;
    let made = |op: usize| {
        outcome
            .ids
            .get(op)
            .copied()
            .flatten()
            .unwrap_or(EntityId(0))
    };
    let items: Vec<(usize, EntityId)> = rows.iter().map(|(row, op)| (*row, made(*op))).collect();
    for (row, op, stated) in totals {
        let computed = cost_of(&changed, made(op), &CostingOptions::new())
            .map_err(CostSheetError::Costing)?
            .total;
        // A table rounds to a hundredth, or to a few digits of a large sum.
        let close = |computed: f64| (computed - stated).abs() <= 0.005_f64.max(stated.abs() * 1e-9);
        if !computed.is_some_and(close) {
            notes.push(CostSheetNote::TotalDiffers {
                row,
                stated,
                computed,
            });
        }
    }
    *model = changed;
    Ok(ImportedCosts {
        schedule: made(0),
        items,
        notes,
    })
}

fn columns(sheet: &Sheet, notes: &mut Vec<CostSheetNote>) -> Result<Columns, CostSheetError> {
    let mut found = Columns {
        fixed: BTreeMap::new(),
        costs: Vec::new(),
    };
    for (index, header) in sheet.header.iter().enumerate() {
        let header = header.trim();
        let twice = || CostSheetError::DuplicateColumn {
            name: header.to_owned(),
        };
        if let Some(name) = FIXED.iter().find(|name| header.eq_ignore_ascii_case(name)) {
            if found.fixed.insert(name, index).is_some() {
                return Err(twice());
            }
        } else if let Some(category) = header.strip_suffix(" Cost") {
            if found.costs.iter().any(|(known, _)| known == category) {
                return Err(twice());
            }
            found.costs.push((category.to_owned(), index));
        } else if !header.is_empty() {
            notes.push(CostSheetNote::UnknownColumn {
                name: header.to_owned(),
            });
        }
    }
    for name in ["Index", "Name"] {
        if !found.fixed.contains_key(name) {
            return Err(CostSheetError::MissingColumn { name });
        }
    }
    Ok(found)
}

struct Import<'a> {
    sheet: &'a Sheet,
    columns: &'a Columns,
    options: &'a CostSheetOptions,
    selector: SelectorIndex<'a>,
    properties: PropertyIndex<'a>,
    model: &'a Model,
    ops: Vec<AuthorOp>,
    /// Unit entities made, by the table's text.
    units: BTreeMap<String, EntityId>,
    notes: &'a mut Vec<CostSheetNote>,
}

type Rows = (Vec<(usize, usize)>, Vec<(usize, usize, f64)>);

impl Import<'_> {
    fn create(&mut self, type_name: &str, attributes: NamedValues) -> EntityId {
        self.ops.push(AuthorOp::Create {
            type_name: type_name.to_owned(),
            attributes,
        });
        authoring_handle(self.ops.len() - 1)
    }

    /// Every row's item, as `(row, operation)`, and the totals stated.
    fn rows(&mut self) -> Result<Rows, CostSheetError> {
        let schedule = authoring_handle(0);
        let (mut items, mut totals) = (Vec::new(), Vec::new());
        // The open item of each level, and what is nested in whom.
        let mut open: Vec<EntityId> = Vec::new();
        let mut children: Vec<(EntityId, Vec<EntityId>)> = vec![(schedule, Vec::new())];
        let levels = self.levels()?;
        for (at, (row, level)) in levels.iter().enumerate() {
            let is_parent = levels.get(at + 1).is_some_and(|(_, next)| next > level);
            let (item, op) = self.item(*row, is_parent)?;
            items.push((*row, op));
            if let Some(total) = self.number(*row, "Total")? {
                totals.push((*row, op, total));
            }
            open.truncate(level - 1);
            let parent = open.last().copied().unwrap_or(schedule);
            open.push(item);
            match children.iter_mut().find(|(known, _)| *known == parent) {
                Some((_, nested)) => nested.push(item),
                None => children.push((parent, vec![item])),
            }
        }
        let refs = |ids: Vec<EntityId>| Value::List(ids.into_iter().map(Value::Ref).collect());
        for (parent, nested) in children {
            if nested.is_empty() {
                continue;
            }
            let (class, relating) = if parent == schedule {
                ("IfcRelAssignsToControl", "RelatingControl")
            } else {
                ("IfcRelNests", "RelatingObject")
            };
            self.create(
                class,
                vec![
                    (relating.to_owned(), Value::Ref(parent)),
                    ("RelatedObjects".to_owned(), refs(nested)),
                ],
            );
        }
        Ok((items, totals))
    }

    /// The rows that have an item, with their levels.
    fn levels(&self) -> Result<Vec<(usize, usize)>, CostSheetError> {
        let mut levels: Vec<(usize, usize)> = Vec::new();
        for row in 2..self.sheet.rows.len() + 2 {
            let Some(cell) = self.cell(row, "Index") else {
                continue;
            };
            let refuse = |reason: String| CostSheetError::Cell {
                row,
                column: "Index".to_owned(),
                reason,
            };
            let level = cell
                .parse::<usize>()
                .ok()
                .filter(|level| *level > 0)
                .ok_or_else(|| refuse(format!("{cell:?} is no level: 1, 2, 3 ...")))?;
            let deepest = levels.last().map_or(0, |(_, level)| *level) + 1;
            if level > deepest {
                return Err(refuse(format!(
                    "level {level} follows level {}",
                    deepest - 1
                )));
            }
            levels.push((row, level));
        }
        Ok(levels)
    }

    fn cell(&self, row: usize, column: &str) -> Option<&str> {
        self.at(row, *self.columns.fixed.get(column)?)
    }

    fn at(&self, row: usize, column: usize) -> Option<&str> {
        let cell = self.sheet.rows.get(row - 2)?.get(column)?.trim();
        (!cell.is_empty()).then_some(cell)
    }

    fn number(&self, row: usize, column: &str) -> Result<Option<f64>, CostSheetError> {
        self.cell(row, column)
            .map(|cell| self.parse(row, column, cell))
            .transpose()
    }

    fn parse(&self, row: usize, column: &str, cell: &str) -> Result<f64, CostSheetError> {
        let (decimal, other) = if self.options.decimal_comma {
            (',', '.')
        } else {
            ('.', ',')
        };
        let number = (!cell.contains(other) && cell.matches(decimal).count() <= 1)
            .then(|| cell.replace(decimal, "."))
            .and_then(|cell| cell.parse::<f64>().ok())
            .filter(|number| number.is_finite());
        number.ok_or_else(|| CostSheetError::Cell {
            row,
            column: column.to_owned(),
            reason: format!("{cell:?} is no number written with {decimal:?} for the decimals"),
        })
    }

    /// The row's `IfcCostItem` and the operation that makes it.
    fn item(&mut self, row: usize, is_parent: bool) -> Result<(EntityId, usize), CostSheetError> {
        let unit = self.cell(row, "Unit").map(str::to_owned);
        let (quantities, elements) = self.quantities(row, unit.as_deref())?;
        let mut costs = Vec::new();
        for (category, column) in &self.columns.costs {
            if let Some(cell) = self.at(row, *column) {
                let amount = self.parse(row, &format!("{category} Cost"), cell)?;
                costs.push((Some(category.clone()), amount));
            }
        }
        if let Some(amount) = self.number(row, "Value")? {
            costs.push((None, amount));
        }
        let basis = match (&unit, costs.is_empty()) {
            (Some(unit), false) => Some(self.basis(unit)),
            _ => None,
        };
        let mut values = Vec::new();
        for (category, amount) in costs {
            let mut named = vec![(
                "AppliedValue".to_owned(),
                typed("IFCMONETARYMEASURE", amount),
            )];
            named.extend(category.map(|category| ("Category".to_owned(), text(&category))));
            named.extend(basis.map(|basis| ("UnitBasis".to_owned(), Value::Ref(basis))));
            values.push(Value::Ref(self.create("IfcCostValue", named)));
        }
        if values.is_empty() && is_parent {
            let sum = vec![("Category".to_owned(), text("*"))];
            values.push(Value::Ref(self.create("IfcCostValue", sum)));
        }
        let mut named = Vec::new();
        for name in ["Name", "Description", "Identification"] {
            named.extend(
                self.cell(row, name)
                    .map(|cell| (name.to_owned(), text(cell))),
            );
        }
        for (name, list) in [("CostValues", values), ("CostQuantities", quantities)] {
            if !list.is_empty() {
                named.push((name.to_owned(), Value::List(list)));
            }
        }
        let item = self.create("IfcCostItem", named);
        let op = self.ops.len() - 1;
        if !elements.is_empty() {
            let related = elements.into_iter().map(Value::Ref).collect();
            self.create(
                "IfcRelAssignsToControl",
                vec![
                    ("RelatingControl".to_owned(), Value::Ref(item)),
                    ("RelatedObjects".to_owned(), Value::List(related)),
                ],
            );
        }
        Ok((item, op))
    }

    /// The row's quantities, and the elements they come from.
    fn quantities(
        &mut self,
        row: usize,
        unit: Option<&str>,
    ) -> Result<(Vec<Value>, Vec<EntityId>), CostSheetError> {
        let refuse = |column: &str, reason: &str| CostSheetError::Cell {
            row,
            column: column.to_owned(),
            reason: reason.to_owned(),
        };
        let query = self.cell(row, "Query").map(str::to_owned);
        let property = self.cell(row, "Property").map(str::to_owned);
        if let Some(count) = self.number(row, "Quantity")? {
            // An exported row states the sum beside where it comes from.
            if query.is_none() {
                let unit = TableUnit::parse(unit.unwrap_or("piece"));
                let named = vec![("Name".to_owned(), text("Quantity"))];
                return Ok((
                    vec![Value::Ref(self.quantity(&unit, count, named))],
                    Vec::new(),
                ));
            }
        }
        let Some(query) = query else {
            return match property {
                Some(_) => Err(refuse("Property", "there is no Query to take it from")),
                None => Ok((Vec::new(), Vec::new())),
            };
        };
        let Some(property) = property else {
            return Err(refuse("Query", "name the quantity that counts in Property"));
        };
        let parsed =
            Selector::parse(&query).map_err(|error| refuse("Query", &error.to_string()))?;
        let elements = self
            .selector
            .select(&parsed)
            .map_err(|error| CostSheetError::Query { row, error })?;
        if elements.is_empty() {
            return Err(refuse("Query", "it selects nothing"));
        }
        if property.eq_ignore_ascii_case("Count") {
            #[allow(clippy::cast_precision_loss)]
            let count = elements.len() as f64;
            let named = vec![("Name".to_owned(), text("Count"))];
            let piece = TableUnit::Piece(unit.unwrap_or("piece").to_owned());
            let quantity = self.quantity(&piece, count, named);
            return Ok((vec![Value::Ref(quantity)], elements));
        }
        let (mut found, mut without) = (Vec::new(), Vec::new());
        for element in &elements {
            let kind = ExactSetKind::QuantitySet;
            let quantity = self
                .properties
                .exact_property_of_kind(*element, kind, None, &property)
                .map_err(|error| {
                    CostSheetError::Costing(CostingError::Property {
                        entity: *element,
                        error,
                    })
                })?;
            match quantity {
                ExactResolution::Present(quantity) => found.push(quantity.property_id),
                _ => without.push(*element),
            }
        }
        if found.is_empty() {
            return Err(refuse("Property", "no selected element has this quantity"));
        }
        if let Some(unit) = unit {
            let measure = |id: &EntityId| measure_of(&self.model.get(*id)?.type_name);
            let fits = match TableUnit::parse(unit) {
                TableUnit::Measured { measure: own, .. } => {
                    found.iter().all(|id| measure(id) == Some(own))
                }
                TableUnit::Piece(_) => found
                    .iter()
                    .all(|id| measure(id) == Some("IFCCOUNTMEASURE")),
            };
            if !fits {
                return Err(refuse(
                    "Unit",
                    "the elements' quantity is measured otherwise",
                ));
            }
        }
        if !without.is_empty() {
            self.notes.push(CostSheetNote::WithoutQuantity {
                row,
                elements: without,
            });
        }
        Ok((found.into_iter().map(Value::Ref).collect(), elements))
    }

    /// An `IfcPhysicalQuantity` of `count` units.
    fn quantity(&mut self, unit: &TableUnit, count: f64, mut named: NamedValues) -> EntityId {
        match unit {
            TableUnit::Measured { quantity, .. } => {
                let entity = self.unit(unit);
                named.push(("Unit".to_owned(), Value::Ref(entity)));
                named.push((quantity.1.to_owned(), Value::Real(count)));
                self.create(quantity.0, named)
            }
            TableUnit::Piece(_) => {
                let Value::Typed { value, .. } = typed("IFCCOUNTMEASURE", count) else {
                    unreachable!("typed gives a typed value")
                };
                named.push(("CountValue".to_owned(), *value));
                self.create("IfcQuantityCount", named)
            }
        }
    }

    /// `1 unit` as an `IfcMeasureWithUnit`.
    fn basis(&mut self, unit: &str) -> EntityId {
        let unit = TableUnit::parse(unit);
        let measure = match &unit {
            TableUnit::Measured { measure, .. } => measure,
            TableUnit::Piece(_) => "IFCCOUNTMEASURE",
        };
        let entity = self.unit(&unit);
        self.create(
            "IfcMeasureWithUnit",
            vec![
                ("ValueComponent".to_owned(), typed(measure, 1.0)),
                ("UnitComponent".to_owned(), Value::Ref(entity)),
            ],
        )
    }

    /// The unit entity, one for each unit of the table.
    fn unit(&mut self, unit: &TableUnit) -> EntityId {
        let key = format!("{unit:?}");
        if let Some(known) = self.units.get(&key) {
            return *known;
        }
        let token = |name: &str| Value::Enum(name.into());
        let made = match unit {
            TableUnit::Measured {
                si: Some((kind, prefix, name)),
                ..
            } => {
                let mut named = vec![
                    ("UnitType".to_owned(), token(kind)),
                    ("Name".to_owned(), token(name)),
                ];
                named.extend(prefix.map(|prefix| ("Prefix".to_owned(), token(prefix))));
                self.create("IfcSIUnit", named)
            }
            TableUnit::Measured { seconds, .. } => {
                let (name, seconds) = seconds.unwrap_or(("SECOND", 1.0));
                let second = self.unit(&TableUnit::parse("s"));
                let factor = self.create(
                    "IfcMeasureWithUnit",
                    vec![
                        (
                            "ValueComponent".to_owned(),
                            typed("IFCTIMEMEASURE", seconds),
                        ),
                        ("UnitComponent".to_owned(), Value::Ref(second)),
                    ],
                );
                let dimensions = self.dimensions([0, 0, 1]);
                self.create(
                    "IfcConversionBasedUnit",
                    vec![
                        ("Dimensions".to_owned(), Value::Ref(dimensions)),
                        ("UnitType".to_owned(), token("TIMEUNIT")),
                        ("Name".to_owned(), text(name)),
                        ("ConversionFactor".to_owned(), Value::Ref(factor)),
                    ],
                )
            }
            TableUnit::Piece(name) => {
                let dimensions = self.dimensions([0, 0, 0]);
                self.create(
                    "IfcContextDependentUnit",
                    vec![
                        ("Dimensions".to_owned(), Value::Ref(dimensions)),
                        ("UnitType".to_owned(), token("USERDEFINED")),
                        ("Name".to_owned(), text(name)),
                    ],
                )
            }
        };
        self.units.insert(key, made);
        made
    }

    /// Exponents of length, mass and time; the others are 0.
    fn dimensions(&mut self, exponents: [i64; 3]) -> EntityId {
        let names = [
            "LengthExponent",
            "MassExponent",
            "TimeExponent",
            "ElectricCurrentExponent",
            "ThermodynamicTemperatureExponent",
            "AmountOfSubstanceExponent",
            "LuminousIntensityExponent",
        ];
        let named = names
            .iter()
            .enumerate()
            .map(|(at, name)| {
                let exponent = exponents.get(at).copied().unwrap_or(0);
                ((*name).to_owned(), Value::Integer(exponent))
            })
            .collect();
        self.create("IfcDimensionalExponents", named)
    }
}

fn text(value: &str) -> Value {
    Value::Text(value.into())
}
