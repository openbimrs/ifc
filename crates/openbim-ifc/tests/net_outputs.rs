//! The net Body per product, as a mesh (#711) and as a graph with its
//! subtraction steps (#712).
//!
//! A 4 x 0.25 x 3 m wall #10 turned and moved far from the origin, voided by a
//! 1 x 2 m door #20 and a 1 x 1 m window #40, both through its thickness; and a
//! 1 m cube #60 nothing voids.

#![cfg(all(
    feature = "step",
    feature = "mesh",
    feature = "geometry-wire",
    feature = "ifc4"
))]

use ifc::geometry::lower::{NetOptions, ReferenceOnlyOpenings};
use ifc::geometry::{GeometryError, RepresentationPurpose};
use ifc::{
    product_graphs, product_meshes, product_meshes_with, product_net_graphs, Codec, EntityId,
    LayerBody, Model, ProductMesh, ProductMeshOptions, StepCodec,
};

const WALL: EntityId = EntityId(10);
const DOOR: EntityId = EntityId(20);
const WINDOW: EntityId = EntityId(40);
const CUBE: EntityId = EntityId(60);

const DATA: &str = "#1=IFCPROJECT('0YvctVUKr0kugbFTf53O9L',$,'P',$,$,$,$,(#2),#3);
#2=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#4,$);
#3=IFCUNITASSIGNMENT((#5));
#4=IFCAXIS2PLACEMENT3D(#6,$,$);
#5=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#6=IFCCARTESIANPOINT((0.,0.,0.));
#7=IFCDIRECTION((0.,0.,1.));
#8=IFCAXIS2PLACEMENT2D(#9,$);
#9=IFCCARTESIANPOINT((0.,0.));
#10=IFCWALL('1YvctVUKr0kugbFTf53O9L',$,'Wall',$,$,#11,#12,$,$);
#11=IFCLOCALPLACEMENT($,#13);
#12=IFCPRODUCTDEFINITIONSHAPE($,$,(#16));
#13=IFCAXIS2PLACEMENT3D(#14,#7,#15);
#14=IFCCARTESIANPOINT((512000.,5403000.,30.));
#15=IFCDIRECTION((0.,1.,0.));
#16=IFCSHAPEREPRESENTATION(#2,'Body','SweptSolid',(#17));
#17=IFCEXTRUDEDAREASOLID(#18,#4,#7,3.);
#18=IFCRECTANGLEPROFILEDEF(.AREA.,$,#8,4.,0.25);
#20=IFCOPENINGELEMENT('2YvctVUKr0kugbFTf53O20',$,'Door',$,$,#21,#22,$,.OPENING.);
#21=IFCLOCALPLACEMENT(#11,#23);
#22=IFCPRODUCTDEFINITIONSHAPE($,$,(#26));
#23=IFCAXIS2PLACEMENT3D(#24,$,$);
#24=IFCCARTESIANPOINT((-1.,0.,0.));
#26=IFCSHAPEREPRESENTATION(#2,'Body','SweptSolid',(#27));
#27=IFCEXTRUDEDAREASOLID(#28,#4,#7,2.);
#28=IFCRECTANGLEPROFILEDEF(.AREA.,$,#8,1.,0.25);
#30=IFCRELVOIDSELEMENT('3YvctVUKr0kugbFTf53O30',$,$,$,#10,#20);
#40=IFCOPENINGELEMENT('2YvctVUKr0kugbFTf53O40',$,'Window',$,$,#41,#42,$,.OPENING.);
#41=IFCLOCALPLACEMENT(#11,#43);
#42=IFCPRODUCTDEFINITIONSHAPE($,$,(#46));
#43=IFCAXIS2PLACEMENT3D(#44,$,$);
#44=IFCCARTESIANPOINT((1.,0.,1.));
#46=IFCSHAPEREPRESENTATION(#2,'Body','SweptSolid',(#47));
#47=IFCEXTRUDEDAREASOLID(#28,#4,#7,1.);
#50=IFCRELVOIDSELEMENT('3YvctVUKr0kugbFTf53O50',$,$,$,#10,#40);
#60=IFCBUILDINGELEMENTPROXY('4YvctVUKr0kugbFTf53O60',$,'Cube',$,$,#11,#62,$,$);
#62=IFCPRODUCTDEFINITIONSHAPE($,$,(#66));
#66=IFCSHAPEREPRESENTATION(#2,'Body','SweptSolid',(#67));
#67=IFCEXTRUDEDAREASOLID(#68,#4,#7,1.);
#68=IFCRECTANGLEPROFILEDEF(.AREA.,$,#8,1.,1.);
#70=IFCSTYLEDITEM(#17,(#71),$);
#71=IFCSURFACESTYLE('red',.BOTH.,(#72));
#72=IFCSURFACESTYLESHADING(#73,0.);
#73=IFCCOLOURRGB($,1.,0.,0.);
";

fn parse(data: &str) -> Model {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
         FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\n\
         ENDSEC;\nDATA;\n{data}ENDSEC;\nEND-ISO-10303-21;\n"
    );
    StepCodec
        .read_bytes(text.as_bytes())
        .expect("fixture parses")
}

fn volume(mesh: &ProductMesh) -> f64 {
    let point = |i: u32| {
        let at = i as usize * 3;
        [0, 1, 2].map(|k| f64::from(mesh.positions[at + k]))
    };
    mesh.indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(point);
            (a[0] * (b[1] * c[2] - b[2] * c[1])
                + a[1] * (b[2] * c[0] - b[0] * c[2])
                + a[2] * (b[0] * c[1] - b[1] * c[0]))
                / 6.0
        })
        .sum()
}

fn net() -> ProductMeshOptions {
    ProductMeshOptions::default().body(LayerBody::Net(NetOptions::default()))
}

fn one(meshes: Vec<(EntityId, Result<ProductMesh, GeometryError>)>) -> ProductMesh {
    let [(_, mesh)] = <[_; 1]>::try_from(meshes).expect("one product");
    mesh.expect("meshes")
}

#[test]
fn the_net_mesh_is_in_the_products_frame_with_its_colour() {
    let model = parse(DATA);
    let gross = one(product_meshes(&model, Some(&[WALL])));
    let mesh = one(product_meshes_with(&model, Some(&[WALL]), net()));
    assert!((volume(&gross) - 3.0).abs() < 1e-5, "{}", volume(&gross));
    assert!((volume(&mesh) - 2.25).abs() < 1e-5, "{}", volume(&mesh));
    assert_eq!(mesh.openings, [DOOR, WINDOW]);
    assert!(mesh.taken_as_applied.is_empty());
    assert_eq!(mesh.world, gross.world);
    assert_eq!(mesh.closure, gross.closure);
    assert!(matches!(&mesh.colour, Ok(Some(_))));
    assert_eq!(mesh.colour, gross.colour);
    // In the wall's own frame, not at the site's coordinates.
    assert!(mesh.positions.iter().all(|value| value.abs() <= 3.0));
    assert!(gross.openings.is_empty());
}

#[test]
fn a_product_without_openings_meshes_as_gross() {
    let model = parse(DATA);
    let gross = product_meshes(&model, None);
    let net = product_meshes_with(&model, None, net());
    let of = |meshes: &[(EntityId, Result<ProductMesh, GeometryError>)]| {
        meshes
            .iter()
            .find(|(id, _)| *id == CUBE)
            .map(|(_, mesh)| mesh.clone().expect("meshes"))
    };
    assert_eq!(of(&net), of(&gross));
    assert_eq!(
        product_meshes_with(&model, None, ProductMeshOptions::default()),
        gross,
        "the default is `product_meshes`"
    );
}

#[test]
fn net_is_of_the_body_only() {
    let model = parse(DATA);
    let options = net().purpose(RepresentationPurpose::Surface);
    let meshes = product_meshes_with(&model, Some(&[WALL]), options);
    assert!(
        matches!(&meshes[0].1, Err(GeometryError::Unsupported { entity, .. }) if *entity == WALL)
    );
}

/// The door's representation is a `Reference` the wall's Body already
/// accounts for.
#[test]
fn a_reference_only_opening_is_refused_or_taken_as_applied() {
    let model = parse(&DATA.replace(
        "#26=IFCSHAPEREPRESENTATION(#2,'Body'",
        "#26=IFCSHAPEREPRESENTATION(#2,'Reference'",
    ));
    let refused = product_meshes_with(&model, Some(&[WALL]), net());
    assert!(matches!(
        &refused[0].1,
        Err(GeometryError::OpeningNotSubtracted { opening, .. }) if *opening == DOOR
    ));
    let options =
        NetOptions::default().with_reference_only_openings(ReferenceOnlyOpenings::TakeAsApplied);
    let mesh = one(product_meshes_with(
        &model,
        Some(&[WALL]),
        ProductMeshOptions::default().body(LayerBody::Net(options)),
    ));
    assert_eq!(mesh.openings, [WINDOW]);
    assert_eq!(mesh.taken_as_applied, [DOOR]);
    assert!((volume(&mesh) - 2.75).abs() < 1e-5);
}

#[test]
fn a_net_graph_keeps_every_step_as_a_root() {
    use ifc::geometry::GeometryGraph;
    let model = parse(DATA);
    let graphs = product_net_graphs(&model, Some(&[WALL, CUBE]), NetOptions::default());
    let wall = graphs[0].1.as_ref().expect("lowers");
    let graph = wall.graph.as_ref().expect("a body");
    assert_eq!(wall.openings, [DOOR, WINDOW]);
    assert_eq!(graph.roots().len(), 3, "gross, after the door, net");
    let mut distinct = graph.roots().to_vec();
    distinct.dedup();
    assert_eq!(distinct.len(), 3);

    let decoded = GeometryGraph::from_cbor(&graph.to_cbor().expect("encodes")).expect("decodes");
    let indices = |graph: &GeometryGraph| -> Vec<usize> {
        graph.roots().iter().map(|root| root.index()).collect()
    };
    assert_eq!(indices(&decoded), indices(graph), "in order");
    let json = GeometryGraph::from_json(&graph.to_json().expect("encodes")).expect("decodes");
    assert_eq!(indices(&json), indices(graph));

    let cube = graphs[1].1.as_ref().expect("lowers");
    assert!(cube.openings.is_empty());
    let single = cube.graph.as_ref().expect("a body");
    assert_eq!(single.roots().len(), 1);
    let gross = product_graphs(&model, Some(&[CUBE]));
    let gross = gross[0].1.as_ref().expect("lowers").graph.as_ref();
    assert_eq!(
        single.to_json().expect("encodes"),
        gross.expect("a body").to_json().expect("encodes"),
        "nothing to subtract: the gross graph"
    );
}

#[test]
fn a_refused_net_graph_names_the_opening() {
    let model = parse(&DATA.replace(
        "#26=IFCSHAPEREPRESENTATION(#2,'Body','SweptSolid',(#27));\n",
        "#26=IFCSHAPEREPRESENTATION(#2,'Body','SweptSolid',(#99));\n",
    ));
    let graphs = product_net_graphs(&model, Some(&[WALL]), NetOptions::default());
    assert!(matches!(
        &graphs[0].1,
        Err(GeometryError::OpeningNotSubtracted { opening, .. }) if *opening == DOOR
    ));
}
