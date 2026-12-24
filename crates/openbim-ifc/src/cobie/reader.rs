//! What the sheets ask of a model, by attribute name in its own release.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use ifc_model::{EntityId, Model, Value};
use ifc_properties::{measure_unit_type, project_units, unit, MeasureUnitType, UnitKind};
use ifc_schema::{for_version, Schema, SchemaVersion};

use super::CobieError;

/// The slot of an attribute in a class, once looked up.
type Slots = BTreeMap<(Arc<str>, &'static str), Option<usize>>;

pub(super) struct Reader<'m> {
    pub(super) model: &'m Model,
    schema: &'static Schema,
    version: SchemaVersion,
    slots: RefCell<Slots>,
    /// What each object is part of or in.
    parents: BTreeMap<EntityId, EntityId>,
    /// `(relationship, whole, parts)`.
    pub(super) wholes: Vec<(EntityId, EntityId, Vec<EntityId>)>,
    types: BTreeMap<EntityId, EntityId>,
    classifications: BTreeMap<EntityId, Vec<EntityId>>,
    units: Vec<(EntityId, UnitKind)>,
}

impl<'m> Reader<'m> {
    pub(super) fn new(model: &'m Model) -> Result<Self, CobieError> {
        let token = model.header().schema_token().unwrap_or_default();
        let refused = || CobieError::Schema {
            token: token.to_owned(),
        };
        let version = SchemaVersion::from_header_token(token).ok_or_else(refused)?;
        // The property and system views bind these releases and no others.
        ifc_properties::exact_schema(model).map_err(|_| refused())?;
        ifc_systems::schema_of(model).map_err(|_| refused())?;
        let schema = for_version(version).map_err(|_| refused())?;
        let mut reader = Self {
            model,
            schema,
            version,
            slots: RefCell::default(),
            parents: BTreeMap::new(),
            wholes: Vec::new(),
            types: BTreeMap::new(),
            classifications: BTreeMap::new(),
            units: project_units(model),
        };
        for class in ["IfcRelAggregates", "IfcRelNests"] {
            for (rel, wholes, parts) in reader.links(class, "RelatingObject", "RelatedObjects") {
                for whole in wholes {
                    for part in &parts {
                        reader.parents.entry(*part).or_insert(whole);
                    }
                    reader.wholes.push((rel, whole, parts.clone()));
                }
            }
        }
        let contained = "IfcRelContainedInSpatialStructure";
        for (_, places, parts) in reader.links(contained, "RelatingStructure", "RelatedElements") {
            for part in parts {
                if let Some(place) = places.first() {
                    reader.parents.entry(part).or_insert(*place);
                }
            }
        }
        for (_, types, objects) in
            reader.links("IfcRelDefinesByType", "RelatingType", "RelatedObjects")
        {
            for object in objects {
                if let Some(type_object) = types.first() {
                    reader.types.entry(object).or_insert(*type_object);
                }
            }
        }
        let associated = "IfcRelAssociatesClassification";
        for (_, references, objects) in
            reader.links(associated, "RelatingClassification", "RelatedObjects")
        {
            for object in objects {
                let own = reader.classifications.entry(object).or_default();
                own.extend(&references);
            }
        }
        Ok(reader)
    }

    /// Every entity of `class` and its subtypes; none when the release lacks
    /// it.
    pub(super) fn all(&self, class: &str) -> Vec<EntityId> {
        crate::ids_of_type_including_subtypes(self.model, self.schema, class)
    }

    pub(super) fn has_class(&self, class: &str) -> bool {
        self.schema.entity(class).is_some()
    }

    pub(super) fn is_a(&self, id: EntityId, class: &str) -> bool {
        self.model
            .get(id)
            .is_some_and(|entity| self.schema.accepts_type(class, &entity.type_name))
    }

    /// The class as the schema spells it.
    pub(super) fn class(&self, id: EntityId) -> Option<String> {
        let entity = self.model.get(id)?;
        Some(match self.schema.entity(&entity.type_name) {
            Some(class) => class.name.to_string(),
            None => entity.type_name.to_string(),
        })
    }

    pub(super) fn value(&self, id: EntityId, attribute: &'static str) -> Option<&'m Value> {
        let entity = self.model.get(id)?;
        let mut slots = self.slots.borrow_mut();
        let slot = slots
            .entry((entity.type_name.clone(), attribute))
            .or_insert_with(|| {
                let names = self.schema.attribute_names(&entity.type_name);
                names.iter().position(|name| *name == attribute)
            });
        entity.attributes.get((*slot)?)
    }

    /// An attribute that is text, a number or an enumeration; `None` when it
    /// is empty.
    pub(super) fn text(&self, id: EntityId, attribute: &'static str) -> Option<String> {
        plain(self.value(id, attribute)?)
    }

    /// The first text of a list.
    pub(super) fn first_text(&self, id: EntityId, attribute: &'static str) -> Option<String> {
        self.value(id, attribute)?.as_list()?.iter().find_map(plain)
    }

    pub(super) fn refs(&self, id: EntityId, attribute: &'static str) -> Vec<EntityId> {
        let mut found = Vec::new();
        if let Some(value) = self.value(id, attribute) {
            value.for_each_ref(&mut |id| found.push(id));
        }
        found
    }

    /// `(relationship, one side, other side)` of every relationship of `class`.
    pub(super) fn links(
        &self,
        class: &str,
        one: &'static str,
        other: &'static str,
    ) -> Vec<(EntityId, Vec<EntityId>, Vec<EntityId>)> {
        let all = self.all(class).into_iter();
        all.map(|id| (id, self.refs(id, one), self.refs(id, other)))
            .collect()
    }

    /// The nearest `class` an object is part of or in.
    pub(super) fn ancestor(&self, id: EntityId, class: &str) -> Option<EntityId> {
        let mut at = id;
        // Deeper than any project; a circle ends here too.
        for _ in 0..64 {
            at = *self.parents.get(&at)?;
            if self.is_a(at, class) {
                return Some(at);
            }
        }
        None
    }

    pub(super) fn type_of(&self, id: EntityId) -> Option<EntityId> {
        self.types.get(&id).copied()
    }

    /// `code : title` of each classification, commas between them, and
    /// whether one has neither.
    pub(super) fn category(&self, id: EntityId) -> (Option<String>, bool) {
        let mut empty = false;
        let mut found: Vec<String> = Vec::new();
        for reference in self.classifications.get(&id).into_iter().flatten() {
            let code = self
                .text(*reference, "Identification")
                .or_else(|| self.text(*reference, "ItemReference"));
            // An `IfcClassification` alone names a system, not a class in it.
            let name = self
                .text(*reference, "Name")
                .filter(|_| !self.is_a(*reference, "IfcClassification"));
            let text = match (code, name) {
                (Some(code), Some(name)) if code != name => format!("{code} : {name}"),
                (Some(text), _) | (None, Some(text)) => text,
                (None, None) => {
                    empty = true;
                    continue;
                }
            };
            if !found.contains(&text) {
                found.push(text);
            }
        }
        ((!found.is_empty()).then(|| found.join(",")), empty)
    }

    /// The person and the organization of an actor.
    pub(super) fn party(&self, actor: EntityId) -> [Option<EntityId>; 2] {
        if self.is_a(actor, "IfcPersonAndOrganization") {
            let first = |attribute| self.refs(actor, attribute).first().copied();
            [first("ThePerson"), first("TheOrganization")]
        } else if self.is_a(actor, "IfcPerson") {
            [Some(actor), None]
        } else {
            [None, Some(actor)]
        }
    }

    /// `read` of the first address that has it, the person's before the
    /// organization's.
    pub(super) fn address(
        &self,
        actor: EntityId,
        read: impl Fn(EntityId) -> Option<String>,
    ) -> Option<String> {
        let parties = self.party(actor).into_iter().flatten();
        let mut addresses = parties.flat_map(|party| self.refs(party, "Addresses"));
        addresses.find_map(read)
    }

    pub(super) fn email(&self, actor: EntityId) -> Option<String> {
        self.address(actor, |address| {
            self.first_text(address, "ElectronicMailAddresses")
        })
    }

    /// Who made an object, when and with what, by its own history. IFC4 made
    /// that optional.
    pub(super) fn history(&self, id: EntityId) -> History {
        let Some(&history) = self.refs(id, "OwnerHistory").first() else {
            return History::default();
        };
        self.history_of(history)
    }

    /// The history of the project, for what is no object and has none.
    pub(super) fn project_history(&self) -> History {
        self.all("IfcProject")
            .first()
            .map(|project| self.history(*project))
            .unwrap_or_default()
    }

    fn history_of(&self, history: EntityId) -> History {
        let first = |attribute| self.refs(history, attribute).first().copied();
        let created = match self.value(history, "CreationDate").map(Value::unwrap_typed) {
            // Exporters without a clock write 0.
            Some(Value::Integer(seconds)) if *seconds > 0 => Some(date_time(*seconds)),
            _ => None,
        };
        History {
            by: first("OwningUser").and_then(|user| self.email(user)),
            on: created,
            with: first("OwningApplication")
                .and_then(|application| self.text(application, "ApplicationFullName")),
        }
    }

    /// The project's unit of a type such as `LENGTHUNIT`, in words.
    pub(super) fn project_unit(&self, unit_type: &str) -> Option<String> {
        let own = |(_, kind): &&(EntityId, UnitKind)| kind.unit_type() == Some(unit_type);
        self.words(&self.units.iter().find(own)?.1)
    }

    pub(super) fn currency(&self) -> Option<String> {
        self.units.iter().find_map(|(_, kind)| match kind {
            UnitKind::Monetary { currency } => currency.as_deref().map(str::to_owned),
            _ => None,
        })
    }

    /// The unit of a value in words: its own, else the project's for its
    /// measure.
    pub(super) fn unit_of(&self, own: Option<EntityId>, measure: Option<&str>) -> Option<String> {
        if let Some(own) = own {
            return self.words(&unit(self.model, own)?);
        }
        let measure = measure?;
        if measure.eq_ignore_ascii_case("IFCMONETARYMEASURE") {
            return self.currency();
        }
        match measure_unit_type(self.version, measure).ok()? {
            MeasureUnitType::Named(unit_type) | MeasureUnitType::Derived(unit_type) => {
                self.project_unit(&unit_type)
            }
            _ => None,
        }
    }

    /// Whether a value with a unit of its own is still in the project's.
    pub(super) fn is_project_unit(&self, own: Option<EntityId>) -> bool {
        own.is_none_or(|own| self.units.iter().any(|(id, _)| *id == own))
    }

    /// The words COBie uses: `millimeters`, `square meters`, `cubic feet`.
    fn words(&self, kind: &UnitKind) -> Option<String> {
        match kind {
            UnitKind::Si { name, prefix, .. } => {
                let prefix = prefix.as_deref().unwrap_or_default().to_lowercase();
                Some(match &**name {
                    "METRE" => format!("{prefix}meters"),
                    "SQUARE_METRE" => format!("square {prefix}meters"),
                    "CUBIC_METRE" => format!("cubic {prefix}meters"),
                    name => format!("{prefix}{}", name.to_lowercase().replace('_', " ")),
                })
            }
            UnitKind::Conversion { name, .. } => {
                let name = name.as_deref()?.to_lowercase();
                Some(match &*name {
                    "foot" | "inch" | "square foot" | "square inch" | "cubic foot"
                    | "cubic inch" => name.replace("foot", "feet").replace("inch", "inches"),
                    _ => name,
                })
            }
            UnitKind::Derived { elements, .. } => {
                let factors: Option<Vec<String>> = elements
                    .iter()
                    .map(|(of, exponent)| {
                        let words = self.words(&unit(self.model, *of)?)?;
                        Some(match exponent {
                            1 => words,
                            _ => format!("{words}^{exponent}"),
                        })
                    })
                    .collect();
                factors.map(|factors| factors.join(" * "))
            }
            _ => None,
        }
    }
}

/// Who made something, when and with what.
#[derive(Debug, Clone, Default)]
pub(super) struct History {
    pub(super) by: Option<String>,
    pub(super) on: Option<String>,
    pub(super) with: Option<String>,
}

fn plain(value: &Value) -> Option<String> {
    let text = match value.unwrap_typed() {
        Value::Text(text) | Value::Enum(text) => text.trim().to_owned(),
        Value::Integer(number) => number.to_string(),
        Value::Real(number) => number.to_string(),
        _ => return None,
    };
    (!text.is_empty()).then_some(text)
}

/// Seconds since 1970 as `YYYY-MM-DDThh:mm:ss`.
fn date_time(seconds: i64) -> String {
    let (days, rest) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    // Count from a March, so that the leap day is the last of its year.
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    let (hour, minute, second) = (rest / 3_600, rest / 60 % 60, rest % 60);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}")
}

#[cfg(test)]
mod tests {
    use super::date_time;

    #[test]
    fn seconds_become_dates() {
        for (seconds, text) in [
            (1, "1970-01-01T00:00:01"),
            (951_782_400, "2000-02-29T00:00:00"),
            (1_078_099_199, "2004-02-29T23:59:59"),
            (1_078_099_200, "2004-03-01T00:00:00"),
            (4_107_542_400, "2100-03-01T00:00:00"),
        ] {
            assert_eq!(date_time(seconds), text);
        }
    }
}
