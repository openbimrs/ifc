//! Zones, systems and what ties components, tasks and documents together.

use std::collections::{BTreeMap, BTreeSet};

use ifc_model::EntityId;
use ifc_systems::{ports, systems, zones, ConnectionGraph, SchemaResolutionError};

use super::objects::Writer;
use super::sets::iso_duration;
use super::{CobieError, CobieReason};

type Refused = SchemaResolutionError;

impl Writer<'_> {
    fn refused(&self) -> impl Fn(Refused) -> CobieError {
        let token = self.reader.model.header().schema_token();
        let token = token.unwrap_or_default().to_owned();
        move |_| CobieError::Schema {
            token: token.clone(),
        }
    }

    /// The classification, else what the object is called a kind of.
    fn kind(&mut self, id: EntityId) -> Option<String> {
        let category = self.category(id);
        category
            .or_else(|| self.reader.text(id, "ObjectType"))
            .or_else(|| {
                let kind = self.reader.text(id, "PredefinedType");
                kind.filter(|kind| kind != "NOTDEFINED" && kind != "USERDEFINED")
            })
    }

    pub(super) fn zones(&mut self) -> Result<(), CobieError> {
        let (zones, _) = zones(self.reader.model).map_err(self.refused())?;
        let members: BTreeMap<EntityId, &[EntityId]> = zones
            .iter()
            .map(|zone| (zone.id, &zone.members[..]))
            .collect();
        for zone in &zones {
            // The spaces of the zones in it are its spaces too.
            let mut names = BTreeSet::new();
            let mut seen = BTreeSet::new();
            let mut open = vec![zone.id];
            while let Some(id) = open.pop() {
                if !seen.insert(id) {
                    continue;
                }
                match members.get(&id) {
                    Some(members) => open.extend(*members),
                    None => match self.name_on(id, "Space") {
                        Some(name) => {
                            names.insert(name);
                        }
                        None => self.note(id, CobieReason::ZoneMember),
                    },
                }
            }
            let category = self.kind(zone.id);
            self.push_each(
                "Zone",
                zone.id,
                "SpaceNames",
                names,
                &[("Category", category)],
            );
        }
        Ok(())
    }

    pub(super) fn systems(&mut self) -> Result<(), CobieError> {
        let (systems, _) = systems(self.reader.model).map_err(self.refused())?;
        for system in systems {
            // Systems by their class only; a zone, one from IFC4 on, has its
            // own sheet.
            let other = ["IfcStructuralAnalysisModel", "IfcZone"];
            if other.iter().any(|class| self.reader.is_a(system.id, class)) {
                continue;
            }
            let members = system.members.iter();
            let names = members
                .filter_map(|member| self.name_on(*member, "Component"))
                .collect();
            let category = self.kind(system.id);
            let cells = [("Category", category)];
            self.push_each("System", system.id, "ComponentNames", names, &cells);
        }
        Ok(())
    }

    /// One row of `id` for each name in `column`: a name may have the comma
    /// that would part a list. One row without a name when there is none.
    fn push_each(
        &mut self,
        sheet: &'static str,
        id: EntityId,
        column: &'static str,
        names: BTreeSet<String>,
        cells: &[(&'static str, Option<String>)],
    ) {
        let mut names: Vec<Option<String>> = names.into_iter().map(Some).collect();
        if names.is_empty() {
            names.push(None);
        }
        for name in names {
            let cells = cells.iter().cloned().chain([(column, name)]);
            self.push(sheet, id, cells);
        }
    }

    pub(super) fn assemblies(&mut self) {
        for (relation, whole, parts) in self.reader.wholes.clone() {
            let Some(sheet) = self.sheets.get(&whole).copied() else {
                continue;
            };
            if !["Type", "Component"].contains(&sheet) {
                continue;
            }
            let children: Vec<String> = parts
                .iter()
                .filter_map(|part| self.name_on(*part, sheet))
                .collect();
            if children.is_empty() {
                continue;
            }
            let parent = self.reader.text(whole, "Name");
            let name = self.reader.text(relation, "Name");
            let cells = [
                ("Name", name.or_else(|| parent.clone())),
                ("SheetName", Some(sheet.to_owned())),
                ("ParentName", parent),
                ("ChildNames", Some(children.join(","))),
                // What IFC aggregates or nests belongs together.
                ("AssemblyType", Some("Fixed".to_owned())),
            ];
            self.push("Assembly", relation, cells);
        }
    }

    pub(super) fn connections(&mut self) -> Result<(), CobieError> {
        let model = self.reader.model;
        let (graph, _) = ConnectionGraph::build(model).map_err(self.refused())?;
        let (ports, _) = ports(model).map_err(self.refused())?;
        let owners: BTreeMap<EntityId, EntityId> = ports
            .iter()
            .filter_map(|port| Some((port.id, port.element?)))
            .collect();
        let named = |writer: &Self, port: EntityId| {
            let owner = owners.get(&port)?;
            let own = writer.sheets.get(owner) == Some(&"Component");
            own.then(|| writer.reader.text(*owner, "Name"))
        };
        for connection in graph.connections() {
            let [one, other] = [connection.relating, connection.related];
            // Between pipes and ducts, which are no components.
            let (Some(first), Some(second)) = (named(self, one), named(self, other)) else {
                continue;
            };
            let reader = &self.reader;
            let kind = |port| {
                let system = reader.text(port, "SystemType");
                reader
                    .text(port, "ObjectType")
                    .or(system.filter(|kind| kind != "NOTDEFINED" && kind != "USERDEFINED"))
            };
            let realizing = connection.realizing;
            let cells = [
                ("ConnectionType", kind(one).or_else(|| kind(other))),
                ("SheetName", Some("Component".to_owned())),
                ("RowName1", first),
                ("RowName2", second),
                (
                    "RealizingElement",
                    realizing.and_then(|id| self.name_on(id, "Component")),
                ),
                ("PortName1", reader.text(one, "Name")),
                ("PortName2", reader.text(other, "Name")),
            ];
            self.push("Connection", connection.id, cells);
        }
        Ok(())
    }

    /// The names on `sheet` of what a relationship assigns to each object.
    fn assigned(
        &self,
        class: &str,
        to: &'static str,
        sheet: &str,
    ) -> BTreeMap<EntityId, BTreeSet<String>> {
        let mut found: BTreeMap<EntityId, BTreeSet<String>> = BTreeMap::new();
        for (_, to, objects) in self.reader.links(class, to, "RelatedObjects") {
            for to in to {
                let names = objects.iter().filter_map(|id| self.name_on(*id, sheet));
                found.entry(to).or_default().extend(names);
            }
        }
        found
    }

    pub(super) fn spares(&mut self) {
        let mut types = self.assigned("IfcRelAssignsToResource", "RelatingResource", "Type");
        for id in self.reader.all("IfcConstructionProductResource") {
            let category = self.kind(id);
            let text = |name| self.sets.text(id, &[name]);
            let cells = [
                ("Category", category),
                ("Suppliers", text("Suppliers")),
                ("SetNumber", text("SetNumber")),
                ("PartNumber", text("PartNumber")),
            ];
            let names = types.remove(&id).unwrap_or_default();
            self.push_each("Spare", id, "TypeName", names, &cells);
        }
    }

    pub(super) fn resources(&mut self) {
        for id in self.reader.all("IfcConstructionEquipmentResource") {
            let category = self.kind(id);
            self.push("Resource", id, [("Category", category)]);
        }
    }

    pub(super) fn jobs(&mut self) {
        let to_task = ("IfcRelAssignsToProcess", "RelatingProcess");
        let mut types = self.assigned(to_task.0, to_task.1, "Type");
        let mut resources = self.assigned(to_task.0, to_task.1, "Resource");
        let mut priors: BTreeMap<EntityId, Vec<String>> = BTreeMap::new();
        let sequence = ("RelatingProcess", "RelatedProcess");
        for (_, before, after) in self.reader.links("IfcRelSequence", sequence.0, sequence.1) {
            for (before, after) in before.into_iter().zip(after) {
                priors.entry(after).or_default().extend(self.number(before));
            }
        }
        for id in self.reader.all("IfcTask") {
            let names = types.remove(&id).unwrap_or_default();
            if names.is_empty() {
                self.note(id, CobieReason::TaskWithoutType);
                continue;
            }
            let category = self.kind(id);
            let (reader, sets) = (&self.reader, &self.sets);
            let stated = sets.duration(reader, id, &["TaskDuration"]).or_else(|| {
                let time = *reader.refs(id, "TaskTime").first()?;
                let (count, unit) = iso_duration(&reader.text(time, "ScheduleDuration")?)?;
                Some((count, Some(unit.to_owned())))
            });
            let (duration, unit) = stated.unzip();
            let (interval, interval_unit) = sets.duration(reader, id, &["TaskInterval"]).unzip();
            let list = |names: Vec<String>| (!names.is_empty()).then(|| names.join(","));
            let with = resources.remove(&id).unwrap_or_default();
            let cells = [
                ("Category", category),
                ("Status", reader.text(id, "Status")),
                ("Duration", duration),
                ("DurationUnit", unit.flatten()),
                ("Start", sets.text(id, &["TaskStartDate"])),
                ("Frequency", interval),
                ("FrequencyUnit", interval_unit.flatten()),
                ("TaskNumber", self.number(id)),
                ("Priors", list(priors.remove(&id).unwrap_or_default())),
                ("ResourceNames", list(with.into_iter().collect())),
            ];
            self.push_each("Job", id, "TypeName", names, &cells);
        }
    }

    /// `TaskId` in IFC2X3, `Identification` from IFC4 on.
    fn number(&self, task: EntityId) -> Option<String> {
        let number = self.reader.text(task, "Identification");
        number.or_else(|| self.reader.text(task, "TaskId"))
    }

    pub(super) fn documents(&mut self) {
        let links = self.reader.links(
            "IfcRelAssociatesDocument",
            "RelatingDocument",
            "RelatedObjects",
        );
        for (relation, documents, objects) in links {
            let Some(&document) = documents.first() else {
                continue;
            };
            let mut found = false;
            for object in objects {
                let Some(sheet) = self.sheets.get(&object).copied() else {
                    continue;
                };
                found = true;
                let row_name = self.reader.text(object, "Name");
                let mut cells = self.document(document);
                cells.push(("SheetName", Some(sheet.to_owned())));
                cells.push(("RowName", row_name));
                self.push("Document", relation, cells);
            }
            if !found {
                self.note(document, CobieReason::DocumentWithoutRow);
            }
        }
    }

    fn document(&self, document: EntityId) -> Vec<(&'static str, Option<String>)> {
        let reader = &self.reader;
        // A reference points to a place in a document, or to a file alone.
        let (about, reference) = if reader.is_a(document, "IfcDocumentInformation") {
            let inner = reader.refs(document, "DocumentReferences");
            let by = || {
                let mut all = reader.all("IfcDocumentReference").into_iter();
                all.find(|id| reader.refs(*id, "ReferencedDocument").contains(&document))
            };
            (document, inner.first().copied().or_else(by))
        } else {
            let mut whole = reader.refs(document, "ReferencedDocument");
            (whole.pop().unwrap_or(document), Some(document))
        };
        let of = |attribute| reader.text(about, attribute);
        let place = of("Location").or_else(|| reader.text(reference?, "Location"));
        let (directory, file) = match place.as_deref().map(|p| (p, p.rfind(['/', '\\']))) {
            Some((place, Some(at))) => (
                Some(place[..=at].to_owned()),
                Some(place[at + 1..].to_owned()),
            ),
            Some((place, None)) => (None, Some(place.to_owned())),
            None => (None, None),
        };
        let number = ["Identification", "DocumentId", "ItemReference"];
        vec![
            ("Name", of("Name")),
            ("Description", of("Description")),
            ("Category", of("Purpose")),
            ("ApprovalBy", of("IntendedUse")),
            ("Stage", of("Scope")),
            ("Directory", directory),
            ("File", file.filter(|file| !file.is_empty())),
            ("Reference", number.into_iter().find_map(of)),
        ]
    }
}
