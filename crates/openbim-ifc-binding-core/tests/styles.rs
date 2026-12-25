//! Styles and layers (#491) over `synthetic-styles/styles_ifc4.ifc`.

use openbim_ifc_binding_core::IfcModel;

fn path() -> String {
    let path = "/../../test/fixtures/synthetic-styles/styles_ifc4.ifc";
    format!("{}{path}", env!("CARGO_MANIFEST_DIR"))
}

#[cfg(not(feature = "styles"))]
#[test]
fn styles_refuse_without_the_feature() {
    let model = IfcModel::open(std::path::Path::new(&path())).expect("fixture reads");
    assert_eq!(model.styles().unwrap_err().code(), "feature-disabled");
}

#[cfg(all(feature = "styles", feature = "ifc4"))]
mod read {
    use openbim_ifc_binding_core::styles::Styles;
    use openbim_ifc_binding_core::value::Tagged;

    use super::*;

    fn edited(from: &str, to: &str) -> IfcModel {
        let text = std::fs::read_to_string(path()).expect("fixture");
        assert!(text.contains(from), "{from}");
        IfcModel::parse(text.replacen(from, to, 1).as_bytes()).expect("parses")
    }

    fn read() -> Styles {
        let model = IfcModel::open(std::path::Path::new(&path())).expect("fixture reads");
        model.styles().expect("reads")
    }

    fn typed(type_name: &str, value: f64) -> Option<Tagged> {
        Some(Tagged::Typed {
            type_name: type_name.into(),
            value: Box::new(Tagged::Real(value)),
        })
    }

    #[test]
    fn an_item_names_its_styles_through_the_assignment() {
        let item = &read().styled_items[0];
        assert_eq!((item.item, &item.styles[..]), (Some(13), &[22, 30][..]));
        assert_eq!(item.name.as_deref(), Some("Painted"));
    }

    #[test]
    fn a_surface_has_its_colour_and_reflectance() {
        let styles = read();
        let [glass, plain] = &styles.surface_styles[..] else {
            panic!("two surface styles");
        };
        let sky = glass.colour.as_ref().expect("a colour");
        assert_eq!((sky.id, &sky.rgb[..]), (24, &[0.5, 0.75, 1.0][..]));
        assert_eq!((&*glass.side, glass.transparency), ("BOTH", Some(0.6)));
        let rendering = glass.rendering.as_ref().expect("a rendering");
        assert_eq!(rendering.reflectance_method, "PHONG");
        let diffuse = rendering.diffuse.as_ref().expect("a factor");
        assert_eq!((diffuse.factor, &diffuse.colour), (Some(0.8), &None));
        let specular = rendering.specular.as_ref().expect("a colour");
        assert_eq!(specular.colour.as_ref().map(|colour| colour.id), Some(25));
        assert_eq!(
            rendering.specular_highlight,
            typed("IFCSPECULAREXPONENT", 64.0)
        );
        assert!(rendering.reflection.is_none());
        assert!(plain.rendering.is_none() && plain.colour.is_some());
        assert_eq!((plain.transparency, &plain.elements[..]), (None, &[27][..]));
    }

    #[test]
    fn a_predefined_colour_has_its_name_and_numbers_when_it_has_any() {
        let styles = read();
        let line = &styles.curve_styles[0];
        let red = line.colour.as_ref().expect("a colour");
        assert_eq!(
            (red.name.as_deref(), &red.rgb[..]),
            (Some("red"), &[1.0, 0.0, 0.0][..])
        );
        assert_eq!(line.width, typed("IFCPOSITIVELENGTHMEASURE", 0.0005));
        assert_eq!(line.model_or_draughting, Some(false));
        let fill = &styles.fill_styles[0];
        assert_eq!(fill.fills, [33, 34]);
        let by_layer = fill.colour.as_ref().expect("a colour");
        assert_eq!(
            (by_layer.name.as_deref(), by_layer.rgb.len()),
            (Some("by layer"), 0)
        );
        let text = &styles.text_styles[0];
        assert_eq!(
            (text.font, &text.font_family[..]),
            (36, &["Arial", "sans-serif"].map(String::from)[..])
        );
        assert_eq!(
            (text.font_weight.as_deref(), &text.font_variant),
            (Some("700"), &None)
        );
        assert_eq!(text.font_size, typed("IFCPOSITIVELENGTHMEASURE", 0.0035));
    }

    #[test]
    fn a_layer_is_visible_only_when_it_says_so() {
        let styles = read();
        let [walls, glazing] = &styles.layers[..] else {
            panic!("two layers");
        };
        assert_eq!(
            (&*walls.name, &walls.items[..], walls.is_on),
            ("A-WALL", &[12][..], None)
        );
        assert_eq!(
            (glazing.is_on, glazing.is_frozen),
            (Some(true), Some(false))
        );
        assert_eq!(glazing.styles, [26]);
    }

    #[test]
    fn what_does_not_fit_is_refused() {
        let code = |model: IfcModel| model.styles().unwrap_err().code();
        assert_eq!(
            code(edited("(('IFC4'))", "(('IFC4X2'))")),
            "unsupported-schema"
        );
        assert_eq!(code(edited("(#22)", "(#99)")), "missing-reference");
        assert_eq!(code(edited("0.5,0.75,1.", "0.5,0.75,2.")), "invalid-model");
        assert_eq!(code(edited(".BOTH.", ".INSIDE.")), "invalid-model");
    }

    #[cfg(feature = "ifc2x3")]
    #[test]
    fn ifc2x3_styles_go_through_the_assignment_too() {
        let file = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('IFC2X3'));\nENDSEC;\nDATA;
#1=IFCCARTESIANPOINT((0.,0.));\n#2=IFCSTYLEDITEM(#1,(#3),$);
#3=IFCPRESENTATIONSTYLEASSIGNMENT((#4,IFCNULLSTYLE(.NULL.)));\n#4=IFCCURVESTYLE('C',$,$,#5);
#5=IFCCOLOURRGB($,0.,0.,0.);
ENDSEC;\nEND-ISO-10303-21;\n";
        let styles = IfcModel::parse(file.as_bytes())
            .expect("parses")
            .styles()
            .expect("reads");
        assert_eq!(styles.styled_items[0].styles, [4]);
        let line = &styles.curve_styles[0];
        assert_eq!(
            (line.colour.as_ref().map(|c| c.id), line.model_or_draughting),
            (Some(5), None)
        );
    }
}
