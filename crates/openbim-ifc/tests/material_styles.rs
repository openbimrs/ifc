//! A material's styles per view, authored and read back by the colour and
//! fill resolvers (#618).

#![cfg(all(
    feature = "style",
    feature = "material",
    feature = "properties",
    feature = "step",
    feature = "schema"
))]

use ifc::material::{create_material_styles, MaterialError, MaterialStylesDraft};
use ifc::style::{StyleIndex, StyleView};
use ifc::{material_fill_for_view, Codec, EntityId, Model, StepCodec, Transaction, Value};

const CONCRETE: EntityId = EntityId(20);
const BRICK: EntityId = EntityId(21);

/// Two materials, a grey and a red fill and a shading; `contexts` are the
/// project's.
fn model(schema: &str, contexts: &str, records: &str) -> Model {
    let shading = match schema {
        "IFC2X3" => "#43=IFCSURFACESTYLESHADING(#44);",
        _ => "#43=IFCSURFACESTYLESHADING(#44,0.);",
    };
    let fill = |id: u64, name: &str, colour: u64| match schema {
        "IFC2X3" => format!("#{id}=IFCFILLAREASTYLE('{name}',(#{colour}));"),
        _ => format!("#{id}=IFCFILLAREASTYLE('{name}',(#{colour}),.F.);"),
    };
    let material = |id: u64, name: &str| match schema {
        "IFC2X3" => format!("#{id}=IFCMATERIAL('{name}');"),
        _ => format!("#{id}=IFCMATERIAL('{name}',$,$);"),
    };
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
         FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('{schema}'));\nENDSEC;\nDATA;
#1=IFCPROJECT('0YvctVUKr0kugbFTf53O9L',$,'P',$,$,$,$,({contexts}),#3);
#3=IFCUNITASSIGNMENT((#5,#6));
#5=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#6=IFCSIUNIT(*,.PLANEANGLEUNIT.,$,.RADIAN.);
{records}
{}
{}
{}
{}
#41=IFCCOLOURRGB($,0.5,0.5,0.5);
#42=IFCSURFACESTYLE('Shade',.BOTH.,(#43));
{shading}
#44=IFCCOLOURRGB($,1.,0.,0.);
ENDSEC;\nEND-ISO-10303-21;\n",
        material(20, "Concrete"),
        material(21, "Brick"),
        fill(30, "Cut", 41),
        fill(31, "Seen", 44),
    );
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

const MODEL_CONTEXT: &str = "#2=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#4,$);
#4=IFCAXIS2PLACEMENT3D(#7,$,$);
#7=IFCCARTESIANPOINT((0.,0.,0.));";

fn all() -> MaterialStylesDraft {
    MaterialStylesDraft::new()
        .section(EntityId(30))
        .elevation(EntityId(31))
        .shading(EntityId(42))
}

fn count(model: &Model, kind: &str) -> usize {
    model.ids_of_type(kind).len()
}

#[test]
fn both_resolvers_read_what_is_authored() {
    for schema in ["IFC2X3", "IFC4", "IFC4X3_ADD2"] {
        let mut model = model(schema, "#2", MODEL_CONTEXT);
        let mut tx = Transaction::new(&model);
        create_material_styles(&mut tx, &model, CONCRETE, all()).expect("stages");
        // The second material shares the contexts of the first, staged only.
        let cut = MaterialStylesDraft::new().section(EntityId(31));
        create_material_styles(&mut tx, &model, BRICK, cut).expect("stages");
        tx.commit(&mut model).expect("commits");
        assert!(model.dangling_references().is_empty());

        for (material, view, name) in [
            (CONCRETE, "SECTION_VIEW", Some("Cut")),
            (CONCRETE, "ELEVATION_VIEW", Some("Seen")),
            (BRICK, "SECTION_VIEW", Some("Seen")),
            (BRICK, "ELEVATION_VIEW", None),
        ] {
            let fill = material_fill_for_view(&model, material, view)
                .unwrap_or_else(|error| panic!("{schema} {view}: {error}"));
            let found = fill.and_then(|fill| fill.name.map(|name| name.to_string()));
            assert_eq!(found.as_deref(), name, "{schema} {material} {view}");
        }
        let release = ifc::schema::SchemaVersion::from_header_token(schema).expect("known");
        let tables = ifc::schema::for_version(release).expect("bundled");
        let styles = StyleIndex::new(StyleView::new(&model, tables)).expect("indexes");
        let colour = styles
            .material_colour(CONCRETE)
            .expect("resolves")
            .expect("a colour");
        assert_eq!(colour.rgb, [1.0, 0.0, 0.0], "{schema}");
        assert_eq!(styles.material_colour(BRICK).expect("resolves"), None);

        // One Plan context beside the model's, three sub-contexts, and both
        // roots in the project.
        assert_eq!(count(&model, "IFCGEOMETRICREPRESENTATIONCONTEXT"), 2);
        assert_eq!(count(&model, "IFCGEOMETRICREPRESENTATIONSUBCONTEXT"), 3);
        let contexts = model.get(EntityId(1)).expect("the project").attributes[7].as_list();
        assert_eq!(contexts.expect("a list").len(), 2, "{schema}");
        let plan = model
            .of_type("IFCGEOMETRICREPRESENTATIONCONTEXT")
            .find(|(_, entity)| entity.text(1) == Some("Plan"))
            .expect("created");
        assert_eq!(plan.1.attributes[3], Value::Real(1e-5), "the Precision");
    }
}

/// Existing contexts are used as they are, whatever they are called.
#[test]
fn existing_contexts_are_found() {
    let records = format!(
        "{MODEL_CONTEXT}
#8=IFCGEOMETRICREPRESENTATIONCONTEXT('Plan','Plan',3,1.E-05,#4,$);
#9=IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Hatching','Plan',*,*,*,*,#8,$,.SECTION_VIEW.,$);
#10=IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Axis','Model',*,*,*,*,#2,$,.MODEL_VIEW.,$);
#11=IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Body','Model',*,*,*,*,#2,$,.MODEL_VIEW.,$);"
    );
    let mut model = model("IFC4", "#2,#8", &records);
    let mut tx = Transaction::new(&model);
    let draft = MaterialStylesDraft::new()
        .section(EntityId(30))
        .shading(EntityId(42));
    create_material_styles(&mut tx, &model, CONCRETE, draft).expect("stages");
    tx.commit(&mut model).expect("commits");
    assert_eq!(count(&model, "IFCGEOMETRICREPRESENTATIONCONTEXT"), 2);
    assert_eq!(count(&model, "IFCGEOMETRICREPRESENTATIONSUBCONTEXT"), 3);
    let used: Vec<_> = model
        .of_type("IFCSTYLEDREPRESENTATION")
        .filter_map(|(_, entity)| entity.attributes[0].as_ref_id())
        .collect();
    assert_eq!(used, [EntityId(9), EntityId(11)], "not the Axis");
}

#[test]
fn what_is_no_style_for_the_view_is_refused_and_nothing_is_staged() {
    let mut base = model("IFC4", "#2", MODEL_CONTEXT);
    let mut tx = Transaction::new(&base);
    create_material_styles(&mut tx, &base, BRICK, all()).expect("stages");
    tx.commit(&mut base).expect("commits");
    let mut tx = Transaction::new(&base);
    let new = MaterialStylesDraft::new;
    for (material, draft) in [
        (CONCRETE, new()),
        (CONCRETE, new().section(EntityId(42))),
        (CONCRETE, new().elevation(EntityId(42))),
        (CONCRETE, new().shading(EntityId(30))),
        (EntityId(30), all()),
        (EntityId(999), all()),
        // Its definition representation is there already.
        (BRICK, all()),
    ] {
        assert!(
            create_material_styles(&mut tx, &base, material, draft).is_err(),
            "{material} {draft:?}"
        );
        assert!(tx.is_empty(), "{material} {draft:?}");
    }
    // Without a project there is nowhere to state a new context.
    let mut orphan = model("IFC4", "#2", MODEL_CONTEXT);
    orphan.remove(EntityId(1));
    let mut tx = Transaction::new(&orphan);
    let error = create_material_styles(&mut tx, &orphan, CONCRETE, all()).expect_err("refused");
    assert!(
        matches!(error, MaterialError::AuthoringInvalid { entity, .. } if entity == "IFCPROJECT"),
        "{error}"
    );
    assert!(tx.is_empty());
}
