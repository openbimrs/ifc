//! `AuthorOp::PlaceProduct`: a product put where a matrix says (#484).

use std::collections::BTreeSet;

use ifc_model::{EntityId, Value};

use super::kinds::Kinds;
use super::plan::Planner;
use super::rebase::Transform;
use super::{AuthoringFailure as F, PlacementChildren, PlacementFrame};

/// How far a matrix may be from a rigid motion and still be one that was
/// rounded: a matrix kept in `f32` is off by 1e-7.
const RIGID: f64 = 1e-6;

impl Planner<'_, '_> {
    pub(super) fn place_product(
        &mut self,
        product: EntityId,
        matrix: &[[f64; 4]; 4],
        frame: PlacementFrame,
        children: PlacementChildren,
    ) -> Result<EntityId, F> {
        let kinds = Kinds::new(self.schema);
        let entity = self.view.get(product).ok_or(F::MissingEntity(product))?;
        if !self.schema.is_a(&entity.type_name, "IfcProduct") {
            return Err(F::NotA {
                type_name: entity.type_name.to_string(),
                expected: "IfcProduct".to_owned(),
            });
        }
        let placement = kinds.reference(entity, "ObjectPlacement");
        let target = rigid(matrix)?;
        let Some(placement) = placement else {
            return self.own_placement(product, None, &target);
        };
        let parent = self.parent_placement(&kinds, placement);
        let (old, previous) = self.local_transform(&kinds, placement)?;
        let local = match (frame, parent) {
            (PlacementFrame::World, Some(parent)) => self
                .world_transform(&kinds, parent)?
                .inverse()
                .then(&target),
            _ => target,
        };

        // Everything that uses the placement, before anything changes.
        let users = self.view.referrers(placement);
        let shared = users.iter().any(|user| {
            *user != product
                && self.view.get(*user).is_some_and(|entity| {
                    kinds.reference(entity, "ObjectPlacement") == Some(placement)
                })
        });
        if shared {
            // The other products keep the placement, and so do the ones
            // relative to it.
            return self.own_placement(product, parent, &local);
        }
        if children == PlacementChildren::Stay {
            let back = local.inverse().then(&old);
            for user in users {
                let relative = self.view.get(user).is_some_and(|entity| {
                    kinds.reference(entity, "PlacementRelTo") == Some(placement)
                });
                if !relative || self.places_a_feature(&kinds, user) {
                    continue;
                }
                let (own, replaced) = self.local_transform(&kinds, user)?;
                self.relocate(user, &back.then(&own), replaced)?;
            }
        }
        self.relocate(placement, &local, previous)?;
        Ok(placement)
    }

    /// `product`'s own new placement relative to `parent`.
    fn own_placement(
        &mut self,
        product: EntityId,
        parent: Option<EntityId>,
        local: &Transform,
    ) -> Result<EntityId, F> {
        let axes = (!local.is_unrotated()).then_some((local.z, local.x));
        let placement = self.placement(parent, local.origin, axes)?;
        self.edit(
            product,
            vec![("ObjectPlacement".to_owned(), Value::Ref(placement))],
        )?;
        Ok(placement)
    }

    /// Give `placement` the transform `local`, and drop `previous` when
    /// nothing uses it any more.
    fn relocate(
        &mut self,
        placement: EntityId,
        local: &Transform,
        previous: Option<EntityId>,
    ) -> Result<(), F> {
        let axes = (!local.is_unrotated()).then_some((local.z, local.x));
        let relative = self.axis_placement(local.origin, axes)?;
        self.edit(
            placement,
            vec![("RelativePlacement".to_owned(), Value::Ref(relative))],
        )?;
        self.remove_owned(previous.as_slice())
    }

    /// Whether `placement` places an `IfcFeatureElement` and nothing else.
    fn places_a_feature(&self, kinds: &Kinds<'_>, placement: EntityId) -> bool {
        let mut placed = self
            .view
            .referrers(placement)
            .into_iter()
            .filter_map(|user| self.view.get(user))
            .filter(|entity| kinds.reference(entity, "ObjectPlacement") == Some(placement))
            .peekable();
        placed.peek().is_some()
            && placed.all(|entity| self.schema.is_a(&entity.type_name, "IfcFeatureElement"))
    }

    /// `placement` composed with every placement above it.
    fn world_transform(&self, kinds: &Kinds<'_>, placement: EntityId) -> Result<Transform, F> {
        let mut seen = BTreeSet::new();
        let mut world: Option<Transform> = None;
        let mut next = Some(placement);
        while let Some(id) = next {
            if !seen.insert(id) {
                return Err(F::UnsupportedRebase {
                    placement: id,
                    detail: "its PlacementRelTo chain is a cycle".to_owned(),
                });
            }
            let local = self.local_transform(kinds, id)?.0;
            world = Some(match world {
                Some(world) => local.then(&world),
                None => local,
            });
            next = self.parent_placement(kinds, id);
        }
        Ok(world.expect("the chain has its first placement"))
    }
}

/// The rigid motion nearest `matrix`, whose axes are off by rounding only.
fn rigid(matrix: &[[f64; 4]; 4]) -> Result<Transform, F> {
    let invalid = |detail: &str| F::InvalidPlacement {
        detail: detail.to_owned(),
    };
    if matrix.iter().flatten().any(|value| !value.is_finite()) {
        return Err(invalid("the matrix is not finite"));
    }
    if matrix[3] != [0.0, 0.0, 0.0, 1.0] {
        return Err(invalid("the matrix's last row is not 0 0 0 1"));
    }
    let column = |k: usize| [matrix[0][k], matrix[1][k], matrix[2][k]];
    let (x, y, z, origin) = (column(0), column(1), column(2), column(3));
    let near = Transform::from_axes(origin, Some(z), Some(x))
        .ok_or_else(|| invalid("the matrix's axes are zero or parallel"))?;
    let off = [(x, near.x), (y, near.y), (z, near.z)]
        .iter()
        .flat_map(|(given, near)| given.iter().zip(near))
        .any(|(given, near)| (given - near).abs() > RIGID);
    if off {
        return Err(invalid(
            "the matrix scales, shears or mirrors, which an IfcAxis2Placement3D cannot state",
        ));
    }
    Ok(near)
}
