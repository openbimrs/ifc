//! `reset_absolute_coordinates` (#471): the numbers change, the building does
//! not.
#![cfg(all(
    feature = "recipe",
    feature = "mesh",
    feature = "schema",
    feature = "step"
))]

use ifc::geometry::compile::{compile_product_mesh, Tolerance};
use ifc::recipe::{reset_absolute_coordinates, AbsoluteReason, RecipeError};
use ifc::{Codec, EntityId, Model, StepCodec, Value};

const HEAD: &str = "\
#1=IFCPROJECT('0Absolute0000000000001',$,'P',$,$,$,$,(#2),#3);
#2=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#4,$);
#3=IFCUNITASSIGNMENT((#5));
#4=IFCAXIS2PLACEMENT3D(#6,$,$);
#5=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);
#6=IFCCARTESIANPOINT((0.,0.,0.));
#7=IFCDIRECTION((0.,0.,1.));
#8=IFCLOCALPLACEMENT($,#4);
";

fn parse(release: &str, data: &str) -> Model {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('','',(''),(''),'','','');\n\
FILE_SCHEMA(('{release}'));\nENDSEC;\nDATA;\n{HEAD}{data}\nENDSEC;\nEND-ISO-10303-21;\n"
    );
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

/// A product `#id` with the items.
fn product(id: u64, items: &str) -> String {
    format!(
        "#{id}=IFCBUILDINGELEMENTPROXY('0Absolute00000000{id:05}',$,'E{id}',$,$,#8,#{}0001,$,$);
#{id}0001=IFCPRODUCTDEFINITIONSHAPE($,$,(#{id}0002));
#{id}0002=IFCSHAPEREPRESENTATION(#2,'Body','Brep',({items}));\n",
        id
    )
}

/// A tetrahedron of 1 m as `#{at}`, its corner at 512, 5648 and 0.1 km.
fn brep(at: u64) -> String {
    let id = |n: u64| format!("#{}", at + n);
    let face = |n: u64, [a, b, c]: [u64; 3]| {
        format!(
            "{}=IFCFACE(({}));\n{}=IFCFACEOUTERBOUND({},.T.);\n{}=IFCPOLYLOOP(({},{},{}));\n",
            id(n),
            id(n + 1),
            id(n + 1),
            id(n + 2),
            id(n + 2),
            id(a),
            id(b),
            id(c)
        )
    };
    format!(
        "#{at}=IFCFACETEDBREP({});\n{}=IFCCLOSEDSHELL(({},{},{},{}));
{}=IFCCARTESIANPOINT((512000000.,5648000000.,100000.));
{}=IFCCARTESIANPOINT((512001000.,5648000000.,100000.));
{}=IFCCARTESIANPOINT((512000000.,5648001000.,100000.));
{}=IFCCARTESIANPOINT((512000000.,5648000000.,101000.));\n",
        id(1),
        id(1),
        id(10),
        id(20),
        id(30),
        id(40),
        id(2),
        id(3),
        id(4),
        id(5)
    ) + &face(10, [2, 4, 3])
        + &face(20, [2, 3, 5])
        + &face(30, [3, 4, 5])
        + &face(40, [4, 2, 5])
}

/// The corners of a product's mesh in the world, metres.
fn corners(model: &Model, id: u64) -> Vec<[f64; 3]> {
    let mesh = compile_product_mesh(model, EntityId(id), Tolerance::MILLIMETRE)
        .unwrap_or_else(|error| panic!("#{id}: {error}"))
        .expect("a Body");
    mesh.positions.iter().map(|p| [p.x, p.y, p.z]).collect()
}

fn assert_same(before: &[[f64; 3]], after: &[[f64; 3]]) {
    assert_eq!(before.len(), after.len());
    for (a, b) in before.iter().zip(after) {
        // An f64 at 5.6e6 m has steps of 1e-9.
        let near = a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6);
        assert!(near, "{a:?} is not {b:?}");
    }
}

/// The largest number in any point.
fn largest(model: &Model, below: &[u64]) -> f64 {
    let mut open: Vec<EntityId> = below.iter().map(|id| EntityId(*id)).collect();
    let mut largest = 0.0_f64;
    while let Some(id) = open.pop() {
        let entity = model.get(id).expect("there");
        if entity.is_type("IFCCARTESIANPOINT") {
            let numbers = entity.attributes[0].as_list().expect("a list").iter();
            for number in numbers {
                if let Value::Real(number) = number {
                    largest = largest.max(number.abs());
                }
            }
        }
        open.extend(entity.references());
    }
    largest
}

#[test]
fn far_shapes_go_near_and_stay_where_they_are() {
    // An extrusion, a tessellation and a block with a shared position at the
    // origin beside a far one, a boolean, and a map put far away.
    let data = brep(1000)
        + &product(100, "#1000")
        + "#2000=IFCEXTRUDEDAREASOLID(#2001,#2002,#7,3000.);
#2001=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,200.,400.);
#2002=IFCAXIS2PLACEMENT3D(#2003,$,$);
#2003=IFCCARTESIANPOINT((512000000.,5648000000.,0.));\n"
        + &product(200, "#2000")
        + "#3000=IFCMAPPEDITEM(#3001,#3002);
#3001=IFCREPRESENTATIONMAP(#4,#3003);
#3002=IFCCARTESIANTRANSFORMATIONOPERATOR3D($,$,#2003,$,$);
#3003=IFCSHAPEREPRESENTATION(#2,'Body','SweptSolid',(#3004));
#3004=IFCEXTRUDEDAREASOLID(#2001,#4,#7,1000.);\n"
        + &product(300, "#3000")
        + "#4000=IFCBOOLEANCLIPPINGRESULT(.DIFFERENCE.,#4001,#4002);
#4001=IFCEXTRUDEDAREASOLID(#2001,#2002,#7,2000.);
#4002=IFCHALFSPACESOLID(#4003,.F.);
#4003=IFCPLANE(#4004);
#4004=IFCAXIS2PLACEMENT3D(#4005,#7,$);
#4005=IFCCARTESIANPOINT((512000000.,5648000000.,1500.));\n"
        + &product(400, "#4000")
        + "#5000=IFCEXTRUDEDAREASOLID(#2001,#4,#7,1000.);\n"
        + &product(500, "#5000");
    let mut model = parse("IFC4", &data);
    let ids = [100, 200, 300, 400, 500];
    let before = ids.map(|id| corners(&model, id));
    let report = reset_absolute_coordinates(&mut model, 10_000.0).expect("resets");
    assert_eq!(report.left, []);
    let reset: Vec<u64> = report.reset.iter().map(|(id, _)| id.0).collect();
    assert_eq!(reset, [100, 200, 300, 400], "#500 is near");
    // The middle in whole metres; the height is near and stays.
    assert_eq!(report.reset[1].1, [512_000.0, 5_648_000.0, 0.0]);
    for (id, before) in ids.iter().zip(&before) {
        assert_same(before, &corners(&model, *id));
        assert!(largest(&model, &[id * 10_000 + 2]) <= 101_000.0, "#{id}");
    }
    // The origin others use is untouched.
    let origin = model.get(EntityId(6)).expect("there");
    assert_eq!(origin.attributes[0], Value::List(vec![Value::Real(0.0); 3]));

    let again = reset_absolute_coordinates(&mut model, 10_000.0).expect("nothing to do");
    assert_eq!((again.reset.len(), again.left.len()), (0, 0));
}

#[test]
fn ifc2x3_has_the_same_shapes() {
    let mut model = parse("IFC2X3", &(brep(1000) + &product(100, "#1000")));
    let before = corners(&model, 100);
    let report = reset_absolute_coordinates(&mut model, 10_000.0).expect("resets");
    assert_eq!(report.reset.len(), 1);
    assert_same(&before, &corners(&model, 100));
}

#[test]
fn what_is_placed_on_the_product_stays_too() {
    let data = brep(1000)
        + &product(100, "#1000").replace(",#8,", ",#9,")
        + "#9=IFCLOCALPLACEMENT(#8,#4);
#10=IFCLOCALPLACEMENT(#9,#11);
#11=IFCAXIS2PLACEMENT3D(#12,$,$);
#12=IFCCARTESIANPOINT((500.,0.,0.));
#5000=IFCEXTRUDEDAREASOLID(#2001,#4,#7,1000.);
#2001=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,200.,400.);\n"
        + &product(500, "#5000").replace(",#8,", ",#10,");
    let mut model = parse("IFC4", &data);
    let before = corners(&model, 500);
    reset_absolute_coordinates(&mut model, 10_000.0).expect("resets");
    assert_same(&before, &corners(&model, 500));
}

#[test]
fn the_boundary_of_a_space_moves_with_it() {
    let space = product(100, "#1000")
        .replace("IFCBUILDINGELEMENTPROXY(", "IFCSPACE(")
        .replace(",$,$);\n#1000001", ",$,.ELEMENT.,$,$);\n#1000001");
    let data = brep(2000)
        + &space.replace("#1000", "#2000")
        + "#50=IFCRELSPACEBOUNDARY('0Absolute0000000000050',$,$,$,#100,#60,#51,.PHYSICAL.,.INTERNAL.);
#51=IFCCONNECTIONSURFACEGEOMETRY(#52,$);
#52=IFCCURVEBOUNDEDPLANE(#53,#56,());
#53=IFCPLANE(#54);
#54=IFCAXIS2PLACEMENT3D(#55,$,$);
#55=IFCCARTESIANPOINT((512000000.,5648000000.,100000.));
#56=IFCPOLYLINE((#57,#58,#59,#57));
#57=IFCCARTESIANPOINT((0.,0.));
#58=IFCCARTESIANPOINT((1000.,0.));
#59=IFCCARTESIANPOINT((0.,1000.));
#60=IFCWALL('0Absolute0000000000060',$,'W',$,$,#8,$,$,$);\n";
    let mut model = parse("IFC4", &data);
    let report = reset_absolute_coordinates(&mut model, 10_000.0).expect("resets");
    assert_eq!((report.reset.len(), report.left.len()), (1, 0));
    assert!(largest(&model, &[51]) <= 100_000.0);
    // Its outline is in the plane and keeps its numbers.
    let corner = model.get(EntityId(58)).expect("there");
    assert_eq!(
        corner.attributes[0].as_list().map(|l| l[0].clone()),
        Some(Value::Real(1000.0))
    );
}

#[test]
fn what_cannot_be_moved_is_said() {
    let far = "#6001=IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,#6002);
#6002=IFCPOLYLINE((#6003,#6004,#6005,#6003));
#6003=IFCCARTESIANPOINT((512000000.,0.));
#6004=IFCCARTESIANPOINT((512001000.,0.));
#6005=IFCCARTESIANPOINT((512000000.,1000.));\n";
    let data = brep(1000)
        // In a profile, whose numbers other numbers are relative to.
        + far
        + "#6000=IFCEXTRUDEDAREASOLID(#6001,#4,#7,1000.);\n"
        + &product(100, "#6000")
        // In a form without a rule.
        + "#7000=IFCSECTIONEDSPINE(#7001,(#6001,#6001),(#7002,#7002));
#7001=IFCCOMPOSITECURVE((),.F.);\n#7002=IFCAXIS2PLACEMENT3D(#1002,$,$);\n"
        + &product(200, "#7000,#1000")
        // A solid that is an operand of something no product has.
        + &brep(8000)
        + "#8900=IFCBOOLEANRESULT(.UNION.,#8000,#8000);\n"
        + &product(300, "#8000");
    let mut model = parse("IFC4", &data);
    let old = model.clone();
    let report = reset_absolute_coordinates(&mut model, 10_000.0).expect("reports");
    assert_eq!(report.reset, []);
    let entity = EntityId;
    assert_eq!(
        report.left,
        [
            (
                entity(100),
                AbsoluteReason::Inside {
                    entity: entity(6001)
                }
            ),
            (
                entity(200),
                AbsoluteReason::Form {
                    entity: entity(7000)
                }
            ),
            (
                entity(300),
                AbsoluteReason::Shared {
                    entity: entity(8000)
                }
            ),
        ]
    );
    assert!(old.iter().eq(model.iter()), "nothing changed");
    let refused = reset_absolute_coordinates(&mut model, 0.0);
    assert!(matches!(refused, Err(RecipeError::NotFinite { .. })));
}

#[test]
fn products_with_one_shape_go_together() {
    let data = brep(1000) + &product(100, "#1000") + &product(200, "#1000");
    let mut model = parse("IFC4", &data);
    let before = corners(&model, 200);
    let report = reset_absolute_coordinates(&mut model, 10_000.0).expect("resets");
    assert_eq!(report.reset.len(), 2);
    assert_same(&before, &corners(&model, 200));
    assert_same(&before, &corners(&model, 100));
}

fn fixtures(directory: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(directory).expect("a directory") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            fixtures(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "ifc") {
            found.push(path);
        }
    }
}

/// The box around a product in the world, or `None` when it has no mesh.
fn bounds(model: &Model, id: EntityId) -> Option<[f64; 6]> {
    let mesh = compile_product_mesh(model, id, Tolerance::MILLIMETRE).ok()??;
    let mut found = [f64::INFINITY; 6];
    for point in &mesh.positions {
        for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
            found[axis] = found[axis].min(value);
            found[axis + 3] = found[axis + 3].min(0.0 - value);
        }
    }
    Some(found)
}

/// With a limit of half a metre nearly every shape is rewritten; none may move.
#[test]
fn no_fixture_moves() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test/fixtures");
    let mut paths = Vec::new();
    fixtures(&root, &mut paths);
    paths.sort();
    let (mut reset, mut compared) = (0, 0);
    for path in paths {
        let bytes = std::fs::read(&path).expect("bytes");
        let Ok(old) = StepCodec.read_bytes(&bytes) else {
            continue;
        };
        let mut new = old.clone();
        // Hostile files and those without a unit are refused.
        let Ok(report) = reset_absolute_coordinates(&mut new, 0.5) else {
            assert!(old.iter().eq(new.iter()), "{}", path.display());
            continue;
        };
        reset += report.reset.len();
        for (id, offset) in report.reset {
            let Some(before) = bounds(&old, id) else {
                continue;
            };
            let after = bounds(&new, id);
            let after = after.unwrap_or_else(|| panic!("{} {id}: no mesh", path.display()));
            let near = before.iter().zip(&after).all(|(a, b)| (a - b).abs() < 1e-4);
            assert!(
                near,
                "{} {id} {offset:?}: {before:?} {after:?}",
                path.display()
            );
            compared += 1;
        }
    }
    assert!(
        reset > 40 && compared > 30,
        "{reset} reset, {compared} compared"
    );
}
