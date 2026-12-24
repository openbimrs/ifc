//! Bodies as instances of shared meshes (#643).

#![cfg(all(feature = "step", feature = "mesh", feature = "schema"))]

use ifc::geometry::compile::MeshClosure;
use ifc::{product_instances, product_meshes, Codec, EntityId, Model, ProductInstances, StepCodec};

/// Two windows of one map, the second turned, twice as large and mirrored in
/// a second map of the same representation; a voided one; one with an item of
/// its own; a plain one; and one whose map cannot be meshed.
fn model() -> Model {
    let product = |id: u64, x: u64, items: &str| {
        format!(
            "#{id}=IFCBUILDINGELEMENTPROXY('1YvctVUKr0kugbFTf53{id}',$,'W',$,$,#{a},#{b},$,$);
#{a}=IFCLOCALPLACEMENT($,#{c});
#{b}=IFCPRODUCTDEFINITIONSHAPE($,$,(#{d}));
#{c}=IFCAXIS2PLACEMENT3D(#{e},$,$);
#{d}=IFCSHAPEREPRESENTATION(#2,'Body','MappedRepresentation',({items}));
#{e}=IFCCARTESIANPOINT(({x}.,0.,0.));
",
            a = id + 1,
            b = id + 2,
            c = id + 3,
            d = id + 4,
            e = id + 5
        )
    };
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
         FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;
#1=IFCPROJECT('0YvctVUKr0kugbFTf53O9L',$,'P',$,$,$,$,(#2),#3);
#2=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#4,$);
#3=IFCUNITASSIGNMENT((#5));
#4=IFCAXIS2PLACEMENT3D(#6,$,$);
#5=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#6=IFCCARTESIANPOINT((0.,0.,0.));
#7=IFCDIRECTION((0.,0.,1.));
#8=IFCDIRECTION((0.,1.,0.));
#9=IFCDIRECTION((1.,0.,0.));
#10=IFCREPRESENTATIONMAP(#11,#13);
#11=IFCAXIS2PLACEMENT3D(#12,$,$);
#12=IFCCARTESIANPOINT((0.,0.,0.5));
#13=IFCSHAPEREPRESENTATION(#2,'Body','SweptSolid',(#14));
#14=IFCEXTRUDEDAREASOLID(#15,#16,#7,2.);
#15=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,1.,0.2);
#16=IFCAXIS2PLACEMENT3D(#17,$,$);
#17=IFCCARTESIANPOINT((0.5,0.1,0.));
#18=IFCREPRESENTATIONMAP(#4,#13);
#20=IFCMAPPEDITEM(#10,#21);
#21=IFCCARTESIANTRANSFORMATIONOPERATOR3D($,$,#6,$,$);
#22=IFCMAPPEDITEM(#18,#23);
#23=IFCCARTESIANTRANSFORMATIONOPERATOR3D(#8,#9,#6,2.,#7);
#24=IFCEXTRUDEDAREASOLID(#15,#4,#7,1.);
#30=IFCREPRESENTATIONMAP(#4,#31);
#31=IFCSHAPEREPRESENTATION(#2,'Body','SweptSolid',(#32));
#32=IFCEXTRUDEDAREASOLID(#33,$,#7,1.);
#33=IFCCRANERAILFSHAPEPROFILEDEF(.AREA.,$,$,1.,1.,$,1.,1.,1.,1.,1.,$);
#34=IFCMAPPEDITEM(#30,#21);
{}{}{}{}{}{}
#90=IFCOPENINGELEMENT('1YvctVUKr0kugbFTf53O90',$,'O',$,$,$,$,$,$);
#91=IFCRELVOIDSELEMENT('1YvctVUKr0kugbFTf53O91',$,$,$,#120,#90);
ENDSEC;\nEND-ISO-10303-21;\n",
        product(100, 0, "#20"),
        product(110, 10, "#22"),
        product(120, 20, "#20"),
        product(130, 30, "#20,#24"),
        product(140, 40, "#24"),
        product(150, 50, "#34"),
    );
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

/// World positions of a product drawn from its instances.
fn drawn(bodies: &ProductInstances, at: usize) -> Vec<[f64; 3]> {
    let body = bodies.products[at].1.as_ref().expect("resolves");
    body.instances
        .iter()
        .flat_map(|instance| {
            let mesh = bodies.sources[instance.source].mesh.as_ref().unwrap();
            mesh.positions
                .as_chunks::<3>()
                .0
                .iter()
                .map(|p| instance.transform.apply([p[0], p[1], p[2]].map(f64::from)))
        })
        .collect()
}

#[test]
fn one_mesh_serves_every_occurrence() {
    let model = model();
    let bodies = product_instances(&model, None);
    let ids: Vec<_> = bodies.products.iter().map(|(id, _)| id.0).collect();
    assert_eq!(ids, [100, 110, 120, 130, 140, 150]);
    // Two maps of one representation, and the refused one.
    let sources: Vec<_> = bodies.sources.iter().map(|s| s.representation.0).collect();
    assert_eq!(sources, [13, 31]);
    let shared = bodies.sources[0].mesh.as_ref().expect("meshes");
    assert_eq!(shared.closure, MeshClosure::Solid);
    assert_eq!(shared.indices.len(), 36, "one box");
    assert!(bodies.sources[1].mesh.is_err(), "refused once, by name");

    let body = |at: usize| bodies.products[at].1.as_ref().expect("resolves");
    let shared: Vec<_> = (0..6).map(|at| body(at).is_shared()).collect();
    assert_eq!(shared, [true, true, false, false, false, true]);
    assert_eq!(body(0).instances[0].map, EntityId(10));
    assert_eq!(body(1).instances[0].map, EntityId(18));
    assert_eq!(body(0).instances[0].source, body(1).instances[0].source);
    assert_eq!(body(2).openings, [EntityId(90)]);
    assert_eq!(body(3).own_items, [EntityId(24)]);
    assert!(body(4).instances.is_empty());
}

/// What the instances draw is the product's own mesh: plain, and turned,
/// scaled and mirrored through a map with another origin.
#[test]
fn instances_draw_the_product_mesh() {
    let model = model();
    let bodies = product_instances(&model, None);
    for (at, (id, _)) in bodies.products.iter().enumerate().take(3) {
        let meshes = product_meshes(&model, Some(&[*id]));
        let mesh = meshes[0].1.as_ref().expect("meshes");
        let own = mesh
            .positions
            .as_chunks::<3>()
            .0
            .iter()
            .map(|p| mesh.world.apply([p[0], p[1], p[2]].map(f64::from)));
        let drawn = drawn(&bodies, at);
        assert_eq!(drawn.len(), mesh.positions.len() / 3);
        for (a, b) in drawn.iter().zip(own) {
            for k in 0..3 {
                assert!((a[k] - b[k]).abs() < 1e-5, "{id}: {a:?}, not {b:?}");
            }
        }
    }
    // By hand: 2 x (x, y) swapped, from x = 10 m on.
    let world = drawn(&bodies, 1);
    let max = [0, 1, 2].map(|k| world.iter().map(|p| p[k]).fold(f64::MIN, f64::max));
    for (found, expected) in max.into_iter().zip([10.4, 2.0, 4.0]) {
        assert!((found - expected).abs() < 1e-6, "{max:?}");
    }
    let transform = &bodies.products[1].1.as_ref().unwrap().instances[0].transform;
    assert!(transform.determinant() < 0.0, "mirrored");
}

#[test]
fn an_unmapped_subset_compiles_no_source() {
    let bodies = product_instances(&model(), Some(&[EntityId(140)]));
    assert!(bodies.sources.is_empty());
    assert_eq!(bodies.products.len(), 1);
}
