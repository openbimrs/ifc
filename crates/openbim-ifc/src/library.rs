//! An IFC project library read as one thing (#619).
//!
//! A library is stated by links between four domains. The
//! `IfcProjectLibrary` **declares** its type objects and templates
//! (`IfcRelDeclares`) and is **associated** with an `IfcLibraryInformation`
//! that says what it is (`IfcRelAssociatesLibrary`). A material is no
//! `IfcRoot` and cannot be declared: it belongs to the library when an
//! `IfcExternalReferenceRelationship` ties it to an `IfcLibraryReference` into
//! that `IfcLibraryInformation`. Its styles are those its
//! `IfcMaterialDefinitionRepresentation` reaches, for a layer, profile or
//! constituent set those of every material in it.
//!
//! [`contents`] follows the links and reports what does not fit as
//! [`LibraryAnomaly`] beside the libraries, never by leaving it out. IFC2X3
//! has no `IfcProjectLibrary`: such a model has no libraries.

#![cfg(feature = "schema-api")]

use std::collections::{BTreeMap, BTreeSet};

use ifc_model::{EntityId, Model, Value};
use ifc_schema::Schema;

/// The libraries of a model and what does not fit in them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Libraries {
    /// Each `IfcProjectLibrary`, by id.
    pub libraries: Vec<LibraryContents>,
    /// Links that do not fit, in the order they were followed.
    pub anomalies: Vec<LibraryAnomaly>,
}

/// One `IfcProjectLibrary` and what belongs to it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct LibraryContents {
    /// The `IfcProjectLibrary`.
    pub library: EntityId,
    /// Its `Name`.
    pub name: Option<String>,
    /// The context that declares it, usually the `IfcProject`; the first by
    /// relationship id when several do.
    pub declared_by: Option<EntityId>,
    /// What the library says about itself; `None` when no
    /// `IfcLibraryInformation` is associated with it.
    pub info: Option<LibraryInfo>,
    /// The type objects, templates and other definitions it declares, in the
    /// order of the relationships.
    pub declared: Vec<EntityId>,
    /// The `IfcMaterialDefinition`s tied to a reference into it, ascending.
    pub materials: Vec<EntityId>,
    /// The presentation styles those materials are drawn with, ascending.
    pub styles: Vec<EntityId>,
}

/// An `IfcLibraryInformation`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct LibraryInfo {
    /// The entity.
    pub id: EntityId,
    /// `Name`.
    pub name: Option<String>,
    /// `Version`.
    pub version: Option<String>,
    /// `Publisher`: a person, an organization or both.
    pub publisher: Option<EntityId>,
    /// `VersionDate`, an ISO 8601 date and time as written.
    pub version_date: Option<String>,
    /// `Location`, such as a URI.
    pub location: Option<String>,
}

/// A link that does not fit.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum LibraryAnomaly {
    /// `from.attribute` names an entity the model does not hold.
    Dangling {
        /// The entity with the reference.
        from: EntityId,
        /// The attribute, by its schema name.
        attribute: &'static str,
        /// The missing entity.
        to: EntityId,
    },
    /// More than one context declares a library; `HasContext` is `SET [0:1]`.
    DeclaredTwice {
        /// The library.
        library: EntityId,
        /// The `IfcRelDeclares` that name it, ascending.
        relationships: Vec<EntityId>,
    },
    /// More than one library declares a definition. It is listed in each.
    DefinitionShared {
        /// The definition.
        definition: EntityId,
        /// The libraries, ascending.
        libraries: Vec<EntityId>,
    },
    /// A library has no `IfcLibraryInformation`, so no material can be tied to
    /// it.
    NoInformation {
        /// The library.
        library: EntityId,
    },
    /// A library is associated with several `IfcLibraryInformation`s; the
    /// first by id is its [`LibraryContents::info`], and materials tied to any
    /// of them are its.
    SeveralInformation {
        /// The library.
        library: EntityId,
        /// The informations, ascending.
        informations: Vec<EntityId>,
    },
    /// Materials are tied to a reference into a library this model has no
    /// `IfcProjectLibrary` for.
    ForeignReference {
        /// The `IfcLibraryReference`.
        reference: EntityId,
        /// The `IfcLibraryInformation` it names.
        information: EntityId,
        /// The materials, ascending.
        materials: Vec<EntityId>,
    },
    /// Materials are tied to a reference that names no library.
    UnresolvedReference {
        /// The `IfcLibraryReference`.
        reference: EntityId,
        /// The materials, ascending.
        materials: Vec<EntityId>,
    },
}

/// The project libraries of `model`, with everything that belongs to each.
///
/// `schema` is the declared release's table. See the module docs for the
/// links that are followed.
#[must_use]
pub fn contents(model: &Model, schema: &Schema) -> Libraries {
    let mut reader = Reader {
        model,
        schema,
        anomalies: Vec::new(),
    };
    let ids: Vec<EntityId> = reader.of_type("IfcProjectLibrary");
    if ids.is_empty() {
        return Libraries::default();
    }
    let (declared, contexts) = reader.declarations(&ids);
    let informations = reader.informations(&ids);
    let owner: BTreeMap<EntityId, Vec<EntityId>> =
        informations
            .iter()
            .fold(BTreeMap::new(), |mut owner, (library, found)| {
                for information in found {
                    owner
                        .entry(*information)
                        .or_insert_with(Vec::new)
                        .push(*library);
                }
                owner
            });
    let mut materials = reader.materials(&owner);
    let libraries = ids
        .into_iter()
        .map(|library| {
            let materials = materials.remove(&library).unwrap_or_default();
            LibraryContents {
                library,
                name: reader.text(library, "Name"),
                declared_by: contexts.get(&library).copied(),
                info: informations[&library].first().map(|id| reader.info(*id)),
                declared: declared.get(&library).cloned().unwrap_or_default(),
                styles: reader.styles(&materials),
                materials: materials.into_iter().collect(),
            }
        })
        .collect();
    Libraries {
        libraries,
        anomalies: reader.anomalies,
    }
}

struct Reader<'m> {
    model: &'m Model,
    schema: &'m Schema,
    anomalies: Vec<LibraryAnomaly>,
}

impl<'m> Reader<'m> {
    /// Entities of exactly `kind`, ascending.
    fn of_type(&self, kind: &str) -> Vec<EntityId> {
        let mut ids = self.model.ids_of_type(kind).to_vec();
        ids.sort_unstable();
        ids
    }

    fn is_a(&self, id: EntityId, kind: &str) -> bool {
        self.model
            .get(id)
            .is_some_and(|entity| self.schema.is_a(&entity.type_name, kind))
    }

    fn value(&self, id: EntityId, name: &str) -> Option<&'m Value> {
        let entity = self.model.get(id)?;
        let slot = self
            .schema
            .attribute_names(&entity.type_name)
            .iter()
            .position(|declared| declared.eq_ignore_ascii_case(name))?;
        entity.attributes.get(slot)
    }

    fn text(&self, id: EntityId, name: &str) -> Option<String> {
        match self.value(id, name)?.unwrap_typed() {
            Value::Text(text) => Some(text.to_string()),
            _ => None,
        }
    }

    /// The entities `id.name` references that the model holds; the others are
    /// reported.
    fn refs(&mut self, id: EntityId, name: &'static str) -> Vec<EntityId> {
        let mut found = Vec::new();
        if let Some(value) = self.value(id, name) {
            value.for_each_ref(&mut |target| found.push(target));
        }
        found.retain(|target| {
            let held = self.model.get(*target).is_some();
            if !held {
                let anomaly = LibraryAnomaly::Dangling {
                    from: id,
                    attribute: name,
                    to: *target,
                };
                if !self.anomalies.contains(&anomaly) {
                    self.anomalies.push(anomaly);
                }
            }
            held
        });
        found
    }

    /// What each library declares, and what declares each library.
    fn declarations(
        &mut self,
        libraries: &[EntityId],
    ) -> (
        BTreeMap<EntityId, Vec<EntityId>>,
        BTreeMap<EntityId, EntityId>,
    ) {
        let mut declared: BTreeMap<EntityId, Vec<EntityId>> = BTreeMap::new();
        let mut contexts = BTreeMap::new();
        let mut declaring: BTreeMap<EntityId, Vec<EntityId>> = BTreeMap::new();
        let mut holders: BTreeMap<EntityId, BTreeSet<EntityId>> = BTreeMap::new();
        for relationship in self.of_type("IfcRelDeclares") {
            let context = self.refs(relationship, "RelatingContext").first().copied();
            let definitions = self.refs(relationship, "RelatedDefinitions");
            for definition in &definitions {
                if libraries.binary_search(definition).is_ok() {
                    declaring.entry(*definition).or_default().push(relationship);
                    if let Some(context) = context {
                        contexts.entry(*definition).or_insert(context);
                    }
                }
            }
            let Some(library) = context.filter(|id| libraries.binary_search(id).is_ok()) else {
                continue;
            };
            let list = declared.entry(library).or_default();
            for definition in definitions {
                if holders.entry(definition).or_default().insert(library) {
                    list.push(definition);
                }
            }
        }
        for (library, relationships) in declaring {
            if relationships.len() > 1 {
                self.anomalies.push(LibraryAnomaly::DeclaredTwice {
                    library,
                    relationships,
                });
            }
        }
        for (definition, libraries) in holders {
            if libraries.len() > 1 {
                self.anomalies.push(LibraryAnomaly::DefinitionShared {
                    definition,
                    libraries: libraries.into_iter().collect(),
                });
            }
        }
        (declared, contexts)
    }

    /// The `IfcLibraryInformation`s of each library, ascending; an associated
    /// reference stands for the library it names.
    fn informations(&mut self, libraries: &[EntityId]) -> BTreeMap<EntityId, Vec<EntityId>> {
        let mut found: BTreeMap<EntityId, BTreeSet<EntityId>> =
            libraries.iter().map(|id| (*id, BTreeSet::new())).collect();
        for relationship in self.of_type("IfcRelAssociatesLibrary") {
            let objects = self.refs(relationship, "RelatedObjects");
            if !objects.iter().any(|id| found.contains_key(id)) {
                continue;
            }
            for target in self.refs(relationship, "RelatingLibrary") {
                let informations = if self.is_a(target, "IfcLibraryReference") {
                    self.refs(target, "ReferencedLibrary")
                } else {
                    vec![target]
                };
                for object in &objects {
                    if let Some(set) = found.get_mut(object) {
                        set.extend(&informations);
                    }
                }
            }
        }
        found
            .into_iter()
            .map(|(library, informations)| {
                let informations: Vec<EntityId> = informations.into_iter().collect();
                match informations.len() {
                    0 => self
                        .anomalies
                        .push(LibraryAnomaly::NoInformation { library }),
                    1 => {}
                    _ => self.anomalies.push(LibraryAnomaly::SeveralInformation {
                        library,
                        informations: informations.clone(),
                    }),
                }
                (library, informations)
            })
            .collect()
    }

    fn info(&mut self, id: EntityId) -> LibraryInfo {
        LibraryInfo {
            id,
            name: self.text(id, "Name"),
            version: self.text(id, "Version"),
            publisher: self.refs(id, "Publisher").first().copied(),
            version_date: self.text(id, "VersionDate"),
            location: self.text(id, "Location"),
        }
    }

    /// The materials tied to a reference into each library, `owner` being the
    /// libraries of each `IfcLibraryInformation`.
    fn materials(
        &mut self,
        owner: &BTreeMap<EntityId, Vec<EntityId>>,
    ) -> BTreeMap<EntityId, BTreeSet<EntityId>> {
        let mut tied: BTreeMap<EntityId, BTreeSet<EntityId>> = BTreeMap::new();
        for relationship in self.of_type("IfcExternalReferenceRelationship") {
            let references = self.refs(relationship, "RelatingReference");
            let Some(&reference) = references
                .first()
                .filter(|id| self.is_a(**id, "IfcLibraryReference"))
            else {
                continue;
            };
            let resources = self.refs(relationship, "RelatedResourceObjects");
            tied.entry(reference).or_default().extend(
                resources
                    .into_iter()
                    .filter(|id| self.is_a(*id, "IfcMaterialDefinition")),
            );
        }
        let mut found: BTreeMap<EntityId, BTreeSet<EntityId>> = BTreeMap::new();
        for (reference, materials) in tied {
            if materials.is_empty() {
                continue;
            }
            let named = self.refs(reference, "ReferencedLibrary");
            let list = || materials.iter().copied().collect();
            match named.first() {
                None => self.anomalies.push(LibraryAnomaly::UnresolvedReference {
                    reference,
                    materials: list(),
                }),
                Some(information) => match owner.get(information) {
                    None => self.anomalies.push(LibraryAnomaly::ForeignReference {
                        reference,
                        information: *information,
                        materials: list(),
                    }),
                    Some(libraries) => {
                        for library in libraries {
                            found.entry(*library).or_default().extend(&materials);
                        }
                    }
                },
            }
        }
        found
    }

    /// The presentation styles of `definitions` and of the materials they are
    /// made of.
    fn styles(&mut self, definitions: &BTreeSet<EntityId>) -> Vec<EntityId> {
        let mut seen = definitions.clone();
        let mut queue: Vec<EntityId> = definitions.iter().copied().collect();
        while let Some(id) = queue.pop() {
            let mut parts = Vec::new();
            if let Some(entity) = self.model.get(id) {
                for value in &entity.attributes {
                    value.for_each_ref(&mut |target| parts.push(target));
                }
            }
            for part in parts {
                if self.is_a(part, "IfcMaterialDefinition") && seen.insert(part) {
                    queue.push(part);
                }
            }
        }
        if seen.is_empty() {
            return Vec::new();
        }
        let mut styles = BTreeSet::new();
        for definition in self.of_type("IfcMaterialDefinitionRepresentation") {
            let represented = self.refs(definition, "RepresentedMaterial");
            if !represented.iter().any(|id| seen.contains(id)) {
                continue;
            }
            for representation in self.refs(definition, "Representations") {
                for item in self.refs(representation, "Items") {
                    for style in self.refs(item, "Styles") {
                        // IFC4 still admits the assignment between them.
                        if self.is_a(style, "IfcPresentationStyleAssignment") {
                            styles.extend(self.refs(style, "Styles"));
                        } else {
                            styles.insert(style);
                        }
                    }
                }
            }
        }
        styles.into_iter().collect()
    }
}
