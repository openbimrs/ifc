//! Contacts, places, types, components and their attributes.

use std::collections::BTreeMap;

use ifc_model::{EntityId, Model};

use super::columns::{Column, LAYOUTS};
use super::reader::{History, Reader};
use super::sets::Sets;
use super::{Cobie, CobieError, CobieNote, CobieOptions, CobieReason, CobieSheet};
use crate::sheet::Sheet;

/// The null of the format.
const NONE: &str = "n/a";

const FLOOR_HEIGHT: &[&str] = &[
    "Height",
    "NetHeight",
    "GrossHeight",
    "Net Height",
    "Gross Height",
    "StoreyHeight",
    "Storey Height",
    "FloorHeight",
    "Floor Height",
];

/// The columns of `Type` a property fills as it is, with the names it can
/// have, as the format's own converter reads them.
const TYPE_TEXTS: [(&str, &[&str]); 18] = [
    ("AssetType", &["AssetType", "AssetAccountingType"]),
    ("Manufacturer", &["Manufacturer"]),
    (
        "ModelNumber",
        &["ModelNumber", "ArticleNumber", "ModelLabel"],
    ),
    ("WarrantyGuarantorParts", &["WarrantyGuarantorParts"]),
    ("WarrantyGuarantorLabor", &["WarrantyGuarantorLabor"]),
    (
        "WarrantyDescription",
        &["WarrantyDescription", "WarrantyIdentifier"],
    ),
    ("ModelReference", &["ModelReference", "Reference"]),
    ("Shape", &["Shape"]),
    ("Size", &["Size"]),
    ("Color", &["Color", "Colour"]),
    ("Finish", &["Finish"]),
    ("Grade", &["Grade"]),
    ("Material", &["Material"]),
    ("Constituents", &["Constituents", "Parts"]),
    ("Features", &["Features"]),
    (
        "AccessibilityPerformance",
        &["AccessibilityPerformance", "Access"],
    ),
    ("CodePerformance", &["CodePerformance", "Regulation"]),
    (
        "SustainabilityPerformance",
        &["SustainabilityPerformance", "Environmental"],
    ),
];

const TYPE_NUMBERS: [(&str, &[&str]); 4] = [
    (
        "ReplacementCost",
        &["ReplacementCost", "Replacement Cost", "Cost", "Replacement"],
    ),
    ("NominalLength", &["NominalLength", "OverallLength"]),
    ("NominalWidth", &["NominalWidth", "Width"]),
    ("NominalHeight", &["NominalHeight", "Height"]),
];

const COMPONENT_TEXTS: [&str; 6] = [
    "SerialNumber",
    "InstallationDate",
    "WarrantyStartDate",
    "TagNumber",
    "BarCode",
    "AssetIdentifier",
];

/// One row, by column.
pub(super) type Row = BTreeMap<&'static str, String>;

pub(super) struct Writer<'m> {
    pub(super) reader: Reader<'m>,
    pub(super) sets: Sets,
    options: &'m CobieOptions,
    rows: BTreeMap<&'static str, Vec<Row>>,
    /// The sheet of every object that has a row, in the order of the rows.
    placed: Vec<(EntityId, &'static str)>,
    pub(super) sheets: BTreeMap<EntityId, &'static str>,
    notes: Vec<CobieNote>,
}

impl<'m> Writer<'m> {
    pub(super) fn new(model: &'m Model, options: &'m CobieOptions) -> Result<Self, CobieError> {
        Ok(Self {
            reader: Reader::new(model)?,
            sets: Sets::new(model),
            options,
            rows: BTreeMap::new(),
            placed: Vec::new(),
            sheets: BTreeMap::new(),
            notes: Vec::new(),
        })
    }

    pub(super) fn note(&mut self, entity: EntityId, reason: CobieReason) {
        self.notes.push(CobieNote { entity, reason });
    }

    /// Add a row of `id` with what every sheet has, and `cells`.
    pub(super) fn push(
        &mut self,
        sheet: &'static str,
        id: EntityId,
        cells: impl IntoIterator<Item = (&'static str, Option<String>)>,
    ) {
        let mut row = self.common(id);
        put(&mut row, cells);
        self.rows.entry(sheet).or_default().push(row);
        if self.sheets.insert(id, sheet).is_none() {
            self.placed.push((id, sheet));
        }
    }

    fn common(&self, id: EntityId) -> Row {
        let reader = &self.reader;
        let mut row = made(reader.history(id));
        let cells = [
            ("Name", reader.text(id, "Name")),
            ("Description", reader.text(id, "Description")),
            ("ExternalObject", reader.class(id)),
            ("ExternalIdentifier", reader.text(id, "GlobalId")),
        ];
        put(&mut row, cells);
        row
    }

    /// The classification of `id`.
    pub(super) fn category(&mut self, id: EntityId) -> Option<String> {
        let (category, empty) = self.reader.category(id);
        if empty {
            self.note(id, CobieReason::EmptyClassification);
        }
        category
    }

    /// The name of `id`, `None` when it has no row on `sheet`.
    pub(super) fn name_on(&self, id: EntityId, sheet: &str) -> Option<String> {
        let own = self.sheets.get(&id).is_some_and(|own| *own == sheet);
        own.then(|| self.reader.text(id, "Name")).flatten()
    }

    pub(super) fn contacts(&mut self) {
        let reader = &self.reader;
        let mut actors: Vec<(EntityId, EntityId)> = Vec::new();
        for party in reader.all("IfcPersonAndOrganization") {
            actors.push((party, party));
        }
        for actor in reader.all("IfcActor") {
            if let Some(&party) = reader.refs(actor, "TheActor").first() {
                match actors.iter_mut().find(|(_, own)| *own == party) {
                    Some(known) => known.0 = actor,
                    None => actors.push((actor, party)),
                }
            }
        }
        let mut seen = Vec::new();
        for (from, party) in actors {
            let email = self.reader.email(party);
            // One person in several organizations, or written several times.
            if let Some(email) = email.as_deref().map(str::to_lowercase) {
                if seen.contains(&email) {
                    continue;
                }
                seen.push(email);
            }
            let row = self.contact(from, party, email);
            self.rows.entry("Contact").or_default().push(row);
        }
    }

    fn contact(&self, from: EntityId, party: EntityId, email: Option<String>) -> Row {
        let reader = &self.reader;
        let [person, organization] = reader.party(party);
        let mut roles: Vec<String> = Vec::new();
        for owner in [Some(party), person, organization].into_iter().flatten() {
            for role in reader.refs(owner, "Roles") {
                let name = reader
                    .text(role, "Role")
                    .filter(|role| role != "USERDEFINED");
                let name = name.or_else(|| reader.text(role, "UserDefinedRole"));
                if let Some(name) = name.filter(|name| !roles.contains(name)) {
                    roles.push(name);
                }
            }
        }
        // A party is no object and has no history; it is as old as the project.
        let history = if from == party {
            reader.project_history()
        } else {
            reader.history(from)
        };
        let mut row = made(history);
        let first = |attribute| reader.address(party, |a| reader.first_text(a, attribute));
        let plain = |attribute| reader.address(party, |a| reader.text(a, attribute));
        let street = reader.address(party, |address| {
            let lines = reader.value(address, "AddressLines")?.as_list()?.iter();
            let lines: Vec<&str> = lines.filter_map(|line| line.as_text()).collect();
            (!lines.is_empty()).then(|| lines.join(", "))
        });
        let of = |party: Option<EntityId>, attribute| reader.text(party?, attribute);
        let code = of(organization, "Identification").or_else(|| of(organization, "Id"));
        put(
            &mut row,
            [
                ("Email", email),
                ("Category", (!roles.is_empty()).then(|| roles.join(","))),
                ("Company", of(organization, "Name")),
                ("Phone", first("TelephoneNumbers")),
                ("ExternalObject", reader.class(from)),
                ("ExternalIdentifier", reader.text(from, "GlobalId")),
                ("Department", plain("InternalLocation")),
                ("OrganizationCode", code),
                ("GivenName", of(person, "GivenName")),
                ("FamilyName", of(person, "FamilyName")),
                ("Street", street),
                ("PostalBox", plain("PostalBox")),
                ("Town", plain("Town")),
                ("StateRegion", plain("Region")),
                ("PostalCode", plain("PostalCode")),
                ("Country", plain("Country")),
            ],
        );
        row
    }

    pub(super) fn facilities(&mut self) {
        // IFC4X3 has bridges, roads and the like beside buildings.
        let class = ["IfcFacility", "IfcBuilding"]
            .into_iter()
            .find(|class| self.reader.has_class(class));
        let project = self.reader.all("IfcProject").first().copied();
        for id in self.reader.all(class.unwrap_or("IfcBuilding")) {
            let category = self.category(id);
            let reader = &self.reader;
            let site = reader.ancestor(id, "IfcSite");
            let of = |object: Option<EntityId>, attribute| reader.text(object?, attribute);
            let class = |object: Option<EntityId>| reader.class(object?);
            let within = ["IfcBuildingStorey", "IfcSpace"].map(|class| reader.all(class));
            let measured = std::iter::once(id)
                .chain(within.into_iter().flatten())
                .find_map(|object| self.sets.method(object));
            let cells = [
                ("Category", category),
                ("ProjectName", of(project, "Name")),
                ("SiteName", of(site, "Name")),
                ("LinearUnits", reader.project_unit("LENGTHUNIT")),
                ("AreaUnits", reader.project_unit("AREAUNIT")),
                ("VolumeUnits", reader.project_unit("VOLUMEUNIT")),
                ("CurrencyUnit", reader.currency()),
                ("AreaMeasurement", measured),
                ("ExternalProjectObject", class(project)),
                ("ExternalProjectIdentifier", of(project, "GlobalId")),
                ("ExternalSiteObject", class(site)),
                ("ExternalSiteIdentifier", of(site, "GlobalId")),
                // One pair of columns for each of the three.
                ("ExternalObject", None),
                ("ExternalIdentifier", None),
                ("ExternalFacilityObject", class(Some(id))),
                ("ExternalFacilityIdentifier", of(Some(id), "GlobalId")),
                ("ProjectDescription", of(project, "Description")),
                ("SiteDescription", of(site, "Description")),
                ("Phase", of(project, "Phase")),
            ];
            self.push("Facility", id, cells);
        }
    }

    pub(super) fn floors(&mut self) {
        for id in self.reader.all("IfcBuildingStorey") {
            let category = self.category(id);
            let cells = [
                ("Category", category),
                ("Elevation", self.reader.text(id, "Elevation")),
                ("Height", self.sets.number(&self.reader, id, FLOOR_HEIGHT)),
            ];
            self.push("Floor", id, cells);
        }
    }

    pub(super) fn spaces(&mut self) {
        for id in self.reader.all("IfcSpace") {
            let category = self.category(id);
            let reader = &self.reader;
            let floor = reader.ancestor(id, "IfcBuildingStorey");
            let number = |names| self.sets.number(reader, id, names);
            let described = reader.text(id, "Description");
            let cells = [
                ("Category", category),
                (
                    "FloorName",
                    floor.and_then(|floor| reader.text(floor, "Name")),
                ),
                // The title of a room, where it has no description.
                (
                    "Description",
                    described.or_else(|| reader.text(id, "LongName")),
                ),
                ("RoomTag", self.sets.text(id, &["RoomTag", "Room Tag"])),
                (
                    "UsableHeight",
                    number(&["UsableHeight", "FinishCeilingHeight", "Height"]),
                ),
                ("GrossArea", number(&["GrossFloorArea", "GrossArea"])),
                ("NetArea", number(&["NetFloorArea", "NetArea"])),
            ];
            self.push("Space", id, cells);
        }
    }

    /// Whether elements of the class of `id`, or of the class its type is
    /// for, are left out.
    fn is_excluded(&self, id: EntityId, suffix: &str) -> bool {
        let mut excluded = self.options.excluded.iter();
        excluded.any(|class| self.reader.is_a(id, &format!("{class}{suffix}")))
    }

    pub(super) fn types(&mut self) {
        // The styles were no element types before IFC4X3 dropped them.
        for class in ["IfcElementType", "IfcDoorStyle", "IfcWindowStyle"] {
            for id in self.reader.all(class) {
                if !self.is_excluded(id, "Type") {
                    let category = self.category(id);
                    let row = self.type_cells(id, category);
                    self.push("Type", id, row);
                }
            }
        }
    }

    fn type_cells(
        &self,
        id: EntityId,
        category: Option<String>,
    ) -> Vec<(&'static str, Option<String>)> {
        let (reader, sets) = (&self.reader, &self.sets);
        let mut cells = vec![("Category", category)];
        for (column, names) in TYPE_TEXTS {
            cells.push((column, sets.text(id, names)));
        }
        for (column, names) in TYPE_NUMBERS {
            cells.push((column, sets.number(reader, id, names)));
        }
        let life = &["ExpectedLife", "Expected Life", "ServiceLifeDuration"][..];
        let (life, unit) = sets.duration(reader, id, life).unzip();
        let named = sets.text(id, &["DurationUnit"]);
        cells.push(("ExpectedLife", life));
        cells.push(("DurationUnit", named.or(unit.flatten())));

        // `Pset_Warranty` states one warranty, for parts and labor alike.
        let contact = sets.text(id, &["PointOfContact"]);
        for (column, _) in &TYPE_TEXTS[3..=4] {
            let cell = cells.iter_mut().find(|cell| cell.0 == *column);
            if let Some(cell) = cell.filter(|cell| cell.1.is_none()) {
                cell.1.clone_from(&contact);
            }
        }
        let duration = |name| sets.duration(reader, id, &[name, "WarrantyPeriod"]);
        let (parts, unit) = duration("WarrantyDurationParts").unzip();
        let (labor, other) = duration("WarrantyDurationLabor").unzip();
        let named = sets.text(id, &["WarrantyDurationUnit"]);
        let unit = named.or(unit.flatten()).or(other.flatten());
        cells.push(("WarrantyDurationParts", parts));
        cells.push(("WarrantyDurationLabor", labor));
        cells.push(("WarrantyDurationUnit", unit));
        cells
    }

    pub(super) fn components(&mut self) {
        for id in self.reader.all("IfcElement") {
            if self.is_excluded(id, "") {
                continue;
            }
            let reader = &self.reader;
            let of_type = reader.type_of(id);
            let space = reader.ancestor(id, "IfcSpace");
            let mut cells = vec![
                (
                    "TypeName",
                    of_type.and_then(|of_type| self.name_on(of_type, "Type")),
                ),
                ("Space", space.and_then(|space| reader.text(space, "Name"))),
            ];
            for column in COMPONENT_TEXTS {
                cells.push((column, self.sets.text(id, &[column])));
            }
            self.push("Component", id, cells);
        }
    }

    pub(super) fn attributes(&mut self) {
        for (id, sheet) in self.placed.clone() {
            let row_name = self.reader.text(id, "Name");
            for rest in self.sets.rest(&self.reader, id) {
                if rest.value.is_none() {
                    self.note(id, CobieReason::PropertyForm);
                    continue;
                }
                let mut row = made(self.reader.history(rest.set));
                let set = rest.set_name;
                put(
                    &mut row,
                    [
                        ("Name", Some(rest.name)),
                        ("Category", self.options.attribute_category.clone()),
                        ("SheetName", Some(sheet.to_owned())),
                        ("RowName", row_name.clone()),
                        ("Value", rest.value),
                        ("Unit", rest.unit),
                        ("ExternalObject", set.clone()),
                        ("ExternalIdentifier", self.reader.text(rest.set, "GlobalId")),
                        ("Description", rest.description.or(set)),
                        ("AllowedValues", rest.allowed),
                    ],
                );
                self.rows.entry("Attribute").or_default().push(row);
            }
        }
    }

    pub(super) fn finish(mut self) -> Cobie {
        let sheets = LAYOUTS.iter().map(|layout| {
            let rows = self.rows.remove(layout.name).unwrap_or_default();
            let line = |mut row: Row| {
                let cell = |column: &Column| row.remove(column.name);
                let cells: Vec<Option<String>> = layout.columns.iter().map(cell).collect();
                debug_assert!(row.is_empty(), "{}: no columns {row:?}", layout.name);
                let null = |cell: Option<String>| cell.unwrap_or_else(|| NONE.to_owned());
                cells.into_iter().map(null).collect()
            };
            let header = layout.columns.iter().map(|c| c.name.to_owned()).collect();
            CobieSheet {
                name: layout.name,
                table: Sheet::new(header, rows.into_iter().map(line).collect()),
            }
        });
        let sheets = sheets.collect();
        Cobie {
            sheets,
            notes: self.notes,
        }
    }
}

fn made(history: History) -> Row {
    let mut row = Row::new();
    put(
        &mut row,
        [
            ("CreatedBy", history.by),
            ("CreatedOn", history.on),
            ("ExternalSystem", history.with),
        ],
    );
    row
}

fn put(row: &mut Row, cells: impl IntoIterator<Item = (&'static str, Option<String>)>) {
    for (column, value) in cells {
        match value {
            Some(value) => row.insert(column, value),
            None => row.remove(column),
        };
    }
}
