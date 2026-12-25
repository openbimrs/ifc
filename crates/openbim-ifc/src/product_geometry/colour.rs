//! The surface colour a viewer paints each product's Body with (#449).
//!
//! `ifc-style` answers where a style is assigned
//! ([`StyleIndex`](ifc_style::StyleIndex)): on the representation item, on
//! its presentation layer, or on a material. `ifc-material` answers which
//! material an element is made of. This module joins them per product, for
//! the items of the Body representation a viewer draws
//! ([`select_shape_representation`]):
//!
//! 1. **The item's own style**: its `IfcStyledItem`, then its styled
//!    presentation layer (the standard's precedence, `ifc-style`). A
//!    boolean result with no style of its own takes its `FirstOperand`'s,
//!    and an item inside a mapped representation with no style of its own
//!    takes the enclosing `IfcMappedItem`'s, innermost first.
//! 2. **The material's style**: the `IfcMaterialDefinitionRepresentation`
//!    of the `IfcMaterial` the product is made of, the product's own
//!    `IfcRelAssociatesMaterial` first, else its type's.
//!
//! The order, and why the standard supports it, is documented and cited
//! in [`ifc_style::StyleIndex`] (its Precedence section): item over layer
//! is the standard's (IFC4 ADD2 TC1, `IfcPresentationLayerWithStyle`);
//! material last is the general case `IfcStyledItem` and
//! `IfcMaterialDefinitionRepresentation` describe, and IfcOpenShell's
//! order.
//!
//! # Which material
//!
//! Only an `IfcMaterial` has a representation, so each material select
//! comes down to one:
//!
//! - `IfcMaterial`: itself.
//! - `IfcMaterialLayer`, `IfcMaterialProfile`, `IfcMaterialConstituent`:
//!   its `Material`.
//! - `IfcMaterialLayerSet`, `IfcMaterialProfileSet` and their usages
//!   (`ForLayerSet`, `ForProfileSet`; IFC2X3's `IfcMaterialLayerSetUsage`
//!   too), and IFC2X3's `IfcMaterialList`: the one material their members
//!   name. The standard does not say which layer or profile of a body a
//!   viewer paints, so members naming several materials are resolved
//!   together (see below), never by the first one.
//! - `IfcMaterialConstituentSet` (IFC4, IFC4X3): by item. IFC4 associates a
//!   constituent with "the part of the shape representation" through an
//!   `IfcShapeAspect` whose `Name` is the constituent's `Name`
//!   (`IfcMaterialConstituent`), so an item an aspect of this product
//!   (or of a representation map it is drawn through) lists takes that
//!   constituent's material. An item no aspect names takes the set's one
//!   material, or the set's materials together (see below).
//!
//! Several materials, which of them paints the item is not stated, so each
//! one's own colour is resolved and they are compared. None styled gives no
//! colour (a cavity wall of unstyled layers is simply unpainted); all styled
//! with the same rgb and transparency give that colour (its source is
//! [`ColourSource::MaterialSet`] naming the set and every material, #603; a
//! set of one material is [`ColourSource::Material`]); anything else,
//! differing styles or a mix of styled and unstyled materials, is
//! [`ColourError::AmbiguousMaterial`] naming every material, never a pick of
//! one.
//!
//! IFC4X1 and IFC4X2 files resolve item and layer styles; the material
//! domain is not verified for those releases, so a material fallback there
//! is refused with its typed error.
//!
//! # One colour per product
//!
//! A mesh is one triangle soup per product (`product_meshes`), so
//! the product's colour is the colour its items agree on.
//! [`ColourResolver::item_colours`] gives every item's; items that differ
//! (one painted, one not, or two colours) are
//! [`ColourError::ItemsDiffer`] for the product. A viewer that colours per
//! item meshes per item too, with
//! `ifc::geometry::compile::compile_product_item_meshes` (#656).
//!
//! # What decides the colour
//!
//! [`ColourResolver::item_deciders`] and [`ColourResolver::product_decider`]
//! name what decides the colour by the rules above: [`ColourDecider::ItemStyle`]
//! (step 1), [`ColourDecider::Material`] (the one `IfcMaterial`, named also
//! while it states no style), [`ColourDecider::Materials`] (a set, list or
//! constituent set whose materials are all unstyled or styled alike) or
//! [`ColourDecider::Nothing`]. `item_colours` reads `item_deciders`, so the
//! two never disagree. An ambiguous material set refuses both with the same
//! [`ColourError::AmbiguousMaterial`]. Items that agree on a colour through
//! different deciders have no one decider for the product:
//! [`ColourError::DecidersDiffer`]. Deciders are the same by identity: item styles by their
//! `IfcSurfaceStyle` alone, so items each with their own `IfcStyledItem` of
//! one surface style agree (the returned [`ColourDecider::ItemStyle`]'s
//! source names the first item's styled item); two different surface styles,
//! or an item style and a material, differ even when their colours are equal.
//!
//! # Cost
//!
//! A subset costs the subset (#608). Style, material and shape-aspect
//! records are found through the referrers of what is asked about, never by
//! walking the model, so colouring one product of N costs that product.
//! [`ColourResolver::new`] makes the model keep its reverse index: the
//! first resolver on a model scans it once, and every later one (also
//! inside `Model::preview`) finds it built and kept current. A malformed
//! record refuses only the products it reaches.

#![cfg(feature = "colour")]

mod aspects;
mod decider;

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Mutex;

use ifc_geometry::{
    select_representation_in_contexts, select_shape_representation, ContextSelector, GeometryError,
    RepresentationPurpose,
};
use ifc_material::{
    MaterialConstituent, MaterialConstituentSet, MaterialDefinition, MaterialError,
    MaterialLayerSet, MaterialProfileSet, MaterialUsageDefinition, MaterialView,
    ResolvedMaterialSelect,
};
use ifc_model::{Entity, EntityId, Model, Value};
use ifc_schema::{Schema, SchemaVersion};
use ifc_style::{StyleError, StyleIndex, StyleView};

pub use decider::ColourDecider;
pub use ifc_style::{ColourSource, SurfaceColour};

/// How deep mapped items and boolean operands are followed.
const MAX_DEPTH: usize = 64;

/// Why a product's or an item's colour could not be resolved.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ColourError {
    /// The header declares no single release this build bundles.
    UnsupportedSchema {
        /// The header's `FILE_SCHEMA`, comma-separated.
        schema: String,
    },
    /// A style is malformed or ambiguous
    /// ([`StyleError::AmbiguousStyleAssignment`],
    /// [`StyleError::AmbiguousSurfaceColour`]).
    Style(StyleError),
    /// The material association is malformed or ambiguous
    /// ([`MaterialError::AmbiguousAssignment`], say).
    Material(MaterialError),
    /// The Body representation or a mapped item is malformed, cyclic or
    /// too deep.
    Geometry(GeometryError),
    /// The material select names several materials, some styled and not all
    /// alike, and the standard does not say which one paints the item: a
    /// layer or profile set, a list, or a constituent set no shape aspect
    /// resolves.
    AmbiguousMaterial {
        /// The representation item.
        item: EntityId,
        /// The material select (the set, the usage or the list).
        definition: EntityId,
        /// The materials it names, ascending.
        materials: Vec<EntityId>,
    },
    /// The product's Body items resolve to different colours, or some to
    /// none; a mesh has one colour per product.
    ItemsDiffer {
        /// The product.
        product: EntityId,
        /// Its Body's items, in representation order.
        items: Vec<EntityId>,
    },
    /// The product's Body items agree on a colour, but not on what decides
    /// it (an item style and a material, or two materials): no one decider
    /// stands for the product.
    DecidersDiffer {
        /// The product.
        product: EntityId,
        /// Its Body's items, in representation order.
        items: Vec<EntityId>,
    },
}

impl fmt::Display for ColourError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchema { schema } => {
                write!(f, "schema {schema} is not one bundled release")
            }
            Self::Style(error) => write!(f, "{error}"),
            Self::Material(error) => write!(f, "{error}"),
            Self::Geometry(error) => write!(f, "{error}"),
            Self::AmbiguousMaterial {
                item,
                definition,
                materials,
            } => write!(
                f,
                "item {item}: material {definition} names {} materials whose colours differ or \
                 are not all stated",
                materials.len()
            ),
            Self::ItemsDiffer { product, items } => write!(
                f,
                "the {} Body items of {product} resolve to different colours",
                items.len()
            ),
            Self::DecidersDiffer { product, items } => write!(
                f,
                "the {} Body items of {product} agree on a colour but not on what decides it",
                items.len()
            ),
        }
    }
}

impl std::error::Error for ColourError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Style(error) => Some(error),
            Self::Material(error) => Some(error),
            Self::Geometry(error) => Some(error),
            _ => None,
        }
    }
}

impl From<StyleError> for ColourError {
    fn from(error: StyleError) -> Self {
        Self::Style(error)
    }
}

impl From<MaterialError> for ColourError {
    fn from(error: MaterialError) -> Self {
        Self::Material(error)
    }
}

impl From<GeometryError> for ColourError {
    fn from(error: GeometryError) -> Self {
        Self::Geometry(error)
    }
}

/// Whether two item colours are alike: both none, or the same rgb and
/// transparency.
fn same_colour(a: &Option<SurfaceColour>, b: &Option<SurfaceColour>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.rgb == b.rgb && a.transparency == b.transparency,
        _ => false,
    }
}

/// The surface colour of each of `products`, or, with `None`, of every
/// product that has a shape ([`ifc_geometry::geometric_products`]), in id
/// order. `Ok(None)`: nothing colours it.
///
/// Builds one [`ColourResolver`]; a model it refuses refuses every product
/// with the same error.
pub fn product_colours(
    model: &Model,
    products: Option<&[EntityId]>,
) -> Vec<(EntityId, Result<Option<SurfaceColour>, ColourError>)> {
    let products = products.map_or_else(
        || ifc_geometry::geometric_products(model),
        <[EntityId]>::to_vec,
    );
    match ColourResolver::new(model) {
        Ok(resolver) => products
            .into_iter()
            .map(|product| (product, resolver.product_colour(product)))
            .collect(),
        Err(error) => products
            .into_iter()
            .map(|product| (product, Err(error.clone())))
            .collect(),
    }
}

/// The style, material and shape-aspect lookups of a model, bound to its
/// release, for colour lookups per product. Records are found through the
/// model's reverse index, not indexed here (#608).
#[derive(Debug)]
pub struct ColourResolver<'m> {
    model: &'m Model,
    schema: &'static Schema,
    styles: StyleIndex<'m, 'static>,
    materials: MaterialView<'m>,
    /// Each material's own colour, resolved once: a model whose products
    /// share a few materials would otherwise resolve them per product.
    material_colours: Mutex<BTreeMap<EntityId, Result<Option<SurfaceColour>, StyleError>>>,
    contexts: Option<ContextSelector>,
}

impl Clone for ColourResolver<'_> {
    fn clone(&self) -> Self {
        Self {
            model: self.model,
            schema: self.schema,
            styles: self.styles.clone(),
            materials: self.materials,
            contexts: self.contexts.clone(),
            material_colours: Mutex::new(
                self.material_colours
                    .lock()
                    .map_or_else(|poisoned| poisoned.into_inner().clone(), |g| g.clone()),
            ),
        }
    }
}

/// One Body item, and what encloses it.
#[derive(Debug, Clone)]
struct Leaf {
    item: EntityId,
    /// Enclosing `IfcMappedItem`s, innermost first.
    mapped: Vec<EntityId>,
    /// The product's `IfcProductDefinitionShape` and every
    /// `IfcRepresentationMap` the item is drawn through.
    owners: Vec<EntityId>,
}

/// The `IfcMaterial` a product is made of, as far as its select says.
#[derive(Debug, Clone)]
enum Made {
    Nothing,
    One(EntityId),
    /// A constituent set naming several materials: `(Name, Material)`.
    Constituents {
        set: EntityId,
        parts: Vec<(Option<String>, EntityId)>,
    },
    Several {
        definition: EntityId,
        materials: Vec<EntityId>,
    },
}

impl<'m> ColourResolver<'m> {
    /// Bind `model`'s styles, materials and shape aspects to the release its
    /// header declares, and make sure the model keeps its reverse index
    /// (built here on first use, one scan, then kept current by every write;
    /// #608). Every lookup then reads the records that reference what it
    /// asks about, so a product costs the product, and a malformed record
    /// elsewhere refuses only the products it reaches.
    ///
    /// # Errors
    ///
    /// [`ColourError::UnsupportedSchema`] unless the header declares one
    /// release this build bundles.
    pub fn new(model: &'m Model) -> Result<Self, ColourError> {
        let declared = &model.header().schema;
        let unsupported = || ColourError::UnsupportedSchema {
            schema: declared.join(","),
        };
        let [token] = declared.as_slice() else {
            return Err(unsupported());
        };
        let version = SchemaVersion::from_header_token(token).ok_or_else(unsupported)?;
        let schema = ifc_schema::for_version(version).map_err(|_| unsupported())?;
        model.reverse_index();
        let styles = StyleIndex::new(StyleView::new(model, schema))?;
        Ok(Self {
            model,
            schema,
            styles,
            materials: MaterialView::new(model),
            material_colours: Mutex::new(BTreeMap::new()),
            contexts: None,
        })
    }

    /// Read each product's colour off its Body in the contexts `contexts`
    /// asks for (#457), as
    /// `product_meshes_in_contexts` draws
    /// it.
    #[must_use]
    pub fn with_contexts(mut self, contexts: ContextSelector) -> Self {
        self.contexts = Some(contexts);
        self
    }

    /// `material`'s own colour, from the cache once resolved (errors too).
    fn material_colour(&self, material: EntityId) -> Result<Option<SurfaceColour>, StyleError> {
        let mut cache = self
            .material_colours
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        cache
            .entry(material)
            .or_insert_with(|| self.styles.material_colour(material))
            .clone()
    }

    /// The colour every Body item of `product` agrees on; `Ok(None)` when
    /// nothing colours it (or it has no Body).
    ///
    /// # Errors
    ///
    /// [`ColourError::ItemsDiffer`] when its items disagree, and every
    /// error of [`Self::item_colours`].
    pub fn product_colour(&self, product: EntityId) -> Result<Option<SurfaceColour>, ColourError> {
        let colours = self.item_colours(product)?;
        let Some((_, first)) = colours.first() else {
            return Ok(None);
        };
        if colours.iter().all(|(_, colour)| same_colour(colour, first)) {
            Ok(first.clone())
        } else {
            Err(ColourError::ItemsDiffer {
                product,
                items: colours.into_iter().map(|(item, _)| item).collect(),
            })
        }
    }

    /// The colour of each item of `product`'s Body, in representation
    /// order with mapped representations expanded: `(item, colour)`.
    /// Empty when the product has no Body.
    ///
    /// Lines up index by index with
    /// `ifc::geometry::compile::compile_product_item_meshes`: the same item
    /// at each index. That call also carries the mapped path, outermost
    /// first (#656).
    ///
    /// # Errors
    ///
    /// The first item's error, in order: a malformed or ambiguous style
    /// ([`ColourError::Style`]), a malformed or ambiguous material
    /// association ([`ColourError::Material`],
    /// [`ColourError::AmbiguousMaterial`]), and a missing, cyclic or
    /// too-deep representation ([`ColourError::Geometry`]).
    pub fn item_colours(
        &self,
        product: EntityId,
    ) -> Result<Vec<(EntityId, Option<SurfaceColour>)>, ColourError> {
        Ok(self
            .item_deciders(product)?
            .into_iter()
            .map(|(item, decider)| (item, decider.colour()))
            .collect())
    }

    /// The colour `materials` (ascending, distinct) agree on: none when no
    /// material is styled, the shared colour when all are styled with the
    /// same rgb and transparency, else ambiguous (a mix of styled and
    /// unstyled materials too: nothing says the unstyled one paints
    /// nothing).
    fn agreed(
        &self,
        item: EntityId,
        definition: EntityId,
        materials: &[EntityId],
    ) -> Result<Option<SurfaceColour>, ColourError> {
        let colours = materials
            .iter()
            .map(|&material| self.material_colour(material))
            .collect::<Result<Vec<_>, _>>()?;
        if colours.iter().all(Option::is_none) {
            return Ok(None);
        }
        if let Some(Some(first)) = colours.first() {
            if colours.iter().all(|colour| {
                colour
                    .as_ref()
                    .is_some_and(|c| (c.rgb, c.transparency) == (first.rgb, first.transparency))
            }) {
                // Named whole, so an edit of one material is not offered as
                // the colour's cause (#603). A set of one material never
                // gets here: it resolves as that material.
                let mut colour = first.clone();
                colour.source = ColourSource::MaterialSet {
                    definition,
                    materials: materials.to_vec(),
                };
                return Ok(Some(colour));
            }
        }
        Err(ColourError::AmbiguousMaterial {
            item,
            definition,
            materials: materials.to_vec(),
        })
    }

    /// The material of the constituent an `IfcShapeAspect` of this
    /// product names for `leaf`, else every material of the set (ascending,
    /// distinct).
    fn constituent(
        &self,
        leaf: &Leaf,
        parts: &[(Option<String>, EntityId)],
    ) -> Result<Vec<EntityId>, ColourError> {
        let mut materials: Vec<EntityId> = self
            .aspects_of(leaf.item)?
            .iter()
            .filter(|aspect| {
                aspect
                    .owner
                    .is_none_or(|owner| leaf.owners.contains(&owner))
            })
            .filter_map(|aspect| aspect.name.as_deref())
            .flat_map(|name| {
                parts
                    .iter()
                    .filter(move |(part, _)| part.as_deref() == Some(name))
                    .map(|(_, material)| *material)
            })
            .collect();
        materials.sort_unstable();
        materials.dedup();
        if materials.is_empty() {
            materials = parts.iter().map(|(_, material)| *material).collect();
            materials.sort_unstable();
            materials.dedup();
        }
        Ok(materials)
    }

    /// What `product` is made of, by its own association or its type's.
    fn made_of(&self, product: EntityId) -> Result<Made, ColourError> {
        use MaterialDefinition as D;
        use MaterialUsageDefinition as U;
        use ResolvedMaterialSelect as S;
        let Some(assigned) = self.materials.assigned_material(product)? else {
            return Ok(Made::Nothing);
        };
        let view = self.materials;
        let (definition, materials) = match assigned.material {
            S::Definition(D::Material(material)) => return Ok(Made::One(material.id())),
            S::Definition(D::Layer(layer)) => return Ok(one(layer.material_id()?)),
            S::Definition(D::LayerWithOffsets(layer)) => return Ok(one(layer.material_id()?)),
            S::Definition(D::Profile(profile)) => return Ok(one(profile.material_id()?)),
            S::Definition(D::ProfileWithOffsets(profile)) => {
                return Ok(one(profile.material_id()?))
            }
            S::Definition(D::Constituent(constituent)) => {
                return Ok(Made::One(constituent.material_id()?))
            }
            S::Definition(D::LayerSet(set)) => (set.id(), self.layer_materials(set)?),
            S::Usage(U::LayerSet(usage)) => {
                let set = MaterialLayerSet::try_from_view(view, usage.layer_set_id()?)?;
                (usage.id(), self.layer_materials(set)?)
            }
            S::Definition(D::ProfileSet(set)) => (set.id(), self.profile_materials(set)?),
            S::Usage(U::ProfileSet(usage)) => {
                let set = MaterialProfileSet::try_from_view(view, usage.profile_set_id()?)?;
                (usage.id(), self.profile_materials(set)?)
            }
            S::Usage(U::ProfileSetTapering(usage)) => {
                let set = MaterialProfileSet::try_from_view(view, usage.profile_set_id()?)?;
                (usage.id(), self.profile_materials(set)?)
            }
            S::List(list) => (list.id(), list.material_ids()?),
            S::Definition(D::ConstituentSet(set)) => {
                return self.constituents(set);
            }
        };
        Ok(distinct(definition, materials))
    }

    fn layer_materials(&self, set: MaterialLayerSet<'m>) -> Result<Vec<EntityId>, ColourError> {
        let mut materials = Vec::new();
        for id in set.layer_ids()? {
            let material = match self.materials.resolve_material_select(id)? {
                ResolvedMaterialSelect::Definition(MaterialDefinition::Layer(layer)) => {
                    layer.material_id()?
                }
                ResolvedMaterialSelect::Definition(MaterialDefinition::LayerWithOffsets(layer)) => {
                    layer.material_id()?
                }
                _ => return Err(self.wrong(id, "IfcMaterialLayer")),
            };
            // A layer with no material is an air gap: it paints nothing.
            materials.extend(material);
        }
        Ok(materials)
    }

    fn profile_materials(&self, set: MaterialProfileSet<'m>) -> Result<Vec<EntityId>, ColourError> {
        let mut materials = Vec::new();
        for id in set.profile_ids()? {
            let material = match self.materials.resolve_material_select(id)? {
                ResolvedMaterialSelect::Definition(MaterialDefinition::Profile(profile)) => {
                    profile.material_id()?
                }
                ResolvedMaterialSelect::Definition(MaterialDefinition::ProfileWithOffsets(
                    profile,
                )) => profile.material_id()?,
                _ => return Err(self.wrong(id, "IfcMaterialProfile")),
            };
            materials.extend(material);
        }
        Ok(materials)
    }

    fn constituents(&self, set: MaterialConstituentSet<'m>) -> Result<Made, ColourError> {
        let mut parts = Vec::new();
        for id in set.constituent_ids()?.unwrap_or_default() {
            let constituent = MaterialConstituent::try_from_view(self.materials, id)?;
            let name = match constituent.name() {
                Ok(name) => name.map(str::to_owned),
                Err(MaterialError::NotInSchema { .. }) => None,
                Err(error) => return Err(error.into()),
            };
            parts.push((name, constituent.material_id()?));
        }
        Ok(
            match distinct(set.id(), parts.iter().map(|(_, m)| *m).collect()) {
                Made::Several { .. } => Made::Constituents {
                    set: set.id(),
                    parts,
                },
                made => made,
            },
        )
    }

    fn wrong(&self, id: EntityId, expected: &'static str) -> ColourError {
        ColourError::Material(MaterialError::WrongEntityType {
            expected,
            actual: self
                .model
                .get(id)
                .map_or_else(String::new, |entity| entity.type_name.to_string()),
        })
    }

    /// The Body's items, with mapped representations expanded.
    fn leaves(&self, product: EntityId) -> Result<Vec<Leaf>, ColourError> {
        let body = match &self.contexts {
            Some(contexts) => select_representation_in_contexts(
                self.model,
                product,
                RepresentationPurpose::Body,
                contexts,
            )?,
            None => select_shape_representation(self.model, product)?,
        };
        let Some(body) = body else {
            return Ok(Vec::new());
        };
        let entity = self.entity(product, product)?;
        let shape = self.reference(product, entity, "Representation")?;
        let mut leaves = Vec::new();
        self.walk(body, &[], &[shape], &mut leaves)?;
        Ok(leaves)
    }

    fn walk(
        &self,
        representation: EntityId,
        mapped: &[EntityId],
        owners: &[EntityId],
        leaves: &mut Vec<Leaf>,
    ) -> Result<(), ColourError> {
        let entity = self.entity(representation, representation)?;
        for item in self.references(representation, entity, "Items")? {
            let item_entity = self.entity(representation, item)?;
            if !self.schema.is_a(&item_entity.type_name, "IfcMappedItem") {
                leaves.push(Leaf {
                    item,
                    mapped: mapped.to_vec(),
                    owners: owners.to_vec(),
                });
                continue;
            }
            let map = self.reference(item, item_entity, "MappingSource")?;
            if owners.contains(&map) {
                return Err(GeometryError::CyclicChain {
                    entity: item,
                    kind: "mapped item",
                }
                .into());
            }
            if owners.len() > MAX_DEPTH {
                return Err(GeometryError::ChainTooDeep {
                    entity: item,
                    kind: "mapped item",
                    limit: MAX_DEPTH,
                }
                .into());
            }
            let map_entity = self.entity(item, map)?;
            let inner = self.reference(map, map_entity, "MappedRepresentation")?;
            let mut enclosing = Vec::with_capacity(mapped.len() + 1);
            enclosing.push(item);
            enclosing.extend_from_slice(mapped);
            let mut within = owners.to_vec();
            within.push(map);
            self.walk(inner, &enclosing, &within, leaves)?;
        }
        Ok(())
    }

    fn entity(&self, referrer: EntityId, id: EntityId) -> Result<&'m Entity, ColourError> {
        self.model.get(id).ok_or_else(|| {
            GeometryError::MissingEntity {
                referrer,
                missing: id,
            }
            .into()
        })
    }

    /// The value of attribute `name`, by the declared release's slot;
    /// `None` when it is unset.
    fn value(
        &self,
        id: EntityId,
        entity: &'m Entity,
        name: &'static str,
    ) -> Result<Option<&'m Value>, ColourError> {
        let slot = slot_named(self.schema, &entity.type_name, name)
            .ok_or_else(|| missing(id, entity, name))?;
        Ok(entity
            .attribute(slot)
            .filter(|value| !matches!(value, Value::Null | Value::Derived)))
    }

    fn reference(
        &self,
        id: EntityId,
        entity: &'m Entity,
        name: &'static str,
    ) -> Result<EntityId, ColourError> {
        let target = self
            .value(id, entity, name)?
            .and_then(Value::as_ref_id)
            .ok_or_else(|| missing(id, entity, name))?;
        self.entity(id, target)?;
        Ok(target)
    }

    fn references(
        &self,
        id: EntityId,
        entity: &'m Entity,
        name: &'static str,
    ) -> Result<Vec<EntityId>, ColourError> {
        let list = self
            .value(id, entity, name)?
            .and_then(Value::as_list)
            .ok_or_else(|| missing(id, entity, name))?;
        list.iter()
            .map(|value| {
                let target = value.as_ref_id().ok_or_else(|| missing(id, entity, name))?;
                self.entity(id, target)?;
                Ok(target)
            })
            .collect()
    }
}

/// The position of attribute `name` on `type_name` in `schema`.
fn slot_named(schema: &Schema, type_name: &str, name: &str) -> Option<usize> {
    (0..schema.attribute_count(type_name)).find(|&slot| {
        schema
            .attribute_at(type_name, slot)
            .is_some_and(|attribute| attribute.name.eq_ignore_ascii_case(name))
    })
}

fn missing(id: EntityId, entity: &Entity, attribute: &'static str) -> GeometryError {
    GeometryError::MissingAttribute {
        entity: id,
        type_name: entity.type_name.to_string(),
        attribute,
    }
}

fn one(material: Option<EntityId>) -> Made {
    material.map_or(Made::Nothing, Made::One)
}

/// The one material `materials` name, nothing, or several.
fn distinct(definition: EntityId, mut materials: Vec<EntityId>) -> Made {
    materials.sort_unstable();
    materials.dedup();
    match materials.as_slice() {
        [] => Made::Nothing,
        [material] => Made::One(*material),
        _ => Made::Several {
            definition,
            materials,
        },
    }
}
