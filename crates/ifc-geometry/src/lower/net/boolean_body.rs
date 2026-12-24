//! Does a product's Body hold a boolean or a clip (#655)?

use ifc_model::EntityId;

use crate::input::body::BodyKind;
use crate::input::representation::{Representation, RepresentationPurpose};
use crate::lower::LoweringSession;

/// Whether an item of `product`'s selected Body is an `IfcBooleanResult`,
/// an `IfcBooleanClippingResult` or an `IfcCsgSolid`. Any read failure
/// answers `false`.
pub(super) fn body_holds_boolean(session: &LoweringSession<'_>, product: EntityId) -> bool {
    let model = session.model();
    let Ok(Some(representation)) = session.select(product, RepresentationPurpose::Body) else {
        return false;
    };
    let Some(entity) = model.get(representation) else {
        return false;
    };
    let Ok(items) = Representation::new(representation, entity).items() else {
        return false;
    };
    items.into_iter().any(|item| {
        model
            .get(item)
            .is_some_and(|entity| BodyKind::classify(&entity.type_name) == Some(BodyKind::Csg))
    })
}
