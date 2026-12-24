//! Profile dimensions and the profile usage of members (#570).

use ifc_model::{EntityId, Value};
use ifc_schema::Schema;
use ifc_validate::Report;

use super::cases::Case;
use super::fixtures::{check, declared, entity, ifc4, text, GUID_A, GUID_B};

fn profile(schema: &Schema, type_name: &str, dimensions: &[(&str, f64)]) -> Report {
    let token = match schema.version() {
        Some(ifc_schema::SchemaVersion::Ifc2x3) => "IFC2X3",
        Some(ifc_schema::SchemaVersion::Ifc4x3) => "IFC4X3_ADD2",
        _ => "IFC4",
    };
    let mut model = declared(token);
    let mut values = vec![("ProfileType", Value::Enum("AREA".into()))];
    values.extend(dimensions.iter().map(|(name, v)| (*name, Value::Real(*v))));
    model.push(entity(schema, type_name, &values));
    check(&model, schema)
}

/// Overall width and depth, web and flange thickness, fillet radius.
fn i_shape(schema: &Schema, [width, depth, web, flange]: [f64; 4], fillet: Option<f64>) -> Report {
    let mut dimensions = vec![
        ("OverallWidth", width),
        ("OverallDepth", depth),
        ("WebThickness", web),
        ("FlangeThickness", flange),
    ];
    dimensions.extend(fillet.map(|radius| ("FilletRadius", radius)));
    profile(schema, "IFCISHAPEPROFILEDEF", &dimensions)
}

/// Depth, flange width, web and flange thickness.
fn t_shape(schema: &Schema, [depth, width, web, flange]: [f64; 4]) -> Report {
    let dimensions = [
        ("Depth", depth),
        ("FlangeWidth", width),
        ("WebThickness", web),
        ("FlangeThickness", flange),
    ];
    profile(schema, "IFCTSHAPEPROFILEDEF", &dimensions)
}

fn material_profile(type_name: &str, priority: Option<i64>) -> Report {
    let schema = ifc_schema::ifc4();
    let mut model = declared("IFC4");
    let priority: Vec<_> = priority
        .map(|priority| ("Priority", Value::Integer(priority)))
        .into_iter()
        .collect();
    model.push(entity(schema, type_name, &priority));
    ifc4(&model)
}

fn usage(type_name: &str, attribute: &str, point: i64) -> Report {
    let schema = ifc_schema::ifc4();
    let mut model = declared("IFC4");
    model.push(entity(
        schema,
        type_name,
        &[(attribute, Value::Integer(point))],
    ));
    ifc4(&model)
}

/// A member related to one material definition of each of `materials`.
fn member(type_name: &str, materials: &[&str]) -> Report {
    let schema = ifc_schema::ifc4();
    let mut model = declared("IFC4");
    let member = model.push(entity(schema, type_name, &[("GlobalId", text(GUID_A))]));
    for (index, material) in materials.iter().enumerate() {
        let material: EntityId = model.push(entity(schema, material, &[]));
        let guid = GUID_B.replace("631", &format!("63{index}"));
        model.push(entity(
            schema,
            "IFCRELASSOCIATESMATERIAL",
            &[
                ("GlobalId", text(&guid)),
                ("RelatedObjects", Value::List(vec![Value::Ref(member)])),
                ("RelatingMaterial", Value::Ref(material)),
            ],
        ));
    }
    ifc4(&model)
}

pub const CASES: &[Case] = &[
    Case {
        rule: "IfcIShapeProfileDef.WR1",
        form: "IFC2X3: flanges that fill the depth",
        fails: || i_shape(ifc_schema::ifc2x3(), [100., 200., 6., 100.], None),
        passes: || i_shape(ifc_schema::ifc2x3(), [100., 200., 6., 99.], None),
    },
    Case {
        rule: "IfcIShapeProfileDef.WR2",
        form: "IFC2X3: a web as wide as the flange",
        fails: || i_shape(ifc_schema::ifc2x3(), [100., 200., 100., 8.], None),
        passes: || i_shape(ifc_schema::ifc2x3(), [100., 200., 99., 8.], None),
    },
    Case {
        rule: "IfcIShapeProfileDef.WR3",
        form: "IFC2X3: a fillet wider than the flange beside the web",
        fails: || i_shape(ifc_schema::ifc2x3(), [100., 200., 6., 8.], Some(47.5)),
        passes: || i_shape(ifc_schema::ifc2x3(), [100., 200., 6., 8.], Some(47.)),
    },
    Case {
        rule: "IfcIShapeProfileDef.WR3",
        form: "IFC2X3: a fillet higher than the web, and none at all",
        fails: || i_shape(ifc_schema::ifc2x3(), [100., 40., 6., 8.], Some(12.5)),
        passes: || i_shape(ifc_schema::ifc2x3(), [100., 40., 6., 8.], None),
    },
    Case {
        rule: "IfcTShapeProfileDef.WR1",
        form: "IFC2X3: a flange as thick as the depth",
        fails: || t_shape(ifc_schema::ifc2x3(), [100., 80., 6., 100.]),
        passes: || t_shape(ifc_schema::ifc2x3(), [100., 80., 6., 99.]),
    },
    Case {
        rule: "IfcTShapeProfileDef.WR2",
        form: "IFC2X3: a web as wide as the flange",
        fails: || t_shape(ifc_schema::ifc2x3(), [100., 80., 80., 8.]),
        passes: || t_shape(ifc_schema::ifc2x3(), [100., 80., 79., 8.]),
    },
    Case {
        rule: "IfcIShapeProfileDef.ValidFlangeThickness",
        form: "IFC4: flanges that fill the depth",
        fails: || i_shape(ifc_schema::ifc4(), [100., 200., 6., 100.], None),
        passes: || i_shape(ifc_schema::ifc4(), [100., 200., 6., 99.], None),
    },
    Case {
        rule: "IfcIShapeProfileDef.ValidWebThickness",
        form: "IFC4: a web as wide as the flange",
        fails: || i_shape(ifc_schema::ifc4(), [100., 200., 100., 8.], None),
        passes: || i_shape(ifc_schema::ifc4(), [100., 200., 99., 8.], None),
    },
    Case {
        rule: "IfcIShapeProfileDef.ValidFilletRadius",
        form: "IFC4: a fillet wider than the flange beside the web",
        fails: || i_shape(ifc_schema::ifc4(), [100., 200., 6., 8.], Some(47.5)),
        passes: || i_shape(ifc_schema::ifc4(), [100., 200., 6., 8.], Some(47.)),
    },
    Case {
        rule: "IfcIShapeProfileDef.ValidFilletRadius",
        form: "IFC4: a fillet higher than the web, and none at all",
        fails: || i_shape(ifc_schema::ifc4(), [100., 40., 6., 8.], Some(12.5)),
        passes: || i_shape(ifc_schema::ifc4(), [100., 40., 6., 8.], None),
    },
    Case {
        rule: "IfcTShapeProfileDef.ValidFlangeThickness",
        form: "IFC4: a flange as thick as the depth",
        fails: || t_shape(ifc_schema::ifc4(), [100., 80., 6., 100.]),
        passes: || t_shape(ifc_schema::ifc4(), [100., 80., 6., 99.]),
    },
    Case {
        rule: "IfcTShapeProfileDef.ValidWebThickness",
        form: "IFC4: a web as wide as the flange",
        fails: || t_shape(ifc_schema::ifc4(), [100., 80., 80., 8.]),
        passes: || t_shape(ifc_schema::ifc4(), [100., 80., 79., 8.]),
    },
    Case {
        rule: "IfcIShapeProfileDef.ValidFlangeThickness",
        form: "IFC4X3: flanges that fill the depth",
        fails: || i_shape(ifc_schema::ifc4x3(), [100., 200., 6., 100.], None),
        passes: || i_shape(ifc_schema::ifc4x3(), [100., 200., 6., 99.], None),
    },
    Case {
        rule: "IfcIShapeProfileDef.ValidWebThickness",
        form: "IFC4X3: a web as wide as the flange",
        fails: || i_shape(ifc_schema::ifc4x3(), [100., 200., 100., 8.], None),
        passes: || i_shape(ifc_schema::ifc4x3(), [100., 200., 99., 8.], None),
    },
    Case {
        rule: "IfcIShapeProfileDef.ValidFilletRadius",
        form: "IFC4X3: a fillet wider than the flange beside the web",
        fails: || i_shape(ifc_schema::ifc4x3(), [100., 200., 6., 8.], Some(47.5)),
        passes: || i_shape(ifc_schema::ifc4x3(), [100., 200., 6., 8.], Some(47.)),
    },
    Case {
        rule: "IfcIShapeProfileDef.ValidFilletRadius",
        form: "IFC4X3: a fillet higher than the web, and none at all",
        fails: || i_shape(ifc_schema::ifc4x3(), [100., 40., 6., 8.], Some(12.5)),
        passes: || i_shape(ifc_schema::ifc4x3(), [100., 40., 6., 8.], None),
    },
    Case {
        rule: "IfcTShapeProfileDef.ValidFlangeThickness",
        form: "IFC4X3: a flange as thick as the depth",
        fails: || t_shape(ifc_schema::ifc4x3(), [100., 80., 6., 100.]),
        passes: || t_shape(ifc_schema::ifc4x3(), [100., 80., 6., 99.]),
    },
    Case {
        rule: "IfcTShapeProfileDef.ValidWebThickness",
        form: "IFC4X3: a web as wide as the flange",
        fails: || t_shape(ifc_schema::ifc4x3(), [100., 80., 80., 8.]),
        passes: || t_shape(ifc_schema::ifc4x3(), [100., 80., 79., 8.]),
    },
    Case {
        rule: "IfcMaterialProfile.NormalizedPriority",
        form: "priority above 100",
        fails: || material_profile("IFCMATERIALPROFILE", Some(101)),
        passes: || material_profile("IFCMATERIALPROFILE", Some(100)),
    },
    Case {
        rule: "IfcMaterialProfile.NormalizedPriority",
        form: "the offsets subtype inherits it; unset passes",
        fails: || material_profile("IFCMATERIALPROFILEWITHOFFSETS", Some(-1)),
        passes: || material_profile("IFCMATERIALPROFILEWITHOFFSETS", None),
    },
    Case {
        rule: "IfcCardinalPointReference.GreaterThanZero",
        form: "a cardinal point of zero",
        fails: || usage("IFCMATERIALPROFILESETUSAGE", "CardinalPoint", 0),
        passes: || usage("IFCMATERIALPROFILESETUSAGE", "CardinalPoint", 1),
    },
    Case {
        rule: "IfcCardinalPointReference.GreaterThanZero",
        form: "a negative end point of a tapering usage",
        fails: || usage("IFCMATERIALPROFILESETUSAGETAPERING", "CardinalEndPoint", -5),
        passes: || usage("IFCMATERIALPROFILESETUSAGETAPERING", "CardinalEndPoint", 5),
    },
    Case {
        rule: "IfcBeamStandardCase.HasMaterialProfileSetUsage",
        form: "no material at all",
        fails: || member("IFCBEAMSTANDARDCASE", &[]),
        passes: || member("IFCBEAMSTANDARDCASE", &["IFCMATERIALPROFILESETUSAGE"]),
    },
    Case {
        rule: "IfcBeamStandardCase.HasMaterialProfileSetUsage",
        form: "a profile set instead of its usage",
        fails: || member("IFCBEAMSTANDARDCASE", &["IFCMATERIALPROFILESET"]),
        passes: || {
            member(
                "IFCBEAMSTANDARDCASE",
                &["IFCMATERIALPROFILESETUSAGETAPERING"],
            )
        },
    },
    Case {
        rule: "IfcColumnStandardCase.HasMaterialProfileSetUsage",
        form: "no material at all",
        fails: || member("IFCCOLUMNSTANDARDCASE", &[]),
        passes: || member("IFCCOLUMNSTANDARDCASE", &["IFCMATERIALPROFILESETUSAGE"]),
    },
    Case {
        rule: "IfcColumnStandardCase.HasMaterialProfileSetUsage",
        form: "a profile set instead of its usage",
        fails: || member("IFCCOLUMNSTANDARDCASE", &["IFCMATERIALPROFILESET"]),
        passes: || {
            member(
                "IFCCOLUMNSTANDARDCASE",
                &["IFCMATERIALPROFILESETUSAGETAPERING"],
            )
        },
    },
    Case {
        rule: "IfcMemberStandardCase.HasMaterialProfileSetUsage",
        form: "no material at all",
        fails: || member("IFCMEMBERSTANDARDCASE", &[]),
        passes: || member("IFCMEMBERSTANDARDCASE", &["IFCMATERIALPROFILESETUSAGE"]),
    },
    Case {
        rule: "IfcMemberStandardCase.HasMaterialProfileSetUsage",
        form: "a profile set instead of its usage",
        fails: || member("IFCMEMBERSTANDARDCASE", &["IFCMATERIALPROFILESET"]),
        passes: || {
            member(
                "IFCMEMBERSTANDARDCASE",
                &["IFCMATERIALPROFILESETUSAGETAPERING"],
            )
        },
    },
    Case {
        rule: "IfcBeamStandardCase.HasMaterialProfileSetUsage",
        form: "two usages; a plain beam needs none",
        fails: || {
            member(
                "IFCBEAMSTANDARDCASE",
                &["IFCMATERIALPROFILESETUSAGE", "IFCMATERIALPROFILESETUSAGE"],
            )
        },
        passes: || member("IFCBEAM", &[]),
    },
];
