//! A project library read as one thing (#619).

#![cfg(all(feature = "step", feature = "schema"))]

use ifc::library::{contents, Libraries, LibraryAnomaly};
use ifc::schema::{for_version, SchemaVersion};
use ifc::{Codec, EntityId, Model, StepCodec};

fn id(id: u64) -> EntityId {
    EntityId(id)
}

fn ids(all: &[u64]) -> Vec<EntityId> {
    all.iter().copied().map(EntityId).collect()
}

/// A library of two wall types and three materials: concrete (cut grey), a
/// layer set of it and brick (cut red), and insulation without a style.
const LIBRARY: &str = "#1=IFCPROJECT('0YvctVUKr0kugbFTf53O01',$,'P',$,$,$,$,(#2),#3);
#2=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#4,$);
#3=IFCUNITASSIGNMENT((#5));
#4=IFCAXIS2PLACEMENT3D(#6,$,$);
#5=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#6=IFCCARTESIANPOINT((0.,0.,0.));
#10=IFCPROJECTLIBRARY('0YvctVUKr0kugbFTf53O10',$,'Office library',$,$,$,$,$,$);
#11=IFCRELDECLARES('0YvctVUKr0kugbFTf53O11',$,$,$,#1,(#10));
#12=IFCLIBRARYINFORMATION('Office',' 2.1',#13,'2026-12-01T00:00:00','https://example.org/office',$);
#13=IFCORGANIZATION($,'Example',$,$,$);
#14=IFCRELASSOCIATESLIBRARY('0YvctVUKr0kugbFTf53O14',$,$,$,(#10),#12);
#15=IFCRELDECLARES('0YvctVUKr0kugbFTf53O15',$,$,$,#10,(#16,#17));
#16=IFCWALLTYPE('0YvctVUKr0kugbFTf53O16',$,'W1',$,$,$,$,$,$,.STANDARD.);
#17=IFCWALLTYPE('0YvctVUKr0kugbFTf53O17',$,'W2',$,$,$,$,$,$,.STANDARD.);
#20=IFCMATERIAL('Concrete',$,$);
#21=IFCMATERIAL('Brick',$,$);
#22=IFCMATERIAL('Insulation',$,$);
#23=IFCMATERIALLAYERSET((#24,#25),'Cavity',$);
#24=IFCMATERIALLAYER(#20,0.2,$,$,$,$,$);
#25=IFCMATERIALLAYER(#21,0.1,$,$,$,$,$);
#30=IFCLIBRARYREFERENCE($,'concrete','Concrete',$,$,#12);
#31=IFCEXTERNALREFERENCERELATIONSHIP($,$,#30,(#20));
#32=IFCLIBRARYREFERENCE($,'cavity','Cavity',$,$,#12);
#33=IFCEXTERNALREFERENCERELATIONSHIP($,$,#32,(#23,#22));
#40=IFCMATERIALDEFINITIONREPRESENTATION($,$,(#41),#20);
#41=IFCSTYLEDREPRESENTATION(#2,'Style','Material',(#42));
#42=IFCSTYLEDITEM($,(#43),$);
#43=IFCFILLAREASTYLE('Grey',(#44),$);
#44=IFCCOLOURRGB($,0.5,0.5,0.5);
#50=IFCMATERIALDEFINITIONREPRESENTATION($,$,(#51),#21);
#51=IFCSTYLEDREPRESENTATION(#2,'Style','Material',(#52));
#52=IFCSTYLEDITEM($,(#53),$);
#53=IFCFILLAREASTYLE('Red',(#54),$);
#54=IFCCOLOURRGB($,1.,0.,0.);";

fn read(schema: &str, extra: &str) -> (Model, Libraries) {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
         FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('{schema}'));\nENDSEC;\nDATA;
{extra}\nENDSEC;\nEND-ISO-10303-21;\n"
    );
    let model = StepCodec.read_bytes(text.as_bytes()).expect("parses");
    let release = SchemaVersion::from_header_token(schema).expect("known");
    let found = contents(&model, for_version(release).expect("bundled"));
    (model, found)
}

#[test]
fn a_library_is_read_with_everything_that_belongs_to_it() {
    for schema in ["IFC4", "IFC4X3_ADD2"] {
        let (_, found) = read(schema, LIBRARY);
        assert_eq!(found.anomalies, [], "{schema}");
        let [library] = found.libraries.as_slice() else {
            panic!("{found:?}")
        };
        assert_eq!(library.library, id(10));
        assert_eq!(library.name.as_deref(), Some("Office library"));
        assert_eq!(library.declared_by, Some(id(1)));
        assert_eq!(library.declared, ids(&[16, 17]));
        assert_eq!(library.materials, ids(&[20, 22, 23]));
        assert_eq!(library.styles, ids(&[43, 53]), "brick's through the set");
        let info = library.info.as_ref().expect("stated");
        assert_eq!(info.id, id(12));
        assert_eq!(info.name.as_deref(), Some("Office"));
        assert_eq!(info.version.as_deref(), Some(" 2.1"));
        assert_eq!(info.publisher, Some(id(13)));
        assert_eq!(info.version_date.as_deref(), Some("2026-12-01T00:00:00"));
        assert_eq!(info.location.as_deref(), Some("https://example.org/office"));
    }
}

#[test]
fn what_does_not_fit_is_reported_and_the_rest_is_read() {
    let extra = "
#60=IFCRELDECLARES('0YvctVUKr0kugbFTf53O60',$,$,$,#1,(#10,#999));
#61=IFCLIBRARYINFORMATION('Other',$,$,$,$,$);
#62=IFCLIBRARYREFERENCE($,'x','X',$,$,#61);
#63=IFCMATERIAL('Foreign',$,$);
#64=IFCEXTERNALREFERENCERELATIONSHIP($,$,#62,(#63));
#65=IFCLIBRARYREFERENCE('https://example.org',$,$,$,$,$);
#66=IFCEXTERNALREFERENCERELATIONSHIP($,$,#65,(#63));
#70=IFCPROJECTLIBRARY('0YvctVUKr0kugbFTf53O70',$,'Bare',$,$,$,$,$,$);
#71=IFCRELDECLARES('0YvctVUKr0kugbFTf53O71',$,$,$,#70,(#17));";
    let (_, found) = read("IFC4", &format!("{LIBRARY}{extra}"));
    assert_eq!(found.libraries.len(), 2);
    assert_eq!(found.libraries[0].materials, ids(&[20, 22, 23]));
    assert_eq!(found.libraries[1].declared, ids(&[17]));
    assert_eq!(found.libraries[1].info, None);
    let expected = [
        LibraryAnomaly::Dangling {
            from: id(60),
            attribute: "RelatedDefinitions",
            to: id(999),
        },
        LibraryAnomaly::DeclaredTwice {
            library: id(10),
            relationships: ids(&[11, 60]),
        },
        LibraryAnomaly::DefinitionShared {
            definition: id(17),
            libraries: ids(&[10, 70]),
        },
        LibraryAnomaly::NoInformation { library: id(70) },
        LibraryAnomaly::ForeignReference {
            reference: id(62),
            information: id(61),
            materials: ids(&[63]),
        },
        LibraryAnomaly::UnresolvedReference {
            reference: id(65),
            materials: ids(&[63]),
        },
    ];
    assert_eq!(found.anomalies, expected);
}

#[test]
fn a_model_without_a_library_has_none() {
    let project = "#1=IFCPROJECT('0YvctVUKr0kugbFTf53O01',$,'P',$,$,$,$,(#2),#3);";
    for schema in ["IFC2X3", "IFC4"] {
        assert_eq!(read(schema, project).1, Libraries::default(), "{schema}");
    }
}
