//! Where an `IfcRectangularPyramid` stands: IFC2X3 TC1 puts one corner of its
//! base at `Position`, IFC4 and IFC4X3 the centre of its base.
#![cfg(feature = "compile-reference-backend")]

use axiolid_core::Tolerance;
use ifc_geometry::compile::compile_product_mesh;
use ifc_model::{Codec, EntityId};
use ifc_step::StepCodec;

#[test]
fn a_pyramid_stands_where_its_release_puts_it() {
    for (schema, min) in [
        ("IFC2X3", [1.0, 2.0, 3.0]),
        ("IFC4", [-1.0, 1.0, 3.0]),
        ("IFC4X3_ADD2", [-1.0, 1.0, 3.0]),
    ] {
        let text = format!(
            "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
             FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('{schema}'));\nENDSEC;\nDATA;
#1=IFCPROJECT('0YvctVUKr0kugbFTf53O9L',$,'P',$,$,$,$,(#2),#3);
#2=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#4,$);
#3=IFCUNITASSIGNMENT((#5));
#4=IFCAXIS2PLACEMENT3D(#6,$,$);
#5=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#6=IFCCARTESIANPOINT((0.,0.,0.));
#10=IFCBUILDINGELEMENTPROXY('1YvctVUKr0kugbFTf53O10',$,'P',$,$,#11,#12,$,$);
#11=IFCLOCALPLACEMENT($,#4);
#12=IFCPRODUCTDEFINITIONSHAPE($,$,(#13));
#13=IFCSHAPEREPRESENTATION(#2,'Body','CSG',(#14));
#14=IFCCSGSOLID(#15);
#15=IFCRECTANGULARPYRAMID(#16,4.,2.,1.5);
#16=IFCAXIS2PLACEMENT3D(#17,$,$);
#17=IFCCARTESIANPOINT((1.,2.,3.));
ENDSEC;\nEND-ISO-10303-21;\n"
        );
        let model = StepCodec.read_bytes(text.as_bytes()).expect("parses");
        let mesh = compile_product_mesh(&model, EntityId(10), Tolerance::MILLIMETRE)
            .expect("compiles")
            .expect("a body");
        let bounds = mesh.bounds();
        assert_eq!(bounds.min.to_array(), min, "{schema}");
        assert_eq!(
            bounds.max.to_array(),
            [min[0] + 4.0, min[1] + 2.0, 4.5],
            "{schema}"
        );
    }
}
