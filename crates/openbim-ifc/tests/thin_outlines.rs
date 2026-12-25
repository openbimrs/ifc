//! Sheet metal thinner than the chord budget of a millimetre (#812).
#![cfg(all(
    feature = "mesh",
    feature = "measure",
    feature = "ifc4",
    feature = "step"
))]

use ifc::{
    product_measures, product_meshes_with, Codec, EntityId, LayerBody, Model, ProductMesh,
    ProductMeshOptions, StepCodec,
};

/// In metres, extruded by 1 m: a flat sheet of 0.6 mm, and one folded to an
/// angle with a hole of 100 x 100 mm in it. And a bent bar of radius 50 mm
/// whose path has a gap of 0.1 mm.
fn model() -> Model {
    let text = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;
#1=IFCPROJECT('0YvctVUKr0kugbFTf53O01',$,'P',$,$,$,$,(#3),#2);
#2=IFCUNITASSIGNMENT((#4));
#3=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-5,#8,$);
#4=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#7=IFCCARTESIANPOINT((0.,0.,0.));
#8=IFCAXIS2PLACEMENT3D(#7,$,$);
#9=IFCDIRECTION((0.,0.,1.));
#12=IFCLOCALPLACEMENT($,#8);
#20=IFCDUCTSEGMENT('0YvctVUKr0kugbFTf53O20',$,'Flat',$,$,#12,#21,$,$);
#21=IFCPRODUCTDEFINITIONSHAPE($,$,(#22));
#22=IFCSHAPEREPRESENTATION(#3,'Body','SweptSolid',(#23));
#23=IFCEXTRUDEDAREASOLID(#24,#8,#9,1.);
#24=IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,#25);
#25=IFCINDEXEDPOLYCURVE(#26,$,$);
#26=IFCCARTESIANPOINTLIST2D(((0.,0.),(0.4,0.),(0.4,0.0006),(0.,0.0006),(0.,0.)));
#30=IFCDUCTSEGMENT('0YvctVUKr0kugbFTf53O30',$,'Folded',$,$,#12,#31,$,$);
#31=IFCPRODUCTDEFINITIONSHAPE($,$,(#32));
#32=IFCSHAPEREPRESENTATION(#3,'Body','SweptSolid',(#33));
#33=IFCEXTRUDEDAREASOLID(#34,#8,#9,1.);
#34=IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,#35);
#35=IFCINDEXEDPOLYCURVE(#36,$,$);
#36=IFCCARTESIANPOINTLIST2D(((0.,0.),(0.4,0.),(0.4,0.0006),(0.0006,0.0006),(0.0006,0.3),(0.,0.3),(0.,0.)));
#70=IFCCABLECARRIERSEGMENT('0YvctVUKr0kugbFTf53O70',$,'Tray',$,$,#12,#71,$,$);
#71=IFCPRODUCTDEFINITIONSHAPE($,$,(#72));
#72=IFCSHAPEREPRESENTATION(#3,'Body','SweptSolid',(#73));
#73=IFCEXTRUDEDAREASOLID(#74,#8,#9,1.);
#74=IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,#75);
#75=IFCINDEXEDPOLYCURVE(#76,$,$);
#76=IFCCARTESIANPOINTLIST2D(((0.,0.),(0.1,0.),(0.1,0.06),(0.0991,0.06),(0.0991,0.0009),(0.0009,0.0009),(0.0009,0.06),(0.,0.06),(0.,0.)));
#40=IFCOPENINGELEMENT('0YvctVUKr0kugbFTf53O40',$,'Hole',$,$,#41,#44,$,.OPENING.);
#41=IFCLOCALPLACEMENT(#12,#42);
#42=IFCAXIS2PLACEMENT3D(#43,$,$);
#43=IFCCARTESIANPOINT((0.2,0.,0.5));
#44=IFCPRODUCTDEFINITIONSHAPE($,$,(#45));
#45=IFCSHAPEREPRESENTATION(#3,'Body','SweptSolid',(#46));
#46=IFCEXTRUDEDAREASOLID(#47,#8,#9,0.1);
#47=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,0.1,0.1);
#48=IFCRELVOIDSELEMENT('0YvctVUKr0kugbFTf53O48',$,$,$,#30,#40);
#50=IFCPIPESEGMENT('0YvctVUKr0kugbFTf53O50',$,'Bent',$,$,#12,#51,$,$);
#51=IFCPRODUCTDEFINITIONSHAPE($,$,(#52));
#52=IFCSHAPEREPRESENTATION(#3,'Body','AdvancedSweptSolid',(#53));
#53=IFCSWEPTDISKSOLID(#54,0.05,$,$,$);
#54=IFCCOMPOSITECURVE((#55,#56),.F.);
#55=IFCCOMPOSITECURVESEGMENT(.CONTINUOUS.,.T.,#57);
#56=IFCCOMPOSITECURVESEGMENT(.DISCONTINUOUS.,.T.,#58);
#57=IFCPOLYLINE((#7,#59));
#58=IFCPOLYLINE((#60,#61));
#59=IFCCARTESIANPOINT((1.,0.,0.));
#60=IFCCARTESIANPOINT((1.0001,0.,0.));
#61=IFCCARTESIANPOINT((1.0001,1.,0.));
ENDSEC;\nEND-ISO-10303-21;\n";
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

const FLAT: EntityId = EntityId(20);
const FOLDED: EntityId = EntityId(30);
/// A cable tray of 100 x 60 mm in sheet of 0.9 mm.
const TRAY: EntityId = EntityId(70);

/// Volume by the divergence theorem.
fn volume(mesh: &ProductMesh) -> f64 {
    let point = |index: u32| {
        let at = 3 * index as usize;
        [0, 1, 2].map(|axis| f64::from(mesh.positions[at + axis]))
    };
    let six: f64 = mesh
        .indices
        .chunks(3)
        .map(|corner| {
            let [a, b, c] = [point(corner[0]), point(corner[1]), point(corner[2])];
            a[0] * (b[1] * c[2] - b[2] * c[1])
                + a[1] * (b[2] * c[0] - b[0] * c[2])
                + a[2] * (b[0] * c[1] - b[1] * c[0])
        })
        .sum();
    six / 6.0
}

/// The flat sheet was refused. The folded one was worse: its outline lost the
/// two short edges and no more, and half its volume without an error; the tray
/// lost a side.
#[test]
fn sheets_thinner_than_a_millimetre_keep_their_shape() {
    let model = model();
    let gross = LayerBody::Gross;
    let net = LayerBody::Net(Default::default());
    let folded = 0.0006 * (0.4 + 0.3 - 0.0006);
    for (product, body, expected) in [
        (FLAT, gross, 0.0006 * 0.4),
        (FOLDED, gross, folded),
        (TRAY, gross, 0.0009 * (0.1 + 2.0 * 0.0591)),
        (FOLDED, net, folded - 0.0006 * 0.01),
    ] {
        let options = ProductMeshOptions::default().body(body);
        let mesh = product_meshes_with(&model, Some(&[product]), options)
            .remove(0)
            .1
            .expect("meshes");
        let found = volume(&mesh);
        assert!(
            (found - expected).abs() < 1e-8,
            "{product} {body:?}: {found} is not {expected}"
        );
        let measured = product_measures(&model, Some(&[product]), body)
            .remove(0)
            .1
            .expect("measures")
            .expect("a Body");
        let found = measured.volume.expect("a volume").value;
        assert!(
            (found - expected).abs() < 1e-9,
            "{product} {body:?}: measured {found}, not {expected}"
        );
    }
}

/// Merging nothing would refuse a path whose segments miss by a hair.
#[test]
fn a_path_with_a_small_gap_still_meshes() {
    let mesh = product_meshes_with(&model(), Some(&[EntityId(50)]), Default::default())
        .remove(0)
        .1
        .expect("meshes");
    let expected = std::f64::consts::PI * 0.0025 * 2.0;
    let found = volume(&mesh);
    assert!((found - expected).abs() < 0.02 * expected, "{found}");
}
