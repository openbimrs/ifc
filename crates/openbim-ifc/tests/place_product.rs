//! `AuthorOp::PlaceProduct`: placements from matrices, over nested
//! placements (#484).

#![cfg(all(
    feature = "step",
    feature = "authoring",
    feature = "properties",
    feature = "geometry-select",
    feature = "schema"
))]

use ifc::{
    apply_authoring, apply_authoring_with, product_placements, AuthorOp, AuthoringFailure,
    AuthoringOptions, Codec, EntityId, InputUnits, Model, PlacementChildren, PlacementFrame,
    StepCodec,
};

const WALL: EntityId = EntityId(20);
const OPENING: EntityId = EntityId(30);
const WINDOW: EntityId = EntityId(40);
const LAMP: EntityId = EntityId(50);
const TWIN: EntityId = EntityId(60);
const BARE: EntityId = EntityId(70);

/// In millimetres: a storey at (0, 0, 3000) turned a quarter about z, a wall
/// at (1000, 0, 0) in it with an opening at (500, 0, 900) that a window
/// fills, and a lamp at (200, 0, 2000) hung relative to the wall. Two proxies
/// share one placement; one has none.
fn model() -> Model {
    let text = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
         FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;
#1=IFCPROJECT('0YvctVUKr0kugbFTf53O01',$,'P',$,$,$,$,(#2),#3);
#2=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#4,$);
#3=IFCUNITASSIGNMENT((#5));
#4=IFCAXIS2PLACEMENT3D(#6,$,$);
#5=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);
#6=IFCCARTESIANPOINT((0.,0.,0.));
#7=IFCDIRECTION((0.,0.,1.));
#8=IFCDIRECTION((0.,1.,0.));
#10=IFCBUILDINGSTOREY('0YvctVUKr0kugbFTf53O10',$,'S',$,$,#11,$,$,$,$);
#11=IFCLOCALPLACEMENT($,#12);
#12=IFCAXIS2PLACEMENT3D(#13,#7,#8);
#13=IFCCARTESIANPOINT((0.,0.,3000.));
#20=IFCWALL('0YvctVUKr0kugbFTf53O20',$,'W',$,$,#21,$,$,$);
#21=IFCLOCALPLACEMENT(#11,#22);
#22=IFCAXIS2PLACEMENT3D(#23,$,$);
#23=IFCCARTESIANPOINT((1000.,0.,0.));
#30=IFCOPENINGELEMENT('0YvctVUKr0kugbFTf53O30',$,'O',$,$,#31,$,$,$);
#31=IFCLOCALPLACEMENT(#21,#32);
#32=IFCAXIS2PLACEMENT3D(#33,$,$);
#33=IFCCARTESIANPOINT((500.,0.,900.));
#34=IFCRELVOIDSELEMENT('0YvctVUKr0kugbFTf53O34',$,$,$,#20,#30);
#40=IFCWINDOW('0YvctVUKr0kugbFTf53O40',$,'F',$,$,#41,$,$,$,$,$,$,$);
#41=IFCLOCALPLACEMENT(#31,#4);
#42=IFCRELFILLSELEMENT('0YvctVUKr0kugbFTf53O42',$,$,$,#30,#40);
#50=IFCLIGHTFIXTURE('0YvctVUKr0kugbFTf53O50',$,'L',$,$,#51,$,$,$);
#51=IFCLOCALPLACEMENT(#21,#52);
#52=IFCAXIS2PLACEMENT3D(#53,$,$);
#53=IFCCARTESIANPOINT((200.,0.,2000.));
#60=IFCBUILDINGELEMENTPROXY('0YvctVUKr0kugbFTf53O60',$,'T1',$,$,#62,$,$,$);
#61=IFCBUILDINGELEMENTPROXY('0YvctVUKr0kugbFTf53O61',$,'T2',$,$,#62,$,$,$);
#62=IFCLOCALPLACEMENT(#11,#22);
#70=IFCBUILDINGELEMENTPROXY('0YvctVUKr0kugbFTf53O70',$,'B',$,$,$,$,$,$);
ENDSEC;\nEND-ISO-10303-21;\n";
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

/// World origin and local x of `product`, metres.
fn world(model: &Model, product: EntityId) -> ([f64; 3], [f64; 3]) {
    let found = product_placements(model, Some(&[product]));
    let world = found[0].world.as_ref().expect("resolves");
    (world.origin, world.basis[0])
}

#[track_caller]
fn at(model: &Model, product: EntityId, origin: [f64; 3], x: [f64; 3]) {
    let found = world(model, product);
    for (found, expected) in [(found.0, origin), (found.1, x)] {
        for k in 0..3 {
            assert!(
                (found[k] - expected[k]).abs() < 1e-12,
                "{product}: {found:?}, not {expected:?}"
            );
        }
    }
}

const X: [f64; 3] = [1.0, 0.0, 0.0];
const Y: [f64; 3] = [0.0, 1.0, 0.0];

/// Unrotated at `origin`.
fn shift([x, y, z]: [f64; 3]) -> [[f64; 4]; 4] {
    [
        [1.0, 0.0, 0.0, x],
        [0.0, 1.0, 0.0, y],
        [0.0, 0.0, 1.0, z],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn place(
    model: &mut Model,
    product: EntityId,
    matrix: [[f64; 4]; 4],
    frame: PlacementFrame,
    children: PlacementChildren,
) -> Result<EntityId, AuthoringFailure> {
    let schema = ifc::schema::ifc4();
    let op = AuthorOp::PlaceProduct {
        product,
        matrix,
        frame,
        children,
    };
    let options = AuthoringOptions::default().with_input_units(InputUnits::Si);
    apply_authoring_with(model, schema, &[op], 7, &options)
        .map(|outcome| outcome.ids[0].expect("the placement"))
        .map_err(|error| *error.failure)
}

/// The storey turns x into y, and the wall stands along it.
#[test]
fn the_fixture_stands_where_it_says() {
    let model = model();
    at(&model, WALL, [0.0, 1.0, 3.0], Y);
    at(&model, WINDOW, [0.0, 1.5, 3.9], Y);
    at(&model, LAMP, [0.0, 1.2, 5.0], Y);
}

#[test]
fn a_world_matrix_moves_a_nested_product_with_its_children() {
    let mut model = model();
    let before = model.len();
    let placement = place(
        &mut model,
        WALL,
        shift([5.0, 6.0, 3.0]),
        PlacementFrame::World,
        PlacementChildren::Follow,
    )
    .expect("moves");
    assert_eq!(placement, EntityId(21), "its own placement, edited");
    at(&model, WALL, [5.0, 6.0, 3.0], X);
    at(&model, OPENING, [5.5, 6.0, 3.9], X);
    at(&model, WINDOW, [5.5, 6.0, 3.9], X);
    at(&model, LAMP, [5.2, 6.0, 5.0], X);
    // Still in the storey, in the project's millimetres.
    let own = model.get(placement).expect("kept");
    assert_eq!(own.attributes[0].as_ref_id(), Some(EntityId(11)));
    // The twins still use the old axis placement; one new one, its point and
    // two directions.
    assert_eq!(model.len(), before + 4);
    assert!(model.dangling_references().is_empty());
}

#[test]
fn children_stay_when_asked_but_the_opening_is_part_of_the_wall() {
    let mut model = model();
    place(
        &mut model,
        WALL,
        shift([5.0, 6.0, 3.0]),
        PlacementFrame::World,
        PlacementChildren::Stay,
    )
    .expect("moves");
    at(&model, WALL, [5.0, 6.0, 3.0], X);
    at(&model, OPENING, [5.5, 6.0, 3.9], X);
    at(&model, WINDOW, [5.5, 6.0, 3.9], X);
    at(&model, LAMP, [0.0, 1.2, 5.0], Y);
    assert!(model.get(EntityId(52)).is_none(), "its old axes are gone");
}

#[test]
fn a_parent_matrix_is_relative_to_the_storey() {
    let mut model = model();
    place(
        &mut model,
        LAMP,
        shift([0.0, 0.5, 1.0]),
        PlacementFrame::Parent,
        PlacementChildren::Follow,
    )
    .expect("moves");
    // The wall's x is world y, its y world -x.
    at(&model, LAMP, [-0.5, 1.0, 4.0], Y);
}

#[test]
fn a_shared_or_missing_placement_gets_one_of_its_own() {
    let mut model = model();
    for (product, parent) in [(TWIN, Some(EntityId(11))), (BARE, None)] {
        let placement = place(
            &mut model,
            product,
            shift([1.0, 2.0, 3.0]),
            PlacementFrame::World,
            PlacementChildren::Stay,
        )
        .expect("moves");
        let own = model.get(placement).expect("created");
        assert_eq!(own.attributes[0].as_ref_id(), parent, "{product}");
        at(&model, product, [1.0, 2.0, 3.0], X);
    }
    at(&model, EntityId(61), [0.0, 1.0, 3.0], Y);
}

/// Without SI input the origin is in the project's unit.
#[test]
fn a_raw_batch_reads_the_origin_in_the_project_unit() {
    let mut model = model();
    let op = AuthorOp::PlaceProduct {
        product: BARE,
        matrix: shift([1500.0, 0.0, 0.0]),
        frame: PlacementFrame::World,
        children: PlacementChildren::Follow,
    };
    apply_authoring(&mut model, ifc::schema::ifc4(), &[op], 7).expect("moves");
    at(&model, BARE, [1.5, 0.0, 0.0], X);
}

#[test]
fn what_no_axis_placement_states_is_refused() {
    let mut scaled = shift([0.0; 3]);
    scaled[0][0] = 2.0;
    let mut mirrored = shift([0.0; 3]);
    mirrored[1][1] = -1.0;
    let mut sheared = shift([0.0; 3]);
    sheared[0][1] = 0.1;
    let mut projective = shift([0.0; 3]);
    projective[3][0] = 1.0;
    let mut open = shift([0.0; 3]);
    open[0][0] = f64::NAN;
    for matrix in [scaled, mirrored, sheared, projective, open] {
        let mut model = model();
        let error = place(
            &mut model,
            WALL,
            matrix,
            PlacementFrame::World,
            PlacementChildren::Follow,
        )
        .expect_err("refused");
        assert!(
            matches!(error, AuthoringFailure::InvalidPlacement { .. }),
            "{matrix:?}: {error}"
        );
        at(&model, WALL, [0.0, 1.0, 3.0], Y);
    }
    let error = place(
        &mut model(),
        EntityId(1),
        shift([0.0; 3]),
        PlacementFrame::World,
        PlacementChildren::Follow,
    )
    .expect_err("a project has no placement");
    assert!(matches!(error, AuthoringFailure::NotA { .. }), "{error}");
}
