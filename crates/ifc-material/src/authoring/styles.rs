//! A material's styles per view kind, with the contexts they stand in
//! (#618).
//!
//! How a material is hatched in a section, drawn in an elevation and shaded
//! in the model are three styled representations of one
//! `IfcMaterialDefinitionRepresentation`, told apart by the `TargetView` of
//! the `IfcGeometricRepresentationSubContext` each stands in. A model states
//! each of those once, so this finds the one there is, staged in the same
//! transaction or not, and creates it only when there is none.

use ifc_model::{Edit, Entity, EntityId, Model, Transaction, Value};

use super::{create_material_definition_representation, invalid, refs, require_type, text};
use crate::release::Release;
use crate::{MaterialError, MaterialResult};

const PROJECT: &str = "IFCPROJECT";
const CONTEXT: &str = "IFCGEOMETRICREPRESENTATIONCONTEXT";
const SUB_CONTEXT: &str = "IFCGEOMETRICREPRESENTATIONSUBCONTEXT";

/// The styles of one material, by what they are for. At least one is needed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct MaterialStylesDraft {
    /// The `IfcFillAreaStyle` where the material is cut: sub-context
    /// `SECTION_VIEW` of the Plan context.
    pub section: Option<EntityId>,
    /// The `IfcFillAreaStyle` where it is seen: `ELEVATION_VIEW` of the Plan
    /// context.
    pub elevation: Option<EntityId>,
    /// The `IfcSurfaceStyle` it is shaded with: sub-context `Body`,
    /// `MODEL_VIEW`, of the Model context.
    pub shading: Option<EntityId>,
}

impl MaterialStylesDraft {
    /// No style yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            section: None,
            elevation: None,
            shading: None,
        }
    }

    /// Sets [`Self::section`].
    #[must_use]
    pub const fn section(mut self, style: EntityId) -> Self {
        self.section = Some(style);
        self
    }

    /// Sets [`Self::elevation`].
    #[must_use]
    pub const fn elevation(mut self, style: EntityId) -> Self {
        self.elevation = Some(style);
        self
    }

    /// Sets [`Self::shading`].
    #[must_use]
    pub const fn shading(mut self, style: EntityId) -> Self {
        self.shading = Some(style);
        self
    }
}

/// The view kinds, each with its root context and sub-context.
struct View {
    root: &'static str,
    identifier: &'static str,
    target: &'static str,
}

const SECTION: View = View {
    root: "Plan",
    identifier: "Annotation",
    target: "SECTION_VIEW",
};
const ELEVATION: View = View {
    root: "Plan",
    identifier: "Annotation",
    target: "ELEVATION_VIEW",
};
const SHADING: View = View {
    root: "Model",
    identifier: "Body",
    target: "MODEL_VIEW",
};

/// Stage the styled representations of `material` and return its
/// `IfcMaterialDefinitionRepresentation`.
///
/// Each style of `draft` becomes an `IfcStyledItem` without an item in an
/// `IfcStyledRepresentation` in the sub-context of its view. A sub-context is
/// found by its `TargetView` and the `ContextType` of its parent, for shading
/// also by the identifier `Body`; a missing one is created under the Plan or
/// Model context, and a missing root context too, listed in the project's
/// `RepresentationContexts`. Contexts staged earlier in `tx` are found, so
/// styling many materials in one transaction creates each once.
///
/// # Errors
///
/// - `AuthoringInvalid` for a draft without a style, a material that already
///   has a definition representation (`HasRepresentation` is `SET [0:1]`),
///   and a model without one `IfcProject` when a root context has to be
///   created;
/// - `AuthoringReferenceType` for a section or elevation style that is no
///   `IfcFillAreaStyle`, a shading style that is no `IfcSurfaceStyle`, and a
///   material that is no `IfcMaterial`;
/// - `UnknownEntity` for an id neither the model nor `tx` holds, and the
///   errors of a header that binds no release.
///
/// Nothing is staged on an error.
pub fn create_material_styles(
    tx: &mut Transaction,
    model: &Model,
    material: EntityId,
    draft: MaterialStylesDraft,
) -> MaterialResult<EntityId> {
    const DEFINITION: &str = "IFCMATERIALDEFINITIONREPRESENTATION";
    let release = Release::of(model);
    release.require_entity(DEFINITION, None)?;
    require_type(tx, model, release, material, &["IFCMATERIAL"])?;
    let styles: Vec<(View, EntityId)> = [
        (SECTION, draft.section, "IFCFILLAREASTYLE"),
        (ELEVATION, draft.elevation, "IFCFILLAREASTYLE"),
        (SHADING, draft.shading, "IFCSURFACESTYLE"),
    ]
    .into_iter()
    .filter_map(|(view, style, kind)| Some((view, style?, kind)))
    .map(|(view, style, kind)| {
        require_type(tx, model, release, style, &[kind]).map(|()| (view, style))
    })
    .collect::<MaterialResult<_>>()?;
    if styles.is_empty() {
        return Err(invalid(DEFINITION, "Representations", "no style is given"));
    }
    let staged = Staged::of(tx, model);
    let taken = staged
        .of_type(DEFINITION)
        .any(|(_, entity)| entity.attributes.get(3).and_then(Value::as_ref_id) == Some(material));
    if taken {
        return Err(invalid(
            DEFINITION,
            "RepresentedMaterial",
            format!("{material} already has a definition representation"),
        ));
    }
    let mut contexts = Contexts::read(&staged);
    drop(staged);
    // Everything that can refuse has to before the first record is staged.
    contexts.check(styles.iter().map(|(view, _)| view))?;

    let mut representations = Vec::with_capacity(styles.len());
    for (view, style) in styles {
        let context = contexts.sub_context(tx, release, &view)?;
        // IFC2X3 styles an item through an assignment.
        let style = if release.instantiates("IFCPRESENTATIONSTYLEASSIGNMENT")
            && !release
                .accepts("IFCSTYLEDITEM", "Styles", "IFCSURFACESTYLE")?
                .0
        {
            tx.create(Entity::new(
                "IFCPRESENTATIONSTYLEASSIGNMENT",
                vec![refs(&[style])],
            ))
        } else {
            style
        };
        let item = release.record("IFCSTYLEDITEM", vec![("Styles", refs(&[style]))])?;
        let item = tx.create(item);
        let representation = release.record(
            "IFCSTYLEDREPRESENTATION",
            vec![
                ("ContextOfItems", Value::Ref(context)),
                ("RepresentationIdentifier", text("Style")),
                ("RepresentationType", text("Material")),
                ("Items", refs(&[item])),
            ],
        )?;
        representations.push(tx.create(representation));
    }
    create_material_definition_representation(tx, model, None, None, &representations, material)
}

/// The model as the transaction so far leaves it.
struct Staged {
    entities: Vec<(EntityId, Entity)>,
}

impl Staged {
    /// The records this module reads, with the edits staged on them.
    fn of(tx: &Transaction, model: &Model) -> Self {
        const READ: [&str; 4] = [
            PROJECT,
            CONTEXT,
            SUB_CONTEXT,
            "IFCMATERIALDEFINITIONREPRESENTATION",
        ];
        let mut entities: Vec<(EntityId, Entity)> = READ
            .iter()
            .flat_map(|kind| model.of_type(kind))
            .map(|(id, entity)| (id, entity.clone()))
            .collect();
        for edit in tx.edits() {
            match edit {
                Edit::Create { id, entity } => {
                    if READ.iter().any(|kind| entity.is_type(kind)) {
                        entities.push((*id, entity.clone()));
                    }
                }
                Edit::SetAttribute { id, slot, value } => {
                    let found = entities.iter_mut().find(|(known, _)| known == id);
                    if let Some(old) = found.and_then(|(_, e)| e.attributes.get_mut(*slot)) {
                        *old = value.clone();
                    }
                }
                Edit::Remove { id, .. } => entities.retain(|(known, _)| known != id),
                _ => {}
            }
        }
        Self { entities }
    }

    fn of_type(&self, kind: &'static str) -> impl Iterator<Item = (EntityId, &Entity)> {
        self.entities
            .iter()
            .filter(move |(_, entity)| entity.is_type(kind))
            .map(|(id, entity)| (*id, entity))
    }
}

/// The contexts a model has, and those this call adds.
struct Contexts {
    /// `(ContextType, id, Precision)` of each root context, by id.
    roots: Vec<(String, EntityId, Value)>,
    /// `(ContextIdentifier, TargetView, parent, id)`.
    subs: Vec<(Option<String>, String, EntityId, EntityId)>,
    /// The project and its `RepresentationContexts`; `None` unless there is
    /// exactly one.
    project: Option<(EntityId, Vec<Value>)>,
}

/// `IfcProject.RepresentationContexts`, in every release.
const PROJECT_CONTEXTS: usize = 7;

impl Contexts {
    fn read(staged: &Staged) -> Self {
        let word = |entity: &Entity, slot: usize| entity.text(slot).map(str::to_owned);
        let roots = staged
            .of_type(CONTEXT)
            .filter_map(|(id, entity)| {
                let precision = entity.attributes.get(3).cloned().unwrap_or(Value::Null);
                Some((word(entity, 1)?, id, precision))
            })
            .collect();
        let subs = staged
            .of_type(SUB_CONTEXT)
            .filter_map(|(id, entity)| {
                let Some(Value::Enum(target)) = entity.attributes.get(8) else {
                    return None;
                };
                let parent = entity.attributes.get(6)?.as_ref_id()?;
                Some((word(entity, 0), target.to_string(), parent, id))
            })
            .collect();
        let mut projects = staged.of_type(PROJECT);
        let project = match (projects.next(), projects.next()) {
            (Some((id, entity)), None) => {
                let contexts = entity
                    .attributes
                    .get(PROJECT_CONTEXTS)
                    .and_then(Value::as_list)
                    .map(<[Value]>::to_vec)
                    .unwrap_or_default();
                Some((id, contexts))
            }
            _ => None,
        };
        Self {
            roots,
            subs,
            project,
        }
    }

    fn root(&self, kind: &str) -> Option<EntityId> {
        self.roots
            .iter()
            .find(|(found, ..)| found.eq_ignore_ascii_case(kind))
            .map(|(_, id, _)| *id)
    }

    /// Whether every view has its root context or a project to add it to.
    fn check<'v>(&self, mut views: impl Iterator<Item = &'v View>) -> MaterialResult<()> {
        if self.project.is_some() || views.all(|view| self.root(view.root).is_some()) {
            return Ok(());
        }
        Err(invalid(
            PROJECT,
            "RepresentationContexts",
            "a representation context has to be added, and the model has not one IfcProject",
        ))
    }

    /// The sub-context of `view`, created when missing.
    fn sub_context(
        &mut self,
        tx: &mut Transaction,
        release: Release<'_>,
        view: &View,
    ) -> MaterialResult<EntityId> {
        let root = match self.root(view.root) {
            Some(root) => root,
            None => self.create_root(tx, release, view.root)?,
        };
        let body = view.identifier == "Body";
        let found = self.subs.iter().find(|(identifier, target, parent, _)| {
            *parent == root
                && target.eq_ignore_ascii_case(view.target)
                && (!body
                    || identifier
                        .as_deref()
                        .is_some_and(|found| found.eq_ignore_ascii_case("Body")))
        });
        if let Some((.., id)) = found {
            return Ok(*id);
        }
        // The four attributes the sub-context derives from its parent, then
        // `ParentContext`, `TargetScale`, `TargetView` and
        // `UserDefinedTargetView`: the same in every release.
        let id = tx.create(Entity::new(
            SUB_CONTEXT,
            vec![
                text(view.identifier),
                text(view.root),
                Value::Derived,
                Value::Derived,
                Value::Derived,
                Value::Derived,
                Value::Ref(root),
                Value::Null,
                Value::Enum(view.target.into()),
                Value::Null,
            ],
        ));
        self.subs.push((
            Some(view.identifier.to_owned()),
            view.target.to_owned(),
            root,
            id,
        ));
        Ok(id)
    }

    /// A root context at the origin, listed in the project: 2D for a plan, 3D
    /// for the model, with the `Precision` the other contexts state.
    fn create_root(
        &mut self,
        tx: &mut Transaction,
        release: Release<'_>,
        kind: &'static str,
    ) -> MaterialResult<EntityId> {
        let (dimension, placement) = if kind == "Plan" {
            (2, "IFCAXIS2PLACEMENT2D")
        } else {
            (3, "IFCAXIS2PLACEMENT3D")
        };
        let precision = self
            .roots
            .iter()
            .map(|(.., precision)| precision)
            .find(|precision| !matches!(precision, Value::Null))
            .cloned()
            .unwrap_or(Value::Null);
        let origin = Value::List(vec![Value::Real(0.0); dimension]);
        let origin = tx.create(release.record("IFCCARTESIANPOINT", vec![("Coordinates", origin)])?);
        let placement =
            tx.create(release.record(placement, vec![("Location", Value::Ref(origin))])?);
        let record = release.record(
            CONTEXT,
            vec![
                ("ContextType", text(kind)),
                (
                    "CoordinateSpaceDimension",
                    Value::Integer(i64::try_from(dimension).unwrap_or(3)),
                ),
                ("Precision", precision.clone()),
                ("WorldCoordinateSystem", Value::Ref(placement)),
            ],
        )?;
        let id = tx.create(record);
        let Some((project, contexts)) = &mut self.project else {
            return Err(MaterialError::UnknownEntity { id });
        };
        contexts.push(Value::Ref(id));
        tx.set_attribute(*project, PROJECT_CONTEXTS, Value::List(contexts.clone()));
        self.roots.push((kind.to_owned(), id, precision));
        Ok(id)
    }
}
