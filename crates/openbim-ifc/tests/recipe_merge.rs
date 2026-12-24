//! Extracting, splitting and merging models (#471).
#![cfg(all(feature = "recipe", feature = "schema", feature = "step"))]

use std::collections::BTreeSet;

use ifc::recipe::{extract, merge, split_by_storey, Leftovers, RecipeError};
use ifc::{product_world_transform, Codec, EntityId, GlobalIdMode, Model, StepCodec};

fn parse(release: &str, data: &str) -> Model {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('','',(''),(''),'','','');\n\
FILE_SCHEMA(('{release}'));\nENDSEC;\nDATA;\n{data}\nENDSEC;\nEND-ISO-10303-21;\n"
    );
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

/// Two storeys: a typed wall with an opening, a door in it and a property set
/// on the ground floor, a wall of the same type above, a tree on the site.
const HOUSE: &str = "#1=IFCPROJECT('0Merge0000000000000001',$,'House',$,$,$,$,(#5),#2);
#2=IFCUNITASSIGNMENT((#3,#4));
#3=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);
#4=IFCSIUNIT(*,.AREAUNIT.,$,.SQUARE_METRE.);
#5=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#6,$);
#6=IFCAXIS2PLACEMENT3D(#7,$,$);
#7=IFCCARTESIANPOINT((0.,0.,0.));
#10=IFCSITE('0Merge0000000000000010',$,'Site',$,$,#11,$,$,.ELEMENT.,$,$,$,$,$);
#11=IFCLOCALPLACEMENT($,#6);
#12=IFCBUILDING('0Merge0000000000000012',$,'Building',$,$,#13,$,$,.ELEMENT.,$,$,$);
#13=IFCLOCALPLACEMENT(#11,#6);
#14=IFCBUILDINGSTOREY('0Merge0000000000000014',$,'Ground',$,$,#15,$,$,.ELEMENT.,0.);
#15=IFCLOCALPLACEMENT(#13,#6);
#16=IFCBUILDINGSTOREY('0Merge0000000000000016',$,'Upper',$,$,#17,$,$,.ELEMENT.,3000.);
#17=IFCLOCALPLACEMENT(#13,#18);
#18=IFCAXIS2PLACEMENT3D(#19,$,$);
#19=IFCCARTESIANPOINT((0.,0.,3000.));
#20=IFCRELAGGREGATES('0Merge0000000000000020',$,$,$,#1,(#10));
#21=IFCRELAGGREGATES('0Merge0000000000000021',$,$,$,#10,(#12));
#22=IFCRELAGGREGATES('0Merge0000000000000022',$,$,$,#12,(#14,#16));
#30=IFCWALL('0Merge0000000000000030',$,'Wall G',$,$,#31,#84,$,$);
#31=IFCLOCALPLACEMENT(#15,#6);
#32=IFCOPENINGELEMENT('0Merge0000000000000032',$,'Hole',$,$,#31,$,$,.OPENING.);
#33=IFCDOOR('0Merge0000000000000033',$,'Door',$,$,#31,$,$,$,$,$,$,$);
#34=IFCRELVOIDSELEMENT('0Merge0000000000000034',$,$,$,#30,#32);
#35=IFCRELFILLSELEMENT('0Merge0000000000000035',$,$,$,#32,#33);
#36=IFCWALL('0Merge0000000000000036',$,'Wall U',$,$,#37,#87,$,$);
#37=IFCLOCALPLACEMENT(#17,#6);
#38=IFCGEOGRAPHICELEMENT('0Merge0000000000000038',$,'Tree',$,$,#11,$,$,$);
#40=IFCRELCONTAINEDINSPATIALSTRUCTURE('0Merge0000000000000040',$,$,$,(#30,#33),#14);
#41=IFCRELCONTAINEDINSPATIALSTRUCTURE('0Merge0000000000000041',$,$,$,(#36),#16);
#42=IFCRELCONTAINEDINSPATIALSTRUCTURE('0Merge0000000000000042',$,$,$,(#38),#10);
#50=IFCWALLTYPE('0Merge0000000000000050',$,'W',$,$,$,(#80),$,$,.STANDARD.);
#51=IFCRELDEFINESBYTYPE('0Merge0000000000000051',$,$,$,(#30,#36),#50);
#52=IFCDOORTYPE('0Merge0000000000000052',$,'D',$,$,$,$,$,$,.DOOR.,.SINGLE_SWING_LEFT.,$,$);
#53=IFCRELDEFINESBYTYPE('0Merge0000000000000053',$,$,$,(#33),#52);
#60=IFCPROPERTYSET('0Merge0000000000000060',$,'Notes',$,(#61));
#61=IFCPROPERTYSINGLEVALUE('Colour',$,IFCLABEL('red'),$);
#62=IFCRELDEFINESBYPROPERTIES('0Merge0000000000000062',$,$,$,(#30,#36),#60);
#70=IFCMATERIAL('Brick',$,$);
#71=IFCRELASSOCIATESMATERIAL('0Merge0000000000000071',$,$,$,(#30),#70);
#72=IFCRELASSOCIATESMATERIAL('0Merge0000000000000072',$,$,$,(#36),#73);
#73=IFCMATERIALLAYERSETUSAGE(#74,.AXIS2.,.POSITIVE.,0.,$);
#74=IFCMATERIALLAYERSET((#75),$,$);
#75=IFCMATERIALLAYER(#76,200.,$,$,$,$,$);
#76=IFCMATERIAL('Concrete',$,$);
#80=IFCREPRESENTATIONMAP(#6,#81);
#81=IFCSHAPEREPRESENTATION(#5,'Body','CSG',(#82));
#82=IFCBLOCK(#6,1000.,200.,2500.);
#83=IFCCARTESIANTRANSFORMATIONOPERATOR3D($,$,#7,$,$);
#84=IFCPRODUCTDEFINITIONSHAPE($,$,(#85));
#85=IFCSHAPEREPRESENTATION(#5,'Body','MappedRepresentation',(#86));
#86=IFCMAPPEDITEM(#80,#83);
#87=IFCPRODUCTDEFINITIONSHAPE($,$,(#88));
#88=IFCSHAPEREPRESENTATION(#5,'Body','MappedRepresentation',(#89));
#89=IFCMAPPEDITEM(#80,#83);
#90=IFCPRESENTATIONLAYERASSIGNMENT('Walls',$,(#85,#88),$);";

fn ids(ids: &[u64]) -> BTreeSet<EntityId> {
    ids.iter().copied().map(EntityId).collect()
}

fn count(model: &Model, class: &str) -> usize {
    model.ids_of_type(class).len()
}

/// No finding, and no reference to an entity that is not there.
#[track_caller]
fn assert_sound(model: &Model) {
    let report = ifc::validate::validate_declared(model).expect("validates");
    assert!(report.is_conformant(), "{:?}", report.findings());
    for (id, entity) in model.iter() {
        for to in entity.references() {
            assert!(model.get(to).is_some(), "{id} references {to}");
        }
    }
}

fn height(model: &Model, id: u64) -> f64 {
    let units = ifc::geometry::units::resolve(model).expect("units");
    let placed = product_world_transform(model, &units, EntityId(id));
    placed.expect("placed").origin[2]
}

#[test]
fn an_extract_has_what_was_asked_for_and_what_it_needs() {
    let mut model = parse("IFC4", HOUSE);
    assert_sound(&model);
    let report = extract(&mut model, &ids(&[36]), &ids(&[]), Leftovers::Remove).expect("extracts");
    assert_eq!(report.elements, [30, 33, 38].map(EntityId));
    assert_eq!(report.types, [EntityId(52)], "no door is left");
    assert_eq!(
        (count(&model, "IFCWALL"), count(&model, "IFCOPENINGELEMENT")),
        (1, 0)
    );
    assert_eq!(
        count(&model, "IFCBUILDINGSTOREY"),
        2,
        "the spatial structure stays"
    );
    assert_eq!(
        (
            count(&model, "IFCWALLTYPE"),
            count(&model, "IFCPROPERTYSET")
        ),
        (1, 1)
    );
    assert_sound(&model);
}

#[test]
fn a_split_and_a_merge_give_the_model_back() {
    let model = parse("IFC4", HOUSE);
    let split = split_by_storey(&model).expect("splits");
    assert_eq!(split.elsewhere, [EntityId(38)], "the tree is on no storey");
    let [ground, upper] = &split.storeys[..] else {
        panic!("two storeys");
    };
    assert_eq!(
        (ground.name.as_deref(), upper.storey),
        (Some("Ground"), EntityId(16))
    );
    for (part, walls, doors) in [(ground, 1, 1), (upper, 1, 0)] {
        assert_eq!(count(&part.model, "IFCWALL"), walls);
        assert_eq!(count(&part.model, "IFCDOOR"), doors);
        assert_eq!(count(&part.model, "IFCDOORTYPE"), doors);
        assert_eq!(count(&part.model, "IFCBUILDINGSTOREY"), 1);
        assert_eq!(count(&part.model, "IFCBUILDING"), 1);
        assert_sound(&part.model);
    }
    assert!((height(&upper.model, 36) - 3.0).abs() < 1e-9);

    let mut merged = ground.model.clone();
    let report = merge(&mut merged, &upper.model, GlobalIdMode::Merge, 1).expect("merges");
    assert_sound(&merged);
    assert!(report.units.is_empty() && report.contexts.is_empty() && !report.converted);
    for class in [
        "IFCPROJECT",
        "IFCSITE",
        "IFCBUILDING",
        "IFCBUILDINGSTOREY",
        "IFCWALL",
        "IFCDOOR",
        "IFCWALLTYPE",
        "IFCPROPERTYSET",
        "IFCRELAGGREGATES",
        "IFCRELDEFINESBYTYPE",
        "IFCRELDEFINESBYPROPERTIES",
        "IFCSIUNIT",
        "IFCGEOMETRICREPRESENTATIONCONTEXT",
        "IFCRELASSOCIATESMATERIAL",
        "IFCMATERIAL",
        "IFCMATERIALLAYERSETUSAGE",
        "IFCREPRESENTATIONMAP",
        "IFCPRESENTATIONLAYERASSIGNMENT",
        "IFCLOCALPLACEMENT",
    ] {
        let expected = count(&model, class);
        assert_eq!(count(&merged, class), expected, "{class}");
    }
}

/// Another office's model of the same site: metres, its own `GlobalId`s except
/// for the site, a second property set `Notes` and a force unit.
const OTHER: &str = "#1=IFCPROJECT('1Merge0000000000000001',$,'Pipes',$,$,$,$,(#5),#2);
#2=IFCUNITASSIGNMENT((#3,#4,#8));
#3=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#4=IFCSIUNIT(*,.AREAUNIT.,$,.SQUARE_METRE.);
#5=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#6,$);
#6=IFCAXIS2PLACEMENT3D(#7,$,$);
#7=IFCCARTESIANPOINT((0.,0.,2.));
#8=IFCSIUNIT(*,.FORCEUNIT.,$,.NEWTON.);
#10=IFCSITE('0Merge0000000000000010',$,'Site',$,$,#11,$,$,.ELEMENT.,$,$,$,$,$);
#11=IFCLOCALPLACEMENT($,#6);
#20=IFCRELAGGREGATES('1Merge0000000000000020',$,$,$,#1,(#10));
#30=IFCPIPESEGMENT('1Merge0000000000000030',$,'Pipe',$,$,#11,$,$,$);
#40=IFCRELCONTAINEDINSPATIALSTRUCTURE('1Merge0000000000000040',$,$,$,(#30),#10);";

#[test]
fn a_model_in_another_unit_joins_at_its_size() {
    let mut model = parse("IFC4", HOUSE);
    let report = merge(&mut model, &parse("IFC4", OTHER), GlobalIdMode::Merge, 1).expect("merges");
    assert!(report.converted);
    assert_eq!(report.units.len(), 1, "the target had no unit of force");
    assert_eq!(
        (count(&model, "IFCSITE"), count(&model, "IFCPROJECT")),
        (1, 1)
    );
    assert_eq!(
        report.superseded,
        [EntityId(20)],
        "the site is in the project already"
    );
    let pipe = model.ids_of_type("IFCPIPESEGMENT")[0];
    assert!((height(&model, pipe.0) - 2.0).abs() < 1e-9);
    assert_sound(&model);
}

#[test]
fn separate_models_keep_their_objects_apart() {
    let mut model = parse("IFC4", HOUSE);
    let mode = GlobalIdMode::RegenerateColliding;
    let report = merge(&mut model, &parse("IFC4", OTHER), mode, 1).expect("merges");
    assert_eq!(count(&model, "IFCSITE"), 2);
    assert_eq!(report.regenerated.len(), 1, "the second site");
    assert_sound(&model);
}

#[test]
fn what_cannot_be_merged_is_refused_and_the_target_stays() {
    let mapped = |east: &str| {
        let map = format!(
            "{HOUSE}\n#170=IFCPROJECTEDCRS('EPSG:25832',$,$,$,$,$,#171);
#171=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#172=IFCMAPCONVERSION(#5,#170,{east},5600000.,0.,$,$,0.001);"
        );
        parse("IFC4", &map)
    };
    let areas = HOUSE.replace(".AREAUNIT.,$,", ".AREAUNIT.,.MILLI.,");
    let mut target = mapped("500000.");
    let before = StepCodec.write_bytes(&target).expect("writes");
    let mut refusal =
        |source: &Model| merge(&mut target, source, GlobalIdMode::Merge, 1).unwrap_err();
    assert!(matches!(
        refusal(&mapped("500010.")),
        RecipeError::DifferentMaps { .. }
    ));
    let units = refusal(&parse("IFC4", &areas));
    assert!(matches!(&units, RecipeError::DifferentUnits { kind, .. } if kind == "AREAUNIT"));
    let empty = refusal(&parse("IFC4", "#7=IFCCARTESIANPOINT((0.,0.,0.));"));
    assert!(matches!(empty, RecipeError::Unsupported { .. }));
    assert!(StepCodec.write_bytes(&target).expect("writes") == before);

    // The same place is no conflict, and is stated once.
    merge(&mut target, &mapped("500000."), GlobalIdMode::Merge, 1).expect("merges");
    assert_eq!(count(&target, "IFCMAPCONVERSION"), 1);
    // Only the source says where it is: the target learns it.
    let mut target = parse("IFC4", HOUSE);
    merge(&mut target, &mapped("500000."), GlobalIdMode::Merge, 1).expect("merges");
    assert_eq!(count(&target, "IFCMAPCONVERSION"), 1);
    assert_sound(&target);
}

#[test]
fn materials_are_one_only_when_their_properties_are() {
    let stated = |value: &str| {
        let extra = format!(
            "{HOUSE}
#180=IFCMATERIALPROPERTIES('Pset_MaterialCommon',$,(#181),#76);
#181=IFCPROPERTYSINGLEVALUE('MassDensity',$,IFCMASSDENSITYMEASURE({value}),$);"
        );
        parse("IFC4", &extra)
    };
    for (value, materials) in [("2400.", 2), ("1800.", 3)] {
        let mut model = stated("2400.");
        let mut other = stated(value);
        // Another building altogether, of the same materials.
        ifc::recipe::regenerate_global_ids(&mut other, ifc::recipe::GlobalIdScope::All, 9)
            .expect("new ids");
        merge(&mut model, &other, GlobalIdMode::Merge, 1).expect("merges");
        assert_eq!(count(&model, "IFCWALL"), 4);
        assert_eq!(count(&model, "IFCMATERIAL"), materials, "{value}");
        assert_eq!(count(&model, "IFCMATERIALPROPERTIES"), materials - 1);
        assert_eq!(count(&model, "IFCRELASSOCIATESMATERIAL"), 4);
        assert_sound(&model);
    }
}

#[test]
fn a_layer_goes_with_its_set() {
    let mut model = parse("IFC4", HOUSE);
    // The same layer in a set of another name.
    let renamed = HOUSE.replace(
        "IFCMATERIALLAYERSET((#75),$,$)",
        "IFCMATERIALLAYERSET((#75),'New',$)",
    );
    let mut other = parse("IFC4", &renamed);
    ifc::recipe::regenerate_global_ids(&mut other, ifc::recipe::GlobalIdScope::All, 9)
        .expect("new ids");
    merge(&mut model, &other, GlobalIdMode::Merge, 1).expect("merges");
    assert_eq!(count(&model, "IFCMATERIALLAYERSET"), 2);
    assert_eq!(count(&model, "IFCMATERIALLAYER"), 2);
    assert_eq!(count(&model, "IFCMATERIAL"), 2);
    assert_sound(&model);
}
