//! Choosing representation contexts (#457): one wall with a Body in each of
//! four sub-contexts, told apart by its height, and an opening that has only
//! one.
#![cfg(all(feature = "mesh", feature = "ifc4", feature = "step"))]

use ifc::geometry::{
    select_representation_in_contexts, ContextFilter, ContextSelector, RepresentationPurpose,
};
use ifc::{
    product_meshes, product_meshes_in_contexts, Codec, EntityId, LayerBody, Model,
    ProductMeshOptions, StepCodec,
};

const WALL: EntityId = EntityId(20);
/// Authored in the coarse context only.
const SLAB: EntityId = EntityId(40);

const DATA: &str = "#1=IFCPROJECT('0YvctVUKr0kugbFTf53O01',$,'P',$,$,$,$,(#3,#14),#2);
#2=IFCUNITASSIGNMENT((#4));
#3=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-5,#8,$);
#4=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#7=IFCCARTESIANPOINT((0.,0.,0.));
#8=IFCAXIS2PLACEMENT3D(#7,$,$);
#9=IFCDIRECTION((0.,0.,1.));
#10=IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Body','Model',*,*,*,*,#3,$,.MODEL_VIEW.,$);
#11=IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Body','Model',*,*,*,*,#3,$,.SKETCH_VIEW.,$);
#12=IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Fine','Model',*,*,*,*,#3,$,.USERDEFINED.,'Works');
#13=IFCLOCALPLACEMENT($,#8);
#14=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Design',3,1.E-5,#8,$);
#15=IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Body',$,*,*,*,*,#14,$,.MODEL_VIEW.,$);
#19=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,4.,0.3);
#20=IFCWALL('0YvctVUKr0kugbFTf53O20',$,'W',$,$,#13,#21,$,$);
#21=IFCPRODUCTDEFINITIONSHAPE($,$,(#22,#23,#24,#25));
#22=IFCSHAPEREPRESENTATION(#10,'Body','SweptSolid',(#32));
#23=IFCSHAPEREPRESENTATION(#11,'Body','SweptSolid',(#33));
#24=IFCSHAPEREPRESENTATION(#12,'Body','SweptSolid',(#34));
#25=IFCSHAPEREPRESENTATION(#15,'Body','SweptSolid',(#35));
#32=IFCEXTRUDEDAREASOLID(#19,#8,#9,1.);
#33=IFCEXTRUDEDAREASOLID(#19,#8,#9,2.);
#34=IFCEXTRUDEDAREASOLID(#19,#8,#9,3.);
#35=IFCEXTRUDEDAREASOLID(#19,#8,#9,4.);
#40=IFCSLAB('0YvctVUKr0kugbFTf53O40',$,'S',$,$,#13,#41,$,$);
#41=IFCPRODUCTDEFINITIONSHAPE($,$,(#42));
#42=IFCSHAPEREPRESENTATION(#10,'Body','SweptSolid',(#32));
#50=IFCOPENINGELEMENT('0YvctVUKr0kugbFTf53O50',$,'O',$,$,#53,#51,$,.OPENING.);
#51=IFCPRODUCTDEFINITIONSHAPE($,$,(#52));
#52=IFCSHAPEREPRESENTATION(#10,'Body','SweptSolid',(#54));
#53=IFCLOCALPLACEMENT(#13,#8);
#54=IFCEXTRUDEDAREASOLID(#55,#8,#9,0.5);
#55=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,1.,1.);
#56=IFCRELVOIDSELEMENT('0YvctVUKr0kugbFTf53O56',$,$,$,#20,#50);
#60=IFCSTYLEDITEM(#34,(#61),$);
#61=IFCSURFACESTYLE($,.BOTH.,(#62));
#62=IFCSURFACESTYLESHADING(#63,$);
#63=IFCCOLOURRGB($,1.,0.,0.);";

fn model() -> Model {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;
{DATA}\nENDSEC;\nEND-ISO-10303-21;\n"
    );
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

fn selector(texts: &[&str]) -> ContextSelector {
    ContextSelector::parse(texts)
        .expect("filters")
        .expect("some")
}

/// The height of `product` meshed from `texts`; `None` without a mesh.
#[track_caller]
fn height(model: &Model, product: EntityId, texts: &[&str]) -> Option<f32> {
    let options = ProductMeshOptions::default();
    let mut found = product_meshes_in_contexts(model, Some(&[product]), &selector(texts), options);
    let mesh = found.remove(0).1.expect("no refusal");
    mesh.positions
        .chunks(3)
        .map(|p| p[2])
        .max_by(f32::total_cmp)
}

#[test]
fn each_body_can_be_chosen() {
    let model = model();
    for (texts, expected) in [
        (&["Model/Body/MODEL_VIEW"][..], 1.0),
        (&["Model/Body/SKETCH_VIEW"], 2.0),
        (&["/Fine"], 3.0),
        (&["model/fine/works"], 3.0),
        // A sub-context's own type is `*` or, here, `$`: its parent's counts.
        (&["Design"], 4.0),
        (&["#11"], 2.0),
        // The first Body in authored order among those that match.
        (&["Model"], 1.0),
        (&["*"], 1.0),
        // By priority, not by file order.
        (&["/Fine", "Model/Body"], 3.0),
        (&["Plan", "#15", "*"], 4.0),
    ] {
        assert_eq!(height(&model, WALL, texts), Some(expected), "{texts:?}");
    }
    // The default choice is untouched.
    let default = product_meshes(&model, Some(&[WALL]));
    let wall = default[0].1.as_ref().expect("meshes");
    assert!(wall.positions.chunks(3).all(|p| p[2] <= 1.0));
}

#[test]
fn a_product_outside_the_contexts_has_no_mesh_unless_asked_for() {
    let model = model();
    assert_eq!(height(&model, SLAB, &["/Fine"]), None);
    assert_eq!(height(&model, SLAB, &["/Fine", "*"]), Some(1.0));
    let fine = selector(&["/Fine"]);
    let select = |product| {
        select_representation_in_contexts(&model, product, RepresentationPurpose::Body, &fine)
    };
    assert_eq!(select(WALL), Ok(Some(EntityId(24))));
    assert_eq!(select(SLAB), Ok(None));
}

/// The opening exists in the coarse context only and is still subtracted from
/// the fine wall, whose colour is that of its fine Body.
#[test]
fn a_net_mesh_takes_its_openings_from_any_context() {
    let model = model();
    let options = ProductMeshOptions::default().body(LayerBody::Net(Default::default()));
    let volume = |texts: &[&str]| {
        let mut found =
            product_meshes_in_contexts(&model, Some(&[WALL]), &selector(texts), options);
        let mesh = found.remove(0).1.expect("no refusal");
        assert_eq!(mesh.openings, [EntityId(50)]);
        let at = |i: u32| {
            let i = 3 * i as usize;
            [0, 1, 2].map(|axis| f64::from(mesh.positions[i + axis]))
        };
        let volume: f64 = mesh
            .indices
            .chunks(3)
            .map(|t| {
                let [a, b, c] = [at(t[0]), at(t[1]), at(t[2])];
                (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                    + a[2] * (b[0] * c[1] - b[1] * c[0]))
                    / 6.0
            })
            .sum();
        (volume, mesh.colour.expect("resolves").is_some())
    };
    let (fine, coloured) = volume(&["/Fine"]);
    assert!(
        (fine - (4.0 * 0.3 * 3.0 - 0.3 * 0.5)).abs() < 1e-5,
        "{fine}"
    );
    assert!(coloured);
    let (coarse, coloured) = volume(&["#10"]);
    assert!((coarse - (4.0 * 0.3 - 0.3 * 0.5)).abs() < 1e-5, "{coarse}");
    assert!(!coloured);
}

#[test]
fn a_slip_in_a_filter_is_refused() {
    for text in ["", "#", "#x", "/", "a/b/c/d", "//"] {
        let error = text.parse::<ContextFilter>().expect_err(text);
        assert_eq!(error.text, text);
    }
    assert_eq!(ContextSelector::parse::<&str>([]), Ok(None));
    assert_eq!(
        "Model//SKETCH_VIEW".parse(),
        Ok(ContextFilter::of_type("Model").with_target_view("SKETCH_VIEW"))
    );
}
