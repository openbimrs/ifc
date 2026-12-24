//! The layer workload (#707): one layered wall of the committed fixture.

use ifc::{material_layer_meshes, EntityId, LayerBody, MaterialLayerMeshes, Model};

/// The layer fixture and its wall named `name`.
pub(crate) fn fixture(name: &str) -> (Model, EntityId) {
    let path = format!(
        "{}/../../test/fixtures/synthetic-layers/material_layers.ifc",
        env!("CARGO_MANIFEST_DIR")
    );
    let model = ifc::read_path(path.as_ref()).expect("the fixture reads");
    let wall = model
        .iter()
        .find(|(_, entity)| entity.text(2) == Some(name))
        .map(|(id, _)| id)
        .expect("the fixture has the wall");
    (model, wall)
}

/// One mesh per material layer of `wall`.
pub(crate) fn split(model: &Model, wall: EntityId) -> MaterialLayerMeshes {
    material_layer_meshes(model, wall, LayerBody::Gross)
        .expect("the wall splits")
        .expect("the wall is layered")
}
