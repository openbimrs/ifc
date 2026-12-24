//! The contexts shapes are written to.
#![cfg(any(feature = "generate", feature = "alignment-design"))]

use ifc_model::{EntityId, Model};

/// The representation contexts a generator writes to by default: the `Body`
/// and `Axis` sub-contexts, else the first 3D context for both.
#[must_use]
pub fn default_contexts(model: &Model) -> Option<(EntityId, EntityId)> {
    let contexts = ifc_geometry::all_contexts(model);
    let named = |name: &str| {
        contexts
            .iter()
            .find(|context| {
                let own = context.identifier();
                context.is_sub_context() && own.is_some_and(|own| own.eq_ignore_ascii_case(name))
            })
            .map(|context| context.id())
    };
    let root = || {
        contexts
            .iter()
            .find(|context| {
                let kind = context.context_type();
                !context.is_sub_context()
                    && kind.is_none_or(|kind| !kind.eq_ignore_ascii_case("Plan"))
            })
            .map(|context| context.id())
    };
    let body = named("Body").or_else(root)?;
    Some((body, named("Axis").unwrap_or(body)))
}
