//! Meshes per material layer (#700) over `synthetic-layers/material_layers.ifc`:
//! `CavityWall` (#36) is 5 m x 2.8 m of brick, wool, air and brick.

use openbim_ifc_binding_core::{IfcModel, ProductLayers, ToRecord};

const AREA: f64 = 5.0 * 2.8;
const THICKNESS: [f64; 4] = [0.115, 0.100, 0.040, 0.115];
const WALL: u64 = 36;

fn text() -> String {
    let path = "/../../test/fixtures/synthetic-layers/material_layers.ifc";
    std::fs::read_to_string(format!("{}{path}", env!("CARGO_MANIFEST_DIR"))).expect("fixture")
}

/// The fixture with a 1 m x 2.1 m opening #1000 through `CavityWall`, its shape
/// under `identifier`.
fn with_opening(identifier: &str) -> IfcModel {
    let added = format!(
        "#1000=IFCOPENINGELEMENT('2YvctVUKr0kugbFTf53O01',$,'Opening',$,$,#1001,#1004,$,.OPENING.);
#1001=IFCLOCALPLACEMENT(#34,#1002);
#1002=IFCAXIS2PLACEMENT3D(#1003,$,$);
#1003=IFCCARTESIANPOINT((1500.,0.,0.));
#1004=IFCPRODUCTDEFINITIONSHAPE($,$,(#1005));
#1005=IFCSHAPEREPRESENTATION(#7,'{identifier}','SweptSolid',(#1006));
#1006=IFCEXTRUDEDAREASOLID(#1007,#1008,#1010,2100.);
#1007=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,1000.,500.);
#1008=IFCAXIS2PLACEMENT3D(#1009,$,$);
#1009=IFCCARTESIANPOINT((0.,0.,0.));
#1010=IFCDIRECTION((0.,0.,1.));
#1011=IFCRELVOIDSELEMENT('3YvctVUKr0kugbFTf53O02',$,$,$,#36,#1000);
ENDSEC;\nEND-ISO"
    );
    let text = text().replace("ENDSEC;\nEND-ISO", &added);
    IfcModel::parse(text.as_bytes()).expect("parses")
}

/// The volume of each layer's range of the arrays.
fn volumes(product: &ProductLayers) -> Vec<f64> {
    let at = |index: u32| -> [f64; 3] {
        std::array::from_fn(|axis| f64::from(product.positions[3 * index as usize + axis]))
    };
    let mut found = Vec::new();
    for layer in &product.layers {
        let indices = &product.indices[layer.first_index..layer.first_index + layer.index_count];
        let vertices = layer.first_vertex..layer.first_vertex + layer.vertex_count;
        assert!(indices.iter().all(|i| vertices.contains(&(*i as usize))));
        found.push(
            indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|corner| {
                    let [a, b, c] = [at(corner[0]), at(corner[1]), at(corner[2])];
                    (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                        + a[2] * (b[0] * c[1] - b[1] * c[0]))
                        / 6.0
                })
                .sum(),
        );
    }
    found
}

#[test]
fn applied_openings_need_a_net_body() {
    let model = IfcModel::parse(text().as_bytes()).expect("parses");
    let error = model.product_layer_meshes(None, false, true).unwrap_err();
    assert_eq!(error.code(), "invalid-value");
}

#[cfg(not(feature = "mesh"))]
#[test]
fn layers_refuse_without_the_feature() {
    let model = with_opening("Body");
    let error = model.product_layer_meshes(None, true, false).unwrap_err();
    assert_eq!(error.code(), "feature-disabled");
    let _ = (
        AREA,
        THICKNESS,
        WALL,
        volumes as fn(&ProductLayers) -> Vec<f64>,
    );
    let _ = <ProductLayers as ToRecord>::to_record;
}

#[cfg(feature = "mesh")]
mod meshed {
    use super::*;

    fn wall(model: &IfcModel, net: bool, applied: bool) -> ProductLayers {
        let mut found = model
            .product_layer_meshes(Some(&[WALL]), net, applied)
            .expect("answers");
        assert_eq!(found.len(), 1);
        found.remove(0)
    }

    fn assert_volumes(product: &ProductLayers, area: f64) {
        let found = volumes(product);
        assert_eq!(found.len(), THICKNESS.len(), "{:?}", product.refusal);
        for (found, thickness) in found.iter().zip(THICKNESS) {
            assert!((found - area * thickness).abs() < 1e-4, "{found}");
        }
    }

    #[test]
    fn a_cavity_wall_has_a_range_per_layer_in_the_order_of_its_set() {
        let model = IfcModel::parse(text().as_bytes()).expect("parses");
        let wall = wall(&model, false, false);
        assert_volumes(&wall, AREA);
        let materials: Vec<_> = wall.layers.iter().map(|l| (l.layer, l.material)).collect();
        assert_eq!(
            materials,
            [(11, Some(10)), (13, Some(12)), (14, None), (15, Some(10))]
        );
        assert_eq!((wall.usage, wall.layer_set), (Some(17), Some(16)));
        assert_eq!(wall.boundaries.len(), 5);
        assert!(wall.layers.iter().all(|layer| layer.closure == "solid"));
        assert_eq!((wall.refusal, wall.refused_layer), (None, None));
        assert!(wall.openings.is_empty());
    }

    #[test]
    fn a_net_wall_loses_its_opening_from_every_layer() {
        let model = with_opening("Body");
        assert_volumes(&wall(&model, false, false), AREA);
        let net = wall(&model, true, false);
        assert_volumes(&net, AREA - 2.1);
        assert_eq!(net.openings, [1000]);
        assert!(net.taken_as_applied.is_empty());
    }

    #[test]
    fn a_reference_only_opening_refuses_unless_taken_as_applied() {
        let model = with_opening("Reference");
        let refused = wall(&model, true, false);
        assert!(refused.layers.is_empty() && refused.positions.is_empty());
        assert!(refused.refusal.is_some());
        let applied = wall(&model, true, true);
        assert_volumes(&applied, AREA);
        assert_eq!(applied.taken_as_applied, [1000]);
        assert!(applied.openings.is_empty());
    }

    #[test]
    fn every_layered_product_answers_and_the_rest_are_asked_for_by_id() {
        let model = IfcModel::parse(text().as_bytes()).expect("parses");
        let all = model.product_layer_meshes(None, false, false).unwrap();
        // The wall with a plain set and the column have no usage.
        assert!(all
            .iter()
            .all(|product| product.id != 227 && product.id != 232));
        assert!(all.iter().any(|product| product.id == WALL));
        // A layer with offsets is refused, naming it, and hides no other.
        let offsets = all
            .iter()
            .find(|product| product.id == 207)
            .expect("listed");
        let refusal = offsets.refusal.as_ref().expect("refused");
        assert_eq!(
            (refusal.code.as_str(), refusal.entity),
            ("unsupported", Some(186))
        );

        let asked = model.product_layer_meshes(Some(&[227, 9999]), false, false);
        let asked = asked.unwrap();
        assert!(asked[0].layers.is_empty() && asked[0].refusal.is_none());
        assert_eq!(asked[1].id, 9999);
        // The record carries no array.
        let record = asked[0].to_record().to_tagged();
        assert!(!format!("{record:?}").contains("positions"));
    }
}
