//! Removing many products, nesting, adding members, survey points and placing
//! by a matrix (#491) in the tape form every host converts to. The facade's
//! suites check the operations themselves.

#![cfg(all(feature = "author", feature = "ifc4", feature = "placements"))]

mod support;

use openbim_ifc_binding_core::value::Tagged;
use openbim_ifc_binding_core::{AuthorOp, IfcModel};
use support::{attributes, code, h, op, reals, text, token};

fn fixture(name: &str) -> IfcModel {
    let path = format!(
        "{}/../../test/fixtures/synthetic-relations/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    IfcModel::open(std::path::Path::new(&path)).expect("fixture reads")
}

fn ids(ids: &[u64]) -> Tagged {
    Tagged::List(ids.iter().copied().map(Tagged::Ref).collect())
}

#[test]
fn many_products_go_in_one_step() {
    let mut model = fixture("cascade_ifc4.ifc");
    let walls = model.ids_of_type("IFCWALL");
    assert_eq!(walls.len(), 2);
    let remove = |flags: &[(&'static str, Tagged)]| {
        let mut fields = vec![("products", ids(&walls))];
        fields.extend_from_slice(flags);
        op("REMOVE_PRODUCTS", &fields)
    };
    // The door placed relative to an opening of the wall stays.
    assert_eq!(code(model.author(vec![remove(&[])])), "still-referenced");
    let rebase = ("rebase_placements", Tagged::Bool(true));
    let result = model.author(vec![remove(&[rebase])]).expect("removes");
    assert_eq!(result.ids, [None]);
    assert!(walls.iter().all(|wall| result.removed.contains(wall)));
    assert!(model.ids_of_type("IFCOPENINGELEMENT").is_empty());
    assert!(!model.ids_of_type("IFCDOOR").is_empty());
}

#[test]
fn parts_nest_in_order_and_groups_take_more_members() {
    let mut model = fixture("selector_ifc4.ifc");
    let create = |name: &str| {
        let named = attributes(&[("Name", text(name))]);
        op(
            "CREATE",
            &[("type", text("IfcTask")), ("attributes", named)],
        )
    };
    let milestone = |name: &str| {
        let named = attributes(&[("Name", text(name)), ("IsMilestone", Tagged::Bool(false))]);
        op(
            "CREATE",
            &[("type", text("IfcTask")), ("attributes", named)],
        )
    };
    // `IsMilestone` is required.
    assert_eq!(code(model.author(vec![create("A")])), "missing-attribute");
    let parts = Tagged::List(vec![h(1), h(2)]);
    let result = model
        .author(vec![
            milestone("Whole"),
            milestone("A"),
            milestone("B"),
            op("NEST", &[("parent", h(0)), ("parts", parts)]),
        ])
        .expect("nests");
    let [_, Some(a), Some(b), Some(nests)] = result.ids[..] else {
        panic!("{:?}", result.ids);
    };
    let related = |model: &IfcModel| model.attribute(nests, 5).expect("RelatedObjects");
    assert_eq!(related(&model), ids(&[a, b]));
    let reorder = [
        ("relationship", Tagged::Ref(nests)),
        ("parts", ids(&[b, a])),
    ];
    model
        .author(vec![op("REORDER_NESTING", &reorder)])
        .expect("reorders");
    assert_eq!(related(&model), ids(&[b, a]));

    let assigns = model.ids_of_type("IFCRELASSIGNSTOGROUP")[0];
    let wall = model.ids_of_type("IFCWALL")[0];
    let add = [("to", Tagged::Ref(assigns)), ("members", ids(&[wall]))];
    let result = model.author(vec![op("ADD_MEMBERS", &add)]).expect("adds");
    assert_eq!(result.ids, [Some(assigns)]);
    let Tagged::List(members) = model.attribute(assigns, 4).expect("RelatedObjects") else {
        panic!("a list");
    };
    assert!(members.contains(&Tagged::Ref(wall)) && members.len() == 2);
}

#[cfg(feature = "ifc4x3")]
#[test]
fn a_survey_point_is_an_annotation() {
    let mut model = fixture("cascade_ifc4x3.ifc");
    let context = model.ids_of_type("IFCGEOMETRICREPRESENTATIONCONTEXT")[0];
    let point = op(
        "SURVEY_POINT",
        &[
            ("context", Tagged::Ref(context)),
            ("location", reals(&[1.0, 2.0, 3.0])),
            ("attributes", attributes(&[("Name", text("P1"))])),
        ],
    );
    let result = model.author(vec![point]).expect("creates");
    let id = result.ids[0].expect("an annotation");
    assert_eq!(
        model.attribute_by_name(id, "PredefinedType").expect("set"),
        token("SURVEY")
    );
    assert_eq!(
        model.attribute_by_name(id, "Name").expect("set"),
        text("P1")
    );
}

/// The matrix goes in as `transform` comes out: column-major. The binding
/// fixture is in millimetres, so its origin is not in metres.
#[test]
fn a_product_moves_to_a_column_major_matrix() {
    let path = format!(
        "{}/../../test/fixtures/synthetic-bindings/binding_geometry.ifc",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut model = IfcModel::open(std::path::Path::new(&path)).expect("fixture reads");
    let wall = 36;
    // A quarter turn about Z, at (10 m, 20 m, 3 m).
    let turn =
        |x: f64, y: f64, z: f64| [0., 1., 0., 0., -1., 0., 0., 0., 0., 0., 1., 0., x, y, z, 1.];
    let place = |matrix: &[f64], extra: &[(&'static str, Tagged)]| {
        let mut fields = vec![("product", Tagged::Ref(wall)), ("matrix", reals(matrix))];
        fields.extend_from_slice(extra);
        op("PLACE_PRODUCT", &fields)
    };
    model
        .author(vec![place(&turn(10_000., 20_000., 3_000.), &[])])
        .expect("moves");
    let placed = model.product_placements(Some(&[wall])).expect("placed");
    let found = placed[0].transform.expect("a transform");
    for (found, expected) in found.iter().zip(turn(10., 20., 3.)) {
        assert!((found - expected).abs() < 1e-9, "{found} is not {expected}");
    }
    // Scaled is no placement.
    let scaled = [
        2., 0., 0., 0., 0., 2., 0., 0., 0., 0., 2., 0., 0., 0., 0., 1.,
    ];
    assert_eq!(
        code(model.author(vec![place(&scaled, &[])])),
        "invalid-value"
    );

    let read = |matrix: &[f64], extra: (&str, &str)| {
        AuthorOp::from_tagged(&Tagged::List(vec![
            token("PLACE_PRODUCT"),
            text("product"),
            Tagged::Ref(wall),
            text("matrix"),
            reals(matrix),
            text(extra.0),
            text(extra.1),
        ]))
    };
    let identity = turn(0., 0., 0.);
    assert!(read(&identity, ("frame", "parent")).is_ok());
    assert!(read(&identity, ("children", "stay")).is_ok());
    for refused in [
        read(&identity, ("frame", "storey")),
        read(&identity, ("children", "leave")),
        read(&identity[..12], ("frame", "world")),
    ] {
        assert_eq!(code(refused), "invalid-value");
    }
}
